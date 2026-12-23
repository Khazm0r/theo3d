//! Places for buildings in the generated terrain. The ground becomes level
//! below the rooms and runs out into the hills around them. Cellars leave no
//! ground inside, and stairs that lead down open its surface.
use super::{Result, basin::Waters, invalid, net::power, relief::smooth};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::sync::Arc;

/// The ground lies this far below the floor, less than the foot of a person
/// climbs without a step.
const SILL: f64 = 0.04;
/// Rise of the banks around a building.
const SLOPE: f64 = 0.45;
/// Largest squares of the ground along the walls and around an opening. The
/// second must hide below a wall or a rail.
const WALL: f64 = 1.;
const HOLE: f64 = 0.25;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Plot {
    pub name: String,
    pub at: [f64; 2],
    #[serde(default)]
    pub yaw: f64,
    /// Floor of the house in the world.
    pub level: f64,
    /// Outlines of the rooms with their walls: x0, x1, y0, y1.
    pub rooms: Vec<[f64; 4]>,
    /// Rooms below the ground, and openings of the ground above them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cellars: Vec<[f64; 4]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub holes: Vec<[f64; 4]>,
    /// From the first camera to the door. Only plants keep out of it.
    #[serde(skip)]
    pub view: Option<[f64; 4]>,
}
impl Plot {
    /// Whether something as wide as `gap` hides the house from the camera.
    fn hides(&self, x: f64, y: f64, gap: f64) -> bool {
        let Some([a, b, c, d]) = self.view.filter(|_| gap > 0.7) else {
            return false;
        };
        let (u, v) = (c - a, d - b);
        let long = libm::hypot(u, v);
        let t = ((x - a) * u + (y - b) * v) / long;
        let side = ((x - a) * v - (y - b) * u).abs() / long;
        t > -gap && t < long && side < gap + 0.35 * t.max(4.)
    }
    fn local(&self, x: f64, y: f64) -> [f64; 2] {
        let (s, c) = libm::sincos(self.yaw.to_radians());
        let [x, y] = [x - self.at[0], y - self.at[1]];
        [c * x + s * y, c * y - s * x]
    }
    pub fn world(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        let (s, c) = libm::sincos(self.yaw.to_radians());
        [self.at[0] + c * x - s * y, self.at[1] + s * x + c * y]
    }
    /// Metres to the nearest wall, 0 inside.
    fn away(&self, x: f64, y: f64) -> f64 {
        self.beside(&self.rooms, x, y)
    }
    fn beside(&self, rooms: &[[f64; 4]], x: f64, y: f64) -> f64 {
        let [x, y] = self.local(x, y);
        let gap = |r: &[f64; 4]| {
            let dx = (r[0] - x).max(x - r[1]).max(0.);
            let dy = (r[2] - y).max(y - r[3]).max(0.);
            libm::hypot(dx, dy)
        };
        rooms.iter().map(gap).fold(f64::INFINITY, f64::min)
    }
    fn corners(&self, [a, b, c, d]: [f64; 4]) -> [[f64; 2]; 4] {
        [[a, c], [b, c], [b, d], [a, d]].map(|p| self.world(p))
    }
    /// Openings in the surface of the ground.
    fn holes(&self) -> impl Iterator<Item = [[f64; 2]; 4]> + '_ {
        self.holes.iter().map(|r| self.corners(*r))
    }
    fn check(&self) -> Result<()> {
        let rect = |r: &[f64; 4]| r.iter().all(|v| v.abs() < 1e5) && r[0] < r[1] && r[2] < r[3];
        let near = |v: &f64| v.abs() <= 1e6;
        if self.rooms.is_empty()
            || !self
                .rooms
                .iter()
                .chain(&self.cellars)
                .chain(&self.holes)
                .all(rect)
            || !self.at.iter().chain([&self.yaw, &self.level]).all(near)
        {
            return Err(invalid(
                "ground.plots",
                "expected rooms, cellars and holes as x0,x1,y0,y1",
            ));
        }
        Ok(())
    }
}

/// All buildings of a scene, shared by the terrain tiles.
#[derive(Clone, Debug, Default)]
pub(crate) struct Plots(pub Arc<Vec<Plot>>);
impl Serialize for Plots {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        self.0.as_ref().serialize(s)
    }
}
impl<'de> Deserialize<'de> for Plots {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        crate::document::value::bounded::<_, _, 64>(d).map(|v| Self(Arc::new(v)))
    }
}
impl Plots {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn check(&self) -> Result<()> {
        self.0.iter().try_for_each(Plot::check)
    }
    /// Height of the ground with all buildings. `cell` is the distance of its
    /// samples: every square that touches a house is level.
    pub fn shape(&self, mut h: f64, [x, y]: [f64; 2], cell: f64, water: &Waters) -> f64 {
        let flat = (1.5 * cell / f64::from(1 << power(cell, WALL))).max(0.9);
        let mut near: Vec<_> = self.0.iter().map(|p| (p.away(x, y), p)).collect();
        // The nearest house has the last word.
        near.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (away, p) in near {
            let level = p.level - SILL;
            let off = h - level;
            let room = SLOPE * (away - flat).max(0.);
            if room >= 4. * off.abs() {
                continue;
            }
            let soft = if room > 0. {
                room * libm::tanh(off / room)
            } else {
                0.
            };
            // Far away the bank ends in the hill without a step.
            let whole = smooth(2., 4., room / off.abs().max(1e-9));
            let mut new = level + soft + (off - soft) * whole;
            if away > 0. && !water.is_empty() {
                // A lake or moat beside the house keeps its bed.
                new = h + (new - h) * water.dry(x, y, flat);
            }
            h = new;
        }
        h
    }
    /// Whether a point lies in a house or less than `gap` beside it.
    pub fn covers(&self, x: f64, y: f64, gap: f64) -> bool {
        self.0
            .iter()
            .any(|p| p.away(x, y) < gap || p.hides(x, y, gap))
    }
    /// Whether a cellar lies below a point or less than `gap` beside it.
    pub fn dug(&self, x: f64, y: f64, gap: f64) -> bool {
        self.0.iter().any(|p| p.beside(&p.cellars, x, y) < gap)
    }
    /// How often a cell splits. Its middle is given in metres.
    pub fn power(&self, x: f64, y: f64, step: f64) -> u8 {
        let half = 0.75 * step;
        let near = |p: &Plot| {
            if p.beside(&p.rooms, x, y) > step + 4. {
                return 0;
            }
            let [a, b] = [x - 0.5 * step, y - 0.5 * step];
            let cell = [[a, b], [a + step, b], [a + step, b + step], [a, b + step]];
            if p.holes().any(|h| area(&within(&cell, &h)) > 1e-7) {
                return power(step, HOLE);
            }
            // Along the walls. Cells deep inside a room stay as they are.
            let [u, v] = p.local(x, y);
            let deep = p.rooms.iter().any(|r| {
                let d = (u - r[0]).min(r[1] - u).min(v - r[2]).min(r[3] - v);
                d > half
            });
            if deep { 0 } else { power(step, WALL) }
        };
        self.0.iter().map(near).max().unwrap_or(0)
    }
    pub fn holes(&self) -> impl Iterator<Item = [[f64; 2]; 4]> + '_ {
        self.0.iter().flat_map(Plot::holes)
    }
}

pub(super) fn area(p: &[[f64; 2]]) -> f64 {
    let mut sum = 0.;
    for (i, a) in p.iter().enumerate() {
        let b = p[(i + 1) % p.len()];
        sum += a[0] * b[1] - a[1] * b[0];
    }
    0.5 * sum
}
/// The part of a convex outline to the left of a line, or to its right.
fn clip(p: &[[f64; 2]], a: [f64; 2], b: [f64; 2], left: bool) -> Vec<[f64; 2]> {
    let side = |q: [f64; 2]| {
        let d = (b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0]);
        if left { d } else { -d }
    };
    let mut out = vec![];
    for (i, &q) in p.iter().enumerate() {
        let r = p[(i + 1) % p.len()];
        let (d, e) = (side(q), side(r));
        if d >= 0. {
            out.push(q);
        }
        if (d > 0. && e < 0.) || (d < 0. && e > 0.) {
            let t = d / (d - e);
            out.push([q[0] + (r[0] - q[0]) * t, q[1] + (r[1] - q[1]) * t]);
        }
    }
    out
}
pub(super) fn within(p: &[[f64; 2]], hole: &[[f64; 2]; 4]) -> Vec<[f64; 2]> {
    (0..4).fold(p.to_vec(), |p, i| {
        clip(&p, hole[i], hole[(i + 1) % 4], true)
    })
}
#[cfg(test)]
pub(super) mod tests {
    use super::super::terrain::Terrain;
    use super::*;
    pub fn terrain(cells: usize) -> Terrain {
        let plot = Plot {
            name: "House".into(),
            at: [3., 2.],
            yaw: 20.,
            level: 1.5,
            rooms: vec![[-4., 4., -5., 5.]],
            cellars: vec![[-3., 3., -4., 4.]],
            holes: vec![[-1., 1., -2., 2.]],
            view: None,
        };
        plot.check().unwrap();
        Terrain {
            tile: [0, 0],
            cells,
            size: 32.,
            relief: 6.,
            base: 1.,
            plaza: 0.,
            water: Waters::default(),
            shape: Arc::default(),
            plots: Plots(Arc::new(vec![plot])),
        }
    }
    #[test]
    fn a_house_stands_level_and_the_hills_far_away_stay() {
        let t = terrain(32);
        let bare = Terrain {
            plots: Plots::default(),
            ..t.clone()
        };
        let mut kept = 0;
        for y in 0..=32 {
            for x in 0..=32 {
                let (h, old) = (t.sample(7, x, y), bare.sample(7, x, y));
                let away = t.plots.0[0].away(f64::from(x), f64::from(y));
                if away < 1.4 {
                    assert!((h - 1.46).abs() < 1e-9, "{x},{y}: {h}");
                } else {
                    // Never beyond the hill or the level of the house.
                    let [lo, hi] = [old.min(1.46), old.max(1.46)];
                    assert!(h > lo - 1e-9 && h < hi + 1e-9, "{x},{y}: {h}");
                    if SLOPE * (away - 1.5) >= 4. * (old - 1.46).abs() {
                        assert_eq!(h, old, "{x},{y}");
                        kept += 1;
                    }
                }
            }
        }
        assert!(kept > 50, "{kept}");
    }
}
