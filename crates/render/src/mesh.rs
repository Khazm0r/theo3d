//! Indexed triangles in a common local frame. The slow, direct intersector
//! also serves as a reference when checking a spatial index.
use super::{Error, Ray, Result, Vec3, camera::Space};
use theo_io::Scene;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Face {
    pub indices: [u32; 3],
    pub part: u32,
}

pub(crate) struct Geometry {
    pub vertices: Vec<Vec3>,
    pub faces: Vec<Face>,
    pub normals: Vec<Vec3>,
}

impl Geometry {
    pub fn new(scene: &Scene, space: Space) -> Result<Self> {
        scene.check_boundary()?;
        let size = scene.size();
        let mut vertices = Vec::with_capacity(size.vertices);
        let mut faces = Vec::with_capacity(size.triangles);
        let mut normals = Vec::with_capacity(size.triangles);
        for (part, p) in scene.parts().iter().enumerate() {
            let start = vertices.len() as u32;
            let m = p.solid.mesh();
            vertices.extend(m.vertices.iter().map(|&v| space.local(v)));
            for &raw in &m.triangles {
                let f = scene.oriented(part, raw);
                let indices = f.map(|i| start + i);
                let [a, b, c] = indices.map(|i| vertices[i as usize]);
                let n = (b - a).cross(c - a);
                let norm = n.normalize();
                if !norm.is_finite() {
                    return Err(Error::invalid(
                        format!("parts[{part}]"),
                        "surface collapsed in camera coordinates",
                    ));
                }
                normals.push(norm);
                faces.push(Face {
                    indices,
                    part: part as u32,
                });
            }
        }
        Ok(Self {
            vertices,
            faces,
            normals,
        })
    }
    #[inline]
    pub fn triangle(&self, face: u32) -> [Vec3; 3] {
        self.faces[face as usize]
            .indices
            .map(|i| self.vertices[i as usize])
    }
    #[inline]
    pub fn point(&self, hit: Hit) -> Vec3 {
        let [a, b, c] = self.triangle(hit.face);
        a * hit.bary.x + b * hit.bary.y + c * hit.bary.z
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Hit {
    pub t: f64,
    pub face: u32,
    pub instance: u32,
    pub bary: Vec3,
}

pub(crate) trait Trace: Sync {
    fn nearest(&self, ray: Ray, maximum: f64) -> Option<Hit>;
    fn occluded(&self, ray: Ray, maximum: f64, test: impl FnMut(Hit) -> bool) -> bool;
    #[cfg(test)]
    fn blocked(&self, ray: Ray, maximum: f64) -> bool {
        self.occluded(ray, maximum, |_| true)
    }
}

/// Project along the largest ray component. Adjacent faces use the same
/// projected endpoints, so a shared edge cannot be excluded from both.
/// Include the boundary and use original face order for distance ties.
pub(crate) struct Projection {
    ray: Ray,
    order: [usize; 3],
    shear: Vec3,
}

/// Signed projected edge. When two products nearly cancel, recover their
/// rounding residuals. Reversing an edge negates both terms, including the
/// correction. This keeps shared edge decisions complementary even for a
/// sliver viewed nearly along its thin side.
#[inline]
fn edge(a: Vec3, b: Vec3) -> f64 {
    let p = a.x * b.y;
    let q = a.y * b.x;
    let cross = p - q;
    if cross.abs() * 16. < p.abs() + q.abs() {
        cross + (a.x.mul_add(b.y, -p) - a.y.mul_add(b.x, -q))
    } else {
        cross
    }
}

impl Projection {
    #[inline]
    pub fn new(ray: Ray) -> Self {
        let d = ray.dir;
        let a = d.abs();
        let k = if a.x > a.y && a.x > a.z {
            0
        } else if a.y > a.z {
            1
        } else {
            2
        };
        let i = (k + 1) % 3;
        let j = (k + 2) % 3;
        let scale = d[k].recip();
        Self {
            ray,
            order: [i, j, k],
            shear: Vec3::new(d[i] * scale, d[j] * scale, scale),
        }
    }

    #[inline]
    pub fn test(&self, g: &Geometry, face: u32, maximum: f64) -> Option<Hit> {
        let [i, j, k] = self.order;
        let [a, b, c] = g.triangle(face).map(|p| {
            let p = p - self.ray.origin;
            Vec3::new(
                p[i] - p[k] * self.shear.x,
                p[j] - p[k] * self.shear.y,
                p[k] * self.shear.z,
            )
        });
        let x = edge(b, c);
        let y = edge(c, a);
        let z = edge(a, b);
        if (x < 0. || y < 0. || z < 0.) && (x > 0. || y > 0. || z > 0.) {
            return None;
        }
        let det = x + y + z;
        if det == 0. {
            return None;
        }
        let t = (x * a.z + y * b.z + z * c.z) / det;
        if !(t > 0. && t <= maximum) {
            return None;
        }
        Some(Hit {
            instance: 0,
            t,
            face,
            bary: Vec3::new(x / det, y / det, z / det),
        })
    }
}

#[inline]
pub(crate) fn update(best: &mut Option<Hit>, limit: &mut f64, hit: Hit) {
    if best.is_none_or(|b| {
        hit.t < b.t || (hit.t == b.t && (hit.instance, hit.face) < (b.instance, b.face))
    }) {
        *limit = hit.t;
        *best = Some(hit);
    }
}

#[cfg(test)]
pub(crate) struct Direct<'a>(pub &'a Geometry);

#[cfg(test)]
impl Trace for Direct<'_> {
    fn nearest(&self, ray: Ray, mut maximum: f64) -> Option<Hit> {
        let projection = Projection::new(ray);
        let mut best = None;
        for face in 0..self.0.faces.len() as u32 {
            if let Some(h) = projection.test(self.0, face, maximum) {
                update(&mut best, &mut maximum, h);
            }
        }
        best
    }
    fn occluded(&self, ray: Ray, maximum: f64, mut test: impl FnMut(Hit) -> bool) -> bool {
        let projection = Projection::new(ray);
        (0..self.0.faces.len() as u32)
            .any(|i| projection.test(self.0, i, maximum).is_some_and(&mut test))
    }
}
