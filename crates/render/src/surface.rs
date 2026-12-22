//! Render attributes live on face corners. Sharp edges and UV seams never
//! modify shared positions, solid indices, topology, or model statistics.
use super::{
    Mapping, Vec3,
    camera::Space,
    detail::{Mark, NO_MARK},
    material::{Finish, Palette},
    mesh::{Geometry, Hit},
};
use theo_io::Scene;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Corner {
    pub normal: [f32; 3],
    pub uv: [f32; 2],
}

pub(crate) struct Surface {
    pub corners: Vec<[Corner; 3]>,
    /// Empty unless a material ages or tells bodies apart.
    pub marks: Vec<[Mark; 3]>,
}

/// Materials whose shading asks for the edges and bodies of the mesh.
fn mark(g: &Geometry, unit: f64, palette: &Palette) -> Vec<[Mark; 3]> {
    let limit = |part: u32| {
        let m = palette.get(part);
        let on = m.effects.detail.is_some_and(|d| d.marked());
        on.then(|| m.smooth.max(25.))
    };
    if (0..palette.indices.len() as u32).all(|i| limit(i).is_none()) {
        return vec![];
    }
    crate::detail::marks(g, unit, limit)
}

fn root(parent: &mut [u32], mut i: u32) -> u32 {
    while parent[i as usize] != i {
        let p = parent[i as usize];
        let grand = parent[p as usize];
        parent[i as usize] = grand;
        i = grand;
    }
    i
}
fn link(parent: &mut [u32], a: u32, b: u32) {
    let a = root(parent, a);
    let b = root(parent, b);
    parent[a.max(b) as usize] = a.min(b);
}
fn next(i: u32) -> u32 {
    if i % 3 == 2 { i - 2 } else { i + 1 }
}

/// Join fans only across shared edges passing the dihedral threshold.
/// Weight each corner by its actual angle, so a diagonal split has no bias.
fn smooth(g: &Geometry, palette: &Palette, out: &mut [[Corner; 3]]) {
    let limits: Vec<_> = palette
        .materials
        .iter()
        .map(|m| {
            if m.smooth == 0. {
                2.
            } else {
                libm::cos(m.smooth.to_radians()) - 1e-14
            }
        })
        .collect();
    if limits.iter().all(|v| *v > 1.) {
        return;
    }
    let n = 3 * g.faces.len();
    let mut parents: Vec<_> = (0..n as u32).collect();
    {
        let mut edges = Vec::with_capacity(n);
        for (f, face) in g.faces.iter().enumerate() {
            if limits[palette.indices[face.part as usize]] > 1. {
                continue;
            }
            for k in 0..3 {
                let a = face.indices[k];
                let b = face.indices[(k + 1) % 3];
                edges.push((a.min(b), a.max(b), (3 * f + k) as u32));
            }
        }
        edges.sort_unstable();
        // Closed, oriented, validated two-manifolds: two opposite half-edges.
        for pair in edges.chunks_exact(2) {
            let (a, b) = (pair[0].2, pair[1].2);
            let f = (a / 3) as usize;
            let part = g.faces[f].part;
            debug_assert_eq!((pair[0].0, pair[0].1), (pair[1].0, pair[1].1));
            if g.normals[f].dot(g.normals[(b / 3) as usize])
                >= limits[palette.indices[part as usize]]
            {
                link(&mut parents, a, next(b));
                link(&mut parents, next(a), b);
            }
        }
    }
    let mut sums = vec![Vec3::ZERO; n];
    for f in 0..g.faces.len() {
        if palette.get(g.faces[f].part).smooth == 0. {
            continue;
        }
        let tri = g.triangle(f as u32);
        for k in 0..3 {
            let a = tri[(k + 1) % 3] - tri[k];
            let b = tri[(k + 2) % 3] - tri[k];
            let angle = libm::atan2(a.cross(b).length(), a.dot(b));
            let i = root(&mut parents, (f * 3 + k) as u32);
            sums[i as usize] += g.normals[f] * angle;
        }
    }
    for (f, corners) in out.iter_mut().enumerate() {
        if palette.get(g.faces[f].part).smooth == 0. {
            continue;
        }
        for (k, c) in corners.iter_mut().enumerate() {
            let i = root(&mut parents, (f * 3 + k) as u32);
            let normal = sums[i as usize].normalize_or_zero();
            if normal.dot(g.normals[f]) > 1e-8 {
                c.normal = normal.to_array().map(|v| v as f32);
            }
        }
    }
}

struct Frame {
    min: Vec3,
    size: Vec3,
    /// Metres per unit of the scaled scene.
    unit: f64,
    shift: [f64; 2],
}
impl Frame {
    fn uv(&self, tri: [Vec3; 3], n: Vec3, m: &Finish) -> [[f32; 2]; 3] {
        let metres = m.texture.as_ref().and_then(|t| t.metres);
        let q = match metres {
            Some(side) => tri.map(|p| (p - self.min) * (self.unit / side)),
            None => tri.map(|p| ((p - self.min) / self.size).clamp(Vec3::ZERO, Vec3::ONE)),
        };
        let axis = n.abs();
        let cylinder = m.mapping == Mapping::Cylinder && axis.z < 0.7;
        // Angles start at the middle of the part, whatever its tiles measure.
        let middle = |p: Vec3| match metres {
            Some(side) => p - self.size * (0.5 * self.unit / side),
            None => p - Vec3::splat(0.5),
        };
        let mut uv = q.map(|p| match m.mapping {
            Mapping::Xy => [p.x, 1. - p.y],
            Mapping::Xz => [p.x, 1. - p.z],
            Mapping::Yz => [p.y, 1. - p.z],
            Mapping::Cylinder if cylinder => {
                let d = middle(p);
                [
                    libm::atan2(d.y, d.x) / std::f64::consts::TAU + 0.5,
                    1. - p.z,
                ]
            }
            Mapping::Cylinder => [p.x, 1. - p.y],
            Mapping::Sphere => {
                let d = middle(p);
                let angle = libm::atan2(d.y, d.x) / std::f64::consts::TAU;
                let latitude =
                    libm::atan2(d.z, (d.x * d.x + d.y * d.y).sqrt()) / std::f64::consts::PI;
                [angle + 0.5, 0.5 - latitude]
            }
            Mapping::Box if axis.z >= axis.x.max(axis.y) => {
                [p.x, if n.z >= 0. { 1. - p.y } else { p.y }]
            }
            Mapping::Box if axis.x >= axis.y => [if n.x >= 0. { p.y } else { 1. - p.y }, 1. - p.z],
            Mapping::Box => [if n.y >= 0. { 1. - p.x } else { p.x }, 1. - p.z],
        });
        if cylinder || m.mapping == Mapping::Sphere {
            // At a pole longitude is undefined. Borrow a neighbour before
            // unwrapping, then interpolate the two adjacent longitudes.
            let pole = if m.mapping == Mapping::Sphere {
                q.iter()
                    .map(|p| middle(*p))
                    .position(|d| d.x.abs() + d.y.abs() < 1e-10)
            } else {
                None
            };
            if let Some(i) = pole {
                uv[i][0] = uv[(i + 1) % 3][0];
            }
            let lo = uv.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
            let hi = uv.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
            if hi - lo > 0.5 {
                for v in &mut uv {
                    if v[0] < 0.5 {
                        v[0] += 1.;
                    }
                }
            }
            if let Some(i) = pole {
                uv[i][0] = (uv[(i + 1) % 3][0] + uv[(i + 2) % 3][0]) * 0.5;
            }
        }
        let round = cylinder || m.mapping == Mapping::Sphere;
        if let Some(side) = metres.filter(|_| round) {
            // As many whole bricks as fit around the part, without a seam.
            let half = self.size * (0.5 * std::f64::consts::PI * self.unit / side);
            let bricks = 8. * m.scale[0];
            let around = ((half.x + half.y) * bricks).round().max(1.) / bricks;
            let up = if cylinder { 1. } else { half.z };
            uv = uv.map(|[u, v]| [u * around, v * up]);
        }
        let [c, s] = m.rotation;
        uv.map(|[u, v]| {
            let x = u - 0.5;
            let y = v - 0.5;
            [
                ((x * c - y * s + 0.5) * m.scale[0] + self.shift[0]) as f32,
                ((y * c + x * s + 0.5) * m.scale[1] + self.shift[1]) as f32,
            ]
        })
    }
}

impl Surface {
    /// A bake source uses the target's smoothing thresholds by part id.
    /// No source UV layout is required for projecting surface normals.
    pub(crate) fn for_bake(g: &Geometry, unit: f64, palette: &Palette) -> Self {
        let mut corners = g
            .normals
            .iter()
            .map(|n| {
                [Corner {
                    normal: n.to_array().map(|v| v as f32),
                    uv: [0.; 2],
                }; 3]
            })
            .collect::<Vec<_>>();
        smooth(g, palette, &mut corners);
        let marks = mark(g, unit, palette);
        Self { corners, marks }
    }

    pub fn new(
        g: &Geometry,
        scene: &Scene,
        space: Space,
        palette: &Palette,
        need_normals: bool,
    ) -> Self {
        let frames: Vec<_> = scene
            .parts()
            .iter()
            .enumerate()
            .map(|(i, part)| {
                let b = part.solid.metrics().bounds;
                let shift = palette.get(i as u32).variation.map_or([0.; 2], |seed| {
                    use super::sample::{mix, uniform};
                    let value = part.id.bytes().fold(seed, |h, b| mix(h ^ u32::from(b)));
                    [uniform(value), uniform(value ^ 0x9e3779b9)]
                });
                Frame {
                    min: space.local(b.min),
                    size: (b.max - b.min) / space.unit,
                    unit: space.unit,
                    shift,
                }
            })
            .collect();
        let mut corners = Vec::with_capacity(g.faces.len());
        for (f, face) in g.faces.iter().enumerate() {
            let m = palette.get(face.part);
            let n = g.normals[f];
            let normal = n.to_array().map(|v| v as f32);
            let uv = if m.texture.is_some() {
                frames[face.part as usize].uv(g.triangle(f as u32), n, m)
            } else {
                [[0.; 2]; 3]
            };
            corners.push(uv.map(|uv| Corner { normal, uv }));
        }
        if need_normals {
            smooth(g, palette, &mut corners);
        }
        let marks = mark(g, space.unit, palette);
        Self { corners, marks }
    }

    #[inline]
    pub fn marks(&self, h: Hit) -> [Mark; 3] {
        self.marks
            .get(h.face as usize)
            .copied()
            .unwrap_or([NO_MARK; 3])
    }

    #[inline]
    pub fn normal(&self, h: Hit) -> Vec3 {
        let [a, b, c] =
            self.corners[h.face as usize].map(|v| Vec3::from_array(v.normal.map(f64::from)));
        (a * h.bary.x + b * h.bary.y + c * h.bary.z).normalize_or_zero()
    }

    #[inline]
    pub fn color(&self, h: Hit, finish: &Finish) -> Vec3 {
        if finish.texture.is_none() {
            return finish.base;
        }
        let [a, b, c] = self.corners[h.face as usize];
        let uv = std::array::from_fn(|i| {
            a.uv[i] as f64 * h.bary.x + b.uv[i] as f64 * h.bary.y + c.uv[i] as f64 * h.bary.z
        });
        finish.color(uv)
    }
}
