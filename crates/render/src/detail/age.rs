//! Traces of use on top of any pattern: worn edges, dirt, streaks, rust,
//! dust and cracks. The Vulkan and Godot version is in craft.glsl.
use super::craft::{back_on, dice, flat_on, fld, line, oct, side};
use super::{Error, Field, Result, Vec3};
use crate::{mesh::Geometry, sample::mix as hash};
use serde::Deserialize;

/// Zero is new, one is ruined. Every number works alone.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct AgeSpec {
    pub edges: f64,
    pub dirt: f64,
    pub streaks: f64,
    pub rust: f64,
    pub dust: f64,
    pub cracks: f64,
}
impl AgeSpec {
    pub(super) fn checked(self, path: &str) -> Result<Self> {
        for (key, v) in Self::NAMES.into_iter().zip(self.values()) {
            if !(0.0..=1.).contains(&v) {
                return Err(Error::invalid(format!("{path}.age.{key}"), "expected 0..1"));
            }
        }
        Ok(self)
    }
    pub const NAMES: [&'static str; 6] = ["edges", "dirt", "streaks", "rust", "dust", "cracks"];
    pub fn values(self) -> [f64; 6] {
        [
            self.edges,
            self.dirt,
            self.streaks,
            self.rust,
            self.dust,
            self.cracks,
        ]
    }
}

/// What a corner knows about its body: distances to two sharp edges
/// (negative in a crease), the way up to the top, and the body's number.
pub(crate) type Mark = [f32; 4];
pub(crate) const NO_MARK: Mark = [9., 9., 9., 0.87];

/// Where a sample lies on its own model.
#[derive(Clone, Copy)]
pub(crate) struct Site {
    /// Metres from the origin of the model, already scaled.
    pub local: Vec3,
    /// Sine and cosine of the turn of this copy, and its place in the world.
    pub turn: [f64; 2],
    pub origin: Vec3,
    pub scale: f64,
    pub mark: [f64; 4],
}
impl Site {
    pub fn still(p: Vec3) -> Self {
        Self {
            local: p,
            turn: [0., 1.],
            origin: Vec3::ZERO,
            scale: 1.,
            mark: NO_MARK.map(f64::from),
        }
    }
    pub fn with(self, marks: [Mark; 3], w: Vec3) -> Self {
        let mark = std::array::from_fn(|i| {
            marks[0][i] as f64 * w.x + marks[1][i] as f64 * w.y + marks[2][i] as f64 * w.z
        });
        Self { mark, ..self }
    }
    pub fn inward(&self, v: Vec3) -> Vec3 {
        let [s, c] = self.turn;
        Vec3::new(c * v.x + s * v.y, c * v.y - s * v.x, v.z)
    }
    pub fn outward(&self, v: Vec3) -> Vec3 {
        let [s, c] = self.turn;
        Vec3::new(c * v.x - s * v.y, c * v.y + s * v.x, v.z)
    }
    /// Copies of a model differ in their noise, never in their joints.
    pub fn apart(&self) -> Vec3 {
        self.local + self.origin * Vec3::new(7.31, 5.17, 3.77)
    }
}

/// Marks for every corner. An edge counts where two faces of a body meet
/// at more than `limit(part)` degrees. Distances are measured to its line,
/// so they stay exact between the corners of a flat face.
pub(crate) fn marks(g: &Geometry, unit: f64, limit: impl Fn(u32) -> Option<f64>) -> Vec<[Mark; 3]> {
    let mut root: Vec<u32> = (0..g.vertices.len() as u32).collect();
    fn find(root: &mut [u32], mut i: u32) -> u32 {
        while root[i as usize] != i {
            root[i as usize] = root[root[i as usize] as usize];
            i = root[i as usize];
        }
        i
    }
    let limits: Vec<_> = (0..g.faces.iter().map(|f| f.part + 1).max().unwrap_or(0))
        .map(&limit)
        .collect();
    let mut edges = vec![];
    for (i, f) in g.faces.iter().enumerate() {
        if limits[f.part as usize].is_none() {
            continue;
        }
        let [a, b, c] = f.indices;
        for (a, b, k) in [(a, b, 0), (b, c, 1), (c, a, 2)] {
            let (p, q) = (find(&mut root, a), find(&mut root, b));
            root[p.max(q) as usize] = p.min(q);
            edges.push((a.min(b), a.max(b), 3 * i as u32 + k));
        }
    }
    edges.sort_unstable();
    // Sharp edges, and the ones that start at each vertex.
    let mut sharp = vec![];
    for pair in edges.windows(2) {
        let (one, two) = (pair[0], pair[1]);
        if (one.0, one.1) != (two.0, two.1) {
            continue;
        }
        let (f, h) = ((one.2 / 3) as usize, (two.2 / 3) as usize);
        let bend = limits[g.faces[f].part as usize].unwrap_or(180.);
        if g.normals[f].dot(g.normals[h]) >= libm::cos(bend.to_radians()) {
            continue;
        }
        let tip = g.faces[h].indices[((two.2 + 2) % 3) as usize];
        let fold = (g.vertices[tip as usize] - g.vertices[one.0 as usize]).dot(g.normals[f]) > 0.;
        sharp.push((one.0, one.1, f as u32, h as u32, fold));
    }
    let mut start = vec![0u32; g.vertices.len() + 1];
    for e in &sharp {
        start[e.0 as usize + 1] += 1;
        start[e.1 as usize + 1] += 1;
    }
    for i in 1..start.len() {
        start[i] += start[i - 1];
    }
    let mut next = start.clone();
    let mut around = vec![0u32; 2 * sharp.len()];
    for (i, e) in sharp.iter().enumerate() {
        for v in [e.0, e.1] {
            around[next[v as usize] as usize] = i as u32;
            next[v as usize] += 1;
        }
    }
    let mut low = vec![Vec3::INFINITY; g.vertices.len()];
    let mut top = vec![Vec3::NEG_INFINITY; g.vertices.len()];
    let mut number = vec![u32::MAX; g.vertices.len()];
    let mut count = vec![0u32; limits.len()];
    for f in &g.faces {
        if limits[f.part as usize].is_none() {
            continue;
        }
        let r = find(&mut root, f.indices[0]) as usize;
        if number[r] == u32::MAX {
            number[r] = count[f.part as usize];
            count[f.part as usize] += 1;
        }
        for v in f.indices {
            low[r] = low[r].min(g.vertices[v as usize]);
            top[r] = top[r].max(g.vertices[v as usize]);
        }
    }
    let mut picks: Vec<(bool, f64, u32)> = vec![];
    g.faces
        .iter()
        .enumerate()
        .map(|(i, f)| {
            if limits[f.part as usize].is_none() {
                return [NO_MARK; 3];
            }
            let n = g.normals[i];
            let tri = f.indices.map(|v| g.vertices[v as usize]);
            let away = |e: u32| {
                let (a, b, ..) = sharp[e as usize];
                let (a, b) = (g.vertices[a as usize], g.vertices[b as usize]);
                let across = (b - a).cross(n).normalize_or_zero();
                tri.map(|p| (p - a).dot(across) * unit)
            };
            picks.clear();
            for v in f.indices {
                let v = v as usize;
                for &e in &around[start[v] as usize..start[v + 1] as usize] {
                    if picks.iter().any(|p| p.2 == e) {
                        continue;
                    }
                    let (.., a, b, _) = sharp[e as usize];
                    let mine = a == i as u32 || b == i as u32;
                    let level = |f: u32| g.normals[f as usize].dot(n) > 0.99999;
                    let d = away(e);
                    let eps = 1e-6 * unit;
                    let split = d.iter().any(|v| *v > eps) && d.iter().any(|v| *v < -eps);
                    if !mine && (split || !(level(a) || level(b))) {
                        continue;
                    }
                    picks.push((!mine, d.iter().map(|v| v.abs()).sum(), e));
                }
            }
            picks.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2)));
            picks.truncate(2);
            // One order for all faces of a plane keeps their corners equal.
            picks.sort_by_key(|p| p.2);
            let r = find(&mut root, f.indices[0]) as usize;
            let body = hash(f.part.wrapping_mul(0x9e3779b1) ^ number[r].wrapping_mul(0x85ebca77));
            // The thirds tell the longest side, upright if in doubt.
            let size = top[r] - low[r];
            let long = if size.x > 1.1 * size.y.max(size.z) {
                0.
            } else if size.y > 1.1 * size.x.max(size.z) {
                1.
            } else {
                2.
            };
            let body = (long + 0.02 + 0.96 * ((body >> 8) as f32 / 16777216.)) / 3.;
            let mut out = tri.map(|p| [9., 9., ((top[r].z - p.z) * unit) as f32, body]);
            for (slot, p) in picks.iter().enumerate() {
                let sign = if sharp[p.2 as usize].4 { -1. } else { 1. };
                for (corner, d) in out.iter_mut().zip(away(p.2)) {
                    corner[slot] = (sign * d.abs()) as f32;
                }
            }
            out
        })
        .collect()
}

/// The state of a surface while its traces are added.
#[derive(Clone, Copy)]
pub(super) struct Aged {
    pub color: Vec3,
    pub slope: Vec3,
    /// The bare material below, which worn edges show.
    pub under: Vec3,
    pub rough: f64,
    /// Share of the metal that still lies open.
    pub bare: f64,
    pub metal: f64,
}
fn unit(x: f64) -> f64 {
    x.clamp(0., 1.)
}
fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
fn step(a: f64, b: f64, x: f64) -> f64 {
    let t = unit((x - a) / (b - a));
    t * t * (3. - 2. * t)
}
/// In metres and directions of the model. `fill` comes from the pattern.
#[allow(clippy::too_many_arguments)]
pub(super) fn ageing(
    mut s: Aged,
    p: Vec3,
    height: f64,
    n: Vec3,
    mark: [f64; 4],
    age: AgeSpec,
    fill: f64,
    seed: u32,
) -> Aged {
    let layer = |i: u32| (seed ^ 0x2f51).wrapping_add(991 * i);
    let a = oct(p, 1.7, layer(0)).f;
    let b = oct(p, 6.1, layer(1)).f;
    let c = oct(p, 23., layer(2)).f;
    let part = |sign: f64| {
        let d = |v: f64| if v * sign >= 0. { v.abs() } else { 9. };
        d(mark[0]).min(d(mark[1]))
    };
    let (rim, fold) = (part(1.), part(-1.));
    let wall = 1. - n.z * n.z;
    let low = libm::exp(-height.max(0.) * 4.6);
    let crease = unit(1. - fold * 16.);
    if age.cracks > 0. {
        let k = side(n);
        let q = flat_on(p, k) * 2.3 + Vec3::new(b, a, 0.) * 0.16 + Vec3::new(c, -c, 0.) * 0.03;
        let cell = q.floor();
        let (mut near, mut next) = ((9., Vec3::ZERO), (9., Vec3::ZERO));
        for i in -1..2 {
            for j in -1..2 {
                let id = Vec3::new(cell.x + i as f64, cell.y + j as f64, k as f64);
                let v = Vec3::new(
                    q.x - id.x - dice(id, seed ^ 0x19d3),
                    q.y - id.y - dice(id, seed ^ 0x7e21),
                    0.,
                );
                let d = v.length() + 0.00001;
                if d < near.0 {
                    next = near;
                    near = (d, v / d);
                } else if d < next.0 {
                    next = (d, v / d);
                }
            }
        }
        let open = unit((0.75 * a + 0.35 * b + 1.7 * age.cracks - 0.75) * 2.);
        let gap = Field {
            f: next.0 - near.0,
            grad: back_on(next.1 - near.1, k),
        };
        let l = line(gap, 0.002, 0.004 + 0.014 * open) * open;
        s.color *= 1. - 0.72 * l.f;
        s.slope -= l.grad * 0.014;
        s.rough = mix(s.rough, 0.95, 0.6 * l.f);
    }
    if age.edges > 0. {
        let width = 0.004 + 0.02 * age.edges * (0.5 + 0.8 * a + 0.7 * b).clamp(0., 1.5);
        let w = (1. - step(0.35 * width, width, rim + 0.004 * c)) * (1.6 * age.edges).min(1.);
        s.color = s.color.lerp(s.under * 1.42 + Vec3::splat(0.035), 0.75 * w);
        s.rough = mix(s.rough, mix(s.rough, 0.26, s.bare * s.metal), 0.8 * w);
        s.slope *= 1. - 0.5 * w;
    }
    if age.rust > 0. {
        let seat = 0.62 * a
            + 0.5 * b
            + 0.34 * c
            + 0.45 * crease
            + 0.32 * low * wall
            + 0.3 * unit(1. - rim * 30.);
        let w = step(0., 0.42, seat + 1.9 * age.rust - 1.25);
        let deep = unit(0.5 + 0.8 * b + 0.7 * c);
        let color = Vec3::new(0.36, 0.13, 0.045).lerp(Vec3::new(0.12, 0.05, 0.028), deep);
        s.color = s.color.lerp(color, w);
        s.rough = mix(s.rough, 0.92, w);
        s.bare *= 1. - w;
        s.slope += (oct(p, 23., layer(2)).grad * 0.004 + oct(p, 61., layer(3)).grad * 0.0016) * w;
    }
    if age.streaks > 0. {
        let run = fld(p, Vec3::new(10.3, 10.3, 0.14), layer(4)).f;
        let thin = fld(p, Vec3::new(29., 29., 0.5), layer(5)).f;
        let reach = 0.35 + 1.5 * (0.5 + run + 0.5 * a).clamp(0., 1.4);
        let w = step(0.02, 0.6, run + 0.5 * thin - 0.02)
            * step(0., 0.03, mark[2])
            * libm::exp(-mark[2] / reach)
            * age.streaks
            * wall
            * wall;
        s.color = s
            .color
            .lerp(s.color * Vec3::new(0.36, 0.33, 0.28), (1.15 * w).min(1.));
        s.rough = mix(s.rough, 0.62 + 0.3 * s.rough, 0.5 * w);
        s.bare *= 1. - 0.3 * w;
    }
    if age.dirt > 0. {
        let seat = wall * low * (0.95 + 0.7 * a + 0.55 * b)
            + 0.9 * crease * (0.8 + 0.6 * b)
            + 0.75 * fill
            + 0.26 * unit(a + 0.6 * b + 0.3 * c);
        let w = (seat * age.dirt * (1. + 0.3 * c)).clamp(0., 0.9);
        s.color = s.color.lerp(Vec3::new(0.052, 0.041, 0.03), w * 0.82);
        s.rough = mix(s.rough, 0.94, w);
        s.bare *= 1. - 0.8 * w;
    }
    if age.dust > 0. {
        let mut w = step(0.55, 0.98, n.z)
            * (age.dust * (0.85 + 0.55 * a + 0.4 * b + 0.25 * c)).clamp(0., 0.95);
        w *= 1. - 0.7 * unit(1. - rim * 22.);
        s.color = s.color.lerp(Vec3::new(0.36, 0.325, 0.27), w * 0.8);
        s.rough = mix(s.rough, 0.97, w);
        s.bare *= 1. - w;
        s.slope *= 1. - 0.6 * w;
    }
    s
}
