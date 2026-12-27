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
/// Part of its height up to which a firm bank changes nothing.
const KEEP: f64 = 0.7;
/// Largest squares of the ground along the walls and around an opening. The
/// second must hide below a wall or a rail.
const WALL: f64 = 1.;
const HOLE: f64 = 0.25;

/// The ground beside something level, where a slope has risen by `room`.
/// A firm one leaves all ground alone that is less steep than the bank.
fn bank(h: f64, level: f64, room: f64, firm: bool) -> f64 {
    let off = h - level;
    if firm {
        let t = off.abs() / room.max(1e-9);
        if t <= KEEP {
            return h;
        }
        let bend = 1. - KEEP;
        return level + off.signum() * room * (KEEP + bend * libm::tanh((t - KEEP) / bend));
    }
    let soft = if room > 0. {
        room * libm::tanh(off / room)
    } else {
        0.
    };
    // Far away the bank ends in the hill without a step.
    let whole = smooth(2., 4., room / off.abs().max(1e-9));
    level + soft + (off - soft) * whole
}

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
    /// Rooms of a dungeon with the depth below the floor that the ground above
    /// them keeps at least.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cover: Vec<[f64; 5]>,
    /// Rooms below the ground, and openings of the ground above them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cellars: Vec<[f64; 4]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub holes: Vec<[f64; 4]>,
    /// A scene with hills of its own. Many houses at the foot of one would
    /// each take a little off its top.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub firm: bool,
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
    /// Rooms with ground above them.
    pub fn below(&self) -> Vec<[f64; 4]> {
        let mut all = self.cover_rects();
        all.extend(&self.cellars);
        all
    }
    fn cover_rects(&self) -> Vec<[f64; 4]> {
        let all = self.cover.iter();
        all.map(|r| [r[0], r[1], r[2], r[3]]).collect()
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
    /// Metres to the nearest wall above the ground.
    pub fn apart(&self, x: f64, y: f64) -> f64 {
        self.away(x, y)
    }
    /// Whether it stands or opens the ground at a point, or `gap` beside it.
    pub fn stands(&self, x: f64, y: f64, gap: f64) -> bool {
        self.away(x, y) < gap || self.beside(&self.holes, x, y) < gap
    }
    fn corners(&self, [a, b, c, d]: [f64; 4]) -> [[f64; 2]; 4] {
        [[a, c], [b, c], [b, d], [a, d]].map(|p| self.world(p))
    }
    /// Openings in the surface of the ground.
    fn holes(&self) -> impl Iterator<Item = [[f64; 2]; 4]> + '_ {
        self.holes.iter().map(|r| self.corners(*r))
    }
    /// Everything below the ground: cellars, and openings beside them.
    fn pits(&self) -> impl Iterator<Item = Pit> + '_ {
        let inside = |q: &&[f64; 4]| {
            let holds = |r: &[f64; 4]| r[0] <= q[0] && r[1] >= q[1] && r[2] <= q[2] && r[3] >= q[3];
            !self.cellars.iter().any(holds)
        };
        let all = self.cellars.iter().chain(self.holes.iter().filter(inside));
        all.map(|r| Pit {
            mid: self.world([0.5 * (r[0] + r[1]), 0.5 * (r[2] + r[3])]),
            size: [r[1] - r[0], r[3] - r[2]],
            yaw: self.yaw,
            corners: self.corners(*r),
        })
    }
    fn check(&self) -> Result<()> {
        let rect = |r: &[f64; 4]| r.iter().all(|v| v.abs() < 1e5) && r[0] < r[1] && r[2] < r[3];
        let near = |v: &f64| v.abs() <= 1e6;
        if self.rooms.is_empty()
            || !self
                .rooms
                .iter()
                .chain(&self.cover_rects())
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

/// A rectangle below the ground.
pub(crate) struct Pit {
    pub mid: [f64; 2],
    pub size: [f64; 2],
    pub yaw: f64,
    /// In the world, running to the left.
    pub corners: [[f64; 2]; 4],
}

impl Pit {
    /// What it leaves of convex outlines, again convex ones.
    pub fn pierce(&self, outlines: Vec<Vec<[f64; 2]>>) -> Vec<Vec<[f64; 2]>> {
        const SMALL: f64 = 1e-3;
        let mut all = vec![];
        for whole in outlines {
            let mut rest = whole.clone();
            let mut parts = vec![];
            for i in 0..4 {
                let (a, b) = (self.corners[i], self.corners[(i + 1) % 4]);
                parts.push(clip(&rest, a, b, false));
                rest = clip(&rest, a, b, true);
            }
            if area(&rest) > SMALL {
                all.extend(parts.into_iter().filter(|p| area(p) > SMALL));
            } else {
                all.push(whole);
            }
        }
        all
    }
}

/// Buildings of one scene.
pub(crate) const MAX_PLOTS: usize = 1024;
/// A circle around the walls, cellars and openings of a building.
#[derive(Clone, Copy, Debug)]
struct Ring {
    at: [f64; 2],
    radius: f64,
}
impl Ring {
    fn new(p: &Plot) -> Self {
        let cover = p.cover_rects();
        let all = || {
            p.rooms
                .iter()
                .chain(&cover)
                .chain(&p.cellars)
                .chain(&p.holes)
        };
        let end = |f: fn(f64, f64) -> f64, i: usize, from: f64| all().map(|r| r[i]).fold(from, f);
        let (a, b) = (
            end(f64::min, 0, f64::INFINITY),
            end(f64::max, 1, f64::NEG_INFINITY),
        );
        let (c, d) = (
            end(f64::min, 2, f64::INFINITY),
            end(f64::max, 3, f64::NEG_INFINITY),
        );
        Self {
            at: p.world([0.5 * (a + b), 0.5 * (c + d)]),
            // A little more than needed, so that rounding hides no wall.
            radius: 0.5 * libm::hypot(b - a, d - c) + 1e-3,
        }
    }
    /// No wall is nearer than this. Negative inside of the circle.
    fn away(&self, x: f64, y: f64) -> f64 {
        let [u, v] = [x - self.at[0], y - self.at[1]];
        (u * u + v * v).sqrt() - self.radius
    }
}
#[derive(Debug, Default)]
struct Quarter {
    list: Vec<Plot>,
    rings: Vec<Ring>,
    /// Lowest and highest level of the ground below the houses.
    levels: [f64; 2],
}

/// All buildings of a scene, shared by the terrain tiles.
#[derive(Clone, Debug, Default)]
pub(crate) struct Plots(Arc<Quarter>);
impl Serialize for Plots {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        self.0.list.serialize(s)
    }
}
impl<'de> Deserialize<'de> for Plots {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        crate::document::value::bounded::<_, _, MAX_PLOTS>(d).map(Self::new)
    }
}
impl Plots {
    pub fn new(list: Vec<Plot>) -> Self {
        let rings = list.iter().map(Ring::new).collect();
        let levels = list.iter().map(|p| p.level - SILL);
        let roofs = list
            .iter()
            .flat_map(|p| p.cover.iter().map(|r| p.level - r[4]));
        let levels = levels.chain(roofs);
        let levels = levels.fold([f64::INFINITY, f64::NEG_INFINITY], |[a, b], l| {
            [a.min(l), b.max(l)]
        });
        Self(Arc::new(Quarter {
            list,
            rings,
            levels,
        }))
    }
    /// The same for a scene with hills of its own.
    pub fn firm(&self) -> Self {
        let mut list = self.0.list.clone();
        list.iter_mut().for_each(|p| p.firm = true);
        Self::new(list)
    }
    pub fn is_empty(&self) -> bool {
        self.0.list.is_empty()
    }
    pub fn list(&self) -> &[Plot] {
        &self.0.list
    }
    /// Lowest and highest level of the ground below the houses.
    pub fn levels(&self) -> [f64; 2] {
        self.0.levels
    }
    /// Those that change anything within a rectangle. The ground without them
    /// stays between `low` and `high`.
    pub fn within(&self, rect: [f64; 4], cell: f64, [low, high]: [f64; 2]) -> Self {
        let [a, b] = self.0.levels;
        let most = high.max(b) - low.min(a) + 1e-3;
        // The reach of `shape`, `power` and `dug`, with some cells to spare.
        let gap = 4. * most / SLOPE + 1. + 5. * cell + 4.;
        let near = |r: &Ring| {
            let [x, y] = [
                r.at[0].clamp(rect[0], rect[2]),
                r.at[1].clamp(rect[1], rect[3]),
            ];
            r.away(x, y) < gap
        };
        let all = self.0.rings.iter().zip(&self.0.list);
        Self::new(
            all.filter(|(r, _)| near(r))
                .map(|(_, p)| p.clone())
                .collect(),
        )
    }
    /// Buildings whose circle is less than `gap` away.
    fn near(&self, x: f64, y: f64, gap: f64) -> impl Iterator<Item = &Plot> + '_ {
        let all = self.0.rings.iter().zip(&self.0.list);
        all.filter(move |(r, _)| r.away(x, y) < gap).map(|(_, p)| p)
    }
    pub fn check(&self) -> Result<()> {
        self.0.list.iter().try_for_each(Plot::check)
    }
    /// Height of the ground with all buildings. `cell` is the distance of its
    /// samples: every square that touches a house is level.
    pub fn shape(&self, mut h: f64, [x, y]: [f64; 2], cell: f64, water: &Waters) -> f64 {
        let flat = (1.5 * cell / f64::from(1 << power(cell, WALL))).max(0.9);
        // Each house moves the ground towards its own level only, so the height
        // stays between the present one and the levels of all houses. Banks
        // further away than this cannot change it.
        let [low, high] = self.0.levels;
        let most = h.max(high) - h.min(low) + 1e-3;
        let reach = flat.max(1.5 * cell) + 4. * most / SLOPE;
        let near = self.near(x, y, reach);
        let mut near: Vec<_> = near.map(|p| (p.away(x, y), p)).collect();
        // The nearest house has the last word.
        near.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (away, p) in &near {
            let level = p.level - SILL;
            let off = h - level;
            let room = SLOPE * (away - flat).max(0.);
            if room >= 4. * off.abs() {
                continue;
            }
            let mut new = bank(h, level, room, p.firm);
            if *away > 0. && !water.is_empty() {
                // A lake or moat beside the house keeps its bed.
                new = h + (new - h) * water.dry(x, y, flat);
            }
            h = new;
        }
        // Earth over the rooms of a dungeon. It ends at the banks of the houses
        // beside it, whose walls it must not bury. No square splits there.
        let wide = flat.max(1.5 * cell);
        for (_, p) in near.iter().filter(|p| !p.1.cover.is_empty()) {
            let [x, y] = p.local(x, y);
            let lift = |low: f64, r: &[f64; 5]| {
                let (level, [a, b, c, d]) = (p.level - r[4], [r[0], r[1], r[2], r[3]]);
                if h >= level {
                    return low;
                }
                let away = libm::hypot((a - x).max(x - b).max(0.), (c - y).max(y - d).max(0.));
                let room = SLOPE * (away - wide).max(0.);
                if room >= 4. * (level - h) {
                    return low;
                }
                low.max(bank(h, level, room, p.firm))
            };
            let high = p.cover.iter().fold(h, lift);
            if high > h {
                let edge = |q: &(f64, &Plot)| q.1.level - SILL + SLOPE * (q.0 - flat).max(0.);
                h = h.max(near.iter().map(edge).fold(high, f64::min));
            }
        }
        h
    }
    /// Whether a point lies in a house or less than `gap` beside it.
    pub fn covers(&self, x: f64, y: f64, gap: f64) -> bool {
        let mut views = self.0.list.iter().filter(|p| p.view.is_some());
        self.near(x, y, gap).any(|p| p.away(x, y) < gap) || views.any(|p| p.hides(x, y, gap))
    }
    pub fn pits(&self) -> impl Iterator<Item = Pit> + '_ {
        self.0.list.iter().flat_map(Plot::pits)
    }
    /// Whether a cellar lies below a point or less than `gap` beside it.
    pub fn dug(&self, x: f64, y: f64, gap: f64) -> bool {
        self.near(x, y, gap)
            .any(|p| p.beside(&p.cellars, x, y) < gap)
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
        // The same distance as above, and rounding.
        self.near(x, y, step + 4.01).map(near).max().unwrap_or(0)
    }
    pub fn holes(&self) -> impl Iterator<Item = [[f64; 2]; 4]> + '_ {
        self.0.list.iter().flat_map(Plot::holes)
    }
}

pub(crate) fn area(p: &[[f64; 2]]) -> f64 {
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
pub(crate) fn within(p: &[[f64; 2]], hole: &[[f64; 2]; 4]) -> Vec<[f64; 2]> {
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
            cover: vec![],
            cellars: vec![[-3., 3., -4., 4.]],
            holes: vec![[-1., 1., -2., 2.]],
            firm: false,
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
            origin: [0; 2],
            water: Waters::default(),
            shape: Arc::default(),
            plots: Plots::new(vec![plot]),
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
                let away = t.plots.0.list[0].away(f64::from(x), f64::from(y));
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
