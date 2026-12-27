//! Buildings on open ground: how high they stand, what they take out of the
//! ground, and the ways that lead to their doors.
use super::spaces::{Site, neat};
use super::*;
use crate::generate::basin::Waters;
use crate::generate::land::Land as Whole;
use serde_json::Value;
use std::collections::BinaryHeap;

/// A finished building.
pub(super) struct House {
    pub name: String,
    /// Middle of the door on the outer face and the direction outwards.
    pub door: Option<([f64; 2], [f64; 2])>,
    /// Corners of all rooms with their walls, in the world.
    pub rooms: Vec<[[f64; 2]; 4]>,
    /// Those above the ground, which a path has to pass.
    pub walls: Vec<[[f64; 2]; 4]>,
    /// Columns and steps before the door, which a path only crosses straight.
    pub steps: Option<[[f64; 2]; 4]>,
}
/// What a building tells about itself, in its own frame.
pub(super) struct Ask {
    /// x0, x1, y0, y1 of all rooms.
    pub rooms: Vec<[f64; 4]>,
    /// Rooms of a dungeon, and how far the ground over them may lie below.
    pub cover: Vec<[f64; 5]>,
    /// Rooms below the ground with the heights of their floor and roof.
    pub deep: Vec<([f64; 4], [f64; 2])>,
    /// Level ground before the entrance.
    pub porch: Option<[f64; 4]>,
    /// Those below the ground, and openings of the ground above them.
    pub cellars: Vec<[f64; 4]>,
    pub holes: Vec<[f64; 4]>,
    /// Floor behind the entrance.
    pub floor: f64,
    /// How far it lies above the ground.
    pub base: f64,
}
/// How far the text was read for the ground, which only grows at its end.
#[derive(Default)]
pub(super) struct Seen {
    to: usize,
    unit: Unit,
    inside: bool,
    /// The last ground outside of models, as in `head`.
    ground: Option<(String, Unit)>,
    hills: Vec<crate::generate::hills::Hill>,
    /// Metres between two samples of the last one.
    grain: Option<f64>,
    /// The few lines that `Land::finish` reads.
    works: String,
}
/// The ground of the scene as far as it is written.
#[derive(Clone)]
pub(super) struct Land {
    pub(super) ground: Value,
    pub(super) seed: u32,
    pub(super) waters: Waters,
}

impl Seen {
    fn keep(&mut self, cmd: &str, line: &str) {
        const MODEL: &str = "model\n";
        match cmd {
            "model" if !self.inside => self.works += MODEL,
            "end" if self.inside => match self.works.strip_suffix(MODEL) {
                Some(rest) => self.works.truncate(rest.len()),
                None => self.works += "end\n",
            },
            "unit" | "path" | "plot" => {
                self.works += line;
                self.works.push('\n');
            }
            _ => {}
        }
    }
}

fn list(v: &[f64]) -> String {
    let v: Vec<_> = v.iter().map(|x| neat(*x).to_string()).collect();
    v.join(",")
}

/// Whether a point lies in an outline that runs to the left.
pub(super) fn holds(q: &[[f64; 2]; 4], c: [f64; 2]) -> bool {
    (0..4).all(|i| {
        let (p, r) = (q[i], q[(i + 1) % 4]);
        (r[0] - p[0]) * (c[1] - p[1]) - (r[1] - p[1]) * (c[0] - p[0]) > 0.
    })
}

impl Land {
    /// xmin, ymin, xmax, ymax of its tiles.
    pub fn extent(&self) -> Option<[f64; 4]> {
        let size = self.ground["size"].as_f64()?;
        let end = |k: usize, more: bool| {
            let first = self.ground["first"][k].as_f64()?;
            let n = self.ground["grid"][k].as_f64().filter(|_| more);
            Some((first + n.unwrap_or(0.)) * size + if more { -0.01 } else { 0.01 })
        };
        Some([end(0, false)?, end(1, false)?, end(0, true)?, end(1, true)?])
    }
    pub fn waters(&self) -> &[crate::generate::basin::Plan] {
        &self.waters.0
    }
    pub fn whole(&self) -> Option<Whole> {
        serde_json::from_value(self.ground["land"].clone()).ok()
    }
    pub(super) fn floor(&self) -> Option<f64> {
        self.whole()?.floor()
    }
    /// Add what later lines did to the ground: places of buildings, paths.
    pub fn finish(&mut self, text: &str) {
        super::super::compile::ground::finished(text, &mut self.ground);
    }
    /// x0, y0, x1, y1 of the whole ground.
    pub fn area(&self) -> [f64; 4] {
        let n = |key: &str, k: usize| self.ground[key][k].as_f64().unwrap_or(0.);
        let size = self.ground["size"].as_f64().unwrap_or(0.);
        let low = [0, 1].map(|k| n("first", k) * size);
        let high = [0, 1].map(|k| low[k] + n("grid", k) * size);
        [low[0], low[1], high[0], high[1]]
    }
    pub fn wet(&self, [x, y]: [f64; 2], shore: f64) -> bool {
        self.waters.wet(x, y, shore)
    }
    /// The finished ground, for many questions one after the other.
    pub fn relief(&self) -> Result<crate::world::Heights> {
        crate::world::Heights::new(&self.ground, &self.waters, self.seed)
    }
    pub fn heights(&self, points: &[[f64; 2]]) -> Result<Vec<f64>> {
        let points: Vec<_> = points
            .iter()
            .map(|p| [p[0] as f32, p[1] as f32, 0.])
            .collect();
        crate::world::heights(&self.ground, &self.waters, self.seed, &points)
    }
}

/// Whether at= names a height.
pub(super) fn high(tail: &str) -> bool {
    tail.split_ascii_whitespace()
        .find_map(|w| w.strip_prefix("at="))
        .is_some_and(|s| s.matches(',').count() == 2)
}

impl Area {
    /// The camera in front of a building, unless the script has one. No tree
    /// grows between them.
    pub(super) fn overview(&mut self, (land, mut line): (Land, String), site: &Site) -> Result<()> {
        let Some(house) = self.houses.last().filter(|_| !self.camera) else {
            return self.emit(&line);
        };
        let points = || house.rooms.iter().flatten();
        let ends = |k: usize| {
            let lo = points().map(|p| p[k]).fold(f64::INFINITY, f64::min);
            (lo, points().map(|p| p[k]).fold(f64::NEG_INFINITY, f64::max))
        };
        let ((x0, x1), (y0, y1)) = (ends(0), ends(1));
        let mid = [0.5 * (x0 + x1), 0.5 * (y0 + y1)];
        let (door, out) = house.door.unwrap_or((mid, [0., -1.]));
        let far = 0.8 * libm::hypot(x1 - x0, y1 - y0) + 6.;
        let eye = [0, 1].map(|k| door[k] + far * out[k] + 0.3 * far * [out[1], -out[0]][k]);
        let floor = site.at.z;
        let ground = land.heights(&[eye]).map_or(floor, |h| h[0]);
        let z = (ground + 2.5).max(floor + 0.16 * far);
        let blank = Site {
            id: String::new(),
            at: Vec3::ZERO,
            yaw: 0.,
        };
        let aim = [0, 1].map(|k| 0.5 * (mid[k] + door[k]));
        line += &format!(" view={},{}", list(&eye), list(&door));
        self.emit(&line)?;
        self.stand(
            &blank,
            [eye[0], eye[1], z],
            [aim[0], aim[1], floor + 0.12 * far],
            55.,
        )
    }

    /// Lines so far that change the finished ground. The whole text has a
    /// hundred times as many, too many to read again for each house.
    pub(super) fn works(&self) -> Cow<'_, str> {
        match &self.text[self.seen.to..] {
            "" => Cow::Borrowed(&self.seen.works),
            new => Cow::Owned(format!("{}{new}", self.seen.works)),
        }
    }

    /// The ground above this line. A wrong one is reported later.
    pub(super) fn land(&mut self, own: &dyn Fn([f64; 2]) -> bool) -> Option<Land> {
        let seen = &mut self.seen;
        for line in self.text[seen.to..].lines() {
            if let Some(tail) = line.strip_prefix("ground ") {
                seen.grain = Some(waters::grain(tail));
            }
            let (cmd, tail) = head(line);
            seen.keep(cmd, line);
            match cmd {
                "model" => seen.inside = true,
                "end" => seen.inside = false,
                "unit" if !seen.inside => seen.unit = Unit::parse(tail).unwrap_or(seen.unit),
                "hill" if !seen.inside => {
                    let hill = super::super::compile::hill::read(tail, seen.unit);
                    seen.hills.extend(hill);
                }
                "ground" if !seen.inside => seen.ground = Some((tail.to_owned(), seen.unit)),
                _ => {}
            }
        }
        seen.to = self.text.len();
        let (tail, unit) = self.seen.ground.as_ref()?;
        let (tail, unit) = (tail.as_str(), *unit);
        let mut ground = if tail.starts_with('{') {
            serde_json::from_str(tail).ok()?
        } else {
            let mut w = Words::parse(tail, unit).ok()?;
            super::super::compile::ground::settings(&mut w).ok()?
        };
        if !self.seen.hills.is_empty() {
            ground["hills"] = serde_json::json!(self.seen.hills);
        }
        let world = self.text.lines().map(head).find(|l| l.0 == "world")?.1;
        let words = world.split_ascii_whitespace();
        let seed = words
            .filter_map(|w| w.strip_prefix("seed="))
            .next()
            .map_or(Some(1), |s| s.parse().ok())?;
        let cell = self.seen.grain.unwrap_or(1.);
        let waters = self.lakes.iter().filter_map(|w| self.lake(w, cell));
        // A pond in a hall stands on its floor and leaves the ground alone.
        let waters = waters.filter(|p| {
            let [w, d] = p.basin.size.map(|v| 0.35 * v);
            let ends = [[0., 0.], [w, d], [-w, d], [w, -d], [-w, -d]];
            !ends.iter().all(|e| own(p.world(*e)))
        });
        Some(Land {
            waters: Waters(Arc::new(waters.collect())),
            ground,
            seed,
        })
    }

    /// Put a building on the ground: its height, unless the script names one,
    /// and a line that makes the ground fit. None without a ground.
    pub(super) fn settle(
        &mut self,
        site: &mut Site,
        high: bool,
        ask: &Ask,
    ) -> Result<Option<(Land, String)>> {
        let found = self.place(site, high, ask)?;
        if let Some((land, line)) = &found {
            if let Some(short) = self.shows(site, ask, land, line)? {
                return Err(error(short.why));
            }
        }
        self.bury(site, ask);
        Ok(found)
    }
    /// The same without a look at the rooms below the ground.
    pub(super) fn place(
        &mut self,
        site: &mut Site,
        high: bool,
        ask: &Ask,
    ) -> Result<Option<(Land, String)>> {
        let name = site.id.clone();
        let world = |[x, y]: [f64; 2]| {
            let [a, b] = site.turn(x, y);
            [site.at.x + a, site.at.y + b]
        };
        let own = |p: [f64; 2]| {
            let (s, c) = libm::sincos(site.yaw.to_radians());
            let [x, y] = [p[0] - site.at.x, p[1] - site.at.y];
            let [x, y] = [c * x + s * y, c * y - s * x];
            ask.rooms
                .iter()
                .copied()
                .chain(ask.cover.iter().map(|r| [r[0], r[1], r[2], r[3]]))
                .any(|r| r[0] < x && x < r[1] && r[2] < y && y < r[3])
        };
        let Some(mut land) = self.land(&own) else {
            if self.grounded {
                return Err(error(format!(
                    "put the ground, biome or landscape above building {name}, so that it stands on the terrain"
                )));
            }
            return Ok(None);
        };
        let mut points = vec![];
        let grid = |[a, b, c, d]: [f64; 4], points: &mut Vec<[f64; 2]>| {
            let n = [b - a, d - c].map(|v| (v / 2.).ceil().clamp(1., 40.) as usize);
            for j in 0..=n[1] {
                for i in 0..=n[0] {
                    let at =
                        |lo: f64, hi: f64, i: usize, n: usize| lo + (hi - lo) * i as f64 / n as f64;
                    points.push(world([at(a, b, i, n[0]), at(c, d, j, n[1])]));
                }
            }
        };
        ask.rooms.iter().for_each(|r| grid(*r, &mut points));
        let level = points.len();
        let cover = ask.cover.iter().map(|r| [r[0], r[1], r[2], r[3]]);
        cover.for_each(|r| grid(r, &mut points));
        let mut front = vec![];
        ask.porch.iter().for_each(|r| grid(*r, &mut front));
        if let Some([x, y]) = self.valley {
            if points.iter().any(|p| p[0].abs() > x || p[1].abs() > y) {
                return Err(error(format!(
                    "{name} reaches into the edge of the landscape, move it with at= or use a larger landscape"
                )));
            }
        }
        for plan in land.waters.0.iter().filter(|p| p.basin.raised == 0.) {
            let shore = -plan.basin.bank;
            let one = Waters(Arc::new(vec![plan.clone()]));
            // A narrow stream finds a way between the points.
            let through = || {
                let mut way = plan.stations.iter().map(|s| plan.world(s.at));
                way.any(own)
            };
            if points.iter().any(|p| one.wet(p[0], p[1], shore)) || through() {
                return Err(error(format!(
                    "{name} stands in the {}, move one of them with at=",
                    plan.basin.water
                )));
            }
        }
        let heights = land.heights(&points).map_err(|_| {
            error(format!(
                "{name} reaches beyond the ground, move it with at= or use a larger ground"
            ))
        })?;
        let whole = land.whole();
        if !high {
            let mut mean = heights[..level].iter().sum::<f64>() / level as f64;
            // A house in a swamp stands on an island of its own.
            if let Some(floor) = whole.as_ref().and_then(Whole::floor) {
                mean = mean.max(floor);
            }
            // Next to a building with a height of its own the ground is no
            // longer the one of the landscape.
            if self.raised {
                land.finish(&self.works());
                if let Ok(all) = land.heights(&points[..level]) {
                    let new = all.iter().sum::<f64>() / all.len() as f64;
                    if (new - mean).abs() > 0.5 {
                        mean = new;
                    }
                }
            }
            site.at.z = neat((mean * 100.).round() / 100. - ask.floor + ask.base);
        }
        let level = site.at.z + ask.floor - ask.base;
        self.raised |= high;
        let still = whole.as_ref().and_then(Whole::level);
        if let Some(water) = still.filter(|w| level < w + 0.05) {
            return Err(error(format!(
                "{name} stands {} m below the water of the swamp, leave the height out of at=",
                neat(((water - level) * 100.).round() / 100.)
            )));
        }
        // The porch follows the house, but not into water or beyond the ground.
        let edge = |p: &[f64; 2]| {
            self.valley
                .is_some_and(|[x, y]| p[0].abs() > x || p[1].abs() > y)
        };
        let wet = |p: &[f64; 2]| {
            land.waters.0.iter().any(|w| {
                let one = Waters(Arc::new(vec![w.clone()]));
                one.wet(p[0], p[1], -w.basin.bank)
            })
        };
        let fits = !front.iter().any(|p| edge(p) || wet(p)) && land.heights(&front).is_ok();
        let level_ground: Vec<_> = ask
            .rooms
            .iter()
            .copied()
            .chain(ask.porch.filter(|_| fits))
            .collect();
        let mut line = format!(
            "plot {name} at={} yaw={} level={}",
            list(&[site.at.x, site.at.y]),
            neat(site.yaw),
            neat(level)
        );
        for (key, rects) in [
            ("rooms", &level_ground),
            ("cellars", &ask.cellars),
            ("holes", &ask.holes),
        ] {
            if !rects.is_empty() {
                let rects: Vec<_> = rects.iter().map(|r| list(r)).collect();
                line += &format!(" {key}={}", rects.join("|"));
            }
        }
        if !ask.cover.is_empty() {
            let rects: Vec<_> = ask.cover.iter().map(|r| list(r)).collect();
            line += &format!(" cover={}", rects.join("|"));
        }
        Ok(Some((land, line)))
    }

    /// `path -30,-20 to=Keep` ends at the door of a building.
    pub(super) fn approach(&self, tail: &str) -> Result<String> {
        let mut words: Vec<_> = tail.split_ascii_whitespace().collect();
        let mut take = |key: &str| {
            let i = words.iter().position(|w| w.starts_with(key))?;
            Some(&words.remove(i)[key.len()..])
        };
        let ends = [("from", take("from=")), ("to", take("to="))];
        let width = words.iter().find_map(|w| w.strip_prefix("width="));
        let width = width.map_or(Ok(2.), |s| self.unit.len(s))?;
        let (mut points, rest): (Vec<_>, Vec<_>) = words.iter().partition(|w| !w.contains('='));
        let mut line: Vec<[f64; 2]> = points
            .drain(..)
            .map(|p| self.unit.list(p))
            .collect::<Result<_>>()?;
        let given = line.len() + ends.iter().filter(|e| e.1.is_some()).count();
        for (key, name) in ends {
            let Some(name) = name else { continue };
            let house = self.houses.iter().find(|h| h.name == name);
            let Some(house) = house else {
                return Err(error(format!(
                    "unknown building {name:.48}, {key}= names a building above this line"
                ))
                .detail("option", key));
            };
            let Some((door, out)) = house.door else {
                return Err(error(format!("{name} has no entrance")).detail("option", key));
            };
            let ahead = |d: f64| [door[0] + out[0] * d, door[1] + out[1] * d];
            // The podium and its steps cover the ground up to their edge.
            let steps = house.steps.as_ref();
            let mut start = 0.3;
            while start < 30. && steps.is_some_and(|q| holds(q, ahead(start + 0.3))) {
                start += 0.1;
            }
            // Straight down all steps of the porch.
            let porch: Vec<_> = self
                .outlines(0.5 * width + 0.6)
                .zip(self.outlines(0.))
                .filter(|(_, q)| holds(q, ahead(0.5)))
                .map(|q| q.0)
                .collect();
            let mut near = 0.5 * width + 0.4;
            while near < 30. && porch.iter().any(|q| holds(q, ahead(near))) {
                near += 0.2;
            }
            // Less straight on where a wall stands ahead.
            let mut far = near.max(0.5 * width + 2.5);
            while far > near && self.outlines(0.5 * width).any(|q| holds(&q, ahead(far))) {
                far -= 0.4;
            }
            let next = if key == "from" {
                line.first()
            } else {
                line.last()
            };
            // From a point between the two it would run back and forth.
            let within = next.is_some_and(|p| {
                let d = [p[0] - door[0], p[1] - door[1]];
                let side = d[1] * out[0] - d[0] * out[1];
                let before = d[0] * out[0] + d[1] * out[1];
                side.abs() < 0.5 * width && (0. ..far + 0.3).contains(&before)
            });
            let mut end = vec![ahead(far), ahead(start)];
            end.drain(..usize::from(within));
            if key == "from" {
                end.reverse();
                line.splice(0..0, end);
            } else {
                line.extend(end);
            }
        }
        if given < 2 {
            return Err(error(
                "a path needs a start, for example path -20,-30 to=Keep",
            ));
        }
        let mut way = vec![line[0]];
        for p in line.windows(2) {
            // Between two houses a path may come closer to the walls.
            let gaps = [0.6, 0.2, -0.2].map(|g| 0.5 * width + g);
            let round = gaps.iter().find_map(|g| self.around(p[0], p[1], *g));
            way.extend(round.unwrap_or_default());
            way.push(p[1]);
        }
        way.dedup_by(|a, b| libm::hypot(a[0] - b[0], a[1] - b[1]) < 0.3);
        let k = 1. / self.unit.metres();
        let mut text: Vec<_> = way.iter().map(|p| list(&p.map(|v| neat(v) * k))).collect();
        text.extend(rest.iter().map(|s| (*s).to_owned()));
        Ok(format!("path {}", text.join(" ")))
    }
    /// Outlines of all rooms above the ground, `d` larger on each side.
    fn outlines(&self, d: f64) -> impl Iterator<Item = [[f64; 2]; 4]> + '_ {
        let all = self
            .houses
            .iter()
            .flat_map(|h| h.walls.iter().chain(&h.steps));
        all.map(move |q| {
            let mid = [0, 1].map(|k| 0.25 * q.iter().map(|p| p[k]).sum::<f64>());
            let axis = |i: usize, j: usize| {
                let v = [q[j][0] - q[i][0], q[j][1] - q[i][1]];
                let l = libm::hypot(v[0], v[1]);
                (v.map(|c| c / l), 0.5 * l + d)
            };
            let ((u, w), (v, h)) = (axis(0, 1), axis(1, 2));
            [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)]
                .map(|(s, t)| [0, 1].map(|k| mid[k] + s * w * u[k] + t * h * v[k]))
        })
    }
    /// Corners to pass on the shortest way that keeps `gap` from all houses.
    fn around(&self, a: [f64; 2], b: [f64; 2], gap: f64) -> Option<Vec<[f64; 2]>> {
        let walls: Vec<_> = self.outlines(gap - 0.1).collect();
        // The part of a segment inside of a convex outline.
        let blocked = |a: [f64; 2], b: [f64; 2]| {
            walls.iter().any(|q| {
                let (mut lo, mut hi) = (0_f64, 1_f64);
                for i in 0..4 {
                    let (p, r) = (q[i], q[(i + 1) % 4]);
                    let side =
                        |c: [f64; 2]| (r[0] - p[0]) * (c[1] - p[1]) - (r[1] - p[1]) * (c[0] - p[0]);
                    let (d, e) = (side(a), side(b));
                    if d < 0. && e < 0. {
                        return false;
                    }
                    if d < 0. {
                        lo = lo.max(d / (d - e));
                    } else if e < 0. {
                        hi = hi.min(d / (d - e));
                    }
                }
                (hi - lo) * libm::hypot(b[0] - a[0], b[1] - a[1]) > 0.05
            })
        };
        // The first and last metres before a door are always free.
        if !blocked(a, b) || libm::hypot(b[0] - a[0], b[1] - a[1]) < gap + 3.5 {
            return Some(vec![]);
        }
        let mut nodes = vec![a, b];
        nodes.extend(self.outlines(gap).flatten());
        let n = nodes.len();
        let mut best = vec![(f64::INFINITY, 0); n];
        best[0].0 = 0.;
        // Micrometres as integers order the heap.
        let mut heap = BinaryHeap::from([(std::cmp::Reverse(0_u64), 0)]);
        while let Some((_, i)) = heap.pop() {
            if i == 1 {
                break;
            }
            for j in 1..n {
                let (p, q) = (nodes[i], nodes[j]);
                let long = best[i].0 + libm::hypot(p[0] - q[0], p[1] - q[1]);
                if long < best[j].0 - 1e-6 && !blocked(p, q) {
                    best[j] = (long, i);
                    heap.push((std::cmp::Reverse((long * 1e6) as u64), j));
                }
            }
        }
        if best[1].0.is_infinite() {
            return None;
        }
        let mut way = vec![];
        let mut i = 1;
        while best[i].1 != 0 {
            i = best[i].1;
            way.push(nodes[i]);
        }
        way.reverse();
        Some(way)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script::compile::ground::{built, finished};
    use serde_json::json;

    #[test]
    fn the_kept_lines_finish_the_same_ground() {
        let text = "world A seed=1\nunit cm\nground size=9000 cells=30 cover=meadow\n\
                    path 0,0 4000,0 width=200\nplot H at=0,1000,0 level=30 rooms=-300,300,-250,250 # a house\n\
                    model M\nplot X at=9,9,0 rooms=-1,1,-1,1\nbox A 0,0,1 1,1,2\nend\n\
                    model N at=0,0,0\nbox A 0,0,1 1,1,2\nend\n\
                      path 0,0 0,3000 width=150\nplot K at=2000,2000,0 rooms=-200,200,-200,200\nplace N 0,0,0\n";
        let mut seen = Seen::default();
        for line in text.lines() {
            let (cmd, _) = head(line);
            seen.keep(cmd, line);
            seen.inside = cmd == "model" || seen.inside && cmd != "end";
        }
        assert!(!seen.works.contains("box") && seen.works.matches("model").count() == 1);
        let plots = [text, seen.works.as_str()].map(|t| json!(built(t)));
        assert_eq!(plots[0], plots[1]);
        let grounds = [text, seen.works.as_str()].map(|t| {
            let mut ground = json!({"dress":{}});
            finished(t, &mut ground);
            ground
        });
        assert_eq!(grounds[0], grounds[1]);
        assert_eq!(grounds[0]["dress"]["paths"].as_array().unwrap().len(), 2);
        assert!(!grounds[0]["plots"].is_null());
    }
}
