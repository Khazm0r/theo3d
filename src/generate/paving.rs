//! Stones, boards and kerbs of a way, each one a body of its own with worn
//! edges. Callers say where the ground lies, so that the same course serves a
//! model for many places and one that is cut to fit a single spot.
use super::craft::{Craft, Face, UP, hash, quad, radial, v};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::f64::consts::TAU;
use theo_geom::Vec3;

type P2 = [f64; 2];

/// Metres of a piece with two rows of cobbles.
pub(crate) const PIECE: f64 = 0.34;
/// How far the tops of the stones and the earth between them lie above the
/// ground that carries feet.
pub(crate) const TOP: f64 = 0.04;
const BED: f64 = 0.012;
/// Metres between the wheels of a cart.
const GAUGE: f64 = 1.4;

/// Numbers of one place that depend on nothing else.
pub(crate) struct Dice(u32);
impl Dice {
    pub fn new(seed: u32) -> Self {
        Self(hash(seed))
    }
    pub fn rand(&mut self, lo: f64, hi: f64) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9);
        lo + (hi - lo) * f64::from(hash(self.0)) / 4_294_967_296.
    }
    pub fn chance(&mut self, p: f64) -> bool {
        self.rand(0., 1.) < p
    }
}

/// How much of the edges is modelled.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Grade {
    /// Seen from far away.
    Far,
    Blockout,
    Standard,
    Hero,
}

/// What makes two courses differ besides their place.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Style {
    pub width: f64,
    pub wear: f64,
    pub ruts: f64,
    pub grade: Grade,
    /// Plants grow in the joints.
    pub green: bool,
}
impl Style {
    /// Height of the way across, 0 without wheels.
    pub fn profile(&self, y: f64) -> f64 {
        if self.ruts <= 0. {
            return 0.;
        }
        let track = |y: f64| {
            let at = self.track();
            let near = |c: f64| {
                let t = (y - c) / 0.17;
                (-t * t).exp()
            };
            near(at).max(near(-at))
        };
        self.ruts * (0.022 - 0.045 * track(y))
    }
    /// Middle of a wheel track, 0 for a footpath.
    pub fn track(&self) -> f64 {
        if self.width < 1.7 {
            0.
        } else {
            0.5 * GAUGE.min(0.6 * self.width)
        }
    }
}

/// One stone from above, counterclockwise, before it is set.
#[derive(Clone, Debug)]
pub(crate) struct Stone {
    pub outline: Vec<P2>,
    /// Metres above its neighbours and slope along X and Y.
    pub lift: f64,
    pub tilt: P2,
    pub tone: usize,
}

pub(crate) fn area(p: &[P2]) -> f64 {
    (0..p.len())
        .map(|i| {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            0.5 * (a[0] * b[1] - a[1] * b[0])
        })
        .sum()
}
pub(crate) fn middle(p: &[P2]) -> P2 {
    [0, 1].map(|k| p.iter().map(|q| q[k]).sum::<f64>() / p.len() as f64)
}
/// The part of a convex outline where `side` is not negative.
pub(crate) fn cut(p: &[P2], side: impl Fn(P2) -> f64) -> Vec<P2> {
    let mut out = vec![];
    for (i, &a) in p.iter().enumerate() {
        let b = p[(i + 1) % p.len()];
        let (d, e) = (side(a), side(b));
        if d >= 0. {
            out.push(a);
        }
        if (d > 0. && e < 0.) || (d < 0. && e > 0.) {
            let t = d / (d - e);
            out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        }
    }
    out.dedup_by(|a, b| (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-4);
    out
}
/// Radius of the largest circle around the middle.
fn inner(p: &[P2], c: P2) -> f64 {
    (0..p.len())
        .map(|i| {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            ((c[0] - a[0]) * dy - (c[1] - a[1]) * dx).abs() / dx.hypot(dy).max(1e-9)
        })
        .fold(f64::INFINITY, f64::min)
}
/// Every corner becomes two, `r` metres apart from it.
/// Whether the outlines of two stones cross.
pub(crate) fn clash(a: &[P2], b: &[P2]) -> bool {
    let turn = |p: P2, q: P2, r: P2| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
    let sides = |p: &[P2], i: usize| [p[i], p[(i + 1) % p.len()]];
    (0..a.len()).any(|i| {
        let [p, q] = sides(a, i);
        (0..b.len()).any(|j| {
            let [r, s] = sides(b, j);
            turn(p, q, r) * turn(p, q, s) < -1e-12 && turn(r, s, p) * turn(r, s, q) < -1e-12
        })
    })
}

fn rounded(p: &[P2], r: f64) -> Vec<P2> {
    let n = p.len();
    let mut out = Vec::with_capacity(2 * n);
    for i in 0..n {
        let c = p[i];
        for q in [p[(i + n - 1) % n], p[(i + 1) % n]] {
            let (dx, dy) = (q[0] - c[0], q[1] - c[1]);
            let t = (r / dx.hypot(dy).max(1e-9)).min(0.36);
            out.push([c[0] + dx * t, c[1] + dy * t]);
        }
    }
    out
}

/// Two rows across the way from X = 0 to `PIECE`. Their ends are straight, so
/// any two pieces fit together.
pub(crate) fn cobbles(seed: u32, s: &Style) -> Vec<Stone> {
    let mut d = Dice::new(seed);
    let half = 0.5 * s.width;
    let mid = PIECE * d.rand(0.45, 0.55);
    let mut list = vec![];
    for (lo, hi) in [(0., mid), (mid, PIECE)] {
        let mut cuts = vec![-half - d.rand(-0.05, 0.07)];
        let end = half + d.rand(-0.05, 0.07);
        while end - cuts[cuts.len() - 1] > 0.34 {
            let last = cuts[cuts.len() - 1];
            cuts.push(last + d.rand(0.13, 0.25));
        }
        cuts.push(end);
        for pair in cuts.windows(2) {
            let [a, b] = [pair[0], pair[1]];
            // The outer stones go first where nobody mends the way.
            let y = 0.5 * (a + b);
            let rim = ((y.abs() - half + 0.5) / 0.5).clamp(0., 1.);
            if d.chance(0.035 * s.wear * s.wear + 0.14 * s.wear * rim) {
                continue;
            }
            let gap = 0.002 + 0.005 * s.wear;
            let mut at = |x: f64, y: f64, u: f64, v: f64| {
                [
                    x + u * (gap + d.rand(0., 0.007)),
                    y + v * (gap + d.rand(-0.002, 0.008)),
                ]
            };
            let outline = vec![
                at(lo, a, 1., 1.),
                at(hi, a, -1., 1.),
                at(hi, b, -1., -1.),
                at(lo, b, 1., -1.),
            ];
            let loose = 0.3 + s.wear;
            list.push(Stone {
                outline,
                lift: d.rand(-0.009, 0.007) * loose
                    - if d.chance(0.05 * s.wear) { 0.014 } else { 0. },
                tilt: [d.rand(-0.05, 0.05) * loose, d.rand(-0.05, 0.05) * loose],
                tone: tone(&mut d),
            });
        }
    }
    list
}
fn tone(d: &mut Dice) -> usize {
    [0, 0, 1, 1, 1, 2][(d.rand(0., 6.) as usize).min(5)]
}

/// Broken slabs that cover a way of `long` metres, from X = 0.
pub(crate) fn flags(seed: u32, long: f64, s: &Style) -> Vec<Stone> {
    let step = (0.3 * s.width).clamp(0.42, 0.56);
    let across = (s.width / step).round().max(1.);
    let wide = s.width / across;
    let rows = (long / step).round().max(1.) as i64;
    let deep = long / rows as f64;
    let half = 0.5 * s.width;
    // Middles of the slabs, every other row half a slab to the side.
    let site = |i: i64, j: i64| -> Option<P2> {
        let odd = i.rem_euclid(2) == 1;
        let n = across as i64 + i64::from(odd);
        if !(0..rows).contains(&i) || !(0..n).contains(&j) {
            return None;
        }
        let mut d = Dice::new(seed ^ hash(i as u32 ^ hash(j as u32 ^ 0x51ab)));
        let y = (j as f64 + if odd { 0. } else { 0.5 }) * wide - half;
        Some([
            (i as f64 + 0.5 + d.rand(-0.3, 0.3)) * deep,
            y.clamp(0.2 * wide - half, half - 0.2 * wide) + d.rand(-0.24, 0.24) * wide,
        ])
    };
    let mut list = vec![];
    for i in 0..rows {
        for j in 0..=across as i64 {
            let Some(c) = site(i, j) else { continue };
            let mut d = Dice::new(seed ^ hash(i as u32 ^ hash(j as u32 ^ 0x77e1)));
            let (lo, hi) = (half + d.rand(-0.07, 0.07), half + d.rand(-0.07, 0.07));
            let mut p = vec![[0., -lo], [long, -lo], [long, hi], [0., hi]];
            let gap = 0.008 + 0.006 * s.wear;
            for a in i - 2..=i + 2 {
                for b in j - 3..=j + 3 {
                    let Some(q) = site(a, b).filter(|_| (a, b) != (i, j)) else {
                        continue;
                    };
                    let (dx, dy) = (q[0] - c[0], q[1] - c[1]);
                    let l = dx.hypot(dy).max(1e-6);
                    let at = 0.5 * l - gap;
                    p = cut(&p, |p| at - ((p[0] - c[0]) * dx + (p[1] - c[1]) * dy) / l);
                }
            }
            if p.len() < 3 || area(&p) < 0.006 {
                continue;
            }
            let shade = tone(&mut d);
            let rim = c[1].abs() > half - 0.6 * wide;
            if rim && d.chance(0.14 * s.wear) {
                continue;
            }
            // Heavy wheels broke some of them.
            let mut parts = vec![p];
            for _ in 0..2 {
                if !d.chance(if parts.len() == 1 {
                    0.1 + 0.4 * s.wear
                } else {
                    0.3
                }) {
                    break;
                }
                let k = (d.rand(0., parts.len() as f64) as usize).min(parts.len() - 1);
                let p = parts.swap_remove(k);
                let m = middle(&p);
                let a = d.rand(0., TAU);
                let (sin, cos) = libm::sincos(a);
                let off = d.rand(0.02, 0.08);
                let side = |q: P2| (q[0] - m[0]) * cos + (q[1] - m[1]) * sin - off;
                parts.push(cut(&p, |q| side(q) - 0.004));
                parts.push(cut(&p, |q| -side(q) - 0.004));
            }
            for p in parts {
                if p.len() < 3 || area(&p) < 0.004 {
                    continue;
                }
                let loose = 0.3 + s.wear;
                list.push(Stone {
                    outline: p,
                    lift: d.rand(-0.007, 0.006) * loose,
                    tilt: [d.rand(-0.02, 0.02) * loose, d.rand(-0.02, 0.02) * loose],
                    tone: shade,
                });
            }
        }
    }
    list
}

/// A single slab to step on, around the origin.
pub(crate) fn step(seed: u32, size: f64) -> Stone {
    let mut d = Dice::new(seed);
    let n = 5 + d.rand(0., 3.) as u32;
    let long = d.rand(0.95, 1.3);
    let outline = (0..n)
        .map(|i| {
            let a = (f64::from(i) + d.rand(-0.3, 0.3)) / f64::from(n) * TAU;
            let r = 0.5 * size * d.rand(0.9, 1.14);
            let (s, c) = libm::sincos(a);
            // Along the way they are shorter than across.
            [0.86 * r * c, r * s * long]
        })
        .collect();
    Stone {
        outline,
        lift: 0.,
        tilt: [d.rand(-0.02, 0.02), d.rand(-0.02, 0.02)],
        tone: tone(&mut d),
    }
}

/// Many closed bodies of one material.
pub(crate) struct Shell<'a> {
    pub name: &'static str,
    pub points: &'a [Vec3],
    pub faces: &'a [Face],
}
/// Closed bodies collected by material.
#[derive(Debug, Default)]
pub(crate) struct Heap {
    parts: BTreeMap<&'static str, (Vec<Vec3>, Vec<Face>)>,
}
pub(crate) const TONES: [&str; 3] = ["PathStone", "PathStoneDark", "PathStoneLight"];

/// How the edge of a body is worked.
#[derive(Clone, Copy)]
pub(crate) struct Edge {
    pub corner: f64,
    pub bevel: f64,
    pub dome: f64,
    pub deep: f64,
}
pub(crate) const COBBLE: Edge = Edge {
    corner: 0.026,
    bevel: 0.021,
    dome: 0.007,
    deep: 0.07,
};
pub(crate) const FLAG: Edge = Edge {
    corner: 0.03,
    bevel: 0.012,
    dome: 0.,
    deep: 0.07,
};

impl Heap {
    /// Let a level model rise along +X.
    pub fn shear(&mut self, rise: f64) {
        for p in self.parts.values_mut().flat_map(|p| &mut p.0) {
            p.z += rise * p.x;
        }
    }
    fn part(&mut self, material: &'static str) -> &mut (Vec<Vec3>, Vec<Face>) {
        self.parts.entry(material).or_default()
    }
    /// Set a stone with its top `top` metres above the ground.
    pub fn stone(
        &mut self,
        material: &'static str,
        s: &Stone,
        top: f64,
        edge: &Edge,
        grade: Grade,
        ground: &dyn Fn(P2) -> f64,
    ) {
        let whole = area(&s.outline);
        if s.outline.len() < 3 || whole < 1e-3 {
            return;
        }
        let c = middle(&s.outline);
        // A rigid body lies on the slope below its middle.
        let r = 0.1;
        let slope = [
            (ground([c[0] + r, c[1]]) - ground([c[0] - r, c[1]])) / (2. * r),
            (ground([c[0], c[1] + r]) - ground([c[0], c[1] - r])) / (2. * r),
        ];
        let base = ground(c);
        let plane = |p: P2, tilt: P2| {
            base + (slope[0] + tilt[0]) * (p[0] - c[0]) + (slope[1] + tilt[1]) * (p[1] - c[1])
        };
        let p = match grade {
            Grade::Hero | Grade::Standard => rounded(&s.outline, edge.corner),
            Grade::Far | Grade::Blockout => s.outline.clone(),
        };
        let n = p.len();
        let radius = inner(&p, c).max(0.01);
        let high = |p: P2| plane(p, s.tilt) + top + s.lift;
        let ring = |inset: f64, down: f64| {
            let f = (1. - inset / radius).max(0.35);
            let list: Vec<_> = p
                .iter()
                .map(|q| {
                    let q = [0, 1].map(|k| c[k] + (q[k] - c[k]) * f);
                    v(q[0], q[1], high(q) - down)
                })
                .collect();
            list
        };
        let b = edge.bevel.min(0.45 * radius);
        let mut rings = vec![
            p.iter()
                .map(|q| v(q[0], q[1], plane(*q, [0.; 2]) - edge.deep))
                .collect(),
        ];
        match grade {
            Grade::Far => rings.push(ring(0.4 * b, 0.)),
            Grade::Blockout | Grade::Standard => rings.extend([ring(0., b), ring(b, 0.)]),
            Grade::Hero => rings.extend([ring(0., b), ring(0.32 * b, 0.32 * b), ring(1.1 * b, 0.)]),
        }
        let (points, faces) = self.part(material);
        let first = points.len() as u32;
        let count = rings.len() as u32;
        let m = n as u32;
        points.extend(rings.into_iter().flatten());
        for k in 0..count - 1 {
            for i in 0..m {
                let j = (i + 1) % m;
                let at = first + k * m;
                quad(faces, at + i, at + j, at + j + m, at + i + m);
            }
        }
        // Nobody sees the lower side in the ground.
        let last = first + (count - 1) * m;
        if edge.dome > 0. && grade > Grade::Far {
            let tip = points.len() as u32;
            points.push(v(c[0], c[1], high(c) + edge.dome));
            for i in 0..m {
                faces.push([last + i, last + (i + 1) % m, tip]);
            }
        } else {
            for i in 1..m - 1 {
                faces.push([last, last + i, last + i + 1]);
            }
        }
    }
    /// A closed sheet, `thick` metres deep, over a grid of points.
    pub fn sheet(
        &mut self,
        material: &'static str,
        [nx, ny]: [usize; 2],
        thick: f64,
        at: impl Fn(usize, usize) -> Vec3,
    ) {
        let (points, faces) = self.part(material);
        let first = points.len() as u32;
        let side = (nx + 1) as u32;
        let count = side * (ny + 1) as u32;
        for down in [0., thick] {
            for j in 0..=ny {
                points.extend((0..=nx).map(|i| at(i, j) - UP * down));
            }
        }
        let id = |i: usize, j: usize| first + j as u32 * side + i as u32;
        for j in 0..ny {
            for i in 0..nx {
                let q = [id(i, j), id(i + 1, j), id(i + 1, j + 1), id(i, j + 1)];
                quad(faces, q[0], q[1], q[2], q[3]);
                let [a, b, c, d] = q.map(|k| k + count);
                quad(faces, a, d, c, b);
            }
        }
        let mut rim: Vec<u32> = (0..nx).map(|i| id(i, 0)).collect();
        rim.extend((0..ny).map(|j| id(nx, j)));
        rim.extend((1..=nx).rev().map(|i| id(i, ny)));
        rim.extend((1..=ny).rev().map(|j| id(0, j)));
        for (k, &a) in rim.iter().enumerate() {
            let b = rim[(k + 1) % rim.len()];
            quad(faces, a + count, b + count, b, a);
        }
    }
    /// A few blades that grow out of a joint.
    pub fn weed(&mut self, d: &mut Dice, root: Vec3, blades: usize) {
        for _ in 0..blades {
            let tall = d.rand(0.05, 0.15);
            let from = root + radial(d.rand(0., 0.035), d.rand(0., TAU), -0.02);
            let turn = d.rand(0., TAU);
            let lean = radial(tall * d.rand(0.2, 0.75), d.rand(0., TAU), 0.);
            let (points, faces) = self.part("PathWeed");
            let first = points.len() as u32;
            for (t, w) in [(0., 0.0045), (0.6, 0.0036)] {
                let at = from + lean * t * t + UP * tall * t;
                for (angle, r) in [(0., 0.3), (TAU / 3., 1.), (TAU / 1.5, 1.)] {
                    points.push(at + radial(r * w, turn + angle, 0.));
                }
            }
            points.push(from + lean + UP * tall * 0.94);
            faces.push([first, first + 2, first + 1]);
            for i in 0..3 {
                let (a, b) = (first + i, first + (i + 1) % 3);
                quad(faces, a, b, b + 3, a + 3);
                faces.push([a + 3, b + 3, first + 6]);
            }
        }
    }
    pub fn points(&self) -> impl Iterator<Item = Vec3> + '_ {
        self.parts.values().flat_map(|p| p.0.iter().copied())
    }
    /// All separate bodies.
    pub fn shells(&self) -> Vec<Shell<'_>> {
        let parts = self.parts.iter().filter(|(name, _)| !SHEETS.contains(name));
        parts
            .map(|(&name, (points, faces))| Shell {
                name,
                points,
                faces,
            })
            .collect()
    }
    /// The sheet below them, a single body with a soil, as a model.
    pub fn solid(&self, palette: &Palette) -> Option<(Value, Value)> {
        let (&name, (points, faces)) = self.parts.iter().find(|(n, _)| SHEETS.contains(n))?;
        let mut c = Craft::new(0);
        c.paint(name, "808080");
        c.mesh(name, name, points.clone(), faces.clone());
        Some(palette.dress(c))
    }
}
/// Parts made of one closed sheet.
const SHEETS: [&str; 2] = ["Ground", "PathBed"];

/// Colours of the stones and of what lies between them, in linear light.
#[derive(Clone, Debug)]
pub(crate) struct Palette {
    pub low: [f64; 3],
    pub high: [f64; 3],
    pub weed: [f64; 3],
    /// Soil between the stones and its season.
    pub bed: (&'static str, &'static str),
    pub snow: bool,
}
impl Palette {
    fn dress(&self, c: Craft) -> (Value, Value) {
        let (doc, mut look) = c.finish(0);
        for m in look["materials"].as_array_mut().unwrap() {
            let name = m["name"].as_str().unwrap_or_default().to_owned();
            for (key, value) in self.material(&name) {
                m[key] = value;
            }
        }
        (doc, look)
    }
    /// One block per material, ten metres apart.
    pub fn samples(&self, shells: &[Shell<'_>]) -> (Value, Value) {
        let mut c = Craft::new(0);
        for (i, s) in shells.iter().enumerate() {
            c.paint(s.name, "808080");
            c.block(s.name, s.name, v(1., 1., 1.), v(10. * i as f64, 0., 0.));
        }
        self.dress(c)
    }
    fn material(&self, name: &str) -> Vec<(&'static str, Value)> {
        let mix = |t: f64, warm: f64| {
            let c = [0, 1, 2].map(|k| self.low[k] + (self.high[k] - self.low[k]) * t);
            json!([c[0] * (1. + warm), c[1], c[2] * (1. - warm)])
        };
        let stone = |t: f64, warm: f64, rough: f64| {
            let mut detail =
                json!({"pattern":"stone","scale":7.,"bump":0.1,"contrast":0.42,"grain":0.35});
            if self.snow {
                detail["deposit"] = json!({"color":"e9edf2","scale":2.2,"coverage":0.42,"roughness":0.8,"slope":0.9,"bump":0.1});
            }
            vec![
                ("color", mix(t, warm)),
                ("smooth", json!(52.)),
                ("roughness", json!(rough)),
                ("detail", detail),
            ]
        };
        match name {
            "PathStone" => stone(0.5, 0.03, 0.8),
            "PathStoneDark" => stone(0.3, -0.02, 0.76),
            "PathStoneLight" => stone(0.74, 0.06, 0.84),
            "PathWeed" => vec![
                ("color", json!(self.weed)),
                ("smooth", json!(60.)),
                ("roughness", json!(0.8)),
            ],
            "PathBed" => vec![
                ("smooth", json!(40.)),
                ("roughness", json!(0.95)),
                ("ground", json!({"cover":self.bed.0,"season":self.bed.1})),
            ],
            "PathBoard" | "PathBoardGrey" => {
                let grey = name == "PathBoardGrey";
                vec![
                    ("color", json!(if grey { "776c5d" } else { "6b5a46" })),
                    ("smooth", json!(30.)),
                    ("roughness", json!(0.86)),
                    (
                        "detail",
                        json!({"pattern":"wood","scale":3.,"bump":0.35,"contrast":0.5}),
                    ),
                ]
            }
            "Ground" => vec![("smooth", json!(70.))],
            "PathBearer" => vec![("color", json!("41342a")), ("roughness", json!(0.92))],
            "PathNail" => vec![
                ("color", json!("2f2c2b")),
                ("roughness", json!(0.6)),
                ("metal", json!(0.7)),
            ],
            _ => vec![],
        }
    }
}

/// Where a point of a piece lies: X along the way, Y to its left. The way
/// turns by `bend` radians per metre.
pub(crate) fn turned(bend: f64, [x, y]: P2) -> P2 {
    if bend.abs() < 1e-6 {
        return [x, y];
    }
    let (s, c) = libm::sincos(bend * x);
    let r = 1. / bend;
    [s * (r - y), r - c * (r - y)]
}

/// Height of the earth between the stones, below the ground at both rims.
pub(crate) fn bed(s: &Style, y: f64) -> f64 {
    let rim = 0.5 * s.width - y.abs();
    let out = (1. - (rim - 0.02) / 0.1).clamp(0., 1.);
    let rut = if s.ruts > 0. {
        s.profile(y).max(-0.004)
    } else {
        0.
    };
    (BED + rut) * (1. - out) - 0.035 * out
}
/// Places across a bed where its sheet has points.
pub(crate) fn seams(s: &Style) -> Vec<f64> {
    let half = 0.5 * s.width;
    let mut list = vec![-half + 0.02, -half + 0.12];
    let inner = 2. * (half - 0.12);
    let n = if s.ruts > 0. {
        (inner / 0.16).ceil()
    } else {
        (inner / 0.8).ceil()
    };
    list.extend((1..n as usize).map(|i| -half + 0.12 + inner * i as f64 / n));
    list.extend([half - 0.12, half - 0.02]);
    list
}

/// Two rows of cobbles as a model for many places. Its middle is the origin,
/// the way runs along +X, bends to the left and rises by `rise`.
pub(crate) fn piece(seed: u32, s: &Style, bend: f64, rise: f64) -> Heap {
    let mut heap = Heap::default();
    let place = |[x, y]: P2| turned(bend, [x - 0.5 * PIECE, y]);
    let ground = |p: P2| rise * p[0];
    let mut dice = Dice::new(seed ^ 0x3aa7);
    let stones = cobbles(seed, s);
    for stone in &stones {
        let y = middle(&stone.outline)[1];
        let set = Stone {
            outline: stone.outline.iter().map(|p| place(*p)).collect(),
            ..stone.clone()
        };
        heap.stone(
            TONES[stone.tone],
            &set,
            TOP + s.profile(y),
            &COBBLE,
            s.grade,
            &ground,
        );
    }
    // It reaches below its neighbours.
    let mut across = seams(s);
    let mut along = vec![
        (-0.015, 0.005),
        (0., 0.),
        (PIECE, 0.),
        (PIECE + 0.015, 0.005),
    ];
    if s.grade == Grade::Far {
        across = vec![across[0], 0., across[across.len() - 1]];
        along = vec![(-0.015, 0.005), (PIECE + 0.015, 0.005)];
    }
    heap.sheet(
        "PathBed",
        [along.len() - 1, across.len() - 1],
        0.08,
        |i, j| {
            let (x, down) = along[i];
            let p = place([x, across[j]]);
            v(p[0], p[1], ground(p) + bed(s, across[j]) - down)
        },
    );
    if s.green && s.grade > Grade::Blockout {
        for (at, blades) in weeds(&mut dice, &stones, s) {
            let p = place(at);
            heap.weed(&mut dice, v(p[0], p[1], ground(p) + 0.01), blades);
        }
    }
    heap
}
/// Corners between stones where something grows: beside the way often, in its
/// middle only where few people walk.
pub(crate) fn weeds(d: &mut Dice, stones: &[Stone], s: &Style) -> Vec<(P2, usize)> {
    let half = 0.5 * s.width;
    let mut list = vec![];
    for stone in stones {
        let p = stone.outline[0];
        let q = middle(&stone.outline);
        let rim = 1. - ((half - p[1].abs()) / 0.55).clamp(0., 1.);
        let much = (0.06 + 0.3 * s.wear) * (0.12 + 0.88 * rim) + 0.45 * rim * rim;
        if d.chance(much) {
            // Out of the stone into the joint.
            let l = (p[0] - q[0]).hypot(p[1] - q[1]).max(1e-6);
            let at = [0, 1].map(|k| p[k] + (p[k] - q[k]) / l * 0.012);
            list.push((at, 4 + d.rand(0., 5.) as usize));
        }
    }
    list
}

/// One stone of the kerb along +X with its middle at the origin.
pub(crate) fn kerb(seed: u32, long: f64, wear: f64, grade: Grade) -> Heap {
    let mut d = Dice::new(seed);
    let (a, b) = (0.5 * long, 0.066);
    let j = |d: &mut Dice| d.rand(-0.006, 0.006) * (0.5 + wear);
    let outline = [[-a, -b], [a, -b], [a, b], [-a, b]]
        .map(|[x, y]| [x + j(&mut d).min(0.), y + j(&mut d)])
        .to_vec();
    let mut stone = Stone {
        outline,
        lift: d.rand(-0.008, 0.006) * (0.4 + wear),
        tilt: [d.rand(-0.02, 0.02) * wear, d.rand(-0.09, 0.09) * wear],
        tone: tone(&mut d),
    };
    // The lower end of a stone never hangs in the air.
    stone.outline.iter_mut().for_each(|p| p[0] *= 0.99);
    let edge = Edge {
        corner: 0.014,
        bevel: 0.018,
        dome: 0.,
        deep: 0.16,
    };
    let mut heap = Heap::default();
    let grade = if grade == Grade::Blockout {
        Grade::Standard
    } else {
        grade
    };
    heap.stone(TONES[stone.tone], &stone, 0.11, &edge, grade, &|_| 0.);
    heap
}

/// One board across the way with its bearers, split and nailed.
pub(crate) fn plank(seed: u32, wide: f64, deep: f64, wear: f64, grade: Grade) -> Heap {
    let mut d = Dice::new(seed);
    let mut heap = Heap::default();
    let half = 0.5 * wide * d.rand(0.96, 1.);
    let shift = d.rand(-0.04, 0.04) * (0.4 + wear);
    let turn = d.rand(-0.02, 0.02) * (0.3 + wear);
    let thick = 0.045;
    let tilt = d.rand(-0.012, 0.012) * (0.3 + wear);
    let top = d.rand(0.024, 0.032);
    // Boards bend up at their ends and are not cut square.
    let bow = d.rand(0., 0.008) * (0.4 + wear);
    let skew = [d.rand(-0.012, 0.012), d.rand(-0.012, 0.012)];
    let far = grade < Grade::Standard;
    let n: usize = if far { 1 } else { 4 };
    let name = if d.chance(0.35 + 0.3 * wear) {
        "PathBoardGrey"
    } else {
        "PathBoard"
    };
    let ring = |k: usize| -> Vec<Vec3> {
        let t = 2. * k as f64 / n as f64 - 1.;
        let h = 0.5 * deep;
        // Seen from the end of the board.
        let section: &[P2] = if far {
            &[[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]]
        } else {
            &[
                [-1., -1.],
                [1., -1.],
                [1., 0.7],
                [0.93, 1.],
                [-0.93, 1.],
                [-1., 0.7],
            ]
        };
        let list = section.iter().map(|[x, z]| {
            let x = x * h;
            let y = t * half + shift + t.abs() * skew[usize::from(t > 0.)] * x / h;
            let low = if *z < 0. {
                thick
            } else {
                (1. - z) * 0.5 * thick
            };
            v(x - turn * y, y, top - low + bow * t * t + tilt * x / h)
        });
        list.collect()
    };
    let (points, faces) = heap.part(name);
    let rings: Vec<Vec<Vec3>> = (0..=n).map(ring).collect();
    let m = rings[0].len() as u32;
    points.extend(rings.into_iter().flatten());
    // The rings run along +Y, their sections turn clockwise seen from there.
    for k in 0..n as u32 {
        for i in 0..m {
            let j = (i + 1) % m;
            quad(faces, k * m + i, k * m + i + m, k * m + j + m, k * m + j);
        }
    }
    let last = n as u32 * m;
    for i in 1..m - 1 {
        faces.push([0, i, i + 1]);
        faces.push([last, last + i + 1, last + i]);
    }
    for side in [-0.34, 0.34] {
        let y = side * wide;
        let at = |i: usize, j: usize| {
            v(
                (i as f64 - 0.5) * (deep + 0.09),
                y + (j as f64 - 0.5) * 0.09,
                top - 0.043,
            )
        };
        heap.sheet("PathBearer", [1, 1], 0.12, at);
        if grade < Grade::Hero {
            continue;
        }
        for x in [-0.27, 0.27] {
            let (x, y) = (x * deep + d.rand(-0.01, 0.01), y + d.rand(-0.015, 0.015));
            heap.nail([x, y], top + 0.0025 + tilt * x / (0.5 * deep));
        }
    }
    heap
}
impl Heap {
    /// The flat head of a nail.
    fn nail(&mut self, [x, y]: P2, top: f64) {
        let (points, faces) = self.part("PathNail");
        let first = points.len() as u32;
        let n = 6;
        for z in [top - 0.012, top] {
            points.extend(
                (0..n).map(|i| v(x, y, z) + radial(0.007, f64::from(i) / f64::from(n) * TAU, 0.)),
            );
        }
        for i in 0..n {
            let j = (i + 1) % n;
            quad(faces, first + i, first + j, first + j + n, first + i + n);
        }
        for i in 1..n - 1 {
            faces.push([first, first + i + 1, first + i]);
            faces.push([first + n, first + n + i, first + n + i + 1]);
        }
    }
}

/// Loose pebbles on about a square metre.
pub(crate) fn pebbles(seed: u32, count: usize, grade: Grade) -> Heap {
    let mut d = Dice::new(seed);
    let mut heap = Heap::default();
    for i in 0..count {
        let r = if i < count / 8 {
            d.rand(0.018, 0.034)
        } else {
            d.rand(0.007, 0.017)
        };
        // More of them close to the middle, so that no patch has a border.
        let at = radial(0.62 * d.rand(0., 1.).sqrt(), d.rand(0., TAU), 0.);
        let turn = d.rand(0., TAU);
        let n: u32 = if grade == Grade::Hero { 6 } else { 5 };
        let size = [
            r * d.rand(1., 1.4),
            r * d.rand(0.75, 1.),
            r * d.rand(0.45, 0.8),
        ];
        let (points, faces) = heap.part(TONES[tone(&mut d)]);
        let first = points.len() as u32;
        for (f, z) in [(1., -0.1), (0.72, 0.75)] {
            for k in 0..n {
                let (s, c) = libm::sincos(f64::from(k) / f64::from(n) * TAU + f);
                let w = f * d.rand(0.85, 1.1);
                let p = at
                    + radial(size[0] * c * w, turn, 0.)
                    + radial(size[1] * s * w, turn + TAU / 4., 0.);
                points.push(v(p.x, p.y, size[2] * z));
            }
        }
        points.extend([v(at.x, at.y, -0.6 * size[2]), v(at.x, at.y, size[2])]);
        let (low, high) = (first + 2 * n, first + 2 * n + 1);
        for k in 0..n {
            let j = (k + 1) % n;
            quad(faces, first + k, first + j, first + j + n, first + k + n);
            faces.push([low, first + j, first + k]);
            faces.push([high, first + k + n, first + j + n]);
        }
    }
    heap
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn style(wear: f64) -> Style {
        Style {
            width: 3.,
            wear,
            ruts: 0.5,
            grade: Grade::Hero,
            green: true,
        }
    }
    /// Whether a line along an edge of `a` keeps the convex outlines apart.
    fn apart(a: &[P2], b: &[P2]) -> bool {
        (0..a.len()).any(|i| {
            let (p, q) = (a[i], a[(i + 1) % a.len()]);
            let side = |r: &P2| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
            b.iter().all(|r| side(r) <= 1e-9)
        })
    }

    #[test]
    fn stones_lie_beside_each_other() {
        for (seed, wear) in [(1, 0.), (2, 0.4), (3, 1.)] {
            for set in [cobbles(seed, &style(wear)), flags(seed, 7., &style(wear))] {
                assert!(set.len() > 8);
                for (i, a) in set.iter().enumerate() {
                    assert!(area(&a.outline) > 0.);
                    for b in &set[..i] {
                        let (a, b) = (&a.outline, &b.outline);
                        assert!(apart(a, b) || apart(b, a), "{a:?} {b:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn faces_of_a_stone_look_outward() {
        for grade in [Grade::Hero, Grade::Standard, Grade::Blockout, Grade::Far] {
            let style = Style {
                grade,
                ..style(0.7)
            };
            let models = [
                piece(5, &style, 0.16, 0.08),
                kerb(5, 1., 0.7, grade),
                plank(5, 1.4, 0.18, 0.7, grade),
                pebbles(5, 6, grade),
            ];
            for heap in &models {
                for s in heap.shells().iter().filter(|s| s.name != "PathWeed") {
                    let mut edges = HashMap::new();
                    for f in s.faces {
                        for k in 0..3 {
                            *edges.entry((f[k], f[(k + 1) % 3])).or_insert(0) += 1;
                        }
                    }
                    // Two faces run along an edge in opposite directions.
                    assert!(edges.values().all(|n| *n == 1), "{}", s.name);
                    let open = edges.keys().filter(|e| !edges.contains_key(&(e.1, e.0)));
                    let height = |i: u32| s.points[i as usize].z;
                    assert!(open.into_iter().all(|e| height(e.0) < 0.02), "{}", s.name);
                }
            }
        }
    }
}
