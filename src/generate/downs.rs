//! Soft wooded hills around a ground. They begin at its edge with a grassy
//! bank and share one function with the trees that stand on them.
use super::basin::noise;
use super::relief::smooth;

/// Height of the bank, too steep to walk up.
pub(crate) const BANK: f64 = 3.;

pub(crate) struct Downs {
    /// Of the ground in their middle.
    pub size: [f64; 2],
    pub tall: f64,
    /// Width of the hills.
    pub reach: f64,
    pub seed: u32,
    /// Heights of the ground along its edge, the same distance apart, from
    /// the corner -X -Y on to the right.
    pub foot: Vec<f64>,
}
impl Downs {
    pub fn around(&self) -> f64 {
        2. * (self.size[0] + self.size[1])
    }
    /// The place on the edge at a length along it, and the way out from there.
    pub fn edge(&self, t: f64) -> ([f64; 2], [f64; 2]) {
        let [w, d] = self.size;
        let [x, y] = [0.5 * w, 0.5 * d];
        match t {
            t if t < w => ([t - x, -y], [0., -1.]),
            t if t < w + d => ([x, t - w - y], [1., 0.]),
            t if t < 2. * w + d => ([x - (t - w - d), y], [0., 1.]),
            t => ([-x, y - (t - 2. * w - d)], [-1., 0.]),
        }
    }
    /// Height of the ground at the nearest place of the edge, and how far away
    /// that is.
    fn near(&self, x: f64, y: f64) -> (f64, f64) {
        let [w, d] = self.size;
        let [a, b] = [0.5 * w, 0.5 * d];
        let [u, v] = [x.clamp(-a, a), y.clamp(-b, b)];
        let gaps = [v + b, a - u, b - v, u + a];
        let side = (0..4).fold(0, |m, i| if gaps[i] < gaps[m] { i } else { m });
        let t = match side {
            0 => u + a,
            1 => w + v + b,
            2 => w + d + a - u,
            _ => 2. * w + d + b - v,
        };
        let n = self.foot.len();
        if n == 0 {
            return (0., (x - u).hypot(y - v));
        }
        let t = t / self.around() * n as f64;
        let (i, part) = (t.floor(), t - t.floor());
        let at = |i: usize| self.foot[i % n];
        let i = i as usize;
        let foot = at(i) + (at(i + 1) - at(i)) * part;
        (foot, (x - u).hypot(y - v))
    }
    pub fn height(&self, x: f64, y: f64) -> f64 {
        let (foot, out) = self.near(x, y);
        let t = out / self.reach;
        let size = 0.45 * self.reach;
        let wide = noise(x / size, y / size, self.seed);
        let fine = noise(2.7 * x / size, 2.7 * y / size, self.seed ^ 0x3d);
        let share = 0.62 + 0.42 * wide + 0.16 * fine;
        let rise = smooth(0., 0.75, t) * (1. - 0.4 * smooth(0.8, 1., t));
        let fold = 0.5 * noise(x / 13., y / 13., self.seed ^ 0x71) * smooth(3., 20., out);
        // Further out the hills forget the ground they began at.
        let foot = foot * (1. - smooth(0., 0.6, t));
        foot + BANK * smooth(0., 4., out) + self.tall * rise * share.max(0.12) + fold
    }
}
