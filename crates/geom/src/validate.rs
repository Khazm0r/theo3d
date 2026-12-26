use crate::{Bounds, GeometryError, MAX_CANDIDATES, Mesh, Size, Vec3, spatial, topology};

/// Measurements of the actual polygonal surface, in metres, m² and m³.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct Metrics {
    pub size: Size,
    pub edges: usize,
    pub genus: usize,
    pub bounds: Bounds,
    pub area: f64,
    pub volume: f64,
}

/// One connected, oriented, closed triangle surface. Access is read-only so
/// the measurements and the geometry always refer to the same validated state.
#[derive(Debug, Clone, PartialEq)]
pub struct Solid {
    mesh: Mesh,
    metrics: Metrics,
    swarm: bool,
}

impl Solid {
    pub fn mesh(&self) -> &Mesh {
        &self.mesh
    }
    pub fn metrics(&self) -> &Metrics {
        &self.metrics
    }

    /// Whether this is a swarm of separate shells, such as the leaves of a
    /// bush. See [`Mesh::validate_swarm`].
    pub fn is_swarm(&self) -> bool {
        self.swarm
    }

    /// Discard the validation guarantee to edit the geometry.
    pub fn into_mesh(self) -> Mesh {
        self.mesh
    }
}

impl Mesh {
    /// Check a raw mesh without allocating a second copy of its geometry.
    pub fn inspect(&self) -> Result<Metrics, GeometryError> {
        let (bounds, measures) = screen(self)?;
        let size = self.size();
        let topology = topology::check(self)?;
        spatial::check(self, MAX_CANDIDATES)?;

        // The determinant's absolute products give a scale for cancellation.
        // Never reinterpret a reversed shell as a positive volume.
        let volume6 = measures.volume6.total();
        if volume6 <= 64.0 * f64::EPSILON * measures.magnitude.total() {
            return Err(GeometryError::Orientation {
                signed_volume: volume6 / 6.0,
            });
        }
        // A connected orientable closed surface has χ = 2 − 2g.
        let genus = (2 + topology.edges - size.vertices - size.triangles) / 2;
        Ok(Metrics {
            size,
            edges: topology.edges,
            genus,
            bounds,
            area: measures.double_area.total() * 0.5,
            volume: volume6 / 6.0,
        })
    }

    /// Check and seal a raw mesh for export or further read-only use.
    ///
    /// ```
    /// use theo_geom::{Primitive, Vec3};
    /// let cube = Primitive::Cuboid { size: Vec3::splat(2.0) };
    /// let solid = cube.mesh()?.validate()?;
    /// assert_eq!(solid.metrics().volume, 8.0);
    /// # Ok::<(), theo_geom::GeometryError>(())
    /// ```
    pub fn validate(self) -> Result<Solid, GeometryError> {
        let metrics = self.inspect()?;
        Ok(Solid {
            mesh: self,
            metrics,
            swarm: false,
        })
    }

    /// Check a mesh of many separate shells, such as leaves. Each shell is a
    /// valid solid of its own, but two of them may cross. The measurements are
    /// sums over all shells. For drawing only: set operations and edits need
    /// one connected surface.
    pub fn validate_swarm(self) -> Result<Solid, GeometryError> {
        // Indices and faces first, the grouping below relies on them.
        let (bounds, _) = screen(&self)?;
        let mut root: Vec<u32> = (0..self.vertices.len() as u32).collect();
        fn find(root: &mut [u32], mut i: u32) -> u32 {
            while root[i as usize] != i {
                root[i as usize] = root[root[i as usize] as usize];
                i = root[i as usize];
            }
            i
        }
        for t in &self.triangles {
            for k in [1, 2] {
                let (a, b) = (find(&mut root, t[0]), find(&mut root, t[k]));
                root[a.max(b) as usize] = a.min(b);
            }
        }
        // Shells in the order of their first vertex.
        let mut number = vec![u32::MAX; self.vertices.len()];
        let mut place = vec![0; self.vertices.len()];
        let mut shells: Vec<Mesh> = vec![];
        for (i, &p) in self.vertices.iter().enumerate() {
            let r = find(&mut root, i as u32) as usize;
            if number[r] == u32::MAX {
                number[r] = shells.len() as u32;
                shells.push(Mesh {
                    vertices: vec![],
                    triangles: vec![],
                });
            }
            let shell = &mut shells[number[r] as usize];
            place[i] = shell.vertices.len() as u32;
            shell.vertices.push(p);
        }
        for t in &self.triangles {
            let shell = number[find(&mut root, t[0]) as usize] as usize;
            let local = t.map(|i| place[i as usize]);
            shells[shell].triangles.push(local);
        }
        let mut sum = Metrics {
            size: self.size(),
            edges: 0,
            genus: 0,
            bounds,
            area: 0.,
            volume: 0.,
        };
        for shell in &shells {
            let m = shell.inspect()?;
            sum.edges += m.edges;
            sum.genus += m.genus;
            sum.area += m.area;
            sum.volume += m.volume;
        }
        Ok(Solid {
            mesh: self,
            metrics: sum,
            swarm: shells.len() > 1,
        })
    }
}

fn screen(mesh: &Mesh) -> Result<(Bounds, Measures), GeometryError> {
    let size = mesh.size().check()?;
    if size.vertices == 0 || size.triangles == 0 {
        return Err(GeometryError::Empty);
    }
    let bounds = check_positions(&mesh.vertices)?;
    Ok((bounds, measure_faces(mesh, bounds)?))
}

/// This checks coordinates, indices and triangles only. The sign is usable
/// for selecting the global winding after enforcing local consistency.
pub(crate) fn screen_for_repair(mesh: &Mesh) -> Result<f64, GeometryError> {
    let (_, m) = screen(mesh)?;
    Ok(m.volume6.total() / 6.)
}

/// Keep products of coordinate differences in the normal f64 exponent range
/// for the cross products, lengths and adaptive determinant predicates.
fn check_positions(points: &[Vec3]) -> Result<Bounds, GeometryError> {
    let mut bounds = Bounds::point(points[0]);
    for (vertex, &v) in points.iter().enumerate() {
        if !valid_position(v) {
            return Err(GeometryError::Coordinate { vertex });
        }
        bounds = bounds.union(Bounds::point(v));
    }
    Ok(bounds)
}

pub(crate) fn valid_position(v: Vec3) -> bool {
    v.to_array()
        .iter()
        .all(|&x| x == 0.0 || (1e-60..=1e30).contains(&x.abs()))
}

/// Shared by full validation and local edit preflight.
pub(crate) fn face_normal(ab: Vec3, ac: Vec3, bc: Vec3) -> Option<(Vec3, f64)> {
    let cross = ab.cross(ac);
    let twice = cross.length();
    let longest_sq = ab
        .length_squared()
        .max(ac.length_squared())
        .max(bc.length_squared());
    (twice > 64.0 * f64::EPSILON * longest_sq).then_some((cross, twice))
}

/// Neumaier summation, in face order, including for alternating signed volumes.
#[derive(Default)]
struct Sum {
    main: f64,
    correction: f64,
}

impl Sum {
    fn add(&mut self, x: f64) {
        let sum = self.main + x;
        self.correction += if self.main.abs() >= x.abs() {
            (self.main - sum) + x
        } else {
            (x - sum) + self.main
        };
        self.main = sum;
    }

    fn total(&self) -> f64 {
        self.main + self.correction
    }
}

#[derive(Default)]
struct Measures {
    double_area: Sum,
    volume6: Sum,
    magnitude: Sum,
}

fn measure_faces(mesh: &Mesh, bounds: Bounds) -> Result<Measures, GeometryError> {
    let origin = (bounds.min + bounds.max) * 0.5;
    let mut measures = Measures::default();
    for (face, &indices) in mesh.triangles.iter().enumerate() {
        for index in indices {
            if index as usize >= mesh.vertices.len() {
                return Err(GeometryError::Index { face, index });
            }
        }
        let [a, b, c] = indices.map(|i| mesh.vertices[i as usize]);
        let ab = b - a;
        let ac = c - a;
        let (cross, twice) =
            face_normal(ab, ac, c - b).ok_or(GeometryError::Degenerate { face })?;
        measures.double_area.add(twice);
        let u = a - origin;
        measures.volume6.add(u.dot(cross));
        // Sum magnitudes of all six triple products before cancellation.
        let (p, q, r) = (u.abs(), ab.abs(), ac.abs());
        measures.magnitude.add(
            p.x * (q.y * r.z + q.z * r.y)
                + p.y * (q.z * r.x + q.x * r.z)
                + p.z * (q.x * r.y + q.y * r.x),
        );
    }
    Ok(measures)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Primitive, Transform};

    #[test]
    fn compensation_retains_small_terms() {
        let mut sum = Sum::default();
        for x in [1.0, 1e30, 2.0, -1e30] {
            sum.add(x);
        }
        assert_eq!(sum.total(), 3.);
    }

    #[test]
    fn exact_translated_box_and_reopen() {
        let raw = Primitive::Cuboid {
            size: Vec3::new(1.0, 2.0, 4.0),
        }
        .mesh()
        .unwrap()
        .transformed(&[Transform::Translate(Vec3::splat(1e14))])
        .unwrap();
        let solid = raw.clone().validate().unwrap();
        let m = solid.metrics();
        assert_eq!((m.edges, m.genus, m.area, m.volume), (18, 0, 28., 8.));
        assert_eq!(m.bounds.max - m.bounds.min, Vec3::new(1., 2., 4.));
        assert_eq!(solid.mesh(), &raw);
        assert_eq!(solid.into_mesh(), raw);
    }

    #[test]
    fn a_swarm_sums_its_shells_and_checks_each() {
        let cube = Primitive::Cuboid { size: Vec3::ONE }.mesh().unwrap();
        let mut two = cube.clone();
        let shift = Vec3::new(0.5, 0., 0.);
        two.vertices
            .extend(cube.vertices.iter().map(|&p| p + shift));
        let n = cube.vertices.len() as u32;
        let more = cube.triangles.iter().map(|t| t.map(|i| i + n));
        two.triangles.extend(more);
        assert!(two.clone().validate().is_err());
        let both = two.clone().validate_swarm().unwrap();
        assert!(both.is_swarm());
        assert_eq!((both.metrics().volume, both.metrics().area), (2., 12.));
        assert!(!cube.validate_swarm().unwrap().is_swarm());
        // One reversed shell is an error, whatever the others add up to.
        for f in &mut two.triangles[..12] {
            f.swap(1, 2);
        }
        assert!(two.validate_swarm().is_err());
    }

    #[test]
    fn rejects_reversed_shell_and_keeps_sign() {
        let mut raw = Primitive::Cuboid { size: Vec3::ONE }.mesh().unwrap();
        for f in &mut raw.triangles {
            f.swap(1, 2);
        }
        assert_eq!(
            raw.inspect(),
            Err(GeometryError::Orientation { signed_volume: -1. })
        );
    }
}
