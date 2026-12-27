//! Bodies of water. One description gives the shore, the bed, the level and
//! the current at every position. The terrain, the meshes and the engine
//! export all read it, so they always fit together.
use super::{Result, craft::hash, invalid, net::power, range};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Kind {
    Lake,
    River,
    Sea,
    Canal,
}

/// Positions are local. `at` is the level of the ground around the water.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Basin {
    pub kind: Kind,
    pub at: [f64; 3],
    #[serde(default)]
    pub yaw: f64,
    /// Width and depth on the map. A river takes its course instead.
    #[serde(default)]
    pub size: [f64; 2],
    /// x, y and full width.
    #[serde(default)]
    pub course: Vec<[f64; 3]>,
    #[serde(default)]
    pub falls: usize,
    /// Height of one fall.
    #[serde(default)]
    pub step: f64,
    pub depth: f64,
    /// Strip of bare shore, a walkway for a canal.
    pub bank: f64,
    /// Water below the ground.
    pub drop: f64,
    /// Irregular shore, 0 to 1.
    #[serde(default)]
    pub rough: f64,
    /// Height of waves in metres.
    #[serde(default)]
    pub waves: f64,
    pub speed: f64,
    /// Stands on a floor instead of lying in the ground.
    #[serde(default)]
    pub raised: f64,
    pub seed: u32,
    /// Largest squares of the terrain along the shore. 0 leaves them whole.
    #[serde(default, skip_serializing_if = "whole")]
    pub fine: f64,
    /// Height of the ground at each point of a course that runs downhill.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub grade: Vec<f64>,
    /// A bed without lumps. The wide net of a sea on the horizon would show
    /// them elsewhere than the ground to stand on.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub even: bool,
    /// Material of the surface.
    pub water: String,
}

fn whole(fine: &f64) -> bool {
    *fine == 0.
}

/// One position of a body of water.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Spot {
    /// Metres to the shore, positive in the water.
    pub inside: f64,
    /// Ground level of this place above `at`.
    pub level: f64,
    pub flow: [f64; 2],
    /// The same level with gentle slopes beside the falls.
    pub ramp: f64,
    /// Width of the bare shore here.
    pub bank: f64,
    /// Metres since the last fall, negative above the next one.
    pub fall: f64,
}

/// A station of a river.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Station {
    pub at: [f64; 2],
    pub dir: [f64; 2],
    pub half: f64,
    /// Distance to the left from the smooth course.
    pub shift: f64,
    pub level: f64,
    pub run: f64,
}

#[derive(Clone, Debug)]
pub(crate) struct Plan {
    pub basin: Basin,
    /// Shore of a lake, counterclockwise.
    pub shore: Vec<[f64; 2]>,
    pub stations: Vec<Station>,
    /// Lips of the falls: position in metres along the river.
    pub lips: Vec<f64>,
    /// Water farther away from its middle than this stays below `inside`.
    reach: f64,
    frame: [[f64; 2]; 2],
    phases: [f64; 6],
    turn: [f64; 2],
}

fn smooth(t: f64) -> f64 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
/// Places of the waves of a shore.
fn phases(seed: u32) -> [f64; 6] {
    std::array::from_fn(|i| {
        f64::from(hash(seed ^ (i as u32 + 3).wrapping_mul(0x9e37_79b9))) / 4_294_967_296.
            * std::f64::consts::TAU
    })
}
/// The curve of a coast that is rough by the share `r`.
pub(crate) fn coastline(x: f64, w: f64, r: f64, seed: u32) -> f64 {
    curve(x, w, r, &phases(seed))
}
fn curve(x: f64, w: f64, r: f64, phases: &[f64; 6]) -> f64 {
    let wave = |k: f64, i: usize| libm::sin(x / w * k + phases[i]);
    r * w * (0.035 * wave(5., 0) + 0.018 * wave(11., 1) + 0.007 * wave(23., 2))
}
/// Waters whose levels differ by more do not flow into each other.
const APART: f64 = 0.3;
/// Smooth value noise in -1..1.
pub(crate) fn noise(x: f64, y: f64, seed: u32) -> f64 {
    let (i, j) = (x.floor(), y.floor());
    let f = |a: f64, b: f64| {
        let k = hash((a as i32 as u32).wrapping_mul(0x8029_db1d) ^ seed)
            ^ (b as i32 as u32).wrapping_mul(0x9e37_79b9);
        f64::from(hash(k)) / 2_147_483_648. - 1.
    };
    let (t, s) = (smooth(x - i), smooth(y - j));
    let a = f(i, j) * (1. - t) + f(i + 1., j) * t;
    let b = f(i, j + 1.) * (1. - t) + f(i + 1., j + 1.) * t;
    a * (1. - s) + b * s
}

impl Basin {
    pub fn plan(self) -> Result<Plan> {
        let bad = |why| Err(invalid("water", why));
        range("water.depth", self.depth, 0.02, 60.)?;
        range("water.bank", self.bank, 0.05, 200.)?;
        range("water.drop", self.drop, 0., 20.)?;
        range("water.rough", self.rough, 0., 1.)?;
        range("water.waves", self.waves, 0., 3.)?;
        range("water.speed", self.speed, 0., 20.)?;
        range("water.raised", self.raised, 0., 5.)?;
        range("water.fine", self.fine, 0., 50.)?;
        range("water.yaw", self.yaw, -360_000., 360_000.)?;
        if self.at.iter().any(|v| v.abs() > 1_000_000.) {
            return bad("position out of bounds");
        }
        if self.kind == Kind::River {
            range("water.step", self.step, 0., 20.)?;
            if !(2..=64).contains(&self.course.len()) || self.falls > 8 {
                return bad("a river needs 2 to 64 points and at most 8 falls");
            }
            if self
                .course
                .iter()
                .any(|p| p[0].abs() > 4000. || p[1].abs() > 4000. || !(0.3..=200.).contains(&p[2]))
            {
                return bad("use a river width of 0.3 to 200 m within 4000 m");
            }
            if !self.grade.is_empty()
                && (self.grade.len() != self.course.len()
                    || self.falls > 0
                    || self.grade.iter().any(|z| z.abs() > 4000.))
            {
                return bad(
                    "a course that runs downhill needs one height for each point and no falls",
                );
            }
        } else if self.size.iter().any(|v| !(0.5..=4000.).contains(v)) {
            return bad("use a size of 0.5 to 4000 m");
        }
        let (s, c) = libm::sincos(self.yaw.to_radians());
        let phases = phases(self.seed);
        let mut plan = Plan {
            shore: vec![],
            stations: vec![],
            lips: vec![],
            reach: 0.,
            frame: [[0.; 2]; 2],
            phases,
            turn: [c, s],
            basin: self,
        };
        match plan.basin.kind {
            Kind::Lake => plan.outline(),
            Kind::River => plan.course()?,
            Kind::Sea | Kind::Canal => {}
        }
        let half = plan.basin.size.map(|v| 0.5 * v);
        plan.reach = match plan.basin.kind {
            Kind::Lake | Kind::Canal => half[0].min(half[1]),
            Kind::Sea => plan.basin.size[1],
            Kind::River => plan.stations.iter().fold(0., |m: f64, s| m.max(s.half)),
        };
        plan.frame = plan.measure();
        Ok(plan)
    }
}

/// Distance to a segment and the position along it, 0 to 1.
fn segment(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> (f64, f64) {
    let [dx, dy] = [b[0] - a[0], b[1] - a[1]];
    let [px, py] = [p[0] - a[0], p[1] - a[1]];
    let t = ((px * dx + py * dy) / (dx * dx + dy * dy).max(1e-12)).clamp(0., 1.);
    (libm::hypot(px - dx * t, py - dy * t), t)
}

impl Plan {
    fn outline(&mut self) {
        let n = 144;
        let b = &self.basin;
        let mut points: Vec<[f64; 2]> = (0..n)
            .map(|i| {
                let a = std::f64::consts::TAU * f64::from(i) / f64::from(n);
                let wave =
                    |k: usize, size: f64| size * libm::sin(k as f64 * a + self.phases[k - 2]);
                let r = 1.
                    + b.rough
                        * (wave(2, 0.3)
                            + wave(3, 0.3)
                            + wave(4, 0.12)
                            + wave(5, 0.13)
                            + wave(7, 0.05));
                let (s, c) = libm::sincos(a);
                [r.max(0.25) * c, r.max(0.25) * s]
            })
            .collect();
        for k in 0..2 {
            let lo = points.iter().fold(f64::INFINITY, |m, p| m.min(p[k]));
            let hi = points.iter().fold(f64::NEG_INFINITY, |m, p| m.max(p[k]));
            for p in &mut points {
                // Keep the origin inside. Only the size is adjusted.
                p[k] *= b.size[k] / (hi - lo);
            }
        }
        self.shore = points;
    }

    /// A smooth curve through the points of a river.
    fn course(&mut self) -> Result<()> {
        let b = &self.basin;
        let at = |i: isize| b.course[i.clamp(0, b.course.len() as isize - 1) as usize];
        let mut points: Vec<[f64; 3]> = vec![];
        let mut levels = vec![];
        let grade = |i: usize| b.grade.get(i).copied().unwrap_or(0.);
        for i in 0..b.course.len() as isize - 1 {
            let [p, q, r, s] = [at(i - 1), at(i), at(i + 1), at(i + 2)];
            let length = libm::hypot(r[0] - q[0], r[1] - q[1]);
            if length < 0.2 {
                return Err(invalid(
                    "water",
                    "neighbouring points of a river are too close",
                ));
            }
            let step = (0.22 * q[2].min(r[2])).clamp(0.3, 3.);
            let n = (length / step).ceil().min(400.) as usize;
            for j in 0..n {
                let t = j as f64 / n as f64;
                let i = i as usize;
                levels.push(grade(i) + (grade(i + 1) - grade(i)) * t);
                points.push(std::array::from_fn(|k| {
                    0.5 * (2. * q[k]
                        + (r[k] - p[k]) * t
                        + (2. * p[k] - 5. * q[k] + 4. * r[k] - s[k]) * t * t
                        + (3. * q[k] - p[k] - 3. * r[k] + s[k]) * t * t * t)
                }));
            }
        }
        points.push(at(b.course.len() as isize - 1));
        levels.push(grade(b.course.len() - 1));
        if points.len() > 1200 {
            return Err(invalid("water", "the river is too long for its width"));
        }
        relax(&mut points)?;
        let mut run = 0.;
        let mut stations = Vec::with_capacity(points.len());
        for (i, p) in points.iter().enumerate() {
            let a = points[i.saturating_sub(1)];
            let c = points[(i + 1).min(points.len() - 1)];
            let d = [c[0] - a[0], c[1] - a[1]];
            let l = libm::hypot(d[0], d[1]).max(1e-9);
            if i > 0 {
                run += libm::hypot(p[0] - a[0], p[1] - a[1]);
            }
            // Both banks wander on their own.
            let wide = 0.5 * p[2].max(0.2);
            let edge = |salt: u32| {
                let wave = noise(run * 0.8 / p[2], 7.5, b.seed ^ salt)
                    + 0.55 * noise(run * 2.1 / p[2], 3.5, b.seed ^ salt);
                wide * (1. + 0.42 * b.rough * wave)
            };
            let [left, right] = [edge(0), edge(0x3f1)];
            let dir = d.map(|v| v / l);
            let shift = 0.5 * (left - right);
            stations.push(Station {
                at: [p[0] - dir[1] * shift, p[1] + dir[0] * shift],
                dir,
                half: 0.5 * (left + right),
                shift,
                level: 0.,
                run,
            });
        }
        // Falls divide the river into even reaches.
        self.lips = (0..b.falls)
            .map(|i| run * (i as f64 + 0.62) / (b.falls as f64 + 0.62))
            .collect();
        for (s, level) in stations.iter_mut().zip(levels) {
            s.level = if b.grade.is_empty() {
                Self::height(&self.lips, b.step, s.run)
            } else {
                level
            };
        }
        self.stations = stations;
        Ok(())
    }
    /// The lower end of a river lies at `at`.
    pub fn height(lips: &[f64], step: f64, run: f64) -> f64 {
        step * lips.iter().filter(|&&l| run < l).count() as f64
    }

    /// The level of the ground at a place along the river.
    pub fn level(&self, run: f64) -> f64 {
        if self.basin.grade.is_empty() {
            return Self::height(&self.lips, self.basin.step, run);
        }
        let all = &self.stations;
        let i = all
            .partition_point(|s| s.run <= run)
            .clamp(1, all.len() - 1);
        let (a, b) = (&all[i - 1], &all[i]);
        let t = ((run - a.run) / (b.run - a.run).max(1e-9)).clamp(0., 1.);
        a.level + (b.level - a.level) * t
    }
    /// Nobody can stand in it.
    pub fn lava(&self) -> bool {
        self.basin.water.ends_with("Lava")
    }

    /// Level beside a river. A fall runs out into a slope that starts at its
    /// lip and gets longer away from the water.
    pub fn ramp(&self, run: f64, inside: f64) -> f64 {
        let b = &self.basin;
        if !b.grade.is_empty() {
            return self.level(run);
        }
        let wide = 0.8 + 1.6 * (-inside - 0.5 * b.bank).max(0.);
        let part = |l: &f64| smooth(1. + (l - run) / wide);
        b.step * self.lips.iter().map(part).sum::<f64>()
    }
    /// Broad parts of a shore grow by up to about three times this width.
    fn bar(&self) -> f64 {
        let usual = self.basin.bank.min(1.1);
        match self.basin.kind {
            Kind::River => usual.max(0.35 * self.reach.min(8.)),
            _ => 1.3 * usual,
        }
    }
    /// Bare shore from place to place: narrow parts and broad bars in turn.
    fn shore_width(&self, x: f64, y: f64, salt: u32) -> f64 {
        let b = &self.basin;
        if b.raised > 0. || b.rough == 0. {
            return b.bank;
        }
        let seed = b.seed ^ salt;
        let n = 0.5 + 0.35 * noise(x, y, seed) + 0.15 * noise(2.7 * x, 2.7 * y, seed ^ 5);
        b.bank + b.rough * self.bar() * (0.5 * n + 2.8 * smooth((n - 0.42) / 0.36))
    }
    /// The same beside a river, on its left or right.
    pub fn river_bank(&self, run: f64, left: bool) -> f64 {
        let long = 2. + 1.5 * self.reach;
        self.shore_width(run / long, 0.5, if left { 0x2a1 } else { 0x77b })
    }
    /// The same in a direction from the middle of a lake.
    pub fn lake_bank(&self, p: [f64; 2]) -> f64 {
        let k = self.reach / (3. + 0.4 * self.reach) / libm::hypot(p[0], p[1]).max(1e-6);
        self.shore_width(p[0] * k, p[1] * k, 0x2a1)
    }
    /// The bare shore is nowhere wider.
    fn widest(&self) -> f64 {
        let b = &self.basin;
        match b.kind {
            Kind::Lake | Kind::River => b.bank + 3.3 * b.rough * self.bar(),
            Kind::Sea | Kind::Canal => b.bank,
        }
    }
    /// Side of the squares of the terrain along the shore.
    fn grain(&self, step: f64) -> f64 {
        step / f64::from(1 << self.splits(step))
    }
    fn splits(&self, step: f64) -> u8 {
        if self.basin.fine > 0. && self.basin.raised == 0. {
            power(step, self.basin.fine)
        } else {
            0
        }
    }

    /// The bed bends where the beach of a wide sea meets the water. The ground
    /// to stand on splits its cells there, the hidden one does not need to.
    fn bends(&self, step: f64) -> u8 {
        if self.basin.even { power(step, 1.6) } else { 0 }
    }

    /// The shoreline of a sea over its width.
    fn coast(&self, x: f64) -> f64 {
        let r = self.basin.rough;
        let w = self.basin.size[0].min(240.).min(2. * self.basin.size[1]);
        curve(x, w, r, &self.phases)
    }

    pub fn local(&self, x: f64, y: f64) -> [f64; 2] {
        let [c, s] = self.turn;
        let [x, y] = [x - self.basin.at[0], y - self.basin.at[1]];
        [c * x + s * y, c * y - s * x]
    }
    pub fn world(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        let [c, s] = self.turn;
        [
            self.basin.at[0] + c * x - s * y,
            self.basin.at[1] + s * x + c * y,
        ]
    }

    pub fn spot(&self, p: [f64; 2]) -> Spot {
        let b = &self.basin;
        match b.kind {
            Kind::Lake => {
                let mut near = f64::INFINITY;
                let mut odd = false;
                for (i, &a) in self.shore.iter().enumerate() {
                    let c = self.shore[(i + 1) % self.shore.len()];
                    near = near.min(segment(p, a, c).0);
                    if (a[1] > p[1]) != (c[1] > p[1])
                        && p[0] < (c[0] - a[0]) * (p[1] - a[1]) / (c[1] - a[1]) + a[0]
                    {
                        odd = !odd;
                    }
                }
                let r = libm::hypot(p[0], p[1]).max(1e-6);
                Spot {
                    inside: if odd { near } else { -near },
                    bank: self.lake_bank(p),
                    flow: [-p[1] / r, p[0] / r],
                    ..Spot::default()
                }
            }
            Kind::Sea => Spot {
                inside: p[1] - self.coast(p[0]),
                bank: b.bank,
                flow: [0., -1.],
                ..Spot::default()
            },
            Kind::Canal => {
                let d = [0.5 * b.size[0] - p[0].abs(), 0.5 * b.size[1] - p[1].abs()];
                let inside = if d[0] >= 0. && d[1] >= 0. {
                    d[0].min(d[1])
                } else {
                    -libm::hypot(d[0].min(0.), d[1].min(0.))
                };
                let flow = if b.size[1] >= b.size[0] {
                    [0., -1.]
                } else {
                    [-1., 0.]
                };
                Spot {
                    inside,
                    bank: b.bank,
                    flow,
                    ..Spot::default()
                }
            }
            Kind::River => {
                let mut best = (f64::NEG_INFINITY, 0, 0.);
                for (i, w) in self.stations.windows(2).enumerate() {
                    let (d, t) = segment(p, w[0].at, w[1].at);
                    let inside = w[0].half + (w[1].half - w[0].half) * t - d;
                    if inside > best.0 {
                        best = (inside, i, t);
                    }
                }
                let (inside, i, t) = best;
                let [a, c] = [self.stations[i], self.stations[i + 1]];
                let run = a.run + (c.run - a.run) * t;
                let fall = self
                    .lips
                    .iter()
                    .map(|l| run - l)
                    .min_by(|x, y| x.abs().total_cmp(&y.abs()))
                    .unwrap_or(f64::INFINITY);
                Spot {
                    inside,
                    level: self.level(run),
                    ramp: self.ramp(run, inside),
                    bank: {
                        let [x, y] = [p[0] - a.at[0], p[1] - a.at[1]];
                        self.river_bank(run, a.dir[0] * y - a.dir[1] * x > 0.)
                    },
                    flow: std::array::from_fn(|k| a.dir[k] + (c.dir[k] - a.dir[k]) * t),
                    fall,
                }
            }
        }
    }

    /// Height of the visible bed and shore above the ground level.
    pub fn bed(&self, p: [f64; 2], s: Spot) -> f64 {
        let b = &self.basin;
        let d = s.inside;
        if b.kind == Kind::Canal {
            return if d > 0. { -b.drop - b.depth } else { 0. };
        }
        let lump = if b.even {
            0.
        } else {
            noise(p[0] * 1.3, p[1] * 1.3, b.seed ^ 77) * 0.6
                + noise(p[0] * 3.1, p[1] * 3.1, b.seed ^ 91) * 0.4
        };
        let z = if d > 0. {
            let width = match b.kind {
                Kind::River => 0.85 * self.reach,
                Kind::Sea => 14. * b.depth,
                _ => (0.9 * self.reach).min(5. * b.depth + 1.),
            };
            // Behind a fall the water has dug a deeper pool.
            let pool = if b.kind == Kind::River && b.step > 0. {
                0.5 * libm::exp(-(s.fall.max(0.) / (0.8 * self.reach)).powi(2))
                    * f64::from(u8::from(s.fall >= 0.))
            } else {
                0.
            };
            let t = (d / width).min(1.);
            let rise = lump * (0.12 * b.depth).min(0.14) * (d / 0.5).min(1.);
            -b.drop - b.depth * (1. + pool) * t * (2. - t) + rise
        } else {
            // Out of the water, over a low edge and down below the grass.
            let edge = s.bank * (1. + 0.12 * lump);
            let t = -d / edge;
            let top = b.drop + 0.05 + 0.03 * lump;
            let out = 0.35 + b.raised;
            -b.drop + top * smooth(t / 0.62) - (out + 0.05) * smooth((t - 0.94) / 0.4)
        };
        // The banks beside a fall slope down behind its lip.
        let beside = smooth(-d / (0.35 * b.bank).min(0.6));
        s.level + (s.ramp - s.level) * beside + z
    }

    /// Visible water. Waves are the state at time 0.
    pub fn surface(&self, p: [f64; 2], s: Spot) -> f64 {
        s.level - self.basin.drop + self.wave(p, s.inside, 0.)
    }

    /// The same sum of sines as in the engine shader.
    pub fn wave(&self, p: [f64; 2], inside: f64, time: f64) -> f64 {
        let b = &self.basin;
        let a = b.waves;
        if a == 0. {
            return 0.;
        }
        let sin = libm::sin;
        if b.kind != Kind::Sea {
            let edge = (inside / 1.5).clamp(0., 1.);
            return a
                * edge
                * (0.5 * sin(p[0] * 0.9 + p[1] * 0.5 + time * 1.1)
                    + 0.3 * sin(p[1] * 1.7 - p[0] * 0.6 + time * 1.5)
                    + 0.2 * sin(p[0] * 2.9 + p[1] * 1.1 - time * 2.1));
        }
        // Rollers come in towards the shore, grow and run out on the beach.
        let bend = 0.9 * sin(p[0] * 0.11) + 0.5 * sin(p[0] * 0.27 + 1.3);
        let far = smooth((inside - 14.) / 30.);
        let near = smooth(inside / 5.);
        let roll = 0.5 + 0.5 * sin(inside * 0.62 + bend + time * 1.05);
        let swell = 0.5 * sin(p[0] * 0.21 + p[1] * 0.33 + time * 0.9)
            + 0.3 * sin(p[0] * 0.53 - p[1] * 0.24 + time * 1.3)
            + 0.2 * sin(p[0] * 0.17 + p[1] * 0.81 + time * 1.6);
        a * (near * (1. - 0.72 * far) * (1.9 * roll * roll * roll - 0.45)
            + 0.55 * far * swell
            + 0.4 * (1. - near) * sin(bend + time * 1.05))
    }
}

/// All waters of a scene, prepared once and shared by the terrain tiles.
#[derive(Clone, Debug, Default)]
pub(crate) struct Waters(pub Arc<Vec<Plan>>);

impl Serialize for Waters {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.collect_seq(self.0.iter().map(|p| &p.basin))
    }
}
impl<'de> Deserialize<'de> for Waters {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        let list: Vec<Basin> = crate::document::value::bounded::<_, _, 32>(d)?;
        let plans = list.into_iter().map(Basin::plan);
        let plans = plans.collect::<Result<Vec<_>>>();
        plans
            .map(|p| Self(Arc::new(p)))
            .map_err(|e| serde::de::Error::custom(e.text()))
    }
}

/// Free space between the drawn terrain and the bed above it.
const GAP: f64 = 0.3;
/// Up to this share of the shore no terrain comes to light.
const HIDDEN: f64 = 0.3;

impl Waters {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    /// Level the terrain around each water and lower it below. `cell` is the
    /// distance of its samples. `walk` asks for the ground to stand on.
    pub fn shape(&self, mut h: f64, at: [f64; 2], cell: f64, relief: f64, walk: bool) -> f64 {
        // Level of the water whose bed is already here.
        let mut bed: Option<f64> = None;
        for plan in self.0.iter() {
            let b = &plan.basin;
            if b.raised > 0. {
                continue;
            }
            let p = plan.local(at[0], at[1]);
            let fade = (3. * relief).max(8.) + 3. * b.step * b.falls as f64;
            if plan.outside(p) > plan.widest() + fade {
                continue;
            }
            let s = plan.spot(p);
            let out = -s.inside;
            let ground = b.at[2] + s.ramp;
            // The slope beside a water at another height would bury this one.
            if out >= 0. && bed.is_some_and(|z| (z - ground).abs() > APART) {
                continue;
            }
            // Samples right behind the edge stay level, so that a smooth line
            // of the shore and not the grid ends the grass.
            let fine = plan.grain(cell);
            let edge = (0.88 * s.bank - 1.2 * fine).max(0.4 * s.bank);
            if out >= edge {
                h = ground + (h - ground) * smooth((out - s.bank).max(0.) / fade);
                // The upper beach lies a little above the ground.
                if walk && b.even {
                    h = h.max(b.at[2] + plan.bed(p, s));
                }
                continue;
            }
            bed = Some(ground);
            if walk && b.kind != Kind::Canal {
                h = b.at[2] + plan.bed(p, s);
                continue;
            }
            // The next sample outwards may lie on the grass. Stay below the
            // bed all the way to it.
            let next = if out < HIDDEN * s.bank { cell } else { fine };
            let deep = Spot {
                inside: s.inside + 0.7 * next,
                ..s
            };
            let low = plan.bed(p, s).min(plan.bed(p, deep)) - GAP;
            h = b.at[2]
                + if b.kind == Kind::Canal {
                    -b.drop - b.depth - GAP
                } else {
                    low
                };
        }
        h
    }
    /// 0 on the banks of a water, 1 from `soft` metres beside them on.
    pub fn dry(&self, x: f64, y: f64, soft: f64) -> f64 {
        let near = |plan: &Plan| {
            let p = plan.local(x, y);
            if plan.basin.raised > 0. || plan.outside(p) > plan.widest() + soft {
                return 1.;
            }
            let s = plan.spot(p);
            smooth((-s.inside - s.bank) / soft)
        };
        self.0.iter().map(near).fold(1., f64::min)
    }
    /// True where nothing should grow or stand.
    pub fn wet(&self, x: f64, y: f64, margin: f64) -> bool {
        self.0.iter().any(|plan| {
            let p = plan.local(x, y);
            // A margin below zero counts from the water, not from bars.
            if margin < 0. {
                let edge = plan.basin.bank + margin;
                return plan.outside(p) <= edge && plan.spot(p).inside > -edge;
            }
            plan.outside(p) <= plan.widest() + margin && {
                let s = plan.spot(p);
                s.inside > -s.bank - margin
            }
        })
    }
    /// Whether the water itself covers a place or ends closer than `margin`.
    pub fn under(&self, x: f64, y: f64, margin: f64) -> bool {
        self.0.iter().any(|plan| {
            let p = plan.local(x, y);
            plan.outside(p) <= plan.widest() + margin && plan.spot(p).inside > -margin
        })
    }
    /// Distance inside the next lava, negative beside it, within this reach.
    pub fn lava(&self, x: f64, y: f64, reach: f64) -> f64 {
        let near = self.0.iter().filter(|plan| plan.lava()).filter_map(|plan| {
            let p = plan.local(x, y);
            (plan.outside(p) <= reach).then(|| plan.spot(p).inside)
        });
        near.fold(f64::NEG_INFINITY, f64::max)
    }
    /// Whether any cell of a ground splits.
    pub fn split(&self, step: f64) -> bool {
        self.0.iter().any(|p| p.splits(step).max(p.bends(step)) > 0)
    }
    /// How often a cell splits. Its middle is given in metres. `walk`
    /// asks for the ground to stand on.
    pub fn power(&self, x: f64, y: f64, step: f64, walk: bool) -> u8 {
        // From the middle to a corner, a little more where a river widens.
        let half = 0.75 * step;
        let near = |plan: &Plan| {
            let power = plan.splits(step);
            let bends = if walk { plan.bends(step) } else { 0 };
            let p = plan.local(x, y);
            let slope = if plan.lips.is_empty() {
                0.
            } else {
                1.25 * step
            };
            if power.max(bends) == 0 || plan.outside(p) > plan.widest() + slope + half {
                return 0;
            }
            let s = plan.spot(p);
            let out = -s.inside;
            // The slopes beside a fall are short close to the water.
            let steep = s.fall.abs() < 2. * step + 0.8 && out < s.bank + slope + half;
            let edge = out > HIDDEN * s.bank - half && out < s.bank + half;
            let power = if edge || steep && out > 0. { power } else { 0 };
            power.max(if out.abs() < half { bends } else { 0 })
        };
        self.0.iter().map(near).max().unwrap_or(0)
    }
}
impl Plan {
    /// A lower bound of the distance to the water.
    fn outside(&self, p: [f64; 2]) -> f64 {
        let b = &self.basin;
        match b.kind {
            Kind::Sea => self.coast(p[0]) - p[1],
            _ => {
                let [lo, hi] = self.frame;
                let d = |k: usize| (lo[k] - p[k]).max(p[k] - hi[k]).max(0.);
                libm::hypot(d(0), d(1))
            }
        }
    }
    /// Smallest box around the water on the map, in local metres.
    pub fn frame(&self) -> [[f64; 2]; 2] {
        self.frame
    }
    fn measure(&self) -> [[f64; 2]; 2] {
        let b = &self.basin;
        let [w, d] = b.size.map(|v| 0.5 * v);
        let points: Vec<[f64; 2]> = match b.kind {
            Kind::Lake => self.shore.clone(),
            Kind::Canal => vec![[-w, -d], [w, d]],
            Kind::Sea => {
                let low = (0..=64)
                    .map(|i| self.coast(w * (f64::from(i) / 32. - 1.)))
                    .fold(f64::INFINITY, f64::min);
                vec![[-w, low - 3.], [w, b.size[1]]]
            }
            Kind::River => self
                .stations
                .iter()
                .flat_map(|s| {
                    [-s.half, s.half].map(|h| [s.at[0] - s.dir[1] * h, s.at[1] + s.dir[0] * h])
                })
                .collect(),
        };
        let mut frame = [[f64::INFINITY; 2], [f64::NEG_INFINITY; 2]];
        for p in points {
            for k in 0..2 {
                frame[0][k] = frame[0][k].min(p[k]);
                frame[1][k] = frame[1][k].max(p[k]);
            }
        }
        frame
    }
    /// Position on the coast of a sea, `inside` metres into the water.
    pub fn beach(&self, x: f64, inside: f64) -> [f64; 2] {
        [x, self.coast(x) + inside]
    }
    pub fn reach(&self) -> f64 {
        self.reach
    }
}

/// Round off bends that are too narrow for the width of the river.
fn relax(points: &mut [[f64; 3]]) -> Result<()> {
    let n = points.len();
    for _ in 0..3000 {
        let sharp = (1..n - 1).any(|i| {
            let d = |a: [f64; 3], b: [f64; 3]| [b[0] - a[0], b[1] - a[1]];
            let (u, v) = (d(points[i - 1], points[i]), d(points[i], points[i + 1]));
            let turn = libm::atan2(u[0] * v[1] - u[1] * v[0], u[0] * v[0] + u[1] * v[1]);
            let length = 0.5 * (libm::hypot(u[0], u[1]) + libm::hypot(v[0], v[1]));
            turn.abs() * 0.7 * points[i][2] > length
        });
        if !sharp {
            return Ok(());
        }
        let old = points.to_vec();
        for i in 1..n - 1 {
            for k in 0..2 {
                points[i][k] = 0.5 * old[i][k] + 0.25 * (old[i - 1][k] + old[i + 1][k]);
            }
        }
    }
    Err(invalid(
        "water",
        "the river bends too sharply for its width, move the points of its course apart",
    ))
}
