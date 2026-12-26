//! Leaves, stems and fruit as closed bodies, collected by material.
use super::super::craft::hash;
use super::{Grown, Plant, Season};
use serde_json::{Value, json};
use std::f64::consts::{PI, TAU};
use theo_geom::{GeometryError, Mesh, Vec3};

pub(super) const UP: Vec3 = Vec3::Z;
pub(super) const O: Vec3 = Vec3::ZERO;
/// Corners lie on this grid, an eighth of a millimetre. Such numbers are the
/// same in the exported file, so nothing moves while it is written.
const GRID: f64 = 8192.;

pub(super) fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}
pub(super) fn around(a: f64) -> Vec3 {
    let (s, c) = libm::sincos(a);
    v(c, s, 0.)
}
pub(super) fn unit(p: Vec3) -> Vec3 {
    p.try_normalize().unwrap_or(UP)
}
/// Turn around the vertical axis.
pub(super) fn turned(p: Vec3, a: f64) -> Vec3 {
    let (s, c) = libm::sincos(a);
    v(p.x * c - p.y * s, p.x * s + p.y * c, p.z)
}
/// The angle between two neighbours in the head of a sunflower.
pub(super) const GOLDEN: f64 = 2.399_963_229_728_653;

/// Kinds of surfaces.
#[derive(Clone, Copy)]
pub(super) enum Skin {
    Leaf,
    Needle,
    Bark,
    Petal,
    Fruit,
    Flesh,
    Soil,
}
pub(super) type Paint = usize;

struct Coat {
    name: String,
    look: Value,
    mesh: Mesh,
}
pub(super) struct Kit<'a> {
    pub plant: &'a Plant,
    seed: u32,
    rng: u32,
    pub level: usize,
    sway: bool,
    coats: Vec<Coat>,
    pub trunk: Option<[f64; 2]>,
}

impl<'a> Kit<'a> {
    pub fn new(plant: &'a Plant, seed: u32, level: usize, sway: bool) -> Self {
        Self {
            plant,
            seed,
            rng: hash(seed),
            level,
            sway,
            coats: vec![],
            trunk: None,
        }
    }
    pub fn season(&self) -> Season {
        self.plant.season
    }
    /// The form that was asked for, or one that the seed takes.
    pub fn form(&self, all: &[&'static str]) -> &'static str {
        let own = self.plant.form.as_deref();
        let own = own.and_then(|f| all.iter().find(|a| **a == f));
        own.unwrap_or(&all[(hash(self.seed ^ 0x51ed) >> 7) as usize % all.len()])
    }
    /// The colour that was asked for, or one that the seed takes.
    pub fn accent(&self, all: &[&str]) -> String {
        let own = self.plant.color.clone();
        own.unwrap_or_else(|| all[(hash(self.seed ^ 0xacce) >> 9) as usize % all.len()].into())
    }
    /// Random numbers for one group of things. Other groups stay the same
    /// when a simpler form leaves some of these out.
    pub fn stream(&mut self, tag: u32) {
        self.rng = hash(self.seed ^ hash(tag.wrapping_mul(0x9e37_79b9)));
    }
    pub fn r(&mut self, lo: f64, hi: f64) -> f64 {
        self.rng = self.rng.wrapping_add(0x9e37_79b9);
        lo + (hi - lo) * f64::from(hash(self.rng)) / 4_294_967_296.
    }
    /// How many of these to draw at each level.
    pub fn few(&self, counts: [usize; 3]) -> usize {
        let n = counts[self.level.min(2)];
        if n < 4 {
            return n;
        }
        // The far forms are cheap already.
        let share = if self.level == 0 {
            self.plant.detail
        } else {
            1.
        };
        ((n as f64 * share).round() as usize).max(3)
    }
    pub fn at<T: Copy>(&self, values: [T; 3]) -> T {
        values[self.level.min(2)]
    }
    /// The same for kinds with a fourth form for the far distance.
    pub fn by<T: Copy>(&self, values: [T; 4]) -> T {
        values[self.level]
    }
    pub fn few4(&self, counts: [usize; 4]) -> usize {
        if self.level == 3 {
            counts[3]
        } else {
            self.few([counts[0], counts[1], counts[2]])
        }
    }
    /// Sides of a round body.
    pub fn sides(&self, n: usize) -> usize {
        let n = n as f64
            * match self.level {
                0 => 0.4 + 0.6 * self.plant.detail,
                1 => 0.6,
                _ => 0.4,
            };
        (n.round() as usize).max(3)
    }

    pub fn paint(&mut self, skin: Skin, color: &str) -> Paint {
        let (word, rough, smooth, detail) = match skin {
            Skin::Leaf => (
                "Leaf",
                0.62,
                50.,
                json!({"pattern":"foliage","scale":9,"bump":0.06,"contrast":0.3,"variation":0.12}),
            ),
            // Counts as a leaf everywhere, only its pattern is finer.
            Skin::Needle => (
                "LeafNeedle",
                0.7,
                50.,
                json!({"pattern":"foliage","scale":26,"bump":0.16,"contrast":0.55,"variation":0.14}),
            ),
            Skin::Bark => (
                "Bark",
                0.88,
                55.,
                json!({"pattern":"bark","scale":5,"bump":0.22,"contrast":0.55,"variation":0.1}),
            ),
            Skin::Petal => (
                "Petal",
                0.6,
                60.,
                json!({"pattern":"foliage","scale":12,"bump":0.02,"contrast":0.14,"variation":0.05}),
            ),
            Skin::Fruit => (
                "Fruit",
                0.42,
                60.,
                json!({"pattern":"foliage","scale":7,"bump":0.03,"contrast":0.2,"variation":0.1}),
            ),
            Skin::Flesh => (
                "Flesh",
                0.7,
                60.,
                json!({"pattern":"stone","scale":6,"bump":0.05,"contrast":0.18,"variation":0.1}),
            ),
            Skin::Soil => (
                "Soil",
                0.95,
                40.,
                json!({"pattern":"stone","scale":5,"bump":0.35,"contrast":0.6,"variation":0.1}),
            ),
        };
        let first = if self.sway { "Sway" } else { "Plant" };
        let name = format!("{first}{word}{color}");
        if let Some(i) = self.coats.iter().position(|c| c.name == name) {
            return i;
        }
        let look =
            json!({"name":name,"color":color,"roughness":rough,"smooth":smooth,"detail":detail});
        let mesh = Mesh {
            vertices: vec![],
            triangles: vec![],
        };
        self.coats.push(Coat { name, look, mesh });
        self.coats.len() - 1
    }
    /// The same for a thing that stands still in the wind.
    pub fn still(&mut self, skin: Skin, color: &str) -> Paint {
        let sway = std::mem::replace(&mut self.sway, false);
        let paint = self.paint(skin, color);
        self.sway = sway;
        paint
    }
    /// Leaves in three tones: inside, most of them, in the light.
    pub fn greens(&mut self, colors: [&str; 3]) -> [Paint; 3] {
        colors.map(|c| self.paint(Skin::Leaf, c))
    }

    /// A steady wind bends everything towards -Y and flattens it.
    fn sweep(&self, p: &Vec3) -> Vec3 {
        if self.plant.form.as_deref() != Some("windswept") {
            return *p;
        }
        let h = self.plant.height;
        let up = (p.z / h).max(0.);
        Vec3::new(
            p.x,
            p.y - 0.5 * h * up * up,
            p.z * (1. - 0.22 * up.min(1.2)),
        )
    }

    /// One closed body. Its faces may be given inside out. A body that would
    /// cross itself is left out, that is rare and nobody misses a leaf.
    pub fn shell(&mut self, mat: Paint, points: &[Vec3], triangles: &[[u32; 3]]) {
        let snap = |p: &Vec3| (self.sweep(p) * GRID).round() / GRID;
        let mut mesh = Mesh {
            vertices: points.iter().map(snap).collect(),
            triangles: triangles.to_vec(),
        };
        if let Err(e) = mesh.inspect() {
            if !matches!(e, GeometryError::Orientation { .. }) {
                return;
            }
            for t in &mut mesh.triangles {
                t.swap(1, 2);
            }
            if mesh.inspect().is_err() {
                return;
            }
        }
        let all = &mut self.coats[mat].mesh;
        let from = all.vertices.len() as u32;
        all.vertices.append(&mut mesh.vertices);
        let moved = mesh.triangles.iter().map(|t| t.map(|i| i + from));
        all.triangles.extend(moved);
    }
    /// Rings of equal size around an axis, closed by a point or a flat end.
    fn rings(&mut self, mat: Paint, n: usize, mut p: Vec<Vec3>, ends: [Option<Vec3>; 2]) {
        let rows = p.len() / n;
        let mut t: Vec<[u32; 3]> = vec![];
        let at = |row: usize, i: usize| (row * n + i % n) as u32;
        for row in 1..rows {
            for i in 0..n {
                let [a, b, c, d] = [
                    at(row - 1, i),
                    at(row - 1, i + 1),
                    at(row, i + 1),
                    at(row, i),
                ];
                t.extend([[a, b, c], [a, c, d]]);
            }
        }
        for (k, end) in ends.into_iter().enumerate() {
            let row = if k == 0 { 0 } else { rows - 1 };
            let mut face = |a: u32, b: u32, c: u32| {
                t.push(if k == 0 { [a, c, b] } else { [a, b, c] });
            };
            if let Some(tip) = end {
                let c = p.len() as u32;
                for i in 0..n {
                    face(at(row, i), at(row, i + 1), c);
                }
                p.push(tip);
            } else if n > 9 {
                // Ribs would cross a fan from the edge.
                let ring = &p[row * n..(row + 1) * n];
                let mid = ring.iter().sum::<Vec3>() / n as f64;
                let c = p.len() as u32;
                for i in 0..n {
                    face(at(row, i), at(row, i + 1), c);
                }
                p.push(mid);
            } else {
                for i in 1..n - 1 {
                    face(at(row, 0), at(row, i), at(row, i + 1));
                }
            }
        }
        self.shell(mat, &p, &t);
    }

    /// A folded leaf of four triangles. Positive `fold` lifts its edges.
    pub fn leaf(&mut self, mat: Paint, from: Vec3, to: Vec3, wide: f64, normal: Vec3, fold: f64) {
        let axis = to - from;
        let side = unit(axis.cross(normal));
        let up = unit(side.cross(axis));
        let mid = from.lerp(to, 0.43) + up * wide * fold;
        let points = [from, to, mid - side * wide * 0.5, mid + side * wide * 0.5];
        self.shell(mat, &points, &[[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]]);
    }
    /// Two narrow leaflets, one to each side of a rib, as one body. `along`
    /// is the direction and width of their foot on the rib.
    pub fn pair(&mut self, mat: Paint, foot: Vec3, tips: [Vec3; 2], along: Vec3) {
        let [a, b] = tips;
        let below = unit(along.cross(b - a)) * along.length() * 0.2;
        let below = if below.z > 0. { -below } else { below };
        let points = [a, b, foot - along * 0.5, foot + along * 0.5, foot + below];
        let sides = [
            [0, 2, 3],
            [0, 3, 4],
            [0, 4, 2],
            [1, 3, 2],
            [1, 4, 3],
            [1, 2, 4],
        ];
        self.shell(mat, &points, &sides);
    }
    /// The same in four triangles, for leaflets that stand straight out: `a`
    /// and `b` lie no further ahead than the foot is wide.
    pub fn wings(&mut self, mat: Paint, foot: Vec3, [a, b]: [Vec3; 2], along: Vec3) {
        let points = [a, b, foot - along * 0.5, foot + along * 0.5];
        self.shell(mat, &points, &[[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]]);
    }
    /// A broad leaf with five lobes on a stalk at `at`, that points to `way`.
    pub fn lobed(&mut self, mat: Paint, at: Vec3, way: Vec3, normal: Vec3, r: f64) {
        let side = unit(normal.cross(way));
        let up = unit(way.cross(side));
        // Angle from the tip, distance and height of each corner.
        const HALF: [[f64; 3]; 5] = [
            [0.42, 0.72, 0.02],
            [0.95, 0.98, 0.1],
            [1.5, 0.68, 0.03],
            [2.1, 0.82, 0.09],
            [2.75, 0.42, 0.],
        ];
        let right = HALF.iter().copied();
        let left = HALF.iter().rev().map(|&[a, d, z]| [-a, d, z]);
        let ring = std::iter::once([0., 1.15, 0.]).chain(right).chain(left);
        let droop = self.r(0.05, 0.3);
        let ring: Vec<_> = ring
            .map(|[a, d, z]| {
                let (s, c) = libm::sincos(a);
                at + (way * c * d + side * s * d + up * (z - droop * c.max(0.) * d)) * r
            })
            .collect();
        let ends = [Some(at - up * 0.12 * r), Some(at - up * 0.05 * r)];
        self.rings(mat, 11, ring, ends);
    }
    /// A long bent leaf along a line, pointed at both ends, with a rib below
    /// (`rib` > 0) or a ridge above. `wide` belongs to the inner points.
    pub fn blade(&mut self, mat: Paint, line: &[Vec3], wide: &[f64], normal: Vec3, rib: f64) {
        let last = line.len() - 1;
        let mut p = vec![];
        for i in 1..last {
            let axis = unit(line[i + 1] - line[i - 1]);
            let side = axis.cross(normal).try_normalize();
            let side = side.unwrap_or_else(|| axis.any_orthonormal_vector());
            let up = side.cross(axis);
            let w = wide[i - 1];
            p.extend([
                line[i] - side * w * 0.5,
                line[i] + side * w * 0.5,
                line[i] - up * w * rib,
            ]);
        }
        self.rings(mat, 3, p, [Some(line[0]), Some(line[last])]);
    }
    /// A round stem along points with their radius. A last radius of zero
    /// ends in a point.
    pub fn tube(&mut self, mat: Paint, line: &[(Vec3, f64)], sides: usize) {
        self.trunk(mat, line, sides, |_, _| 1.);
    }
    /// The same, with a factor for the radius from the row and the angle.
    pub fn trunk(
        &mut self,
        mat: Paint,
        line: &[(Vec3, f64)],
        sides: usize,
        form: impl Fn(usize, f64) -> f64,
    ) {
        let last = line.len() - 1;
        let tip = (line[last].1 == 0.).then_some(line[last].0);
        let mut side = Vec3::ZERO;
        let mut p = vec![];
        for (i, &(at, r)) in line.iter().enumerate() {
            if i == last && tip.is_some() {
                break;
            }
            let axis = unit(line[(i + 1).min(last)].0 - line[i.saturating_sub(1)].0);
            side = (side - axis * axis.dot(side))
                .try_normalize()
                .unwrap_or_else(|| {
                    let x = Vec3::X - axis * axis.x;
                    x.try_normalize()
                        .unwrap_or_else(|| axis.any_orthonormal_vector())
                });
            let other = axis.cross(side);
            for k in 0..sides {
                let a = k as f64 * TAU / sides as f64;
                let (s, c) = libm::sincos(a);
                p.push(at + (side * c + other * s) * r * form(i, a));
            }
        }
        self.rings(mat, sides, p, [None, tip]);
    }
    /// A body turned around an axis from pairs of radius and height. Ends
    /// with radius zero are points. `form` gives a factor for each angle.
    pub fn turn(
        &mut self,
        mat: Paint,
        at: Vec3,
        axis: Vec3,
        profile: &[[f64; 2]],
        sides: usize,
        form: impl Fn(f64) -> f64,
    ) {
        let axis = unit(axis);
        let x = Vec3::X - axis * axis.x;
        let x = x
            .try_normalize()
            .unwrap_or_else(|| axis.any_orthonormal_vector());
        let y = axis.cross(x);
        let ends = [profile[0], profile[profile.len() - 1]];
        let ends = ends.map(|[r, z]| (r == 0.).then_some(at + axis * z));
        let mut p = vec![];
        for &[r, z] in profile.iter().filter(|q| q[0] > 0.) {
            for k in 0..sides {
                let a = k as f64 * TAU / sides as f64;
                let (s, c) = libm::sincos(a);
                p.push(at + axis * z + (x * c + y * s) * r * form(a));
            }
        }
        self.rings(mat, sides, p, ends);
    }
    /// An uneven ball: the dark inside of a bush, a berry, a clump of moss.
    pub fn ball(&mut self, mat: Paint, at: Vec3, radii: Vec3, sides: usize, rough: f64) {
        let rows = (sides / 2).max(2);
        let mut p = vec![];
        for row in 1..rows {
            let (s, c) = libm::sincos(PI * row as f64 / rows as f64);
            for k in 0..sides {
                let a = (k as f64 + 0.5 * (row % 2) as f64) * TAU / sides as f64;
                let far = self.r(1. - rough, 1. + rough);
                p.push(at + radii * (around(a) * s - UP * c) * far);
            }
        }
        let ends = [Some(at - UP * radii.z), Some(at + UP * radii.z)];
        self.rings(mat, sides, p, ends);
    }
    /// The smallest round thing, eight triangles.
    pub fn bead(&mut self, mat: Paint, at: Vec3, radii: Vec3) {
        let turn = self.r(0., TAU);
        let ring = (0..4)
            .map(|k| at + radii * around(turn + k as f64 * PI * 0.5))
            .collect();
        let ends = [Some(at - UP * radii.z), Some(at + UP * radii.z)];
        self.rings(mat, 4, ring, ends);
    }
    /// An open blossom of one body: petals around an axis. `cup` lifts their
    /// tips, 0 is flat.
    pub fn blossom(&mut self, mat: Paint, at: Vec3, axis: Vec3, r: f64, petals: usize, cup: f64) {
        let axis = unit(axis);
        let x = axis.any_orthonormal_vector();
        let y = axis.cross(x);
        let shift = self.r(0., TAU);
        let mut ring = vec![];
        for k in 0..2 * petals {
            let tip = k % 2 == 0;
            let far = if tip { self.r(0.88, 1.1) } else { 0.5 } * r;
            let (s, c) = libm::sincos(shift + k as f64 * PI / petals as f64);
            let lift = if tip { cup } else { cup * 0.35 };
            ring.push(at + (x * c + y * s) * far + axis * lift * r);
        }
        let ends = [Some(at - axis * 0.2 * r), Some(at + axis * 0.06 * r)];
        self.rings(mat, 2 * petals, ring, ends);
    }
    /// A twig that divides again and again. Collects its ends with their
    /// directions.
    pub fn twigs(&mut self, mat: Paint, from: Vec3, dir: Vec3, t: Twig, ends: &mut Vec<[Vec3; 2]>) {
        let mut line = vec![(from, t.r)];
        let mut d = dir;
        let mut p = from;
        let thin = if t.depth == 0 { 0. } else { 0.62 };
        for i in 1..=t.steps {
            let turn = v(self.r(-1., 1.), self.r(-1., 1.), self.r(-1., 1.));
            d = unit(d + turn * t.bend + UP * t.lift);
            p += d * t.len / t.steps as f64;
            let f = i as f64 / t.steps as f64;
            line.push((p, t.r * (1. - f * (1. - thin))));
        }
        self.tube(mat, &line, t.sides);
        if t.depth == 0 {
            ends.push([p, d]);
            return;
        }
        let shift = self.r(0., TAU);
        for i in 0..t.forks {
            // The first one goes on, the others leave below the end.
            let main = i == 0;
            let f = if main { 1. } else { self.r(0.45, 0.95) };
            let k = (f * t.steps as f64).min(t.steps as f64 - 1e-6);
            let a = line[k as usize];
            let b = line[k as usize + 1];
            let at = a.0.lerp(b.0, k.fract());
            let r = a.1 + (b.1 - a.1) * k.fract();
            let x = d.any_orthonormal_vector();
            let y = d.cross(x);
            let (s, c) = libm::sincos(shift + i as f64 * TAU / t.forks as f64);
            let open = t.open * self.r(0.75, 1.25) * if main { 0.35 } else { 1. };
            let next = unit(d + (x * c + y * s) * open);
            let small = Twig {
                len: t.len * self.r(0.62, 0.86),
                r: r * if main { 0.98 } else { 0.72 },
                depth: t.depth - 1,
                sides: (t.sides - 1).max(3),
                steps: t.steps.min(3),
                ..t
            };
            self.twigs(mat, at - d * r * 0.3, next, small, ends);
        }
    }

    pub fn finish(self, seed: u32) -> Grown {
        let used: Vec<_> = self
            .coats
            .into_iter()
            .filter(|c| !c.mesh.triangles.is_empty())
            .collect();
        let mut parts = vec![];
        let mut materials = vec![];
        for c in used {
            let vertices: Vec<_> = c.mesh.vertices.iter().map(|p| p.to_array()).collect();
            parts.push(json!({"id":c.name,"shape":{"mesh":{"swarm":true,
                "vertices":vertices,"triangles":c.mesh.triangles}}}));
            let mut look = c.look;
            look["parts"] = json!([c.name]);
            materials.push(look);
        }
        let look = json!({"size":[800,800],"samples":16,"seed":seed,"denoise":true,"bounces":1,
            "camera":{"from":[0.7,-1.7,0.55],"margin":1.12},"ground":"8a8f7c",
            "background":"c9dbe2","environment":0.8,
            "lights":[{"from":[-0.7,-0.9,1.35],"power":3.1,"angle":6,"color":"ffedd2"}],
            "materials":materials});
        Grown {
            document: json!({"v":1,"parts":parts}).to_string(),
            look,
            trunk: self.trunk,
        }
    }
}

/// How a twig divides.
#[derive(Clone, Copy)]
pub(super) struct Twig {
    pub len: f64,
    pub r: f64,
    /// How often it divides again.
    pub depth: usize,
    pub forks: usize,
    pub sides: usize,
    pub steps: usize,
    /// How crooked it grows, how far it opens and whether it rises.
    pub bend: f64,
    pub open: f64,
    pub lift: f64,
}
