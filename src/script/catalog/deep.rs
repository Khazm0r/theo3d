//! Rooms below the ground: whether the ground hides them, also beside and
//! under other buildings.
use super::plots::{Ask, Land};
use super::spaces::{Site, neat};
use super::*;
use crate::generate::plots::{area, within};

/// The ground may miss this much of the earth over a roof.
const LOOSE: f64 = 0.05;
/// The ground lies this far below the floor of a house.
const SILL: f64 = 0.04;
/// Earth between the rooms of two buildings.
const BETWEEN: f64 = 0.4;
/// Floors of other houses reach this far below their ground.
const SLAB: f64 = 0.4;
/// Rise of the ground beside a building, a little less than its banks have.
const RISE: f64 = 0.4;

/// What a building has below the ground.
pub(super) struct Deep {
    name: String,
    /// In the world, running to the left, with floor and roof.
    rooms: Vec<([[f64; 2]; 4], [f64; 2])>,
    /// Rooms of a dungeon with the height that the ground over them needs.
    cover: Vec<([[f64; 2]; 4], f64)>,
}
/// Rooms that the ground does not hide.
pub(super) struct Short {
    /// So much deeper they have to lie.
    pub need: f64,
    pub why: String,
}

fn metres(v: f64) -> f64 {
    neat((v * 10.).ceil() / 10.)
}
/// Points in and on the edge of an outline, about a metre apart.
fn dots(q: &[[f64; 2]; 4]) -> impl Iterator<Item = [f64; 2]> + '_ {
    let long = |i: usize, j: usize| libm::hypot(q[j][0] - q[i][0], q[j][1] - q[i][1]);
    let n = [long(0, 1), long(0, 3)].map(|v| v.ceil().clamp(1., 60.) as usize);
    let at = move |i: usize, j: usize| {
        let [u, v] = [i as f64 / n[0] as f64, j as f64 / n[1] as f64];
        [0, 1].map(|k| q[0][k] + u * (q[1][k] - q[0][k]) + v * (q[3][k] - q[0][k]))
    };
    (0..=n[1]).flat_map(move |j| (0..=n[0]).map(move |i| at(i, j)))
}

impl Deep {
    fn new(site: &Site, ask: &Ask) -> Self {
        let world = |[a, b, c, d]: [f64; 4]| {
            [[a, c], [b, c], [b, d], [a, d]].map(|[x, y]| {
                let [x, y] = site.turn(x, y);
                [site.at.x + x, site.at.y + y]
            })
        };
        let z = site.at.z;
        let level = z + ask.floor - ask.base;
        let cover = ask.cover.iter();
        Self {
            name: site.id.clone(),
            rooms: (ask.deep.iter())
                .map(|(r, h)| (world(*r), h.map(|h| z + h)))
                .collect(),
            cover: cover
                .map(|r| (world([r[0], r[1], r[2], r[3]]), level - r[4]))
                .collect(),
        }
    }
    /// How much deeper this one has to lie to pass below the other.
    fn meets(&self, other: &Self) -> Option<f64> {
        let mut most = None;
        for (a, [lo, hi]) in &self.rooms {
            for (b, [low, high]) in &other.rooms {
                let apart = lo - BETWEEN > *high || low - BETWEEN > *hi;
                if !apart && area(&within(a, b)) > 0.05 {
                    let need = hi - low + BETWEEN;
                    most = Some(most.map_or(need, |m: f64| m.max(need)));
                }
            }
        }
        most
    }
}

impl Area {
    pub(super) fn bury(&mut self, site: &Site, ask: &Ask) {
        if !ask.deep.is_empty() {
            self.deep.push(Deep::new(site, ask));
        }
    }
    /// Whether rooms of a dungeon show above the ground or run into those of
    /// another building, once the building of `line` stands.
    pub(super) fn shows(
        &self,
        site: &Site,
        ask: &Ask,
        land: &Land,
        line: &str,
    ) -> Result<Option<Short>> {
        let new = Deep::new(site, ask);
        let dungeon = !new.cover.is_empty();
        let level = site.at.z + ask.floor - ask.base;
        // No roof lies as high as the floor at the gate.
        let highest = (new.cover.iter()).fold(f64::NEG_INFINITY, |h, r| h.max(r.1));
        if highest > level - SILL {
            let need = highest - level + SILL;
            let why = format!(
                "the roofs of {} rise up to {} m above its gate, use another style=",
                new.name,
                metres(need)
            );
            return Ok(Some(Short { need, why }));
        }
        for old in &self.deep {
            if !dungeon && old.cover.is_empty() {
                continue;
            }
            if let Some(need) = new.meets(old) {
                let why = format!(
                    "rooms of {} below the ground run into those of {}, move one of them with at= or use another seed=",
                    new.name, old.name
                );
                return Ok(Some(Short { need, why }));
            }
        }
        // Only a lower house nearby takes earth from the rooms of another one.
        let walls: Vec<[f64; 2]> = (ask.rooms.iter())
            .flat_map(|r| [[r[0], r[2]], [r[1], r[2]], [r[1], r[3]], [r[0], r[3]]])
            .map(|[x, y]| {
                let [x, y] = site.turn(x, y);
                [site.at.x + x, site.at.y + y]
            })
            .collect();
        let wide = (walls.iter().flat_map(|a| walls.iter().map(move |b| (a, b))))
            .map(|(a, b)| libm::hypot(a[0] - b[0], a[1] - b[1]))
            .fold(0., f64::max);
        let near = |q: &[[f64; 2]; 4], high: f64| {
            let far = (high - level) / RISE + wide + 15.;
            let mid = [0, 1].map(|k| 0.5 * (q[0][k] + q[2][k]));
            let half = 0.5 * libm::hypot(q[2][0] - q[0][0], q[2][1] - q[0][1]);
            high > level - 0.1
                && (walls.iter()).any(|w| libm::hypot(w[0] - mid[0], w[1] - mid[1]) < far + half)
        };
        let mut want = vec![];
        let mut points = vec![];
        for (q, high) in &new.cover {
            for p in dots(q) {
                let mut houses = self.houses.iter().flat_map(|h| &h.walls);
                let below = houses.any(|w| plots::holds(w, p));
                points.push(p);
                want.push((high + if below { SLAB } else { 0. }, new.name.as_str()));
            }
        }
        for old in &self.deep {
            for (q, high) in old.cover.iter().filter(|(q, high)| near(q, *high)) {
                for p in dots(q) {
                    points.push(p);
                    want.push((*high, old.name.as_str()));
                }
            }
        }
        if points.is_empty() {
            return Ok(None);
        }
        let mut land = land.clone();
        land.finish(&format!("{}\n{line}\n", self.works()));
        let heights = land.heights(&points)?;
        let mut worst = (LOOSE, 0);
        for (i, (h, (high, _))) in heights.iter().zip(&want).enumerate() {
            if high - h > worst.0 {
                worst = (high - h, i);
            }
        }
        let (need, i) = worst;
        if need <= LOOSE {
            return Ok(None);
        }
        let name = want[i].1;
        let [x, y] = points[i];
        let away = |q: &[[f64; 2]; 4]| {
            dots(q)
                .map(|p| libm::hypot(p[0] - x, p[1] - y))
                .fold(f64::INFINITY, f64::min)
        };
        let house = (self.houses.iter())
            .map(|h| {
                (
                    h.walls.iter().map(away).fold(f64::INFINITY, f64::min),
                    &*h.name,
                )
            })
            .chain((name != new.name).then_some((0., &*new.name)))
            .filter(|h| h.1 != name)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let beside = house.map_or(String::new(), |h| format!(" beside {}", h.1));
        let why = format!(
            "rooms of {name} would show up to {} m above the ground{beside}, move one of them with at= or give both the same height with at=x,y,z",
            metres(need)
        );
        Ok(Some(Short { need, why }))
    }
}
