//! `hill 0,10 height=14 top=80,70`: a level top above the ground around it,
//! or below it, with sides that run out into the ground.
use super::plots::Land;
use super::spaces::neat;
use super::*;
use crate::generate::basin::{Kind, Waters};
use crate::generate::hills::{Hill, MAX_HILLS};
use crate::generate::land::Land as Whole;

/// Samples along the longer side of the ground that a hill changes.
const FINE: f64 = 90.;
/// Less than this nobody sees.
const MOVED: f64 = 0.05;

/// The ground below and around a hill before it rises.
struct Field {
    lo: [f64; 2],
    step: f64,
    n: [usize; 2],
    heights: Vec<f64>,
}
impl Field {
    /// Points that the hill moves.
    fn moved(&self, hill: &Hill) -> Vec<[f64; 2]> {
        let mut list = vec![];
        for (i, &h) in self.heights.iter().enumerate() {
            let p = self.at(i);
            if (hill.shape(h, p[0], p[1]) - h).abs() > MOVED {
                list.push(p);
            }
        }
        list
    }
    /// Height of the nearest sample.
    fn near(&self, p: [f64; 2]) -> Option<f64> {
        let k = [0, 1].map(|j| ((p[j] - self.lo[j]) / self.step).round());
        let inside = [0, 1]
            .iter()
            .all(|&j| k[j] >= 0. && k[j] < self.n[j] as f64);
        inside.then(|| self.heights[k[1] as usize * self.n[0] + k[0] as usize])
    }
    fn at(&self, i: usize) -> [f64; 2] {
        let k = [i % self.n[0], i / self.n[0]];
        [0, 1].map(|j| self.lo[j] + self.step * k[j] as f64)
    }
}
fn meters(v: f64) -> f64 {
    neat((v * 10.).round() / 10.)
}
/// Points inside and on the edge of a rectangle, no more than 2 m apart.
fn dots([a, b, c, d]: [f64; 4]) -> Vec<[f64; 2]> {
    let n = [b - a, d - c].map(|v| (v / 2.).ceil().clamp(1., 60.) as usize);
    let on = |lo: f64, hi: f64, i: usize, n: usize| lo + (hi - lo) * i as f64 / n as f64;
    (0..=n[1])
        .flat_map(|j| (0..=n[0]).map(move |i| [on(a, b, i, n[0]), on(c, d, j, n[1])]))
        .collect()
}

impl Area {
    pub(super) fn hill(&mut self, w: &mut Words<'_>) -> Result<()> {
        let unit = w.unit;
        let at: [f64; 2] = unit.list(w.next("a place x,y")?)?;
        let yaw = w.opt("yaw", 0.)?;
        let top = w.pop("top").map_or(Ok([40., 40.]), |s| unit.list(s))?;
        if top.iter().any(|v| !(4.0..=2000.).contains(v)) {
            let [lo, hi] = [4., 2000.].map(|v| unit.show(v));
            return Err(
                error(format!("top= takes a width and depth of {lo} to {hi}"))
                    .detail("option", "top"),
            );
        }
        let slope = w.limited("slope", 0.35, 0.05, 3.)?;
        let level = w.pop("level").map(|s| unit.len(s)).transpose()?;
        let height = w.pop("height").map(|s| unit.len(s)).transpose()?;
        if level.is_some() && height.is_some() {
            return Err(error(
                "use height= above the ground there or level= in the world, not both",
            ));
        }
        let height = height.unwrap_or(10.);
        let low = |v: f64| !(-60.0..=300.).contains(&v);
        if low(height) || height.abs() < 0.3 || level.is_some_and(low) {
            let [lo, hi, small] = [-60., 300., 0.3].map(|v| unit.show(v));
            return Err(error(format!(
                "a hill rises up to {hi} or sinks down to {lo}, and by {small} at least"
            ))
            .detail("option", "height"));
        }
        if self.hills == MAX_HILLS {
            return Err(Diagnostic::limit("hills", MAX_HILLS));
        }
        self.hills += 1;
        let Some(land) = self.land(&|_| false) else {
            return Err(error(
                "put the ground, biome or landscape above the hill, which rises from it",
            ));
        };
        let mut hill = Hill {
            at,
            yaw,
            top,
            level: 0.,
            slope,
        };
        let bounds = self.bounds(&land)?;
        let before = Self::ground_below(&land, &mut hill, bounds, level.ok_or(height))?;
        Self::room_for(&hill, &before, bounds)?;
        let points = before.moved(&hill);
        Self::dry(&hill, &before, &points, &land)?;
        self.free(&hill, &land, bounds)?;
        let [w, d] = top.map(neat);
        let mut line = format!(
            "hill {},{} level={} top={w},{d} slope={}",
            neat(at[0]),
            neat(at[1]),
            neat(hill.level),
            neat(slope)
        );
        if yaw != 0. {
            line += &format!(" yaw={}", neat(yaw));
        }
        self.metric(|s| s.emit(&line))?;
        self.behold(&hill, bounds)
    }

    /// xmin, ymin, xmax, ymax of the free ground.
    fn bounds(&self, land: &Land) -> Result<[f64; 4]> {
        if let Some([x, y]) = self.valley {
            return Ok([-x, -y, x, y]);
        }
        land.extent()
            .ok_or_else(|| error("the hill needs a ground of tiles, such as a landscape"))
    }

    /// Look at the ground, and set the height of the top.
    fn ground_below(
        land: &Land,
        hill: &mut Hill,
        [x0, y0, x1, y1]: [f64; 4],
        want: std::result::Result<f64, f64>,
    ) -> Result<Field> {
        let (s, c) = libm::sincos(hill.yaw.to_radians());
        let [a, b] = hill.top.map(|v| 0.5 * v);
        let list: Vec<_> = dots([-a, a, -b, b])
            .into_iter()
            .map(|[u, v]| [hill.at[0] + c * u - s * v, hill.at[1] + s * u + c * v])
            .filter(|p| hill.away(p[0], p[1]) <= 0.)
            .collect();
        let out = |p: &[f64; 2]| p[0] < x0 || p[1] < y0 || p[0] > x1 || p[1] > y1;
        if list.iter().any(out) {
            return Err(error(format!(
                "the top of the hill reaches beyond the ground, which ends at {},{} and {},{}. Move the hill or use a larger landscape",
                meters(x0),
                meters(y0),
                meters(x1),
                meters(y1)
            )));
        }
        let all = land.heights(&list)?;
        let mean = all.iter().sum::<f64>() / all.len() as f64;
        hill.level = match want {
            Ok(level) => level,
            Err(height) => neat(((mean + height) * 100.).round() / 100.),
        };
        // The land around may lie lower or higher than below the top.
        let far = all
            .iter()
            .map(|h| (h - hill.level).abs())
            .fold(0., f64::max);
        let reach = hill.reach(1.3 * far + 6.) + libm::hypot(a, b);
        let lo = [(hill.at[0] - reach).max(x0), (hill.at[1] - reach).max(y0)];
        let hi = [(hill.at[0] + reach).min(x1), (hill.at[1] + reach).min(y1)];
        let size = [0, 1].map(|k| hi[k] - lo[k]);
        let step = (size[0].max(size[1]) / FINE).max(0.5);
        let n = size.map(|v| (v / step).floor() as usize + 1);
        let mut field = Field {
            lo,
            step,
            n,
            heights: vec![],
        };
        let points: Vec<_> = (0..n[0] * n[1]).map(|i| field.at(i)).collect();
        field.heights = land.heights(&points)?;
        Ok(field)
    }

    /// The sides have to end before the ground does.
    fn room_for(hill: &Hill, before: &Field, [x0, y0, x1, y1]: [f64; 4]) -> Result<()> {
        let mut most = 0_f64;
        let mut least = f64::INFINITY;
        for (i, h) in before.heights.iter().enumerate() {
            let [x, y] = before.at(i);
            let edge = (x - x0).min(y - y0).min(x1 - x).min(y1 - y);
            let away = hill.away(x, y);
            if edge < 1.5 * before.step {
                least = least.min(away + edge);
                if (hill.shape(*h, x, y) - h).abs() > MOVED {
                    most = most.max(hill.reach(h - hill.level));
                }
            }
        }
        if most > 0. {
            return Err(error(format!(
                "the sides of the hill need up to {} m around its top and have {} m to the edge of the ground, make it lower, steeper or smaller, or move it",
                most.ceil(),
                least.floor()
            )));
        }
        Ok(())
    }

    /// Neither hill nor hollow reaches into water.
    fn dry(hill: &Hill, before: &Field, points: &[[f64; 2]], land: &Land) -> Result<()> {
        if let Some(level) = land.whole().as_ref().and_then(Whole::level) {
            if hill.level < level + 0.1 {
                return Err(error(format!(
                    "the top lies at {} m, below the water of the swamp at {} m, give the hill more height",
                    meters(hill.level),
                    meters(level)
                )));
            }
        }
        for plan in land.waters().iter().filter(|p| p.basin.raised == 0.) {
            let name = &plan.basin.water;
            let level = plan.basin.at[2];
            // A pond on the top lies in it like in any other ground.
            let one = Waters(Arc::new(vec![plan.clone()]));
            let shore = -plan.basin.bank;
            let wet = |p: &[f64; 2]| one.wet(p[0], p[1], shore);
            let moves = |p: [f64; 2]| {
                let h = before.near(p);
                h.is_some_and(|h| (hill.shape(h, p[0], p[1]) - h).abs() > MOVED)
            };
            let way: Vec<_> = plan.stations.iter().map(|s| plan.world(s.at)).collect();
            if !points.iter().any(wet) && !way.iter().any(|p| moves(*p)) {
                // A sea has no other side: below its height the ground floods.
                if plan.basin.kind == Kind::Sea && hill.level < level + 0.1 {
                    return Err(error(format!(
                        "the top lies at {} m, below the sea at {} m, give the hill more height",
                        meters(hill.level),
                        meters(level)
                    )));
                }
                continue;
            }
            let on_top = plan.basin.kind != Kind::Sea
                && points
                    .iter()
                    .filter(|p| wet(p))
                    .all(|p| hill.away(p[0], p[1]) <= 0.)
                && way.iter().all(|p| hill.away(p[0], p[1]) <= 0.);
            if on_top && (level - hill.level).abs() < 1.5 {
                continue;
            }
            let fix = if on_top {
                format!(
                    "the {name} lies on the hill, but at another height, use at={},{},{} for it",
                    meters(plan.basin.at[0]),
                    meters(plan.basin.at[1]),
                    neat(hill.level)
                )
            } else {
                format!(
                    "the hill reaches into the {name}, move one of them or make the hill smaller or steeper"
                )
            };
            return Err(error(fix));
        }
        Ok(())
    }

    /// Nothing that already stands gets buried or loses its ground.
    fn free(&self, hill: &Hill, land: &Land, [x0, y0, x1, y1]: [f64; 4]) -> Result<()> {
        // How far the ground moves at the points that lie on it.
        let moves = |mut points: Vec<[f64; 2]>| -> Result<Vec<f64>> {
            points.retain(|p| p[0] > x0 && p[1] > y0 && p[0] < x1 && p[1] < y1);
            points.retain(|p| hill.away(p[0], p[1]) < hill.reach(400.));
            if points.is_empty() {
                return Ok(vec![]);
            }
            let all = land.heights(&points)?;
            let all = all.iter().zip(&points);
            Ok(all.map(|(h, p)| hill.shape(*h, p[0], p[1]) - h).collect())
        };
        let say = |name: &str| {
            error(format!(
                "the hill changes the ground of {name}, which stands further up in the script, put the hill above it or move one of them"
            ))
        };
        for plot in super::super::compile::ground::built(&self.works()).list() {
            let points = |r: &[f64; 4]| dots(*r).into_iter().map(|p| plot.world(p));
            let rooms = moves(plot.rooms.iter().flat_map(points).collect())?;
            // Rooms below the ground only care for a hollow above them.
            let below = moves(plot.below().iter().flat_map(points).collect())?;
            if rooms.iter().any(|v| v.abs() > MOVED) || below.iter().any(|v| *v < -MOVED) {
                return Err(say(&plot.name));
            }
        }
        for q in &self.floors {
            let points = (0..=16).flat_map(|i| (0..=16).map(move |j| [i, j]));
            let points = points.map(|k| {
                let [u, v] = k.map(|k| f64::from(k) / 16.);
                [0, 1].map(|j| {
                    let [a, b] = [
                        q[0][j] * (1. - u) + q[1][j] * u,
                        q[3][j] * (1. - u) + q[2][j] * u,
                    ];
                    a + (b - a) * v
                })
            });
            if moves(points.collect())?.iter().any(|v| v.abs() > MOVED) {
                return Err(say("a hall"));
            }
        }
        Ok(())
    }

    /// A first view of the hill, unless a building or the script has one.
    fn behold(&mut self, hill: &Hill, [x0, y0, x1, y1]: [f64; 4]) -> Result<()> {
        if self.camera || self.overview {
            return Ok(());
        }
        let Some(land) = self.land(&|_| false) else {
            return Ok(());
        };
        let half = 0.5 * libm::hypot(hill.top[0], hill.top[1]);
        let far = half + 1.2 * hill.reach(10.) + 12.;
        let eye = [
            (hill.at[0] + 0.35 * far).clamp(x0 + 2., x1 - 2.),
            (hill.at[1] - far).clamp(y0 + 2., y1 - 2.),
        ];
        let ground = land.heights(&[eye])?[0];
        let blank = spaces::Site {
            id: String::new(),
            at: Vec3::ZERO,
            yaw: 0.,
        };
        self.metric(|s| {
            s.stand(
                &blank,
                [eye[0], eye[1], neat(ground + 3.)],
                [hill.at[0], hill.at[1], neat(hill.level)],
                60.,
            )
        })
    }
}
