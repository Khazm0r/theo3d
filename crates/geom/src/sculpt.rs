//! Non-destructive input strokes, evaluated on the solid after placement.
//! Each stroke reads one frozen mesh. A denser pointer path therefore never
//! builds up more clay just because the user moved the pointer more slowly.
use crate::{GeometryError as Error, Mesh, Size, Solid, Vec3};
use std::collections::BTreeMap;

/// Bound the work of a whole model, including point/segment comparisons.
pub const MAX_SCULPT_WORK: usize = 128_000_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Brush {
    Draw,
    Inflate,
    Grab,
    Smooth,
    Flatten,
    Pinch,
    Crease,
    Mask,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Falloff {
    Linear,
    #[default]
    Smooth,
    Sharp,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mirror {
    X,
    Y,
    Z,
}

/// Positions, radius and grab delta are in metres. A normal selects the
/// front hemisphere. Mirroring reflects the whole stroke about a world axis.
#[derive(Clone, Debug)]
pub struct Stroke {
    pub brush: Brush,
    pub path: Vec<Vec3>,
    pub radius: f64,
    pub strength: f64,
    pub normal: Option<Vec3>,
    pub delta: Option<Vec3>,
    pub falloff: Falloff,
    pub mirror: Option<Mirror>,
}

/// Refine a closed mesh uniformly, then execute a stack of local edits.
/// Relaxation interpolates between linear splits and smooth subdivision.
#[derive(Clone, Debug, Default)]
pub struct Sculpt {
    pub subdivide: u32,
    pub relax: f64,
    pub strokes: Vec<Stroke>,
}

fn invalid(field: &'static str, rule: &'static str) -> Error {
    Error::Parameter { field, rule }
}

fn bounded(v: Vec3) -> bool {
    v.is_finite() && v.abs().max_element() <= 1e30
}

impl Stroke {
    /// Check all parameters before touching the mesh.
    pub fn check(&self) -> Result<(), Error> {
        if !(1..=256).contains(&self.path.len()) || !self.path.iter().copied().all(bounded) {
            return Err(invalid(
                "sculpt.path",
                "expected 1..256 finite points within +/-1e30 m",
            ));
        }
        if !(1e-12..=1e12).contains(&self.radius) {
            return Err(invalid("sculpt.radius", "expected 1e-12..1e12 metres"));
        }
        if !(-1.0..=1.0).contains(&self.strength)
            || self.strength == 0.
            || (self.strength < 0.
                && matches!(self.brush, Brush::Smooth | Brush::Flatten | Brush::Grab))
        {
            return Err(invalid(
                "sculpt.strength",
                "expected nonzero -1..1, positive for smooth, flatten and grab",
            ));
        }
        if self
            .normal
            .is_some_and(|n| !bounded(n) || n.length_squared() < 1e-24)
            || (matches!(self.brush, Brush::Draw | Brush::Flatten) && self.normal.is_none())
        {
            return Err(invalid(
                "sculpt.normal",
                "expected a direction, required for draw and flatten",
            ));
        }
        if (self.brush == Brush::Grab) != self.delta.is_some()
            || self
                .delta
                .is_some_and(|v| !bounded(v) || v.length_squared() == 0.)
        {
            return Err(invalid(
                "sculpt.delta",
                "a nonzero offset is required for grab only",
            ));
        }
        Ok(())
    }

    fn closest(&self, p: Vec3) -> (f64, Vec3) {
        let mut target = self.path[0];
        let mut distance = p.distance_squared(target);
        for pair in self.path.windows(2) {
            let d = pair[1] - pair[0];
            let length = d.length_squared();
            if length > 0. {
                let t = ((p - pair[0]).dot(d) / length).clamp(0., 1.);
                let q = pair[0] + d * t;
                let candidate = p.distance_squared(q);
                if candidate < distance {
                    target = q;
                    distance = candidate;
                }
            }
        }
        (distance, target)
    }

    fn apply(&self, mesh: &mut Mesh, mask: &mut [f64], work: &mut [Vec3], degree: &[u32]) -> bool {
        let normal = self.normal.map(|v| v.normalize());
        let smooth = self.brush == Brush::Smooth;
        let need_normals =
            normal.is_some() || matches!(self.brush, Brush::Inflate | Brush::Pinch | Brush::Crease);
        if need_normals {
            normals(mesh, work);
        }
        let neighbors = smooth.then(|| neighbor_sum(mesh));
        let axis = self.mirror.map(|m| m as usize);
        let mut touched = false;
        for (i, p) in mesh.vertices.iter_mut().enumerate() {
            let (mut d2, mut q) = self.closest(*p);
            let mut reflection = Vec3::ONE;
            if let Some(k) = axis {
                let mut other = *p;
                other[k] = -other[k];
                let (d, t) = self.closest(other);
                if d < d2 {
                    reflection[k] = -1.;
                    d2 = d;
                    q = t * reflection;
                }
            }
            if d2 >= self.radius * self.radius {
                continue;
            }
            let n = work[i];
            let dir = normal.unwrap_or_default() * reflection;
            if need_normals && (n == Vec3::ZERO || normal.is_some() && dir.dot(n) <= 0.) {
                continue;
            }
            touched = true;
            let u = (1. - d2.sqrt() / self.radius).max(0.);
            let weight = self.strength
                * match self.falloff {
                    Falloff::Linear => u,
                    Falloff::Smooth => u * u * (3. - 2. * u),
                    Falloff::Sharp => u * u,
                };
            let to_line = q - *p;
            let tangent = to_line - n * n.dot(to_line);
            let mut shift = match self.brush {
                Brush::Mask => {
                    mask[i] = (mask[i] + weight).clamp(0., 1.);
                    continue;
                }
                Brush::Draw => dir * (self.radius * weight),
                Brush::Inflate => n * (self.radius * weight),
                Brush::Grab => self.delta.unwrap() * reflection * weight,
                Brush::Flatten => dir * (to_line.dot(dir) * weight),
                Brush::Smooth => (neighbors.as_ref().unwrap()[i] / degree[i] as f64 - *p) * weight,
                Brush::Pinch => tangent * weight,
                Brush::Crease => tangent * (0.65 * weight.abs()) - n * (self.radius * weight * 0.6),
            };
            // A brush on a symmetry seam acts once and cannot open the seam.
            if let Some(k) = axis {
                if p[k] == 0. {
                    shift[k] = 0.;
                }
            }
            *p += shift * (1. - mask[i]);
        }
        touched
    }
}

// One directed edge per incident face, since a Solid is closed and oriented.
fn degrees(m: &Mesh) -> Vec<u32> {
    let mut degree = vec![0; m.vertices.len()];
    for &i in m.triangles.iter().flatten() {
        degree[i as usize] += 1;
    }
    degree
}

fn neighbor_sum(m: &Mesh) -> Vec<Vec3> {
    let mut sum = vec![Vec3::ZERO; m.vertices.len()];
    for &[a, b, c] in &m.triangles {
        for (i, j) in [(a, b), (b, c), (c, a)] {
            sum[i as usize] += m.vertices[j as usize];
        }
    }
    sum
}

fn normals(m: &Mesh, out: &mut [Vec3]) {
    out.fill(Vec3::ZERO);
    for &face in &m.triangles {
        let [a, b, c] = face.map(|i| m.vertices[i as usize]);
        let n = (b - a).cross(c - a);
        for i in face {
            out[i as usize] += n;
        }
    }
    for n in out {
        *n = n.normalize_or_zero();
    }
}

fn refine(m: Mesh, relax: f64) -> Mesh {
    let count = m.triangles.len();
    let mut vertices = Vec::with_capacity(m.vertices.len() + count * 3 / 2);
    let mut triangles = Vec::with_capacity(count * 4);
    if relax > 0. {
        let sum = neighbor_sum(&m);
        let degree = degrees(&m);
        for (i, &p) in m.vertices.iter().enumerate() {
            let n = degree[i] as f64;
            let w = if degree[i] == 3 { 9. / 16. } else { 3. / 8. };
            vertices.push(p.lerp(sum[i] / n, w * relax));
        }
    } else {
        vertices.extend_from_slice(&m.vertices);
    }
    // Assign each edge one midpoint, regardless of face order. The two
    // opposite vertices contribute 1/8 each to a smoothed edge.
    let mut edge = BTreeMap::new();
    for [a, b, c] in m.triangles {
        let [ab, bc, ca] = [(a, b, c), (b, c, a), (c, a, b)].map(|(i, j, k)| {
            let key = (i.min(j), i.max(j));
            let (index, other) = *edge.entry(key).or_insert_with(|| {
                let index = vertices.len();
                vertices.push((m.vertices[i as usize] + m.vertices[j as usize]) * 0.5);
                (index, k)
            });
            if relax > 0. && other != k {
                let middle = (m.vertices[other as usize] + m.vertices[k as usize]) * 0.5;
                vertices[index] = vertices[index].lerp(middle, relax * 0.25);
            }
            index as u32
        });
        triangles.extend([[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]);
    }
    Mesh {
        vertices,
        triangles,
    }
}

impl Sculpt {
    /// Preflight refined counts before allocating any new vertices.
    pub fn budget(&self, mut size: Size) -> Result<(Size, usize), Error> {
        size.check()?;
        if self.subdivide > 8
            || !(0.0..=1.0).contains(&self.relax)
            || self.subdivide == 0 && self.relax != 0.
        {
            return Err(invalid(
                "sculpt.subdivide",
                "expected 0..8 steps and relax 0..1 only with subdivision",
            ));
        }
        if self.strokes.len() > 256 || self.strokes.is_empty() && self.subdivide == 0 {
            return Err(invalid(
                "sculpt.strokes",
                "expected subdivision or 1..256 strokes",
            ));
        }
        for _ in 0..self.subdivide {
            size.vertices += size.triangles * 3 / 2;
            size.triangles *= 4;
            size.check()?;
        }
        let mut work = 0usize;
        for s in &self.strokes {
            s.check()?;
            let k = 1 + usize::from(s.mirror.is_some());
            work = work.saturating_add(size.triangles.saturating_mul(1 + k * s.path.len()));
            if work > MAX_SCULPT_WORK {
                return Err(Error::Limit {
                    resource: "sculpt_work",
                    limit: MAX_SCULPT_WORK,
                });
            }
        }
        Ok((size, work))
    }

    /// The caller can keep its original solid on failure. Any open edge,
    /// self-intersection, collapse or invalid winding rejects the result.
    pub fn apply(&self, solid: Solid) -> Result<Solid, Error> {
        self.budget(solid.metrics().size)?;
        let mut mesh = solid.into_mesh();
        for _ in 0..self.subdivide {
            mesh = refine(mesh, self.relax);
        }
        if !self.strokes.is_empty() {
            let mut mask = vec![0.; mesh.vertices.len()];
            let mut work = vec![Vec3::ZERO; mesh.vertices.len()];
            let degree = degrees(&mesh);
            for (index, s) in self.strokes.iter().enumerate() {
                if !s.apply(&mut mesh, &mut mask, &mut work, &degree) {
                    return Err(Error::SculptMiss { stroke: index });
                }
            }
        }
        mesh.validate()
    }
}
