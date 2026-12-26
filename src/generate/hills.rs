//! Hills and hollows that a script raises: a level top with slopes that run
//! out into the ground around them.
use super::{Result, invalid, relief::smooth, terrain::noise};
use serde::{Deserialize, Serialize};

/// Hills of one scene.
pub(crate) const MAX_HILLS: usize = 64;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Hill {
    pub at: [f64; 2],
    #[serde(default)]
    pub yaw: f64,
    /// Width and depth of the level top.
    pub top: [f64; 2],
    /// Its height in the world.
    pub level: f64,
    /// Steepest rise of the sides.
    pub slope: f64,
}
impl Hill {
    pub fn check(&self) -> Result<()> {
        let near = |v: &f64| v.abs() <= 1e6;
        if !self.at.iter().chain([&self.yaw, &self.level]).all(near)
            || !self.top.iter().all(|v| (1.0..=4000.).contains(v))
            || !(0.02..=4.).contains(&self.slope)
        {
            return Err(invalid(
                "ground.hills",
                "expected a top of 1 to 4000 m and a slope of 0.02 to 4",
            ));
        }
        Ok(())
    }
    /// Metres to the edge of the top, whose corners are round. 0 on it.
    pub fn away(&self, x: f64, y: f64) -> f64 {
        let (s, c) = libm::sincos(self.yaw.to_radians());
        let [x, y] = [x - self.at[0], y - self.at[1]];
        let round = 0.3 * self.top[0].min(self.top[1]);
        let [u, v] = [c * x + s * y, c * y - s * x];
        let [u, v] = [(u, 0), (v, 1)].map(|(p, k)| (p.abs() + round - 0.5 * self.top[k]).max(0.));
        (libm::hypot(u, v) - round).max(0.)
    }
    /// The edge of the top bends over this many metres.
    fn shoulder(&self) -> f64 {
        (0.25 * self.top[0].min(self.top[1])).min(4.)
    }
    /// How far the side may lie from the top at a distance from it.
    fn drop(&self, x: f64, y: f64, away: f64) -> f64 {
        let r = self.shoulder();
        let deep = self.slope * (libm::hypot(away, r) - r);
        if deep <= 0. {
            return 0.;
        }
        // Some sides run out further than others. The same all the way down a
        // side, so that no spot is much steeper than asked for.
        let [u, v] = [x - self.at[0], y - self.at[1]];
        let far = libm::hypot(u, v).max(1e-9);
        let [i, j] = self.at.map(|v| 0.37 * v);
        let wave = noise(i + 1.3 * u / far, j + 1.3 * v / far, 0x5eed) + 0.5;
        deep * (1. - 0.3 * smooth(0.2, 0.8, wave))
    }
    /// No slope is longer than this for a height between top and ground.
    pub fn reach(&self, height: f64) -> f64 {
        let r = self.shoulder();
        let long = (height.abs() + FOOT) / (0.7 * self.slope) + r;
        (long * long - r * r).sqrt()
    }
    pub fn shape(&self, h: f64, x: f64, y: f64) -> f64 {
        let off = h - self.level;
        let away = self.away(x, y);
        if away > self.reach(off) {
            return h;
        }
        let (a, b) = (off.abs(), self.drop(x, y, away));
        // The foot runs out softly into the ground.
        let soft = FOOT.min(2. * a).min(2. * b);
        let near = (soft - (a - b).abs()).max(0.);
        if near == 0. && a <= b {
            return h;
        }
        let ease = if soft > 0. {
            0.25 * near * near / soft
        } else {
            0.
        };
        self.level + (a.min(b) - ease).copysign(off)
    }
}
/// Metres of height over which the foot of a slope bends.
const FOOT: f64 = 2.5;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hill_is_level_above_and_runs_out_into_the_ground() {
        for (level, slope, top) in [
            (14., 0.35, [80., 60.]),
            (-6., 0.35, [80., 60.]),
            (40., 0.6, [20., 26.]),
            (1., 0.2, [80., 60.]),
        ] {
            let hill = Hill {
                at: [5., -3.],
                yaw: 25.,
                top,
                level,
                slope,
            };
            hill.check().unwrap();
            assert_eq!(hill.shape(0.3, 5., -3.), level);
            let far = hill.reach(level) + 51.;
            for k in 0..72 {
                let (s, c) = libm::sincos(f64::from(k * 5).to_radians());
                let at = |d: f64| hill.shape(0., 5. + c * d, -3. + s * d);
                assert_eq!(at(far), 0.);
                let steps = (far * 4.) as usize;
                for i in 0..steps {
                    let [a, b] = [i, i + 1].map(|i| at(0.25 * i as f64));
                    // It only falls, and never steeper than it says.
                    assert!((b - a) * level.signum() < 1e-9, "{level} {k} {i}");
                    assert!((b - a).abs() <= 0.25 * slope * 1.12, "{level} {k} {i}");
                }
            }
        }
    }
}
