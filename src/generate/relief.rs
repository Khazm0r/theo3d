//! Changes to the generated terrain: paths worn into it and hollows for
//! water. Heights depend on the position alone, so neighbouring tiles and
//! the collision shape keep fitting together.
use super::{Result, hills::Hill, invalid};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// A way through the terrain, level from side to side.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Bed {
    /// X, Y and height of the terrain along the middle.
    pub line: Vec<[f64; 3]>,
    /// Half of the width, depth in the middle and width of the slope beside.
    pub half: f64,
    pub depth: f64,
    pub shoulder: f64,
    #[serde(skip)]
    pub spans: Spans,
}
/// Points of a way that share a box in `Spans`.
const SPAN: usize = 8;
/// Boxes around a way and its parts, made when they are asked for first. The
/// middle of a way never moves, only its height.
#[derive(Clone, Default)]
pub(crate) struct Spans(OnceLock<([f64; 4], Vec<[f64; 4]>)>);
impl std::fmt::Debug for Spans {
    // They add nothing to the way, and prints of a ground compare this text.
    fn fmt(&self, _: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Ok(())
    }
}
/// A hollow below a water surface.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Dip {
    /// Closed outline of the shore.
    pub outline: Vec<[f64; 2]>,
    /// Height of the shore, depth below it and width of the banks.
    pub level: f64,
    pub depth: f64,
    #[serde(default = "bank")]
    pub bank: f64,
}
fn bank() -> f64 {
    2.
}
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Relief {
    /// Hills and hollows, before anything else changes the ground.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hills: Vec<Hill>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub beds: Vec<Bed>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub dips: Vec<Dip>,
    /// A whole landscape in place of the usual hills.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub land: Option<super::land::Land>,
}

pub(crate) fn smooth(lo: f64, hi: f64, x: f64) -> f64 {
    let t = ((x - lo) / (hi - lo)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// Square of the distance to a piece of a way, and the height there.
fn beside(pair: &[[f64; 3]], x: f64, y: f64) -> (f64, f64) {
    let ([ax, ay, az], [bx, by, bz]) = (pair[0], pair[1]);
    let (dx, dy) = (bx - ax, by - ay);
    let t = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)).clamp(0., 1.);
    let d = (x - ax - dx * t).powi(2) + (y - ay - dy * t).powi(2);
    (d, az + (bz - az) * t)
}
impl Bed {
    /// Distance from the middle and the height there.
    pub fn nearest(&self, x: f64, y: f64) -> (f64, f64) {
        let mut best = (f64::INFINITY, 0.);
        for pair in self.line.windows(2) {
            let (d, z) = beside(pair, x, y);
            if d < best.0 {
                best = (d, z);
            }
        }
        (best.0.sqrt(), best.1)
    }
    /// Distance to the way and its height there, or None from `reach` on.
    pub fn close(&self, x: f64, y: f64, reach: f64) -> Option<(f64, f64)> {
        let (whole, spans) = self.spans.0.get_or_init(|| {
            let last = self.line.len().saturating_sub(1);
            let part = |i: usize| {
                let points = &self.line[i * SPAN..=((i + 1) * SPAN).min(last)];
                let far = f64::INFINITY;
                points.iter().fold([far, far, -far, -far], |b, p| {
                    [
                        b[0].min(p[0]),
                        b[1].min(p[1]),
                        b[2].max(p[0]),
                        b[3].max(p[1]),
                    ]
                })
            };
            let parts: Vec<_> = (0..last.div_ceil(SPAN)).map(part).collect();
            let far = f64::INFINITY;
            let whole = parts.iter().fold([far, far, -far, -far], |a, b| {
                [
                    a[0].min(b[0]),
                    a[1].min(b[1]),
                    a[2].max(b[2]),
                    a[3].max(b[3]),
                ]
            });
            (whole, parts)
        });
        if x < whole[0] - reach
            || x > whole[2] + reach
            || y < whole[1] - reach
            || y > whole[3] + reach
        {
            return None;
        }
        let mut best = (reach * reach, 0.);
        let mut found = false;
        for (i, b) in spans.iter().enumerate() {
            let dx = (b[0] - x).max(x - b[2]).max(0.);
            let dy = (b[1] - y).max(y - b[3]).max(0.);
            // Rounding must not hide the nearest point.
            if dx * dx + dy * dy > best.0 * (1. + 1e-9) {
                continue;
            }
            let end = ((i + 1) * SPAN).min(self.line.len() - 1);
            for pair in self.line[i * SPAN..=end].windows(2) {
                let (d, z) = beside(pair, x, y);
                if d < best.0 {
                    best = (d, z);
                    found = true;
                }
            }
        }
        found.then(|| (best.0.sqrt(), best.1))
    }
    fn shape(&self, h: f64, x: f64, y: f64) -> f64 {
        let reach = self.half + self.shoulder;
        let Some((d, z)) = self.close(x, y, reach) else {
            return h;
        };
        let share = 1. - smooth(self.half, reach, d);
        let hollow = self.depth * (1. - 0.3 * (d / self.half).min(1.).powi(2));
        h + (z - hollow - h) * share
    }
}
impl Dip {
    /// Distance to the shore, positive inside.
    pub fn inside(&self, x: f64, y: f64) -> f64 {
        let n = self.outline.len();
        let (mut best, mut odd) = (f64::INFINITY, false);
        for i in 0..n {
            let ([ax, ay], [bx, by]) = (self.outline[i], self.outline[(i + 1) % n]);
            let (dx, dy) = (bx - ax, by - ay);
            let long = (dx * dx + dy * dy).max(1e-12);
            let t = (((x - ax) * dx + (y - ay) * dy) / long).clamp(0., 1.);
            best = best.min((x - ax - dx * t).powi(2) + (y - ay - dy * t).powi(2));
            if (ay > y) != (by > y) && x < ax + (y - ay) / dy * dx {
                odd = !odd;
            }
        }
        if odd { best.sqrt() } else { -best.sqrt() }
    }
    fn shape(&self, h: f64, x: f64, y: f64) -> f64 {
        let d = self.inside(x, y);
        if d >= 0. {
            // The bottom falls away from the shore over one width of bank.
            let bottom = self.level - self.depth * smooth(-0.15 * self.bank, self.bank, d);
            return h.min(bottom);
        }
        // Outside the ground comes down, or up, to the edge of the water.
        h + (self.level + 0.03 - h) * (1. - smooth(0., self.bank, -d))
    }
}
impl Relief {
    pub fn is_flat(&self) -> bool {
        self.hills.is_empty() && self.beds.is_empty() && self.dips.is_empty() && self.land.is_none()
    }
    /// The part that changes anything within a rectangle.
    pub fn within(&self, rect: [f64; 4]) -> Self {
        let near = |points: &mut dyn Iterator<Item = [f64; 2]>, reach: f64| {
            let none = [
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ];
            let [a, b, c, d] = points.fold(none, |[a, b, c, d], [x, y]| {
                [a.min(x), b.min(y), c.max(x), d.max(y)]
            });
            a - reach <= rect[2]
                && rect[0] <= c + reach
                && b - reach <= rect[3]
                && rect[1] <= d + reach
        };
        let mut part = self.clone();
        part.beds.retain(|b| {
            near(
                &mut b.line.iter().map(|p| [p[0], p[1]]),
                b.half + b.shoulder,
            )
        });
        part.dips
            .retain(|d| near(&mut d.outline.iter().copied(), d.bank));
        part
    }
    /// Between which heights a ground of `-high..high` stays.
    pub fn span(&self, high: f64) -> [f64; 2] {
        let mut span = [-high, high];
        let mut add = |lo: f64, hi: f64| span = [span[0].min(lo), span[1].max(hi)];
        for h in &self.hills {
            add(h.level, h.level);
        }
        for b in &self.beds {
            b.line.iter().for_each(|p| add(p[2] - b.depth, p[2]));
        }
        self.dips
            .iter()
            .for_each(|d| add(d.level - d.depth, d.level + 0.03));
        span
    }
    pub fn check(&self) -> Result<()> {
        if let Some(land) = &self.land {
            land.check()?;
        }
        self.hills.iter().try_for_each(Hill::check)?;
        for d in &self.dips {
            let far = d.outline.iter().flatten().any(|v| v.abs() > 1e6);
            if !(3..=512).contains(&d.outline.len())
                || far
                || !(-1000. ..=1000.).contains(&d.level)
                || !(0.01..=60.).contains(&d.depth)
                || !(0.05..=60.).contains(&d.bank)
            {
                return Err(invalid(
                    "ground.dips",
                    "expected an outline of 3 to 512 points, a level, a depth of 0.01 to 60 m and a bank of 0.05 to 60 m",
                ));
            }
        }
        Ok(())
    }
    /// Height of the shaped terrain at a point.
    pub fn shape(&self, h: f64, x: f64, y: f64) -> f64 {
        let h = self.hills.iter().fold(h, |h, i| i.shape(h, x, y));
        let h = self.beds.iter().fold(h, |h, b| b.shape(h, x, y));
        self.dips.iter().fold(h, |h, d| d.shape(h, x, y))
    }
}

/// A smooth curve through the points, in steps of about `step`.
pub(crate) fn curve(points: &[[f64; 2]], step: f64) -> Vec<[f64; 2]> {
    let n = points.len();
    let mut out = vec![];
    for i in 0..n - 1 {
        let (b, c) = (points[i], points[i + 1]);
        let mirror = |p: [f64; 2], q: [f64; 2]| [2. * p[0] - q[0], 2. * p[1] - q[1]];
        let a = if i > 0 { points[i - 1] } else { mirror(b, c) };
        let d = points.get(i + 2).copied().unwrap_or_else(|| mirror(c, b));
        // Knots by the root of the distance keep tight corners free of loops.
        let gap = |p: [f64; 2], q: [f64; 2]| (p[0] - q[0]).hypot(p[1] - q[1]).sqrt().max(1e-6);
        let (r, s, t) = (gap(a, b), gap(b, c), gap(c, d));
        let long = s * s;
        let parts = (long / step).ceil().clamp(1., 4000.) as usize;
        for k in 0..parts {
            let u = k as f64 / parts as f64;
            out.push(std::array::from_fn(|j| {
                let m = s * ((b[j] - a[j]) / r - (c[j] - a[j]) / (r + s)) + (c[j] - b[j]);
                let w = s * ((d[j] - c[j]) / t - (d[j] - b[j]) / (s + t)) + (c[j] - b[j]);
                let (u2, u3) = (u * u, u * u * u);
                (2. * u3 - 3. * u2 + 1.) * b[j]
                    + (u3 - 2. * u2 + u) * m
                    + (3. * u2 - 2. * u3) * c[j]
                    + (u3 - u2) * w
            }));
        }
    }
    out.push(points[n - 1]);
    out
}

/// Terrain tiles share one relief. The recipe of a tile still lists it.
pub(crate) mod shared {
    use super::Relief;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::sync::Arc;
    pub fn serialize<S: Serializer>(r: &Arc<Relief>, s: S) -> Result<S::Ok, S::Error> {
        r.as_ref().serialize(s)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Arc<Relief>, D::Error> {
        Relief::deserialize(d).map(Arc::new)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn water_gets_a_basin_with_a_shore_at_its_level() {
        let dip = Dip {
            outline: vec![[-5., -5.], [5., -5.], [5., 5.], [-5., 5.]],
            level: 1.,
            depth: 2.,
            bank: 2.,
        };
        let relief = Relief {
            dips: vec![dip],
            ..Default::default()
        };
        relief.check().unwrap();
        assert!((relief.shape(3., 0., 0.) + 1.).abs() < 1e-9);
        assert!((relief.shape(3., 5.0001, 0.) - 1.03).abs() < 1e-3);
        assert!(relief.shape(3., 4.9, 0.) < 1.);
        assert_eq!(relief.shape(3., 8., 0.), 3.);
    }
    #[test]
    fn curves_pass_through_their_points() {
        let points = [[0., 0.], [10., 2.], [12., 14.]];
        let line = curve(&points, 1.);
        for p in points {
            assert!(line.iter().any(|q| (q[0] - p[0]).hypot(q[1] - p[1]) < 1e-9));
        }
        assert!(
            line.windows(2)
                .all(|p| (p[0][0] - p[1][0]).hypot(p[0][1] - p[1][1]) < 2.)
        );
    }
}
