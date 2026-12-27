//! `gate=` on a room: a low way down into the ground in place of a house. The
//! room is as narrow as its stairs, which begin behind a sill at the front.
//! Everything here is drawn around that shaft: X across, Y down the stairs.
use super::super::furnish::{Door, Floor};
use super::house::{Shelf, Spot};
use super::masonry::{Rubble, left, outwards};
use super::rooms::{Plan, Room, STOREY};
use super::*;

/// What stands over the stairs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Gate {
    /// Low walls between two piers, open to the sky.
    Steps,
    /// A barrel vault behind an arch.
    Vault,
    /// The same after centuries: the arch stands alone.
    Arch,
    /// A small house of ashlar with a roof of stone.
    Tomb,
    /// Upright stones with great slabs on top.
    Barrow,
}
pub(super) const GATES: [(&str, Gate); 5] = [
    ("steps", Gate::Steps),
    ("vault", Gate::Vault),
    ("arch", Gate::Arch),
    ("tomb", Gate::Tomb),
    ("barrow", Gate::Barrow),
];
/// Earth between the roof of the room below and the floor of a house above.
pub(super) const EARTH: f64 = 0.6;
/// Width of the stairs, of the shaft around them and of the sill before them.
pub(super) const WAY: f64 = 2.2;
pub(super) const WIDE: f64 = 2.4;
pub(super) const SILL: f64 = 0.8;
/// From here on a wall is as thick as this.
pub(super) const THICK: f64 = 0.5;
/// Steps no higher than a person likes to climb, and rather steep.
const RISE: f64 = 0.19;
const TREAD: f64 = 0.26;
/// How deep the joints between the stones are.
const JOINT: f64 = 0.05;
/// Old stone with moss, for the styles that have none of their own.
const OLD: &str = "mat ThGateStone 8d8776 detail=hewn age=.4 moss=5f7030,.45
mat ThGateDark 7a7565 detail=hewn age=.45 moss=56682c,.6
mat ThGatePale a19a87 detail=hewn age=.35 moss=6b7a3c,.35
mat ThGateCore 57534a detail=hewn age=.4";

impl Gate {
    pub fn parse(w: &mut Words<'_>) -> Result<Option<Self>> {
        let Some(name) = w.pop("gate") else {
            return Ok(None);
        };
        let found = GATES.iter().find(|g| g.0 == name);
        found.map(|g| Some(g.1)).ok_or_else(|| {
            error(format!("use gate={}", GATES.map(|g| g.0).join(", "))).detail("option", "gate")
        })
    }
    /// The doorway as a game and a path find it.
    pub fn hole(self, mid: f64) -> Hole {
        let (width, top) = match self {
            Self::Tomb => (1.7, 2.55),
            _ => (2., 2.3),
        };
        Hole::new("flat", mid, width, 0., top)
    }
}
/// Number of steps over a rise, and the depth of one.
pub(super) fn steps(rise: f64) -> (usize, f64) {
    ((rise / RISE).ceil() as usize, TREAD)
}
/// Depth of the room for stairs down to a room of this height.
pub(super) fn depth(height: f64) -> f64 {
    let rise = height + STOREY + EARTH;
    let (n, tread) = steps(rise);
    let long = n as f64 * tread;
    let hidden = ((height - 2.1) / rise * long - tread).max(0.);
    ((SILL + long - hidden) * 10.).ceil() / 10.
}
/// Length of the whole flight.
pub(super) fn run(height: f64) -> f64 {
    let (n, tread) = steps(height + STOREY + EARTH);
    n as f64 * tread
}

/// Buildings and walls of a script that lie in ruins: middle and reach.
pub(in crate::script::catalog) fn ruins(raw: &str) -> Vec<([f64; 2], f64)> {
    let mut unit = Unit::default();
    let mut all = vec![];
    for (cmd, tail) in raw.lines().map(head) {
        if cmd == "unit" {
            unit = Unit::parse(tail).unwrap_or(unit);
        }
        if !matches!(cmd, "building" | "tower" | "barrier" | "hall") {
            continue;
        }
        let words = || tail.split_ascii_whitespace();
        let ruin = words().find_map(|w| w.strip_prefix("ruin="));
        if ruin
            .and_then(|v| v.parse().ok())
            .is_none_or(|v: f64| v < 0.1)
        {
            continue;
        }
        let place = |s: &str| -> Option<[f64; 2]> {
            let mut v = s.split(',').map(|v| unit.len(v).ok());
            Some([v.next()??, v.next()??])
        };
        let points: Vec<_> = if cmd == "barrier" {
            words()
                .filter(|w| !w.contains('='))
                .filter_map(place)
                .collect()
        } else {
            let at = words().find_map(|w| w.strip_prefix("at="));
            vec![at.and_then(place).unwrap_or([0.; 2])]
        };
        let end = |k: usize, f: fn(f64, f64) -> f64| points.iter().map(|p| p[k]).reduce(f);
        if let (Some(a), Some(b), Some(c), Some(d)) = (
            end(0, f64::min),
            end(0, f64::max),
            end(1, f64::min),
            end(1, f64::max),
        ) {
            let mid = [0.5 * (a + b), 0.5 * (c + d)];
            // The size of a building is not known here.
            let more = if cmd == "barrier" { 0. } else { 12. };
            all.push((mid, 0.5 * libm::hypot(b - a, d - c) + more));
        }
    }
    all
}

/// The materials of a gate: its stones, the mortar behind and the trim.
struct Stones {
    all: [String; 4],
    core: String,
    trim: String,
}
impl Stones {
    fn list(&self) -> [&str; 4] {
        self.all.each_ref().map(String::as_str)
    }
}
/// The upper half of a ring of stones around X = 0: inner and outer radius.
struct Barrel {
    spring: f64,
    r: [f64; 2],
    n: usize,
}
impl Barrel {
    fn at(&self, r: f64, t: f64) -> [f64; 2] {
        let (s, c) = libm::sincos(std::f64::consts::PI * (1. - t));
        [r * c, self.spring + r * s]
    }
    /// A stone from `t[0]` to `t[1]` of the arch, with worn edges.
    fn stone(&self, mat: &str, t: [f64; 2], y: [f64; 2], out: f64, edge: f64) -> String {
        let [a, b] = [self.r[0], self.r[1] + out];
        let corners = [
            self.at(a, t[0]),
            self.at(b, t[0]),
            self.at(b, 0.5 * (t[0] + t[1])),
            self.at(b, t[1]),
            self.at(a, t[1]),
        ];
        let mid =
            [0, 1].map(|k| 0.25 * (corners[0][k] + corners[1][k] + corners[3][k] + corners[4][k]));
        let ring = |y: f64, e: f64| -> Vec<[f64; 3]> {
            corners
                .iter()
                .map(|p| {
                    let v = [p[0] - mid[0], p[1] - mid[1]];
                    let k = 1. - e / libm::hypot(v[0], v[1]).max(0.1);
                    [mid[0] + k * v[0], y, mid[1] + k * v[1]]
                })
                .collect()
        };
        loft(
            mat,
            &[
                ring(y[0], edge),
                ring(y[0] + edge, 0.),
                ring(y[1] - edge, 0.),
                ring(y[1], edge),
            ],
        )
    }
    /// A smooth shell just below the faces of the stones, in convex pieces.
    fn shell(&self, mat: &str, y: [f64; 2], t: [f64; 2]) -> String {
        let r = [self.r[0] + 0.03, self.r[1] - 0.05];
        let n = 8;
        let at = |k: usize| t[0] + (t[1] - t[0]) * k as f64 / n as f64;
        (0..n)
            .map(|k| {
                let [p, q] = [at(k), at(k + 1)];
                let ring = [
                    self.at(r[0], p),
                    self.at(r[1], p),
                    self.at(r[1], q),
                    self.at(r[0], q),
                ];
                plate(mat, &ring, y)
            })
            .collect()
    }
    /// Planes that keep the stones of an end wall below the arch.
    fn planes(&self, x: f64, r: f64) -> Vec<[f64; 3]> {
        (0..9)
            .map(|k| {
                let (s, c) = libm::sincos(std::f64::consts::PI * f64::from(k) / 8.);
                [-c, -s, r + c * x + s * self.spring]
            })
            .collect()
    }
}

/// Parts of a gate with a place each. Solid ones stop a person.
#[derive(Default)]
struct Parts(Vec<(&'static str, bool, String, [f64; 3], f64)>);
impl Parts {
    fn put(&mut self, name: &'static str, solid: bool, body: String, at: [f64; 3], yaw: f64) {
        if !body.is_empty() {
            self.0.push((name, solid, body, at, yaw));
        }
    }
}

impl Kit<'_> {
    /// A free wall seen from outside, X from 0 to `l`, with stones on both
    /// faces: the outer one from the ground, the inner one from `low`.
    fn dry_wall(&mut self, m: &Stones, l: f64, h: f64, low: f64, inner: [f64; 2]) -> [String; 2] {
        let core = block(&m.core, [0., JOINT, low], [l, THICK - JOINT, h - 0.03]);
        if self.q == Quality::Blockout {
            return [core, String::new()];
        }
        let list = m.list();
        let c = Rubble {
            mats: &list,
            row: 0.27,
            long: 0.52,
            relief: JOINT,
        };
        let mut s = self.rubble(&c, l, [-0.35, h], None, &[]);
        let [a, b] = inner;
        let back = self.rubble(&c, b - a, [low, h], None, &[]);
        s += &outwards(&back, l, l - b, THICK);
        [core, s]
    }
    /// Flat stones along the top of a wall, some of them out of place.
    fn capped(&mut self, m: &Stones, l: f64, z: f64, gone: &[usize]) -> String {
        let n = (l / 0.85).round().max(1.) as usize;
        let step = l / n as f64;
        let mut s = String::new();
        for k in 0..n {
            let a = step * k as f64 + 0.012;
            let b = a + step - 0.024;
            let [tip, side, tall] = [0.035, 0.03, 0.03].map(|v| self.rng.between(-v, v));
            if gone.contains(&k) {
                continue;
            }
            let pick = (self.rng.unit() * 4.) as usize % 4;
            let (y0, y1) = (-0.07 + side, THICK + 0.07 + side);
            let ring = |x: f64, e: f64| {
                let z = z + tip * (x - a) / step - 0.02;
                let top = z + 0.15 + tall;
                vec![
                    [x, y0 + e, z],
                    [x, y1 - e, z],
                    [x, y1 - e, top - 0.05],
                    [x, y1 - 0.07 - e, top - e],
                    [x, y0 + 0.07 + e, top - e],
                    [x, y0 + e, top - 0.05],
                ]
            };
            let c = 0.02;
            s += &loft(
                &m.all[pick],
                &[ring(a, c), ring(a + c, 0.), ring(b - c, 0.), ring(b, c)],
            );
        }
        s
    }
    /// A square pier of worn blocks with a cap, around X = 0 and Y = 0.
    fn pier(&mut self, m: &Stones, wide: f64, h: f64) -> String {
        let n = (h / 0.36).round().max(1.) as usize;
        let tall = h / n as f64;
        let mut s = String::new();
        for k in 0..n {
            let e = self.rng.between(0., 0.03);
            let half = 0.5 * wide - e;
            let low = if k == 0 { -0.4 } else { tall * k as f64 };
            let high = tall * (k + 1) as f64 - 0.012;
            let mat = &m.all[(self.rng.unit() * 4.) as usize % 4];
            s += &worn(mat, [half, half], [low, high], 0.025);
        }
        s += &worn(&m.trim, [0.5 * wide + 0.07; 2], [h - 0.01, h + 0.13], 0.03);
        s + &worn(&m.trim, [0.5 * wide - 0.03; 2], [h + 0.12, h + 0.24], 0.05)
    }
    /// Stones that fell long ago, around the middle and half in the ground.
    fn fallen(&mut self, m: &Stones, n: usize, reach: [f64; 2]) -> String {
        let mut s = String::new();
        for _ in 0..n {
            let at = reach.map(|r| self.rng.between(-r, r));
            let [a, b] = [(0.14, 0.3), (0.12, 0.22)].map(|(p, q)| self.rng.between(p, q));
            let turn = self.rng.between(0., 180.);
            let lean = self.rng.between(-0.35, 0.35);
            let mat = &m.all[(self.rng.unit() * 4.) as usize % 4];
            let (sin, cos) = libm::sincos(turn.to_radians());
            let ring = |z: f64, e: f64| {
                [[-a, -b], [a, -b], [a, b], [-a, b]]
                    .map(|[x, y]| {
                        let [x, y] = [x - e * x.signum(), y - e * y.signum()];
                        [
                            at[0] + cos * x - sin * y,
                            at[1] + sin * x + cos * y,
                            z + lean * x,
                        ]
                    })
                    .to_vec()
            };
            let high = self.rng.between(0.1, 0.24);
            s += &loft(
                mat,
                &[ring(-0.18, 0.), ring(high - 0.04, 0.), ring(high, 0.04)],
            );
        }
        s
    }
    /// Rings of stones from `y[0]` to `y[1]`. `keep` leaves some of them out.
    fn barrel(
        &mut self,
        m: &Stones,
        b: &Barrel,
        y: [f64; 2],
        keep: impl Fn(usize, usize) -> bool,
    ) -> String {
        let rows = ((y[1] - y[0]) / 0.46).round().max(1.) as usize;
        let step = (y[1] - y[0]) / rows as f64;
        let mut s = String::new();
        for i in 0..rows {
            // The joints of one ring lie beside those of the next.
            let shift = if i % 2 == 0 { 0. } else { 0.5 };
            let n = b.n + i % 2;
            for k in 0..n {
                let out = self.rng.between(0., 0.05);
                let mat = &m.all[(self.rng.unit() * 4.) as usize % 4];
                let t = [k as f64 - shift, k as f64 + 1. - shift];
                let t = t.map(|t| (t / b.n as f64).clamp(0., 1.));
                if t[1] - t[0] < 0.01 || !keep(i, k) {
                    continue;
                }
                let gap = 0.004;
                let from = y[0] + step * i as f64;
                s += &b.stone(
                    mat,
                    [t[0] + gap, t[1] - gap],
                    [from + 0.008, from + step - 0.008],
                    out,
                    0.02,
                );
            }
        }
        s
    }
}
/// A block around X = 0 and Y = 0 with blunt edges.
fn worn(mat: &str, half: [f64; 2], z: [f64; 2], e: f64) -> String {
    let ring = |z: f64, e: f64| {
        let [a, b] = half.map(|v| v - e);
        let c = 0.6 * e.max(0.01) + 0.01;
        vec![
            [-a + c, -b, z],
            [a - c, -b, z],
            [a, -b + c, z],
            [a, b - c, z],
            [a - c, b, z],
            [-a + c, b, z],
            [-a, b - c, z],
            [-a, -b + c, z],
        ]
    };
    loft(
        mat,
        &[
            ring(z[0], e),
            ring(z[0] + e, 0.),
            ring(z[1] - e, 0.),
            ring(z[1], e),
        ],
    )
}
fn slid(text: &str, by: [f64; 3]) -> String {
    super::outdoors::moved(text, by)
}

impl Kit<'_> {
    fn gate_parts(&mut self, gate: Gate, m: &Stones, d: f64) -> Parts {
        let mut p = Parts::default();
        let out = 0.5 * WIDE + THICK;
        let half = 0.5 * d;
        // The walls run over the whole outside.
        let (near, far) = (-half - THICK, half + THICK);
        let low = -STOREY - 0.5 * EARTH;
        let fine = self.q != Quality::Blockout;
        let barrel = Barrel {
            spring: 1.3,
            r: [0.5 * WIDE - 0.04, out - 0.06],
            n: 9,
        };
        // Side walls, then the wall behind the stairs.
        let sides =
            |s: &mut Self, p: &mut Parts, from: f64, h: f64, gone: [&[usize]; 2], cope: bool| {
                let l = far - from;
                for (k, x) in [-out, out].into_iter().enumerate() {
                    // The left one starts at its far end.
                    let inner = [[THICK, l], [0., l - THICK]][k];
                    let [core, trim] = s.dry_wall(m, l, h, low, inner);
                    let (at, yaw) = if k == 0 {
                        ([x, far, 0.], 270.)
                    } else {
                        ([x, from, 0.], 90.)
                    };
                    p.put("Wall", true, core, at, yaw);
                    let mut trim = trim;
                    if cope && fine {
                        trim += &s.capped(m, l, h, gone[k]);
                    }
                    p.put("Stones", false, trim, at, yaw);
                }
            };
        let back = |s: &mut Self, p: &mut Parts, h: f64, cope: bool| {
            let l = 2. * out;
            let [core, trim] = s.dry_wall(m, l, h, low, [THICK, l - THICK]);
            let trim = if cope && fine {
                trim + &s.capped(m, l, h, &[])
            } else {
                trim
            };
            p.put("Wall", true, core, [out, far, 0.], 180.);
            p.put("Stones", false, trim, [out, far, 0.], 180.);
        };
        match gate {
            Gate::Steps => {
                sides(self, &mut p, near + 0.3, 0.8, [&[1], &[4]], true);
                back(self, &mut p, 0.8, true);
                let body = self.pier(m, 0.66, 1.2);
                for x in [-out + 0.24, out - 0.24] {
                    p.put("Pier", true, body.clone(), [x, near + 0.3, 0.], 0.);
                }
                if fine {
                    let body = self.fallen(m, 4, [0.35, 0.9]);
                    p.put("Fallen", false, body, [-out - 0.75, 0.2 * d, 0.], 0.);
                }
            }
            Gate::Vault | Gate::Arch => {
                let old = gate == Gate::Arch;
                let h = barrel.spring + 0.02;
                sides(self, &mut p, near, h, [&[], &[]], false);
                self.end_wall(m, &barrel, out, [low, far], &mut p);
                // The first ring stands alone where the next ones fell.
                let ring = near + 0.48;
                let from = if old { near + 1.9 } else { near + 0.3 };
                let solid = barrel.shell(&m.core, [from + 0.1, far - 0.02], [0., 1.]);
                p.put("Shell", true, solid, [0.; 3], 0.);
                if fine {
                    let rows = ((far - from) / 0.46).round().max(1.) as usize;
                    // What is left of the broken edge.
                    let body = self.barrel(m, &barrel, [from, far], |i, k| {
                        !old || i > 1
                            || i + 1 >= rows
                            || if i == 0 { k < 3 } else { !(4..=6).contains(&k) }
                    });
                    p.put("Vault", false, body, [0.; 3], 0.);
                }
                if old {
                    let solid = barrel.shell(&m.core, [near + 0.03, ring - 0.03], [0., 1.]);
                    p.put("Shell", true, solid, [0.; 3], 0.);
                }
                self.front_arch(m, &barrel, [near, ring], old, &mut p);
                if old && fine {
                    let body = self.fallen(m, 6, [0.45, 0.8]);
                    p.put("Fallen", false, body, [out + 0.7, near + 1.7, 0.], 0.);
                    let body = self.fallen(m, 4, [0.35, 0.5]);
                    p.put("Fallen", false, body, [-out - 0.6, near + 1.1, 0.], 0.);
                }
            }
            Gate::Tomb => self.tomb(m, out, [near, far, low], &mut p),
            Gate::Barrow => self.barrow(m, out, [near, far, low], &mut p),
        }
        p
    }

    /// The wall that closes a vault behind the stairs.
    fn end_wall(&mut self, m: &Stones, b: &Barrel, out: f64, [low, far]: [f64; 2], p: &mut Parts) {
        let r = b.r[0] + 0.1;
        let mut ring = vec![[-r, low]];
        ring.extend((0..=8).map(|k| b.at(r, f64::from(k) / 8.)));
        ring.push([r, low]);
        let core = plate(&m.core, &ring, [far - THICK + JOINT, far - JOINT]);
        p.put("Back", true, core, [0.; 3], 0.);
        if self.q == Quality::Blockout {
            return;
        }
        let list = m.list();
        let c = Rubble {
            mats: &list,
            row: 0.27,
            long: 0.52,
            relief: JOINT,
        };
        let top = b.spring + b.r[1];
        let edges = b.planes(out, b.r[1] - 0.02);
        let body = self.rubble(&c, 2. * out, [-0.35, top], None, &edges);
        p.put("BackStones", false, body, [out, far, 0.], 180.);
        let l = 2. * b.r[0];
        let edges = b.planes(0.5 * l, b.r[0] + 0.01);
        let body = self.rubble(&c, l, [low, b.spring + b.r[0]], None, &edges);
        p.put("BackStones", false, body, [-0.5 * l, far - THICK, 0.], 0.);
    }

    /// The arch in front: great stones on two piers, with a gable of stones
    /// above it as long as the vault is whole.
    fn front_arch(&mut self, m: &Stones, b: &Barrel, y: [f64; 2], old: bool, p: &mut Parts) {
        if self.q == Quality::Blockout {
            return;
        }
        let great = Barrel {
            spring: b.spring,
            r: [b.r[0] - 0.05, b.r[1] + 0.1],
            n: 9,
        };
        let n = great.n;
        let mut s = String::new();
        for k in 0..n {
            let t = [k, k + 1].map(|k| k as f64 / n as f64);
            let key = k == n / 2;
            let out = if key {
                0.12
            } else {
                self.rng.between(0., 0.05)
            };
            let ahead = if key {
                0.07
            } else {
                self.rng.between(0., 0.03)
            };
            let mat = if key {
                &m.trim
            } else {
                &m.all[(self.rng.unit() * 4.) as usize % 4]
            };
            let y = [y[0] - 0.06 - ahead, y[1]];
            s += &great.stone(mat, [t[0] + 0.004, t[1] - 0.004], y, out, 0.03);
        }
        // Piers of long and short stones below its ends.
        for side in [-1., 1.] {
            let rows = 4;
            let tall = great.spring / f64::from(rows);
            for k in 0..rows {
                let long = if k % 2 == 0 { 0.09 } else { 0.03 };
                let half = 0.5 * (great.r[1] - great.r[0]);
                let mat = &m.all[(self.rng.unit() * 4.) as usize % 4];
                let low = if k == 0 { -0.35 } else { tall * f64::from(k) };
                let z = [low, tall * f64::from(k + 1) - 0.01];
                let body = worn(
                    mat,
                    [half + 0.5 * long, 0.5 * (y[1] - y[0]) + 0.05],
                    z,
                    0.025,
                );
                let x = side * (great.r[0] + half + 0.5 * long);
                s += &slid(&body, [x, 0.5 * (y[0] + y[1]) - 0.03, 0.]);
            }
        }
        if !old {
            // Flat stones lie on the back of the arch, in steps to its crown.
            let top = great.spring + great.r[1];
            s += &slid(
                &worn(&m.trim, [0.42, 0.3], [top + 0.04, top + 0.2], 0.03),
                [0., 0.5 * (y[0] + y[1]), 0.],
            );
        }
        p.put("Arch", false, s, [0.; 3], 0.);
    }

    /// Ashlar on a plinth, piers at the corners, a cornice and a roof of slabs.
    fn tomb(&mut self, m: &Stones, out: f64, [near, far, low]: [f64; 3], p: &mut Parts) {
        const HIGH: f64 = 3.;
        const PITCH: f64 = 0.52;
        let fine = self.q != Quality::Blockout;
        let (l, w) = (far - near, 2. * out);
        let door = Hole::new("round", out, 1.7, 0., 2.56);
        let c = Courses {
            height: 0.42,
            length: 0.95,
            relief: JOINT,
            bevel: 0.022,
            rough: 0.6,
        };
        let list = m.list();
        let foot = |l: f64, hole: Option<Hole>| {
            let gap = hole.map(|o| [o.mid - o.half - 0.24, o.mid + o.half + 0.24]);
            let mut body = String::new();
            for [a, b] in left([0., l], gap.into_iter()) {
                let ring = |x: f64| {
                    vec![
                        [x, -0.12, -0.35],
                        [x, 0.1, -0.35],
                        [x, 0.1, 0.4],
                        [x, -0.02, 0.4],
                        [x, -0.12, 0.3],
                    ]
                };
                body += &loft(&m.trim, &[ring(a), ring(b)]);
                let n = ((b - a) / 1.1).round().max(1.) as usize;
                // Joints of the plinth.
                for k in 1..n {
                    let x = a + (b - a) * k as f64 / n as f64;
                    body += &block(&m.core, [x - 0.008, -0.124, -0.3], [x + 0.008, -0.05, 0.3]);
                }
            }
            body
        };
        for (at, yaw, long, hole) in [
            ([-out, near, 0.], 0., w, Some(door)),
            ([out, near, 0.], 90., l, None),
            ([out, far, 0.], 180., w, None),
            ([-out, far, 0.], 270., l, None),
        ] {
            let end = hole.is_some() || yaw == 180.;
            // The long walls lie between the short ones.
            let core = if let Some(o) = hole {
                let mut s = block(&m.core, [0., JOINT, 0.], [o.mid - o.half, THICK, HIGH]);
                s += &block(&m.core, [o.mid + o.half, JOINT, 0.], [long, THICK, HIGH]);
                // Every part is one box for collisions. A single one over the
                // whole arch would hang at the height of its springs.
                let n = self.q.pick(6, 10, 16);
                let k = n / 3;
                let ring = |[x, z]: &[f64; 2]| {
                    let y = [JOINT, THICK];
                    vec![
                        [*x, y[0], *z],
                        [*x, y[1], *z],
                        [*x, y[1], HIGH],
                        [*x, y[0], HIGH],
                    ]
                };
                let rings: Vec<_> = o.curve(n, 0.).iter().map(ring).collect();
                for part in [&rings[..=k], &rings[k..=n - k], &rings[n - k..]] {
                    s += &loft(&m.core, part);
                }
                s += &block(&m.core, [0., JOINT, low], [long, THICK, 0.]);
                s
            } else if end {
                block(&m.core, [0., JOINT, low], [long, THICK, HIGH])
            } else {
                block(&m.core, [THICK, JOINT, low], [long - THICK, THICK, HIGH])
            };
            p.put(if end { "Front" } else { "Side" }, true, core, at, yaw);
            if !fine {
                continue;
            }
            let rim = 0.24;
            let mut s = self.courses(&list, long, [0.3, HIGH], hole.map(|o| (o, 0.7 * rim)), &c);
            s += &foot(long, hole);
            if let Some(o) = hole {
                s += &self.voussoirs(&m.trim, o, -0.01, rim, [-0.09, THICK + 0.03]);
                let top = o.top();
                let key = |z: f64, a: f64| {
                    vec![
                        [o.mid - a, -0.15, z],
                        [o.mid + a, -0.15, z],
                        [o.mid + a, 0.1, z],
                        [o.mid - a, 0.1, z],
                    ]
                };
                s += &loft(&m.trim, &[key(top - 0.03, 0.09), key(top + 0.34, 0.15)]);
            }
            // The inner face shows the same stones down to the first steps.
            let inner = [THICK, long - THICK];
            let run = inner[1] - inner[0];
            let cut = hole.map(|o| {
                (
                    Hole {
                        mid: 0.5 * run,
                        ..o
                    },
                    0.05,
                )
            });
            let floor = if hole.is_some() { 0. } else { low };
            let body = self.courses(&list, run, [floor, HIGH], cut, &c);
            s += &outwards(&body, long, inner[0], THICK);
            p.put(
                if end { "FrontTrim" } else { "SideTrim" },
                false,
                s,
                at,
                yaw,
            );
        }
        // Piers clasp the corners.
        if fine {
            for x in [-out, out] {
                for y in [near, far] {
                    let mut s = String::new();
                    let c = 0.17;
                    let foot = [
                        [-0.4, 0.42, 0.06],
                        [0.42, HIGH - 0.2, 0.],
                        [HIGH - 0.2, HIGH, 0.04],
                    ];
                    for [a, b, more] in foot {
                        s += &worn(&m.trim, [c + more; 2], [a, b], 0.02);
                    }
                    let at = [x - x.signum() * 0.1, y - y.signum() * 0.1, 0.];
                    p.put("Corner", false, s, at, 0.);
                }
            }
        }
        // A cornice all around in two steps, then the ceiling.
        let ledge = |a: f64, z: [f64; 2]| {
            block(
                &m.trim,
                [-out - a, near - a, z[0]],
                [out + a, far + a, z[1]],
            )
        };
        let top = HIGH + 0.34;
        let mut s = ledge(0.05, [HIGH, HIGH + 0.18]);
        s += &ledge(0.17, [HIGH + 0.18, top]);
        p.put("Cornice", true, s, [0.; 3], 0.);
        // Gables with a frame, and slabs that overlap like tiles.
        let peak = top + PITCH * out;
        let gable = [[-out, top - 0.01], [out, top - 0.01], [0., peak]];
        let mut s = plate(&m.all[0], &gable, [near + 0.05, far - 0.05]);
        let rows = if fine { 3 } else { 1 };
        let cols = if fine {
            ((l + 0.4) / 1.2).round() as usize
        } else {
            1
        };
        let reach = out + 0.26;
        for side in [-1., 1.] {
            for i in 0..rows {
                for k in 0..cols {
                    let a = [i, i + 1].map(|i| reach * f64::from(i) / f64::from(rows));
                    // The upper slab covers the edge of the lower one.
                    let lap = if i + 1 < rows { 0.12 } else { 0. };
                    let y = [k, k + 1].map(|k| near - 0.24 + (l + 0.48) * k as f64 / cols as f64);
                    let lift = 0.05 * f64::from(rows - 1 - i) + self.rng.between(0., 0.015);
                    let z = |x: f64| top + PITCH * (out - x) + lift;
                    let [u, v] = [a[0].max(0.001), a[1] + lap];
                    let mat = &m.all[(self.rng.unit() * 4.) as usize % 4];
                    let ring = |y: f64, e: f64| {
                        vec![
                            [side * u, y, z(u)],
                            [side * (v - e), y, z(v)],
                            [side * (v - e), y, z(v) + 0.13 - e],
                            [side * u, y, z(u) + 0.13 - e],
                        ]
                    };
                    let g = 0.012;
                    s += &loft(
                        mat,
                        &[
                            ring(y[0] + g, 0.02),
                            ring(y[0] + g + 0.02, 0.),
                            ring(y[1] - g - 0.02, 0.),
                            ring(y[1] - g, 0.02),
                        ],
                    );
                }
            }
        }
        // The ridge, and a stone on the gable.
        let r = peak + if fine { 0.2 } else { 0.1 };
        let ridge = [
            [-0.24, r - 0.05],
            [0.24, r - 0.05],
            [0.1, r + 0.1],
            [-0.1, r + 0.1],
        ];
        s += &plate(&m.trim, &ridge, [near - 0.28, far + 0.28]);
        p.put("Roof", true, s, [0.; 3], 0.);
        if fine {
            let mut s = worn(&m.trim, [0.17, 0.17], [r + 0.08, r + 0.28], 0.03);
            let bar = |x: [f64; 2], z: [f64; 2]| {
                block(
                    &m.trim,
                    [x[0], -0.055, r + 0.26 + z[0]],
                    [x[1], 0.055, r + 0.26 + z[1]],
                )
            };
            s += &bar([-0.055, 0.055], [0., 0.66]);
            s += &bar([-0.2, 0.2], [0.34, 0.45]);
            p.put("Finial", false, s, [0., near, 0.], 0.);
        }
    }

    /// Rough slabs: uprights along both sides, great stones across them.
    fn barrow(&mut self, m: &Stones, out: f64, [near, far, low]: [f64; 3], p: &mut Parts) {
        const HIGH: f64 = 2.25;
        let l = far - near;
        let n = (l / 1.35).round().max(2.) as usize;
        let step = l / n as f64;
        // Seen from above: a slab from a to b, `thick` deep.
        let slab = |s: &mut Self, mat: &str, x: [f64; 2], y: [f64; 2], z: [f64; 2], loose: f64| {
            let mut off = [0.; 16];
            off.iter_mut()
                .for_each(|v| *v = s.rng.between(-loose, loose));
            let ring = |z: f64, e: f64, k: usize| {
                let c = 0.09;
                let q = [
                    [x[0] + c, y[0]],
                    [x[1] - c, y[0]],
                    [x[1], y[0] + c],
                    [x[1], y[1] - c],
                    [x[1] - c, y[1]],
                    [x[0] + c, y[1]],
                    [x[0], y[1] - c],
                    [x[0], y[0] + c],
                ];
                let mid = [0.5 * (x[0] + x[1]), 0.5 * (y[0] + y[1])];
                let mut i = 0;
                q.map(|[a, b]| {
                    i += 1;
                    let o = off[(i / 2 * 3 + k) % 16];
                    [
                        a + (mid[0] - a).signum() * (e + o.abs()),
                        b + (mid[1] - b).signum() * (e + 0.5 * o.abs()),
                        z + 0.3 * o,
                    ]
                })
                .to_vec()
            };
            let h = z[1] - z[0];
            let e = 0.16 * h.min(0.6);
            loft(
                mat,
                &[
                    ring(z[0], 0.4 * e, 0),
                    ring(z[0] + e, 0., 1),
                    ring(z[0] + 0.55 * h, 0.01, 2),
                    ring(z[1] - e, 0.02, 3),
                    ring(z[1], e, 4),
                ],
            )
        };
        for side in [0, 1] {
            let mut s = String::new();
            for k in 0..n {
                let y = [near + step * k as f64, near + step * (k + 1) as f64 - 0.03];
                let lean = self.rng.between(0., 0.1);
                let x = if side == 0 {
                    [-out - lean, -0.5 * WIDE + 0.05]
                } else {
                    [0.5 * WIDE - 0.05, out + lean]
                };
                let mat = &m.all[(k + side) % 4];
                s += &slab(self, mat, x, y, [low, HIGH + 0.06], 0.05);
            }
            p.put("Upright", true, s, [0.; 3], 0.);
        }
        let x = [-0.5 * WIDE + 0.02, 0.5 * WIDE - 0.02];
        let body = slab(
            self,
            &m.all[1],
            x,
            [far - THICK - 0.03, far - 0.05],
            [low, HIGH + 0.05],
            0.03,
        );
        p.put("Upright", true, body, [0.; 3], 0.);
        // Fewer stones lie on top than stand below.
        let n = (l / 1.9).round().max(2.) as usize;
        let step = (l + 0.3) / n as f64;
        let mut s = String::new();
        for k in 0..n {
            let y = [
                near - 0.3 + step * k as f64,
                near - 0.3 + step * (k + 1) as f64 + 0.03,
            ];
            let more = self.rng.between(0.05, 0.3);
            let thick = self.rng.between(0.42, 0.6) + if k == 0 { 0.12 } else { 0. };
            let mat = &m.all[(k + 2) % 4];
            s += &slab(
                self,
                mat,
                [-out - more, out + more],
                y,
                [HIGH, HIGH + thick],
                0.09,
            );
        }
        p.put("Capstone", true, s, [0.; 3], 0.);
        if self.q != Quality::Blockout {
            let body = self.fallen(m, 5, [0.4, 1.2]);
            p.put("Fallen", false, body, [out + 0.75, 0.1 * l, 0.], 0.);
        }
    }
}

impl Area {
    /// Whether a place stands among ruins.
    pub(super) fn decayed(&self, at: [f64; 2]) -> bool {
        let near = |(p, r): &([f64; 2], f64)| libm::hypot(p[0] - at[0], p[1] - at[1]) < r + 30.;
        self.decay.iter().any(near)
    }

    /// Draw a room with `gate=`, its shaft and what stands around it.
    pub(super) fn raise_gate(
        &mut self,
        site: &Site,
        plan: &Plan<'_>,
        index: usize,
        shelf: &mut Shelf,
    ) -> Result<()> {
        let r: &Room<'_> = &plan.rooms[index];
        let Some(gate) = r.gate else { return Ok(()) };
        self.enter(r, shelf)?;
        let blank = Site {
            id: String::new(),
            at: Vec3::ZERO,
            yaw: 0.,
        };
        let mut kit = Kit::new(&blank, r.style, self.quality, r.size, r.set)?;
        kit.rng = Rng(seed("gate", 0x51e5));
        let plain = kit.plain();
        // Marble, clay and basalt stay as they are, other stone is old.
        let own = !matches!(r.style.name, "stone" | "castle" | "nordic" | "timber");
        let m = if own || r.own.is_some() {
            Stones {
                all: [&plain.wall, &plain.base, &plain.wall, &plain.trim].map(String::clone),
                core: plain.base.clone(),
                trim: plain.trim.clone(),
            }
        } else {
            self.dress("gate", "ThGate", OLD)?;
            Stones {
                all: ["Stone", "Dark", "Stone", "Pale"].map(|s| format!("ThGate{s}")),
                core: "ThGateCore".into(),
                trim: "ThGatePale".into(),
            }
        };
        let spot = Spot {
            site,
            at: r.at,
            yaw: 0.,
        };
        let prefix = &r.style.prefix[2..];
        let (mut models, mut lines) = (String::new(), String::new());
        // The sill before the stairs, and the edges of the shaft beside them.
        let [w, d, _] = r.size;
        let (half, out) = ([0.5 * w, 0.5 * d], 0.5 * w + THICK);
        let low = -STOREY - 0.5 * EARTH;
        let [near, far] = [-half[1] - THICK, half[1] + THICK];
        let edge = -half[1] + SILL;
        let x = 0.5 * WAY + 0.04;
        let mut body = block(&m.trim, [-out, near - 0.12, low], [out, edge, 0.]);
        for [a, b] in [[-half[0] - JOINT, -x], [x, half[0] + JOINT]] {
            body += &block(&m.core, [a, edge, low], [b, far - THICK, -0.02]);
        }
        let id = shelf.share(&format!("{prefix}Sill"), " colliders=3", &body, &mut models);
        lines += &spot.put(&id, [0.; 2], 0., 0.);
        for (part, solid, body, [x, y, z], yaw) in kit.gate_parts(gate, &m, d).0 {
            let options = if solid {
                format!(" colliders={}", body.lines().count())
            } else {
                String::new()
            };
            let id = shelf.share(&format!("{prefix}Gate{part}"), &options, &body, &mut models);
            lines += &spot.put(&id, [x, y], z, yaw);
        }
        self.emit(&(models + &lines))?;
        let p = site.turn(r.at[0], r.at[1]);
        let floor = Floor {
            at: site.at + Vec3::new(p[0], p[1], r.at[2]),
            yaw: site.yaw,
            size: r.size,
            style: r.look().to_owned(),
            house: shelf.name.clone(),
            doors: vec![Door {
                side: 0,
                at: 0.,
                half: gate.hole(0.).half,
                outside: true,
            }],
            lanes: r.free.iter().map(|z| r.within_rect(*z).0).collect(),
            holes: r.down.iter().map(|z| r.within_rect(*z).0).collect(),
            feet: r.feet.iter().map(|p| r.within(*p)).collect(),
            shut: true,
            ..Floor::default()
        };
        if gate == Gate::Arch {
            self.known.fallen.push(floor.at);
        }
        let key = [floor.house.clone(), r.name.clone()];
        self.dwellings.insert(key, floor.clone());
        self.insides.insert(r.name.clone(), floor);
        self.skin = None;
        Ok(())
    }
}
