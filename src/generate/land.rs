//! Whole landscapes: dunes, a swamp, a coast and a volcano. One function of
//! the position gives the height and the soils, so the terrain, the ground
//! map, scattered things and the far country around it always agree.
use super::basin::{coastline, noise};
use super::relief::smooth;
use super::{Result, invalid};
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Kind {
    Desert,
    Swamp,
    Coast,
    Volcano,
}
pub(crate) const KINDS: [&str; 4] = ["desert", "swamp", "coast", "volcano"];

/// All lengths in metres of the world. Written as one word of a script:
/// `desert:width,depth,tall,clear,seed`, and three more numbers for a coast.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Land {
    pub kind: Kind,
    pub size: [f64; 2],
    /// Height of the dunes, the islands, the cliffs or the cone.
    pub tall: f64,
    /// Radius of the level ground in the middle.
    pub clear: f64,
    pub seed: u32,
    /// Of a coast: the mean shoreline, the width of the beach and the share
    /// of the cliffs.
    #[serde(default, skip_serializing_if = "none")]
    pub shore: [f64; 3],
}
fn none(v: &[f64; 3]) -> bool {
    *v == [0.; 3]
}

/// The ground at one place.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Place {
    /// Shares of the second soil and of the soil of steep places.
    pub soils: [f64; 2],
    /// Share of the usual grass that grows here.
    pub grass: f64,
}

/// The dark water of a swamp.
pub(crate) const MARSH: f64 = -0.42;
/// Ways and houses in a swamp stay this far above its water. The rock over a
/// dungeon is 0.3 thick, its top must not lie in the water.
const CAUSEWAY: f64 = 0.33;

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
/// Three octaves in -1..1.
fn rolling(x: f64, y: f64, seed: u32) -> f64 {
    0.62 * noise(x, y, seed)
        + 0.27 * noise(2.3 * x + 5.1, 2.3 * y, seed ^ 0x51)
        + 0.11 * noise(5.7 * x, 5.7 * y + 3.7, seed ^ 0xa7)
}
/// Sharp crests between round hollows, 0..1.
fn ridged(x: f64, y: f64, seed: u32) -> f64 {
    let n = 0.68 * noise(x, y, seed) + 0.32 * noise(2.6 * x, 2.6 * y, seed ^ 0x33);
    // Round at the top, cells of a metre or two would show a sharp edge as folds.
    1.16 - 1.6 * (n * n + 0.01).sqrt()
}

impl Land {
    pub fn check(&self) -> Result<()> {
        let far = |v: f64| !(1.0..=4000.).contains(&v);
        if self.size.iter().any(|v| far(*v))
            || !(0.0..=1000.).contains(&self.tall)
            || !(0.0..=2000.).contains(&self.clear)
            || self.shore.iter().any(|v| v.abs() > 4000.)
        {
            return Err(invalid("ground.land", "a size or height is out of bounds"));
        }
        Ok(())
    }
    pub fn small(&self) -> f64 {
        self.size[0].min(self.size[1])
    }
    /// Height alone. `cell` is the distance of the samples around it.
    pub fn height(&self, x: f64, y: f64, cell: f64) -> f64 {
        match self.kind {
            Kind::Desert => self.dunes(x, y, cell)[0],
            Kind::Swamp => self.marsh(x, y),
            Kind::Coast => self.strand(x, y, cell).0,
            Kind::Volcano => self.cone(x, y),
        }
    }
    /// Height of the country beyond the ground, which stays below a sea.
    pub fn far(&self, x: f64, y: f64, cell: f64) -> f64 {
        let h = self.height(x, y, cell);
        if self.kind != Kind::Coast {
            return h;
        }
        let [shore, beach, _] = self.shore;
        let inland = shore + self.bay(x) - y;
        h - 2. * (1. - smooth(0.9 * beach, 1.3 * beach, inland)) + (0.05 * inland).clamp(-9., 0.)
    }
    /// The lowest ground for ways and houses.
    pub fn floor(&self) -> Option<f64> {
        (self.kind == Kind::Swamp).then_some(MARSH + CAUSEWAY)
    }
    /// Whether steep places and the feet of walls show the soil of slopes.
    pub fn trodden(&self) -> bool {
        self.kind == Kind::Swamp
    }
    /// Standing water that no `lake` line describes.
    pub fn level(&self) -> Option<f64> {
        (self.kind == Kind::Swamp).then_some(MARSH)
    }
    fn slope(&self, x: f64, y: f64, cell: f64) -> f64 {
        let d = cell.clamp(0.5, 4.);
        let h = |x, y| self.height(x, y, cell);
        let [a, b] = [h(x + d, y) - h(x - d, y), h(x, y + d) - h(x, y - d)];
        a.hypot(b) / (2. * d)
    }
    /// Metres from the middle, over the level ground, as a share of `soft`.
    fn open(&self, x: f64, y: f64, soft: f64) -> f64 {
        smooth(0., soft, x.hypot(y) - self.clear)
    }

    /// Everything about a place. `drift` is a slow change in 0..1 and `fleck`
    /// a finer one, both from the pattern of the soils.
    pub fn place(&self, x: f64, y: f64, cell: f64, drift: f64, fleck: f64) -> Place {
        let ragged = 0.5 * (drift - 0.5) + 0.5 * (fleck - 0.5);
        match self.kind {
            Kind::Desert => {
                let [_, lee, bare] = self.dunes(x, y, cell);
                Place {
                    soils: [
                        smooth(0.35, 0.8, bare + 0.7 * ragged) * (1. - lee),
                        smooth(0.2, 0.7, lee + 0.3 * ragged),
                    ],
                    grass: 0.3 + 1.6 * bare,
                }
            }
            Kind::Swamp => {
                let height = self.marsh(x, y);
                let above = height - MARSH + 0.25 * ragged;
                Place {
                    soils: [
                        smooth(0.42, 0.62, 0.5 * drift + 0.5 * fleck),
                        1. - smooth(0.05, 0.3, above),
                    ],
                    grass: smooth(0.02, 0.3, above),
                }
            }
            Kind::Coast => {
                let (_, inland, crag) = self.strand(x, y, cell);
                let [_, beach, _] = self.shore;
                let steep = self.slope(x, y, cell);
                // Sand reaches into the dunes and lies open on their crests.
                let sand = 1. - smooth(0.9, 1.9, inland / beach + 0.9 * ragged);
                let blown = smooth(0.32, 0.55, steep + 0.5 * ragged)
                    * (1. - smooth(2., 5., inland / beach));
                let rock = smooth(0.55, 0.9, steep + 0.3 * ragged) * smooth(0.02, 0.2, crag);
                Place {
                    soils: [sand.max(blown * (1. - crag)) * (1. - rock), rock],
                    grass: 1. + 0.5 * (1. - smooth(2., 4., inland / beach)),
                }
            }
            Kind::Volcano => {
                let height = self.cone(x, y);
                let steep = self.slope(x, y, cell);
                let up = height / self.tall.max(1.);
                let field = self.field(x, y);
                Place {
                    soils: [
                        smooth(0.35, 0.65, field + 0.8 * ragged),
                        smooth(0.55, 0.9, up + 0.5 * steep + 1.1 * ragged),
                    ],
                    grass: 1. - smooth(0.02, 0.2, up),
                }
            }
        }
    }

    /// Distance from one dune to the next.
    pub fn wave(&self) -> f64 {
        (0.11 * self.small()).clamp(20., 130.)
    }
    /// The wind blows along this direction.
    pub fn wind(&self) -> [f64; 2] {
        let a = 0.45 * noise(self.seed as f64 * 0.618, 0.5, self.seed);
        [libm::cos(a), libm::sin(a)]
    }
    /// Height, share of the slip face and of open ground between the dunes.
    fn dunes(&self, x: f64, y: f64, cell: f64) -> [f64; 3] {
        let l = self.wave();
        let [c, s] = self.wind();
        let (u, v) = (x * c + y * s, y * c - x * s);
        // The crest is as sharp as the grid can show it without steps.
        let soft = 0.55 * cell;
        let mut all = [0.; 4];
        for (d, w) in [(-soft, 0.25), (0., 0.5), (soft, 0.25)] {
            let one = self.dune(u + d, v, l);
            for k in 0..4 {
                all[k] += w * one[k];
            }
        }
        let [high, lee, bare, calm] = all;
        let mut out = [high, lee, bare];
        // Low mounds carry it all, small dunes ride on the large ones.
        // Samples far apart see no single dunes any more.
        let seen = 1. - smooth(0.12 * l, 0.45 * l, cell);
        out[0] = lerp(0.3 * self.tall, out[0], seen);
        out[1] *= seen;
        let small = l / 5.5;
        if cell < 0.2 * small {
            let p = u / small + 0.8 * noise(v / (1.7 * small), u / (14. * small), self.seed ^ 0x77);
            let t = p - p.floor();
            let shape = if t < 0.78 {
                smooth(0., 0.78, t)
            } else {
                (1. - t) / 0.22
            };
            let some = smooth(
                -0.3,
                0.5,
                noise(u / (2.4 * l), v / (1.9 * l), self.seed ^ 0x99),
            );
            out[0] += 0.055 * self.tall * shape * some * (1. - calm);
        }
        out[0] += 0.22 * self.tall * (1. + rolling(x / (6. * l), y / (6. * l), self.seed ^ 0xb1));
        let open = self.open(x, y, 1.4 * l);
        out[0] *= open;
        out[1] *= open;
        out[2] = out[2].max(1. - open);
        out
    }
    /// The last number keeps small dunes off the crest, the slip face and its
    /// foot, where their own edges would make a step.
    fn dune(&self, u: f64, v: f64, l: f64) -> [f64; 4] {
        let sd = self.seed;
        let warp = 0.62 * noise(v / (2.3 * l), u / (16. * l), sd)
            + 0.2 * noise(v / (0.8 * l), u / (11. * l), sd ^ 0x21);
        let p = u / l + warp;
        let i = p.floor();
        let t = p - i;
        // Every dune swells and dies out on its own, so none is a long wall.
        let one = noise(v / (1.5 * l) + 17.31 * i, 0.371 * i, sd ^ 0x43);
        let area = noise(u / (5. * l), v / (5. * l), sd ^ 0x65);
        let a = smooth(-0.75, 0.55, one + 0.45 * area) * (0.75 + 0.35 * area);
        let high = self.tall * a;
        let lee = (high / (0.6 * l)).clamp(0.07, 0.36);
        let brink = 1. - lee;
        if t < brink {
            let r = t / brink;
            let rise = 0.6 * r * r * (3. - 2. * r) + 0.4 * libm::pow(r, 1.6);
            let calm = 1. - smooth(0., 0.25, r) * (1. - smooth(0.5, 0.95, r));
            [
                high * rise,
                0.,
                1. - smooth(0.05, 0.45, a * (0.35 + rise)),
                calm,
            ]
        } else {
            let q = (t - brink) / lee;
            // Straight at the angle of rest, with a short foot.
            let fall = if q < 0.85 {
                1. - 1.09 * q
            } else {
                let e = (1. - q) / 0.15;
                0.0735 * e * e
            };
            let on = smooth(0.15, 0.4, a) * smooth(0., 0.06, q) * (1. - smooth(0.88, 1., q));
            [
                high * fall,
                on,
                1. - smooth(0.05, 0.45, a * (0.35 + fall)),
                1.,
            ]
        }
    }

    /// The dry way through a swamp at a place along Y.
    pub fn trail(&self, y: f64) -> f64 {
        let [w, d] = self.size;
        let turn = |k: f64| libm::sin(TAU * y / d * k + 1.7 * k + f64::from(self.seed % 97));
        let out = smooth(0., 0.12 * d, y.abs() - self.clear);
        (0.05 * w).min(14.) * (0.7 * turn(1.6) + 0.3 * turn(3.7)) * out
    }
    fn marsh(&self, x: f64, y: f64) -> f64 {
        let l = (0.15 * self.small()).clamp(13., 46.);
        let sd = self.seed;
        let n = 0.6 * noise(x / l, y / l, sd)
            + 0.27 * noise(x / (0.42 * l), y / (0.42 * l), sd ^ 0x51)
            + 0.13 * noise(x / (0.16 * l), y / (0.16 * l), sd ^ 0xa7);
        // Gentle banks, level islands and level ground below the water.
        let t = (n - 0.02) / 0.34;
        let bend = |t: f64| t.min(1.) * (2. - t.min(1.));
        let mut h = if t > 0. {
            self.tall * bend(t)
        } else {
            -1.15 * bend(-t)
        };
        h += 0.09 * noise(x / 1.9, y / 1.9, sd ^ 0x13);
        let dry = 0.36 + 0.1 * noise(x / 3.1, y / 3.1, sd ^ 0x17);
        let beside = (x - self.trail(y)).abs() + 1.1 * noise(x / 6., y / 6., sd ^ 0x19);
        let way = 1. - smooth(1.6, 5.5, beside);
        h = h.max(lerp(h, dry, way));
        lerp(-MARSH, h, self.open(x, y, 9.)) + MARSH
    }

    /// Above 0 where plants stand together, over about a fifth of the land.
    pub fn grove(&self, x: f64, y: f64) -> f64 {
        let l = (0.09 * self.small()).clamp(9., 46.);
        let ragged = 0.2 * noise(x / 5.3, y / 5.3, self.seed ^ 0xe3);
        noise(x / l, y / l, self.seed ^ 0xe1) + ragged - 0.33
    }
    /// The strip of a coast that the first dunes or the cliffs hide from the
    /// sea. Everywhere on other land.
    pub fn lee(&self, x: f64, y: f64) -> bool {
        let [shore, beach, _] = self.shore;
        let inland = shore + self.bay(x) - y;
        self.kind != Kind::Coast || (2.2 * beach..9. * beach).contains(&inland)
    }

    /// Curve of the shore around its mean line, that of the sea before it.
    pub fn bay(&self, x: f64) -> f64 {
        coastline(x, 240., 0.5, self.seed)
    }
    /// Metres from the shore to the foot of the cliffs.
    pub fn foot(&self, x: f64) -> f64 {
        let beach = self.shore[1];
        beach * (0.95 + 0.6 * noise(x / 41., 1.5, self.seed ^ 0x81))
            + 3. * noise(x / 11., 2.5, self.seed ^ 0x83)
    }
    /// Metres from there to the edge above.
    pub fn face(&self, cell: f64) -> f64 {
        (0.3 * self.tall).max(1.3 * cell)
    }
    /// 1 where cliffs stand behind the beach, 0 where dunes do.
    pub fn crag(&self, x: f64) -> f64 {
        let share = self.shore[2];
        if share <= 0. || share >= 1. {
            return share.clamp(0., 1.);
        }
        let w = self.size[0];
        let e = x / w + 0.07 * noise(x / (0.17 * w), 4.5, self.seed ^ 0x85);
        smooth(-0.05, 0.05, share - 0.5 - e)
    }
    /// Height, metres to the shore and share of the cliffs.
    fn strand(&self, x: f64, y: f64, cell: f64) -> (f64, f64, f64) {
        let [shore, beach, _] = self.shore;
        let sd = self.seed;
        let inland = shore + self.bay(x) - y;
        if inland < 0. {
            return (0., inland, self.crag(x));
        }
        let base = 0.05 * (inland - beach).clamp(0., beach);
        // Hummocks held by grass, lower and wider away from the wind.
        let behind = smooth(beach, 1.8 * beach, inland);
        let far = smooth(2. * beach, 5. * beach, inland);
        let hump = ridged(x / 23., inland / 15., sd ^ 0x91).max(0.);
        let high = (0.22 * self.tall).clamp(1.6, 5.);
        let dune = behind * high * lerp(0.25 + 0.75 * hump * hump, 0.45 + 0.2 * hump, far);
        let hills = far * 1.6 * (1. + rolling(x / 90., y / 90., sd ^ 0x95));
        let soft = base + dune + hills + 0.012 * (inland - 2. * beach).clamp(0., 400.);
        let crag = self.crag(x);
        let mut h = soft;
        if crag > 0. {
            let foot = self.foot(x);
            let face = self.face(cell);
            let top = self.tall * (1. + 0.16 * noise(x / 60., 9.5, sd ^ 0x97))
                + 1.4 * rolling(x / 31., y / 31., sd ^ 0x99)
                + 0.02 * (inland - foot).clamp(0., 200.);
            let up = smooth(0., face, inland - foot);
            h = lerp(soft, lerp(base, top, up), crag);
        }
        (h * self.open(x, y, 22.), inland, crag)
    }

    /// Middle of a volcano and the radius of its foot.
    pub fn vent(&self) -> ([f64; 2], f64) {
        ([0., 0.26 * self.size[1]], 0.27 * self.small())
    }
    /// Radius of the crater and the height of its floor.
    pub fn crater(&self) -> (f64, f64) {
        let (_, foot) = self.vent();
        let r = 0.15 * foot;
        (r, self.rise(0.15) - 0.62 * r)
    }
    fn rise(&self, t: f64) -> f64 {
        self.tall * libm::pow((1. - t).max(0.), 1.75) / libm::pow(0.85, 1.75)
    }
    /// Fields of old lava on the plain, 0..1.
    fn field(&self, x: f64, y: f64) -> f64 {
        let l = (0.13 * self.small()).clamp(14., 90.);
        0.5 + 0.75 * rolling(x / l, y / l, self.seed ^ 0xc1)
    }
    fn cone(&self, x: f64, y: f64) -> f64 {
        let sd = self.seed;
        let ([mx, my], foot) = self.vent();
        let (dx, dy) = (x - mx, y - my);
        let r = dx.hypot(dy);
        let (a, b) = (dx / r.max(1e-6), dy / r.max(1e-6));
        // Ash plain with low humps, and tongues of old lava with a rough top.
        let fields = smooth(0.45, 0.62, self.field(x, y));
        let clod = ridged(x / 9., y / 9., sd ^ 0xd1).max(0.);
        let plain =
            0.5 * (1. + rolling(x / 37., y / 37., sd ^ 0xd3)) + fields * (0.5 + 0.8 * clod * clod);
        let open = self.open(x, y, 16.);
        let plain = plain * open;
        let t = r / foot * (1. + 0.13 * noise(1.4 * a + 9., 1.4 * b, sd ^ 0xd5));
        if t >= 1.35 {
            return plain;
        }
        let (rim, _) = self.crater();
        let depth = smooth(0.12, 0.4, t) * (1. - smooth(0.55, 1.3, t));
        // Gullies start below the rim and get wider downhill.
        let fine = 0.3 * smooth(0.35, 0.7, t);
        let cut = ridged(4.1 * a + 0.5 * t, 4.1 * b, sd ^ 0xd7) * (1. - fine)
            + ridged(8.3 * a, 8.3 * b + 0.9 * t, sd ^ 0xd9) * fine;
        let up = self.rise(t.max(0.15));
        // Never below the plain, however high the cone is.
        let mut h = up - (0.075 * self.tall * depth * cut).min(0.5 * up);
        h += (0.012 * self.tall).min(0.4 * up) * noise(x / 9., y / 9., sd ^ 0xdb);
        // The rim is higher on one side, the crater a bowl with steep walls.
        let lip = 1. - smooth(0.15, 0.3, t);
        h += 0.05 * self.tall * lip * noise(1.1 * a, 1.1 * b + 5., sd ^ 0xdd);
        let inside = smooth(
            0.,
            0.75 * rim,
            rim * (1. + 0.1 * noise(2. * a, 2. * b, sd)) - r,
        );
        // Exactly the floor in the middle, where the lake lies.
        h = lerp(h, self.crater().1, inside);
        // The foot runs out before the clear middle. The crater of a small
        // volcano is close to it and keeps its height.
        let soft = (my - self.clear - 1.4 * rim).clamp(3., 40.);
        h * self.open(x, y, soft) + plain * smooth(0.6, 1., t)
    }

    /// Ways of the lava from the rim down to the plain: x, y and full width.
    /// None of them reaches the middle or the lane along Y.
    pub fn streams(&self, count: usize) -> Vec<Vec<[f64; 3]>> {
        let ([mx, my], foot) = self.vent();
        let (rim, _) = self.crater();
        let wide = (0.016 * self.small()).clamp(2.4, 13.);
        // To both sides of the lane first, then around the cone.
        [-40., 47., -112., 124., 176.]
            .iter()
            .take(count)
            .enumerate()
            .map(|(k, turn)| {
                let salt = self.seed ^ (k as u32 + 1).wrapping_mul(0x9e37_79b9);
                let a = f64::to_radians(turn - 90. + 9. * noise(0.5, k as f64, salt));
                let end = foot * (1.38 + 0.2 * noise(3.5, k as f64, salt));
                let n = 24;
                (0..=n)
                    .map(|i| {
                        let t = f64::from(i) / f64::from(n);
                        let r = lerp(0.8 * rim, end, t);
                        // Loops get wider where the ground is level.
                        let loose = (0.5 + 1.9 * smooth(0.45, 0.8, t)) * smooth(0., 0.15, t);
                        let bend = 0.3 * t * noise(3.2 * t, 1.5, salt)
                            + loose * wide * noise(r / (4.6 * wide), 2.5, salt) / r;
                        let (s, c) = libm::sincos(a + bend);
                        // Pools, narrows and a broad fan at the end.
                        let swell = 1. + 0.42 * noise(8. * t, 5.5, salt);
                        let fan =
                            (1. + 1.3 * smooth(0.8, 0.92, t)) * (1. - 0.86 * smooth(0.92, 1., t));
                        let w = wide * (0.6 + 1.3 * t * t) * swell * fan;
                        [mx + c * r, my + s * r, w]
                    })
                    .collect()
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    pub fn land(kind: Kind) -> Land {
        Land {
            kind,
            size: [400., 400.],
            tall: match kind {
                Kind::Desert => 5.,
                Kind::Swamp => 0.8,
                Kind::Coast => 18.,
                Kind::Volcano => 70.,
            },
            clear: 12.,
            seed: 7,
            shore: [50., 14., 0.5],
        }
    }
    #[test]
    fn heights_have_no_jumps_and_the_middle_is_level() {
        for kind in [Kind::Desert, Kind::Swamp, Kind::Coast, Kind::Volcano] {
            let l = land(kind);
            l.check().unwrap();
            let top = if kind == Kind::Desert { 1.0 } else { 4. };
            for k in 0..4000 {
                let (x, y) = (0.09 * f64::from(k) - 180., 0.071 * f64::from(k) - 150.);
                let step = l.height(x + 0.01, y, 1.) - l.height(x, y, 1.);
                assert!(step.abs() < 0.01 * top, "{kind:?} {x} {y}: {step}");
            }
            assert!(l.height(3., -4., 1.).abs() < 0.05, "{kind:?}");
        }
    }
    #[test]
    fn dunes_rise_slowly_and_fall_at_the_angle_of_rest() {
        let l = land(Kind::Desert);
        let [c, s] = l.wind();
        let (mut up, mut down) = (0f64, 0f64);
        for j in -20..20 {
            for i in 0..4000 {
                let (u, v) = (0.1 * f64::from(i) - 200., 9. * f64::from(j));
                let at = |u: f64| l.height(u * c - v * s, u * s + v * c, 0.5);
                let d = (at(u + 0.1) - at(u)) / 0.1;
                up = up.max(d);
                down = down.max(-d);
            }
        }
        assert!((0.5..0.8).contains(&down), "{down}");
        assert!(up < 0.6 * down, "{up} {down}");
    }
    #[test]
    fn a_swamp_has_water_on_both_sides_of_a_dry_way() {
        let l = land(Kind::Swamp);
        let n = 10_000;
        let wet = (0..n).filter(|k| {
            let (i, j) = (k % 100, k / 100);
            l.height(3.6 * f64::from(i) - 180., 3.6 * f64::from(j) - 180., 1.) < MARSH
        });
        let share = wet.count() as f64 / f64::from(n);
        assert!((0.25..0.6).contains(&share), "{share}");
        for k in -90..90 {
            let y = 2. * f64::from(k);
            assert!(l.height(l.trail(y), y, 1.) > MARSH + 0.1, "{y}");
        }
    }
    #[test]
    fn lava_runs_downhill_beside_the_lane() {
        let l = land(Kind::Volcano);
        for s in l.streams(5) {
            assert!(s.iter().all(|p| p[1] > 60. || p[0].abs() > 12.));
            let h: Vec<_> = s.iter().map(|p| l.height(p[0], p[1], 1.)).collect();
            assert!(h[2] > 0.6 * l.tall && h[24] < 0.1 * l.tall, "{h:?}");
        }
    }
}
