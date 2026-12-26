//! Periodic tiles of the soils: grass from above, leaves, crumbs, pebbles,
//! ripples. Everything is drawn once per process from fixed seeds.
use super::{Layer, Season, TILE, smooth};
use crate::{
    Vec3, color,
    sample::{mix, uniform},
};
use std::f64::consts::TAU;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Soil {
    Turf,
    Dry,
    Litter,
    Moss,
    Earth,
    Gravel,
    Shingle,
    Sand,
    Snow,
    Crust,
    Rock,
    Mud,
    Heath,
    Cobbles,
    Slabs,
    Straw,
    /// Four fields of slow changes, not a soil.
    Broad,
    // The number of a soil is its seed, so new ones go to the end.
    /// Loose sand on the lee of a dune.
    Slip,
    /// Black wet earth of a swamp with rotting leaves.
    Peat,
    /// Fine dark cinders.
    Ash,
    /// Old lava, blocks and ropes.
    Basalt,
    /// Red and black slag.
    Scoria,
}
use Soil::*;
#[cfg(test)]
pub(super) const ALL: [Soil; 22] = [
    Turf, Dry, Litter, Moss, Earth, Gravel, Shingle, Sand, Snow, Crust, Rock, Mud, Heath, Cobbles,
    Slabs, Straw, Broad, Slip, Peat, Ash, Basalt, Scoria,
];

fn hex(rgb: u32) -> Vec3 {
    color::decode([(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8])
}

impl Soil {
    /// Laid stones keep one direction and never mix with a turned copy.
    pub fn laid(self) -> bool {
        matches!(self, Cobbles | Slabs)
    }
    pub fn layer(self, season: Season) -> Layer {
        // Colours: low, high, second, drift. Then metres, relief, roughness
        // of both colours, share of the drift.
        let turf = match season {
            Season::Summer => [0x2c3a12, 0x7d9440, 0xa3a04e, 0x9a9448],
            Season::Autumn => [0x35340f, 0x908a3e, 0xb08f45, 0xa07c3a],
            Season::Winter => [0x3a3621, 0x958a5c, 0xb8b192, 0x8a8468],
        };
        let dry = match season {
            Season::Summer => [0x3c3a19, 0x9b9550, 0xb9a869, 0x7f9040],
            Season::Autumn => [0x40331a, 0xa58a4c, 0xbf9a55, 0x8a7838],
            Season::Winter => [0x443c2a, 0xa19572, 0xc4bda4, 0x8f896f],
        };
        let litter = match season {
            Season::Summer => [0x241a10, 0x7a5a38, 0x6d7236, 0x5a4a2c],
            Season::Autumn => [0x271a0e, 0x9a5a28, 0xc58a34, 0x83401f],
            Season::Winter => [0x2a221b, 0x75604a, 0xd4d8da, 0x6a5b4b],
        };
        let (c, metres, relief, rough, drifting) = match self {
            Turf => (turf, 2.2, 0.75, [0.86, 0.84], 0.5),
            Dry => (dry, 2.2, 0.7, [0.9, 0.88], 0.4),
            Litter => (litter, 2.4, 1., [0.84, 0.8], 0.45),
            Moss => (
                [0x26300f, 0x74843a, 0x93a04c, 0x5b6a30],
                1.8,
                0.85,
                [0.94, 0.92],
                0.5,
            ),
            Earth => (
                [0x32281e, 0x857059, 0x9a9184, 0x6d5a45],
                2.4,
                0.9,
                [0.95, 0.84],
                0.5,
            ),
            Gravel => (
                [0x48423a, 0xa9a297, 0xb3a48c, 0x8d8371],
                1.7,
                1.,
                [0.86, 0.82],
                0.4,
            ),
            Shingle => (
                [0x9d8256, 0xd2b684, 0x9c907e, 0xbb9f70],
                2.1,
                0.8,
                [0.93, 0.76],
                0.4,
            ),
            Sand => (
                [0xab8c5c, 0xdcc190, 0xb09468, 0xcba56f],
                2.6,
                0.75,
                [0.95, 0.92],
                0.5,
            ),
            Snow => (
                [0xb9c8da, 0xf0f4f7, 0xffffff, 0xdbe5ee],
                3.4,
                0.6,
                [0.7, 0.42],
                0.5,
            ),
            Crust => (
                [0xaebccc, 0xe9eef2, 0x9a8f70, 0xd6dfe6],
                3.1,
                0.8,
                [0.58, 0.86],
                0.4,
            ),
            Rock => (
                [0x45423c, 0x9a9286, 0x7d8154, 0x847764],
                3.6,
                1.,
                [0.88, 0.94],
                0.5,
            ),
            Mud => (
                [0x2a2017, 0x6b533b, 0x3d3a35, 0x59452f],
                2.9,
                0.8,
                [0.7, 0.16],
                0.4,
            ),
            Heath => {
                let c = match season {
                    Season::Summer => [0x2a2b13, 0x7c7a3c, 0x8f5a72, 0x6d6a34],
                    Season::Autumn => [0x2f2212, 0x8d6a35, 0x7c4a4a, 0x6f5527],
                    Season::Winter => [0x352e22, 0x877a5c, 0xc9ced2, 0x6f6550],
                };
                (c, 2.2, 0.9, [0.92, 0.9], 0.5)
            }
            Cobbles => (
                [0x4c4841, 0xa39c8f, 0x4d4a2c, 0x8f8068],
                2.2,
                1.,
                [0.7, 0.93],
                0.3,
            ),
            Slabs => (
                [0x595348, 0xaaa08e, 0x3f3a2b, 0x8f836d],
                3.2,
                0.9,
                [0.72, 0.93],
                0.3,
            ),
            Straw => (
                [0x5a4520, 0xcfae62, 0x8a6c38, 0xb18f4c],
                1.8,
                0.9,
                [0.8, 0.84],
                0.4,
            ),
            Slip => (
                [0xc09c66, 0xdfc08a, 0xb8925c, 0xd1a970],
                3.7,
                0.4,
                [0.96, 0.95],
                0.5,
            ),
            Peat => (
                [0x15110b, 0x4a3d2a, 0x5c5a2c, 0x2e2b1b],
                2.3,
                0.9,
                [0.72, 0.85],
                0.5,
            ),
            Ash => (
                [0x32302f, 0x86807b, 0x7d5746, 0x565250],
                2.5,
                0.7,
                [0.95, 0.9],
                0.5,
            ),
            Basalt => (
                [0x171516, 0x625d5a, 0x656a54, 0x423d3d],
                3.3,
                1.,
                [0.74, 0.92],
                0.4,
            ),
            Scoria => (
                [0x261e1c, 0x7d5a4c, 0x86452f, 0x4e3e39],
                2.1,
                1.,
                [0.93, 0.9],
                0.6,
            ),
            Broad => ([0, 0xffffff, 0, 0], 1., 0., [1., 1.], 0.),
        };
        let [low, high, accent, drift] = c.map(hex);
        Layer {
            soil: self,
            low,
            high,
            accent,
            drift,
            metres,
            relief,
            rough,
            drifting,
        }
    }
    /// Colour of blades at rest between root and tip.
    pub(super) fn blade(self, l: &Layer) -> (Vec3, Vec3) {
        match self {
            Turf | Dry | Moss | Heath => (l.low.lerp(l.high, 0.62), l.high * 1.25),
            _ => (hex(0x6d6a34), hex(0xa79c58)),
        }
    }
}

static TILES: [OnceLock<Vec<[u8; 4]>>; 22] = [const { OnceLock::new() }; 22];
pub(super) fn tile(soil: Soil) -> &'static [[u8; 4]] {
    TILES[soil as usize].get_or_init(|| draw(soil))
}
/// Draw those that nobody has asked for yet at the same time.
pub(super) fn prepare(soils: impl Iterator<Item = Soil>) {
    std::thread::scope(|scope| {
        for soil in soils.filter(|s| TILES[*s as usize].get().is_none()) {
            scope.spawn(move || tile(soil));
        }
    });
}

/// Seamless value noise with `n` cells along the tile.
fn noise(seed: u32, u: f64, v: f64, n: i32) -> f64 {
    let (x, y) = (u * f64::from(n), v * f64::from(n));
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let fade = |t: f64| t * t * t * (t * (t * 6. - 15.) + 10.);
    let (a, b) = (fade(x - f64::from(i)), fade(y - f64::from(j)));
    let at = |p: i32, q: i32| {
        uniform(seed ^ mix((p.rem_euclid(n) as u32) << 16 | q.rem_euclid(n) as u32))
    };
    let top = at(i, j) * (1. - a) + at(i + 1, j) * a;
    let low = at(i, j + 1) * (1. - a) + at(i + 1, j + 1) * a;
    top * (1. - b) + low * b
}
fn fractal(seed: u32, u: f64, v: f64, n: i32, octaves: u32, gain: f64) -> f64 {
    let (mut sum, mut all, mut w) = (0., 0., 1.);
    for k in 0..octaves {
        sum += w * noise(seed.wrapping_add(k * 977), u, v, n << k);
        all += w;
        w *= gain;
    }
    sum / all
}
/// Distances to the two closest of n x n scattered points, in cells, and
/// a number of the closest one.
fn cells(seed: u32, u: f64, v: f64, n: i32, jitter: f64) -> (f64, f64, u32) {
    let (x, y) = (u * f64::from(n), v * f64::from(n));
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let (mut one, mut two, mut id) = (9f64, 9f64, 0);
    for q in j - 1..=j + 1 {
        for p in i - 1..=i + 1 {
            let key = mix(seed ^ ((p.rem_euclid(n) as u32) << 16 | q.rem_euclid(n) as u32));
            let px = f64::from(p) + 0.5 + jitter * (uniform(key) - 0.5);
            let py = f64::from(q) + 0.5 + jitter * (uniform(key ^ 0x51ed) - 0.5);
            let d = (px - x).hypot(py - y);
            if d < one {
                (two, one, id) = (one, d, key);
            } else if d < two {
                two = d;
            }
        }
    }
    (one, two, id)
}

#[derive(Clone, Copy, Default)]
struct Dot {
    /// Height in metres.
    h: f64,
    tone: f64,
    second: f64,
}
struct Canvas {
    dots: Vec<Dot>,
    metres: f64,
    rng: u32,
}
/// A long or round body lying on the ground.
struct Body {
    at: [f64; 2],
    angle: f64,
    half: [f64; 2],
    bend: f64,
    z: f64,
    rise: f64,
    tone: f64,
    second: f64,
}
impl Canvas {
    fn new(seed: u32, metres: f64, f: impl Fn(f64, f64) -> Dot) -> Self {
        let n = TILE as f64;
        Self {
            dots: (0..TILE * TILE)
                .map(|i| f(((i % TILE) as f64 + 0.5) / n, ((i / TILE) as f64 + 0.5) / n))
                .collect(),
            metres,
            rng: seed,
        }
    }
    fn rand(&mut self, lo: f64, hi: f64) -> f64 {
        self.rng = self.rng.wrapping_add(0x9e37_79b9);
        lo + (hi - lo) * uniform(self.rng)
    }
    /// Draw a body over everything lower. `face` turns the place along and
    /// across, both -1..1, into its profile, tone and second colour, or
    /// nothing outside.
    fn body(&mut self, b: &Body, face: impl Fn(f64, f64) -> Option<[f64; 3]>) {
        let px = TILE as f64 / self.metres;
        let (s, c) = libm::sincos(b.angle);
        let reach = (b.half[0].hypot(b.half[1]) + b.bend.abs()) * px + 1.;
        let (cx, cy) = (b.at[0] * px, b.at[1] * px);
        let mask = TILE as i64 - 1;
        for y in (cy - reach).floor() as i64..=(cy + reach).ceil() as i64 {
            for x in (cx - reach).floor() as i64..=(cx + reach).ceil() as i64 {
                let (dx, dy) = ((x as f64 + 0.5 - cx) / px, (y as f64 + 0.5 - cy) / px);
                let a = (dx * c + dy * s) / b.half[0];
                let t = (dy * c - dx * s - b.bend * a * a) / b.half[1];
                if a.abs() > 1. || t.abs() > 1. {
                    continue;
                }
                let Some([rise, tone, second]) = face(a, t) else {
                    continue;
                };
                let dot = &mut self.dots[((y & mask) * TILE as i64 + (x & mask)) as usize];
                let h = b.z + b.rise * rise;
                if h > dot.h {
                    *dot = Dot {
                        h,
                        tone: b.tone * tone,
                        second: b.second * second,
                    };
                }
            }
        }
    }
    /// Thin stalks and blades, seen from above.
    fn stalks(&mut self, count: usize, long: [f64; 2], wide: [f64; 2], high: f64, second: f64) {
        for _ in 0..count {
            let half = [
                0.5 * self.rand(long[0], long[1]),
                0.5 * self.rand(wide[0], wide[1]),
            ];
            let z = self.rand(0., high);
            let b = Body {
                at: [self.rand(0., self.metres), self.rand(0., self.metres)],
                angle: self.rand(0., TAU),
                half,
                bend: self.rand(-0.3, 0.3) * half[0],
                z,
                rise: half[1] * 1.4 + 0.004,
                tone: self.rand(0.36, 0.8) + 0.3 * z / high,
                second: f64::from(u8::from(self.rand(0., 1.) < second)),
            };
            self.body(&b, |a, t| {
                (t.abs() < 1. - 0.7 * a.abs()).then_some([
                    1. - t * t + 0.4 * a,
                    0.78 + 0.22 * a - 0.16 * t,
                    1.,
                ])
            });
        }
    }
    /// Rounded stones between two sizes.
    fn stones(&mut self, count: usize, size: [f64; 2], second: f64) {
        for _ in 0..count {
            // Small stones are more common.
            let r = 0.5 * (size[0] + (size[1] - size[0]) * self.rand(0., 1.).powi(3));
            let half = [r, r * self.rand(0.6, 0.95)];
            let edge = self.rand(2.2, 3.4);
            let b = Body {
                at: [self.rand(0., self.metres), self.rand(0., self.metres)],
                angle: self.rand(0., TAU),
                half,
                bend: self.rand(-0.12, 0.12) * r,
                z: self.rand(-0.004, 0.004) - 0.15 * r,
                rise: 0.75 * r,
                tone: self.rand(0.45, 1.),
                second: f64::from(u8::from(self.rand(0., 1.) < second)),
            };
            let grain = self.rng;
            self.body(&b, |a, t| {
                let d = (libm::pow(a.abs(), edge) + libm::pow(t.abs(), edge)).min(2.);
                let speck = uniform(mix(
                    grain ^ ((a * 19.) as i32 * 57 + (t * 17.) as i32) as u32
                ));
                (d < 1.).then(|| {
                    let dome = (1. - d).sqrt();
                    [dome, 0.52 + 0.48 * dome.min(0.75) + 0.1 * (speck - 0.5), 1.]
                })
            });
        }
    }
    fn leaves(&mut self, count: usize, second: f64) {
        for _ in 0..count {
            let r = 0.5 * self.rand(0.045, 0.1);
            let half = [r, r * self.rand(0.42, 0.7)];
            let curl = self.rand(-0.6, 1.);
            let b = Body {
                at: [self.rand(0., self.metres), self.rand(0., self.metres)],
                angle: self.rand(0., TAU),
                half,
                bend: self.rand(-0.2, 0.2) * r,
                z: self.rand(0.002, 0.022),
                rise: 0.009,
                tone: self.rand(0.42, 1.05),
                second: if self.rand(0., 1.) < second {
                    self.rand(0.55, 1.)
                } else {
                    0.
                },
            };
            let teeth = self.rand(5., 9.);
            self.body(&b, |a, t| {
                let rim = (1. - a * a) * (0.86 + 0.14 * libm::sin(teeth * TAU * a).abs());
                (t.abs() < rim).then(|| {
                    let rib = 1. - smooth(0., 0.12, t.abs());
                    [
                        curl * t * t + 0.3 * a - 0.3 * rib,
                        0.82 + 0.16 * t - 0.25 * rib + 0.1 * a,
                        1.,
                    ]
                })
            });
        }
    }
    /// Pack heights as slopes.
    fn finish(self) -> Vec<[u8; 4]> {
        let step = 2. * self.metres / TILE as f64;
        let mask = TILE - 1;
        let h = |x: usize, y: usize| self.dots[(y & mask) * TILE + (x & mask)].h;
        let byte = |v: f64| (v.clamp(0., 1.) * 255. + 0.5) as u8;
        (0..TILE * TILE)
            .map(|i| {
                let (x, y) = (i % TILE, i / TILE);
                let sx = (h(x + TILE - 1, y) - h(x + 1, y)) / step;
                let sy = (h(x, y + TILE - 1) - h(x, y + 1)) / step;
                // Steep edges are bent, not cut.
                let bend = 1. / (1. + sx * sx + sy * sy).sqrt();
                let d = self.dots[i];
                [
                    byte(d.tone),
                    byte(d.second),
                    byte(0.5 + 0.5 * sx * bend),
                    byte(0.5 + 0.5 * sy * bend),
                ]
            })
            .collect()
    }
}

fn draw(soil: Soil) -> Vec<[u8; 4]> {
    let seed = 0x7e01 + 131 * soil as u32;
    let metres = if soil == Broad {
        1.
    } else {
        soil.layer(Season::Summer).metres
    };
    let f = |s: u32, u, v, n, o, g| fractal(seed ^ (s * 0x9e37), u, v, n, o, g);
    let canvas = |g: &dyn Fn(f64, f64) -> Dot| Canvas::new(seed, metres, g);
    // Fine crumbs that lie between larger things.
    let crumbs = |u: f64, v: f64| {
        let (a, b, id) = cells(seed ^ 0x33, u, v, 64, 0.9);
        let lump = smooth(0., 0.6, b - a) * uniform(id);
        let bed = f(1, u, v, 4, 6, 0.6);
        (
            0.03 * bed + 0.009 * lump,
            0.16 + 0.5 * bed + 0.3 * lump,
            bed,
        )
    };
    let c = match soil {
        Turf | Dry => {
            let mut c = canvas(&|u, v| Dot {
                h: 0.02 * f(1, u, v, 5, 4, 0.5),
                tone: 0.04 + 0.2 * f(2, u, v, 9, 4, 0.6),
                second: 0.,
            });
            let n = if soil == Turf { 15_000 } else { 9_000 };
            c.stalks(
                n,
                [0.05, 0.15],
                [0.005, 0.011],
                0.05,
                if soil == Turf { 0.07 } else { 0.3 },
            );
            c
        }
        Litter => {
            let mut c = canvas(&|u, v| {
                let (h, tone, _) = crumbs(u, v);
                Dot {
                    h: h - 0.02,
                    tone: 0.45 * tone,
                    second: 0.,
                }
            });
            c.leaves(5_200, 0.34);
            c.stalks(130, [0.1, 0.34], [0.006, 0.014], 0.03, 0.);
            c
        }
        Moss => canvas(&|u, v| {
            let warp = 0.02 * (f(5, u, v, 8, 3, 0.5) - 0.5);
            let (a, b, id) = cells(seed, u + warp, v - warp, 11, 0.85);
            let dome = smooth(0., 0.75, b - a);
            let fluff = f(2, u, v, 60, 3, 0.7);
            Dot {
                h: 0.045 * dome * (0.6 + 0.4 * uniform(id)) + 0.012 * fluff,
                tone: 0.1 + 0.34 * dome + 0.62 * (fluff - 0.2) * (0.5 + 0.5 * dome),
                second: smooth(0.6, 0.8, f(3, u, v, 90, 2, 0.6)) * 0.6 * dome,
            }
        }),
        Earth => {
            let mut c = canvas(&|u, v| {
                let (h, tone, bed) = crumbs(u, v);
                let crack = smooth(0.03, 0., (f(4, u, v, 5, 4, 0.5) - 0.5).abs()) * bed;
                let (a, b, id) = cells(seed ^ 0x44, u + 0.02 * bed, v, 23, 0.95);
                let clod = smooth(0.05, 0.7, b - a) * smooth(0.45, 0.9, uniform(id));
                Dot {
                    h: h - 0.008 * crack + 0.016 * clod,
                    tone: 0.9 * tone - 0.2 * crack + 0.22 * clod,
                    second: 0.,
                }
            });
            c.stones(900, [0.008, 0.045], 0.75);
            c
        }
        Gravel => {
            let mut c = canvas(&|u, v| Dot {
                h: -0.012,
                tone: 0.12 + 0.2 * f(2, u, v, 60, 2, 0.6),
                second: 0.,
            });
            c.stones(9_000, [0.012, 0.05], 0.22);
            c
        }
        Sand | Shingle => {
            let mut c = canvas(&|u, v| {
                let bend = 1.5 * f(1, u, v, 3, 3, 0.5) + 0.12 * f(2, u, v, 12, 2, 0.5);
                let wave = 0.5 + 0.5 * libm::sin(TAU * (17. * v + 3. * u + 2.6 * bend));
                let size = smooth(0.25, 0.7, f(3, u, v, 3, 2, 0.5));
                let ridge = wave.powf(1.6) * size;
                let grain = uniform(mix(((u * 512.) as u32) << 10 | (v * 512.) as u32));
                Dot {
                    h: 0.02 * ridge + 0.01 * bend,
                    tone: 0.3 + 0.32 * ridge + 0.2 * bend + 0.22 * (grain - 0.5),
                    second: 0.25 * (1. - size) * grain,
                }
            });
            if soil == Shingle {
                c.stones(900, [0.012, 0.07], 1.);
            }
            c
        }
        // Smooth, with the thin tongues of small slides.
        Slip => canvas(&|u, v| {
            let run = f(1, u, v, 4, 3, 0.45);
            let tongue = f(2, u + 0.05 * run, v, 9, 2, 0.5);
            let edge = smooth(0.035, 0., (tongue - 0.52).abs());
            let grain = uniform(mix(((u * 512.) as u32) << 10 | (v * 512.) as u32));
            Dot {
                h: 0.03 * run + 0.012 * smooth(0.46, 0.56, tongue),
                tone: 0.42 + 0.35 * (run - 0.5) + 0.12 * edge + 0.16 * (grain - 0.5),
                second: 0.1 * grain,
            }
        }),
        Peat => {
            let mut c = canvas(&|u, v| {
                let (h, tone, bed) = crumbs(u, v);
                let damp = smooth(0.5, 0.36, bed);
                Dot {
                    h: h - 0.012,
                    tone: tone * (0.75 - 0.35 * damp),
                    second: smooth(0.55, 0.7, f(6, u, v, 7, 4, 0.6)) * 0.8,
                }
            });
            c.leaves(900, 0.2);
            c.stalks(900, [0.08, 0.3], [0.004, 0.01], 0.02, 0.35);
            c
        }
        Ash => {
            let mut c = canvas(&|u, v| {
                let soft = f(1, u, v, 3, 5, 0.5);
                let grit = f(2, u, v, 80, 2, 0.6);
                Dot {
                    h: 0.05 * soft + 0.006 * grit,
                    tone: 0.12 + 0.55 * soft + 0.4 * (grit - 0.5),
                    second: 0.,
                }
            });
            c.stones(2_600, [0.006, 0.03], 0.25);
            c
        }
        Basalt => canvas(&|u, v| {
            let warp = 0.06 * (f(5, u, v, 4, 4, 0.55) - 0.5);
            // Plates with deep joints, ropes of cooled lava across them.
            let (a, b, id) = cells(seed, u + warp, v - warp, 6, 0.95);
            let joint = smooth(0.07, 0.01, b - a);
            let turn = TAU * uniform(id);
            let along = libm::cos(turn).round() * u + libm::sin(turn).round() * v;
            let bend = f(6, u, v, 5, 3, 0.5);
            let rope = 0.5 + 0.5 * libm::sin(TAU * (22. * along + 4. * bend));
            let ropy = f64::from(u8::from(uniform(id ^ 3) < 0.55));
            let rough = f(1, u, v, 16, 5, 0.62);
            let pit = smooth(0.34, 0.24, f(7, u, v, 70, 2, 0.6));
            Dot {
                h: 0.05 * uniform(id ^ 7) + 0.022 * rope * ropy + 0.045 * rough
                    - 0.05 * joint
                    - 0.006 * pit,
                tone: 0.1 + 0.2 * uniform(id ^ 9) + 0.5 * rough + 0.16 * rope * ropy
                    - 0.3 * joint
                    - 0.2 * pit,
                second: 0.6 * smooth(0.6, 0.75, f(3, u, v, 6, 5, 0.62)),
            }
        }),
        Scoria => {
            let mut c = canvas(&|u, v| Dot {
                h: -0.006 + 0.02 * f(1, u, v, 6, 4, 0.5),
                tone: 0.12 + 0.3 * f(2, u, v, 40, 3, 0.6),
                second: smooth(0.45, 0.65, f(3, u, v, 4, 4, 0.55)) * 0.7,
            });
            c.stones(5_200, [0.01, 0.075], 0.42);
            c
        }
        Snow | Crust => {
            let mut c = canvas(&|u, v| {
                let soft = f(1, u, v, 3, 4, 0.42);
                let grain = f(2, u, v, 90, 2, 0.6);
                let drift = if soil == Crust {
                    let lip = f(4, u, 0.5 * v.sin().abs() + v, 5, 3, 0.5);
                    smooth(0.44, 0.56, lip + 0.1 * (soft - 0.5))
                } else {
                    0.
                };
                let glint = uniform(mix(((u * 512.) as u32) << 10 | (v * 512.) as u32) ^ 5);
                Dot {
                    h: 0.13 * soft + 0.003 * grain + 0.016 * drift,
                    tone: 0.34 + 0.6 * soft + 0.14 * (grain - 0.5) + 0.1 * drift,
                    second: if soil == Snow && glint > 0.997 {
                        0.45
                    } else {
                        0.
                    },
                }
            });
            if soil == Crust {
                c.stalks(420, [0.04, 0.12], [0.004, 0.009], 0.12, 1.);
            }
            c
        }
        Rock => canvas(&|u, v| {
            let warp = 0.05 * (f(5, u, v, 4, 4, 0.55) - 0.5);
            let (a, b, id) = cells(seed, u + warp, v + 1.4 * warp, 5, 0.95);
            let (p, q, _) = cells(seed ^ 0x77, u - warp, v + warp, 13, 0.95);
            let crack = smooth(0.035, 0., b - a) * smooth(0.4, 0.6, f(8, u, v, 4, 3, 0.5));
            let small = smooth(0.045, 0., q - p) * uniform(id ^ 9);
            let rough = f(1, u, v, 7, 6, 0.62);
            let step = uniform(id);
            // Layers of the rock break the surface into low steps.
            let bed = 9. * (f(6, u, v, 3, 4, 0.5) + 0.12 * rough);
            let shelf = bed.floor() + smooth(0., 0.22, bed - bed.floor());
            let lip = smooth(0.2, 0., bed - bed.floor());
            Dot {
                h: 0.05 * step + 0.075 * rough + 0.035 * shelf - 0.03 * crack - 0.012 * small,
                tone: 0.14 + 0.1 * step + 0.8 * rough - 0.26 * crack - 0.12 * small - 0.16 * lip,
                second: 0.75 * smooth(0.56, 0.72, f(3, u, v, 6, 5, 0.62)),
            }
        }),
        Mud => canvas(&|u, v| {
            let bed = f(1, u, v, 5, 4, 0.5);
            let clod = f(2, u, v, 26, 3, 0.6);
            let pool = smooth(0.43, 0.36, bed + 0.12 * (clod - 0.5));
            Dot {
                h: (0.13 * bed.max(0.4) + 0.022 * clod * (1. - pool)) * 0.8,
                tone: 0.1 + 0.55 * bed + 0.4 * (clod - 0.35) * (1. - pool),
                second: pool,
            }
        }),
        Heath => {
            let mut c = canvas(&|u, v| {
                let (a, b, _) = cells(seed, u, v, 8, 0.9);
                let dome = smooth(0., 0.8, b - a);
                let fluff = f(2, u, v, 50, 3, 0.7);
                let bloom = smooth(0.5, 0.62, f(3, u, v, 5, 3, 0.55));
                Dot {
                    h: 0.05 * dome + 0.014 * fluff,
                    tone: 0.06 + 0.3 * dome + 0.5 * (fluff - 0.2),
                    second: bloom * smooth(0.55, 0.7, f(4, u, v, 84, 2, 0.6)),
                }
            });
            c.stalks(5_200, [0.05, 0.16], [0.004, 0.009], 0.07, 0.05);
            c
        }
        Cobbles => canvas(&|u, v| {
            // Rows shifted by half a stone, every stone a little off.
            let row = (v * 16.).floor();
            let shift = if row as i32 % 2 == 0 { 0. } else { 0.5 };
            let x = u * 14. + shift + 0.12 * (noise(seed ^ 2, u, v, 20) - 0.5);
            let y = v * 16. + 0.12 * (noise(seed ^ 3, u, v, 20) - 0.5);
            let key = mix(seed
                ^ ((x.floor() as i32).rem_euclid(14) as u32) << 8
                ^ (y.floor() as i32).rem_euclid(16) as u32);
            let (a, b) = (2. * x.rem_euclid(1.) - 1., 2. * y.rem_euclid(1.) - 1.);
            let size = 0.86 + 0.1 * uniform(key);
            let d = (libm::pow(a.abs() / size, 3.4) + libm::pow(b.abs() / size, 3.4)).min(2.);
            let rough = f(4, u, v, 40, 3, 0.6);
            let stone = smooth(1.12, 0.86, d);
            let dome = (1. - 0.8 * d.min(1.)).max(0.).sqrt();
            Dot {
                h: 0.034 * dome * stone + 0.004 * uniform(key ^ 7) + 0.004 * rough,
                tone: stone * (0.22 + 0.42 * uniform(key ^ 3) + 0.2 * dome + 0.3 * (rough - 0.5))
                    + (1. - stone) * (0.1 + 0.6 * rough),
                second: 1. - stone,
            }
        }),
        Slabs => canvas(&|u, v| {
            // Courses of three heights, each cut at its own places.
            const COURSES: [(f64, f64, i32); 5] = [
                (0., 0.21, 4),
                (0.21, 0.39, 5),
                (0.39, 0.62, 3),
                (0.62, 0.8, 5),
                (0.8, 1., 4),
            ];
            let wob = 0.004 * (noise(seed ^ 2, u, v, 32) - 0.5);
            let y = (v + wob).rem_euclid(1.);
            let k = COURSES.iter().position(|r| y < r.1).unwrap_or(4);
            let (lo, hi, n) = COURSES[k];
            let x = (u + wob + 0.137 * k as f64).rem_euclid(1.) * f64::from(n);
            let i = x.floor() as i32 % n;
            let cut = |i: i32| {
                0.3 * (uniform(seed ^ mix((k as u32) << 8 | i.rem_euclid(n) as u32)) - 0.5)
            };
            let (i, left, right) = if x - f64::from(i) < cut(i) {
                (i - 1, f64::from(i) - 1. + cut(i - 1), f64::from(i) + cut(i))
            } else if x - f64::from(i) > 1. + cut(i + 1) {
                (
                    i + 1,
                    f64::from(i) + 1. + cut(i + 1),
                    f64::from(i) + 2. + cut(i + 2),
                )
            } else {
                (i, f64::from(i) + cut(i), f64::from(i) + 1. + cut(i + 1))
            };
            let key = mix(seed ^ (k as u32) << 8 ^ i.rem_euclid(n) as u32);
            let edge = ((x - left).min(right - x) / f64::from(n))
                .min(y - lo)
                .min(hi - y)
                * metres;
            let rough = f(4, u, v, 24, 4, 0.6);
            let slab = smooth(0.003, 0.012, edge + 0.01 * (rough - 0.5));
            // Some slabs are broken.
            let warp = 0.05 * (f(5, u, v, 6, 4, 0.6) - 0.5);
            let (a, b, _) = cells(seed ^ 0x91, u + warp, v - warp, 4, 0.95);
            let broken = f64::from(u8::from(uniform(key ^ 21) < 0.45));
            let crack = smooth(0.014, 0.003, b - a) * broken;
            let worn = f(6, u, v, 5, 4, 0.55);
            Dot {
                h: 0.024 * slab + 0.006 * uniform(key ^ 5) + 0.006 * rough - 0.012 * crack,
                tone: slab
                    * (0.26 + 0.3 * uniform(key ^ 3) + 0.42 * (worn - 0.3) + 0.26 * (rough - 0.5))
                    * (1. - 0.65 * crack)
                    + (1. - slab) * 0.5 * rough,
                second: (1. - slab).max(0.8 * crack),
            }
        }),
        Straw => {
            let mut c = canvas(&|u, v| Dot {
                h: 0.,
                tone: 0.1 + 0.25 * f(2, u, v, 30, 3, 0.6),
                second: 0.6,
            });
            c.stalks(7_500, [0.1, 0.34], [0.005, 0.009], 0.045, 0.16);
            c
        }
        Broad => {
            // Spread every field over the full range.
            let wide = |x: f64| smooth(0.24, 0.76, x);
            return Canvas::new(seed, metres, |u, v| Dot {
                h: wide(f(3, u, v, 6, 3, 0.5)),
                tone: wide(f(1, u, v, 4, 4, 0.5)),
                second: wide(f(2, u, v, 5, 5, 0.6)),
            })
            .dots
            .iter()
            .enumerate()
            .map(|(i, d)| {
                let (u, v) = (
                    ((i % TILE) as f64 + 0.5) / TILE as f64,
                    ((i / TILE) as f64 + 0.5) / TILE as f64,
                );
                let clump = wide(f(4, u, v, 14, 4, 0.6));
                [d.tone, d.second, d.h, clump].map(|x| (255. * x + 0.5) as u8)
            })
            .collect();
        }
    };
    c.finish()
}
