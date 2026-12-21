//! Ring-based solids. The control data is cheap to count before tessellation.
//! Profiles are not "fixed" by welding. Every generated shell passes the same
//! geometric and topological checks as the built-in solids.
use crate::{GeometryError, Mesh, Size, Vec3};
use std::f64::consts::TAU;

type Result<T> = std::result::Result<T, GeometryError>;

/// End caps for sections of equal size. The strip mode pairs opposite vertices
/// of the ring: useful for a thin curved wall with inner and outer profiles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Caps {
    #[default]
    Fan,
    Strip,
    Closed,
}

#[derive(Clone, Debug)]
pub enum Profile {
    /// Spatial Catmull-Rom centreline with a radius at each control point.
    Sweep {
        path: Vec<[f64; 4]>,
        segments: u32,
        steps: u32,
        twist: f64,
        fluting: f64,
        phase: f64,
        limit_bends: bool,
        /// Compress the vertical direction in each tangent plane.
        flatten: f64,
    },
    /// Matched vertices in adjacent sections, without duplicated seam vertices.
    Loft { rings: Vec<Vec<Vec3>>, caps: Caps },
    /// Closed cross-section of (radius,z) pairs swept once about Z.
    Lathe {
        section: Vec<[f64; 2]>,
        segments: u32,
    },
}

fn param(field: &'static str, rule: &'static str) -> GeometryError {
    GeometryError::Parameter { field, rule }
}
fn range(field: &'static str, n: usize, min: usize, max: usize) -> Result<()> {
    if n < min || n > max {
        return Err(param(field, "count outside the permitted range"));
    }
    Ok(())
}
fn dimensions(rows: usize, width: usize, caps: Caps) -> Result<Size> {
    // Counts are bounded before multiplication even on a 32-bit target.
    range(
        "rings",
        rows,
        if caps == Caps::Closed { 3 } else { 2 },
        262_145,
    )?;
    range("section", width, 3, 1024)?;
    if caps == Caps::Strip && width % 2 != 0 {
        return Err(param("caps", "strip requires an even section size"));
    }
    let vertices = rows * width;
    Size {
        vertices,
        triangles: 2 * vertices - if caps == Caps::Closed { 0 } else { 4 },
    }
    .check()
}
fn direction(p: Vec3) -> Result<Vec3> {
    p.try_normalize().filter(|v| v.is_finite()).ok_or(param(
        "path",
        "coincident points, reversal or unrepresentable tangent",
    ))
}
impl Profile {
    /// Determine the exact untouched mesh budget before allocating vertices.
    pub fn size(&self) -> Result<Size> {
        match self {
            Self::Loft { rings, caps } => {
                range("rings", rings.len(), 2, 4096)?;
                let width = rings.first().map_or(0, Vec::len);
                let size = dimensions(rings.len(), width, *caps)?;
                if rings
                    .iter()
                    .any(|r| r.len() != width || r.iter().any(|p| !p.is_finite()))
                {
                    return Err(param("rings", "expected equal sections of finite points"));
                }
                Ok(size)
            }
            Self::Lathe { section, segments } => {
                range("segments", *segments as usize, 3, 4096)?;
                if section
                    .iter()
                    .any(|&[r, z]| !r.is_finite() || r <= 0. || !z.is_finite())
                {
                    return Err(param(
                        "section",
                        "finite radius > 0 and finite height required",
                    ));
                }
                dimensions(*segments as usize, section.len(), Caps::Closed)
            }
            Self::Sweep {
                path,
                segments,
                steps,
                twist,
                fluting,
                phase,
                flatten,
                ..
            } => {
                range("path", path.len(), 2, 4096)?;
                range("steps", *steps as usize, 1, 64)?;
                if path
                    .iter()
                    .any(|p| p[3] <= 0. || p.iter().any(|x| !x.is_finite()))
                {
                    return Err(param(
                        "path",
                        "finite coordinates and positive radii required",
                    ));
                }
                if path.windows(2).any(|p| p[0][..3] == p[1][..3]) {
                    return Err(param("path", "coincident control points"));
                }
                if !(0.0..=0.82).contains(flatten) {
                    return Err(param("flatten", "expected 0..0.82"));
                }
                if !(0.0..=0.5).contains(fluting)
                    || twist.abs() > 36000.
                    || phase.abs() > 1e6
                    || !twist.is_finite()
                    || !phase.is_finite()
                {
                    return Err(param(
                        "sweep",
                        "expected fluting 0..0.5, |twist| <= 36000 and |phase| <= 1000000",
                    ));
                }
                dimensions(
                    (path.len() - 1) * *steps as usize + 1,
                    *segments as usize,
                    Caps::Fan,
                )
            }
        }
    }
    /// Generate indexed triangles. Use Mesh::validate before treating the
    /// output as a solid. As with raw meshes, authors must avoid self-intersections.
    pub fn mesh(&self) -> Result<Mesh> {
        let size = self.size()?;
        let mut mesh = Mesh {
            vertices: Vec::with_capacity(size.vertices),
            triangles: Vec::with_capacity(size.triangles),
        };
        let (width, caps) = match self {
            Self::Loft { rings, caps } => {
                mesh.vertices.extend(rings.iter().flatten().copied());
                (rings[0].len(), *caps)
            }
            Self::Lathe { section, segments } => {
                for i in 0..*segments {
                    let (s, c) = libm::sincos(TAU * i as f64 / *segments as f64);
                    for &[r, z] in section {
                        mesh.vertices.push(Vec3::new(r * c, r * s, z));
                    }
                }
                (section.len(), Caps::Closed)
            }
            Self::Sweep {
                path,
                segments,
                steps,
                twist,
                fluting,
                phase,
                limit_bends,
                flatten,
            } => {
                let guides = sample_path(path, *steps as usize)?;
                let width = *segments as usize;
                let axis = transport(&guides, *limit_bends)?;
                let mut e = Vec3::ZERO;
                for (i, (&[x, y, z, _], (t, r))) in guides.iter().zip(axis).enumerate() {
                    if i == 0 {
                        e = direction(t.cross(if t.z.abs() > 0.85 { Vec3::Y } else { Vec3::Z }))?;
                    }
                    // Project, instead of constructing a new frame per knot.
                    // This keeps long nearly straight sections from flipping.
                    let u = e - t * t.dot(e);
                    e = if u.length_squared() < 1e-20 {
                        direction(t.cross(if t.z.abs() > 0.85 { Vec3::Y } else { Vec3::Z }))?
                    } else {
                        direction(u)?
                    };
                    let f = t.cross(e);
                    let h = i as f64;
                    for j in 0..width {
                        let a = TAU * j as f64 / width as f64;
                        let rotation = a + twist.to_radians() * h / (guides.len() - 1) as f64;
                        let (s, c) = libm::sincos(rotation);
                        let wave = if *fluting == 0. || i == 0 || i + 1 == guides.len() {
                            0.
                        } else {
                            0.53 * libm::sin(a * 5. + phase + 0.22 * h)
                                + 0.4 * libm::cos(a * 3. + phase * 3. - 0.07 * h)
                                + 0.21 * libm::sin(a * 8. - 0.11 * h)
                        };
                        let mut dir = e * c + f * s;
                        if *flatten > 0. {
                            // Projection into the section plane keeps the cap
                            // planar and avoids a frame flip on a vertical run.
                            dir -= (Vec3::Z - t * t.z) * (dir.z * flatten);
                        }
                        mesh.vertices
                            .push(Vec3::new(x, y, z) + dir * (r * (1. + fluting * wave)));
                    }
                }
                (width, Caps::Fan)
            }
        };
        connect(&mut mesh, width as u32, caps);
        debug_assert_eq!(mesh.size(), size);
        Ok(mesh)
    }
}

fn sample_path(path: &[[f64; 4]], steps: usize) -> Result<Vec<[f64; 4]>> {
    let n = path.len();
    let mut guides = Vec::with_capacity((n - 1) * steps + 1);
    for k in 0..n - 1 {
        let a = path[k.saturating_sub(1)];
        let b = path[k];
        let c = path[k + 1];
        let d = path[(k + 2).min(n - 1)];
        guides.push(b);
        for i in 1..steps {
            let t = i as f64 / steps as f64;
            let q: [f64; 4] = std::array::from_fn(|j| {
                let (w, x, y, z) = (a[j], b[j], c[j], d[j]);
                0.5 * (2. * x
                    + (-w + y) * t
                    + (2. * w - 5. * x + 4. * y - z) * t * t
                    + (-w + 3. * x - 3. * y + z) * t * t * t)
            });
            if q[3] <= 0. || q.iter().any(|x| !x.is_finite()) {
                return Err(param(
                    "path",
                    "curve overshoot, add intermediate controls or use steps=1",
                ));
            }
            guides.push(q);
        }
    }
    guides.push(path[n - 1]);
    Ok(guides)
}

fn transport(guides: &[[f64; 4]], limit: bool) -> Result<Vec<(Vec3, f64)>> {
    let n = guides.len();
    let mut edges = Vec::with_capacity(n - 1);
    for pair in guides.windows(2) {
        let e = Vec3::from_slice(&pair[1]) - Vec3::from_slice(&pair[0]);
        edges.push((direction(e)?, e.length()));
    }
    let mut axis = Vec::with_capacity(n);
    for (i, pt) in guides.iter().enumerate() {
        let mut r = pt[3];
        let t = if i == 0 {
            edges[0].0
        } else if i + 1 == n {
            edges[n - 2].0
        } else {
            let (a, da) = edges[i - 1];
            let (b, db) = edges[i];
            let curve = a.distance(b);
            if limit && curve > 1e-8 {
                r = r.min(0.81 * da.min(db) / curve)
            }
            direction(a + b)?
        };
        axis.push((t, r));
    }
    if limit {
        for (i, &(_, length)) in edges.iter().enumerate() {
            let change = axis[i].0.distance(axis[i + 1].0);
            if change > 1e-8 {
                let cap = 0.68 * length / change;
                axis[i].1 = axis[i].1.min(cap);
                axis[i + 1].1 = axis[i + 1].1.min(cap);
            }
        }
    }
    Ok(axis)
}

fn connect(mesh: &mut Mesh, width: u32, caps: Caps) {
    let rows = mesh.vertices.len() as u32 / width;
    let last = (rows - 1) * width;
    for i in 0..(if caps == Caps::Closed { rows } else { rows - 1 }) {
        let a = i * width;
        let b = (i + 1) % rows * width;
        for j in 0..width {
            let k = (j + 1) % width;
            mesh.triangles
                .extend([[a + j, a + k, b + k], [a + j, b + k, b + j]]);
        }
    }
    if caps != Caps::Closed {
        let mut pair = |a, b, c| {
            mesh.triangles
                .extend([[a, c, b], [last + a, last + b, last + c]])
        };
        if caps == Caps::Fan {
            for j in 1..width - 1 {
                pair(0, j, j + 1);
            }
        } else {
            for j in 0..width / 2 - 1 {
                pair(j, j + 1, width - 2 - j);
                pair(j, width - 2 - j, width - 1 - j);
            }
        }
    }
    // Both ring orientations are accepted. Translate to the first point to
    // avoid catastrophic cancellation at large offsets.
    let origin = mesh.vertices[0];
    let volume: f64 = mesh
        .triangles
        .iter()
        .map(|tri| {
            let [a, b, c] = tri.map(|k| mesh.vertices[k as usize] - origin);
            a.dot(b.cross(c))
        })
        .sum();
    if volume < 0. {
        for f in &mut mesh.triangles {
            f.swap(0, 2)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn line(path: Vec<[f64; 4]>, steps: u32) -> Profile {
        Profile::Sweep {
            path,
            steps,
            segments: 12,
            twist: 0.,
            fluting: 0.,
            phase: 0.,
            limit_bends: false,
            flatten: 0.,
        }
    }
    #[test]
    fn swept_cylinder_has_expected_volume_and_closed_winding() {
        let s = line(vec![[0., 0., 0., 1.], [0., 0., 3., 1.]], 3);
        let mesh = s.mesh().unwrap();
        assert_eq!(mesh.size(), s.size().unwrap());
        assert_eq!(mesh.size().triangles, 92);
        let solid = mesh.validate().unwrap();
        assert_eq!(solid.metrics().genus, 0);
        assert!((solid.metrics().volume - 9.).abs() < 1e-12);
    }
    #[test]
    fn variable_sweep_uses_curve_controls_and_does_not_close_the_path() {
        let s = Profile::Sweep {
            path: vec![
                [2., 2., 0., 0.18],
                [1., 2., 1., 0.14],
                [0., 0., 2., 0.10],
                [-1., -0.5, 2., 0.06],
            ],
            segments: 14,
            steps: 6,
            twist: 38.,
            fluting: 0.23,
            phase: 17.3,
            limit_bends: true,
            flatten: 0.,
        };
        let m = s.mesh().unwrap();
        assert_eq!(
            m.size(),
            Size {
                vertices: 266,
                triangles: 528
            }
        );
        assert_eq!(m, s.mesh().unwrap());
        for ring in [0, 6, 12, 18] {
            let c = m.vertices[ring * 14..ring * 14 + 14].iter().sum::<Vec3>() / 14.;
            assert!(c.is_finite());
        }
        m.validate().unwrap();
    }
    #[test]
    fn reversed_sections_and_paired_caps_produce_the_same_volume() {
        let mut rings: Vec<Vec<Vec3>> = [-1., 1.]
            .map(|z| {
                [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)]
                    .map(|(x, y)| Vec3::new(x, y, z))
                    .to_vec()
            })
            .to_vec();
        for caps in [Caps::Fan, Caps::Strip] {
            for _ in 0..2 {
                let s = Profile::Loft {
                    rings: rings.clone(),
                    caps,
                }
                .mesh()
                .unwrap()
                .validate()
                .unwrap();
                assert!((s.metrics().volume - 8.).abs() < 1e-12);
                for r in &mut rings {
                    r.reverse();
                }
            }
        }
    }
    #[test]
    fn lathe_has_a_through_hole_and_no_welded_seam() {
        let s = Profile::Lathe {
            section: vec![[1., 0.], [2., 0.], [2., 1.], [1., 1.]],
            segments: 64,
        };
        assert_eq!(s.size().unwrap().vertices, 256);
        let solid = s.mesh().unwrap().validate().unwrap();
        assert_eq!(solid.metrics().genus, 1);
        assert!((solid.metrics().volume - 3. * std::f64::consts::PI).abs() < 0.02);
    }
    #[test]
    fn preflight_bounds_count_and_curves_reject_reversals() {
        assert!(line(vec![[1.; 4]; 2], 1).mesh().is_err());
        assert!(line(vec![[1.; 4], [2.; 4], [1.; 4]], 1).mesh().is_err());
        assert!(line(vec![[1.; 4], [2.; 4]], u32::MAX).size().is_err());
        let points = (0..4096).map(|i| [i as f64, 0., 0., 1.]).collect();
        assert!(line(points, 64).size().is_err());
        assert!(
            Profile::Lathe {
                section: vec![[0., 0.]; 3],
                segments: 12
            }
            .size()
            .is_err()
        );
        assert!(
            Profile::Loft {
                rings: vec![vec![Vec3::ZERO; 3], vec![Vec3::ONE; 4]],
                caps: Caps::Fan
            }
            .size()
            .is_err()
        );
        assert!(
            Profile::Loft {
                rings: vec![vec![Vec3::ZERO; 3]; 2],
                caps: Caps::Strip
            }
            .size()
            .is_err()
        );
    }
}
