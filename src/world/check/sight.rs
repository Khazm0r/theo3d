//! Rays from inside of rooms: holes in floor, wall and roof, and light. The
//! cost of the picture from each room comes from the same places.
use super::super::far::{Far, REACH};
use super::*;
use std::f64::consts::TAU;

/// Between two rays towards floor and roof.
const GRID: f64 = 0.3;
const RAYS: usize = 12_000;
/// Triangles in one direction of view, at the distances of the game.
const HEAVY: f64 = 6e6;
/// A thing is drawn up to this many times its size, see `small` in world.gd.
const SMALL: f64 = 300.;
/// Collision boxes that a physics engine still handles without a thought.
const BOXES: usize = 6000;

pub(super) fn inspect(
    scene: &Scene<'_>,
    rooms: &[Zone],
    memory: Option<&Memory<'_>>,
    tracks: &mut Vec<(u128, Track)>,
) -> Vec<Finding> {
    let found = theo_geom::try_parts(
        rooms.iter(),
        200_000,
        |r| (r.size.x * r.size.y) as usize + 1,
        |_, r| {
            // The rooms of a ruin are open on purpose.
            let middle = r.point(0., 0., 0.4 * r.size.z);
            if scene.input.facts.ruins.iter().any(|a| a.holds(middle)) {
                return Ok((vec![], None));
            }
            let fallen = &scene.input.facts.known.fallen;
            if fallen.iter().any(|a| a.distance(r.at) < 0.1) {
                return Ok((vec![], None));
            }
            let key = memory.map_or(0, |_| scene.around(r, rooms));
            if let Some(track) = memory.and_then(|m| m.room(key)) {
                return Ok((vec![], Some((key, track))));
            }
            let look = |w: &Watch<'_>| {
                let mut list = vec![];
                let day = w.holes(r, rooms, &mut list);
                w.dark(r, day, &mut list);
                list
            };
            let (list, track) = Watch::track(scene, false, look, Vec::is_empty);
            Ok::<_, std::convert::Infallible>((list, track.map(|t| (key, t))))
        },
    )
    .unwrap_or_else(|e| match e {});
    let mut list = vec![];
    for (more, track) in found {
        list.extend(more);
        tracks.extend(track.filter(|_| memory.is_some()));
    }
    scene.heavy(rooms, &mut list);
    list
}

/// Marked cells of a grid in connected groups: lower and upper corner.
fn groups(marks: &[bool], wide: usize) -> Vec<[usize; 5]> {
    let mut seen = marks.to_vec();
    let mut list = vec![];
    for first in 0..seen.len() {
        if !seen[first] {
            continue;
        }
        seen[first] = false;
        let mut stack = vec![first];
        let mut b = [usize::MAX, 0, usize::MAX, 0, 0];
        while let Some(k) = stack.pop() {
            let (x, y) = (k % wide, k / wide);
            b = [b[0].min(x), b[1].max(x), b[2].min(y), b[3].max(y), b[4] + 1];
            let next = [
                (x > 0).then(|| k - 1),
                (x + 1 < wide).then_some(k + 1),
                k.checked_sub(wide),
                Some(k + wide).filter(|k| *k < seen.len()),
            ];
            for n in next.into_iter().flatten() {
                if seen[n] {
                    seen[n] = false;
                    stack.push(n);
                }
            }
        }
        list.push(b);
    }
    list
}

impl Scene<'_> {
    /// Everything of the script that a room depends on, for the memory. The
    /// rest are the things that its rays meet.
    fn around(&self, r: &Zone, rooms: &[Zone]) -> u128 {
        let mut print = theo_geom::Print::default();
        let mut add = |z: &Zone| {
            // All of it but its place in the script.
            let z = Zone {
                line: 0,
                ..z.clone()
            };
            print.text(&format!("{z:?}"));
        };
        add(r);
        // Farther than a look out of the doorways and down the stairs.
        let own = r.area(14.);
        let meets =
            |b: [f64; 4]| own[0] <= b[2] && b[0] <= own[2] && own[1] <= b[3] && b[1] <= own[3];
        rooms
            .iter()
            .filter(|o| meets(o.area(1.5)))
            .for_each(&mut add);
        let doors = self.input.zones.iter().filter(|z| z.name == "entrance");
        doors.filter(|z| meets(z.area(3.))).for_each(&mut add);
        for (at, range) in self.lamps() {
            if at.distance(r.at) < range + 2. * r.size.length() {
                print.numbers(&[at.x, at.y, at.z, range]);
            }
        }
        print.finish()
    }
    /// Place and reach of all lights.
    fn lamps(&self) -> impl Iterator<Item = (Vec3, f64)> + '_ {
        let lights = self.input.lights.iter().filter(|l| l.power > 0.);
        lights
            .filter_map(|l| {
                let range = l.range.unwrap_or((40. * l.power).sqrt());
                Some((Vec3::from_array(l.at?), range))
            })
            .chain(self.input.flames.iter().copied())
    }
}
impl Watch<'_> {
    /// First surface that is not terrain far below or above a room.
    fn see(&self, p: Vec3, dir: Vec3) -> Option<(f64, bool)> {
        let hit = self.seen(p, dir)?;
        Some((hit.distance, hit.normal.dot(dir) < 0.))
    }
    /// A ray can slip through the seam of two boxes that only touch, so ask
    /// its neighbours before calling it open.
    fn seen(&self, p: Vec3, dir: Vec3) -> Option<Contact> {
        let side = dir.normalize().any_orthonormal_vector();
        let up = side.cross(dir.normalize());
        let near = [side * 0.013 + up * 0.007, side * -0.009 + up * -0.012];
        self.cast(p, dir)
            .or_else(|| near.into_iter().find_map(|d| self.cast(p + d, dir)))
    }

    /// Reports what is missing and returns whether daylight comes in.
    fn holes(&self, r: &Zone, rooms: &[Zone], list: &mut Vec<Finding>) -> bool {
        let [w, d, h] = r.size.to_array();
        let step = GRID.max((w * d / RAYS as f64).sqrt());
        let [nx, ny] = [w, d].map(|s| ((s - 0.1) / step).floor().max(1.) as usize);
        let mut above = vec![false; nx * ny];
        let mut below = vec![false; nx * ny];
        let mut free = 0usize;
        let mut open = 0usize;
        let eye = 1.4f64.min(0.6 * h);
        let place = |k: usize| {
            let x = ((k % nx) as f64 + 0.5) / nx as f64 - 0.5;
            let y = ((k / nx) as f64 + 0.5) / ny as f64 - 0.5;
            [x * (w - 0.1), y * (d - 0.1)]
        };
        let inner = self.inner(r, eye, [nx, ny], place);
        for k in (0..nx * ny).filter(|k| inner[*k]) {
            let [x, y] = place(k);
            let p = r.point(x, y, eye);
            let up = self.see(p, Vec3::Z);
            let down = self.see(p, -Vec3::Z);
            // Inside a column or in the rock around a cave.
            if up.is_some_and(|h| !h.1) || down.is_some_and(|h| !h.1) {
                continue;
            }
            free += 1;
            if up.is_none() {
                // Stairs into a yard on the next floor are open on purpose.
                let higher = rooms.iter().any(|o| {
                    let b = Vec3::new(p.x, p.y, o.at.z + 0.5);
                    o.at.z > r.at.z + 0.8 * h && o.holds(b, 0.)
                });
                above[k] = !higher;
                open += 1;
            }
            let lower = rooms.iter().any(|o| {
                let b = Vec3::new(p.x, p.y, o.at.z + 0.5);
                o.at.z < r.at.z - 1. && o.holds(b, 1.5)
            });
            below[k] = !lower && down.is_none_or(|h| h.0 > eye + 6.);
        }
        if free < 9 {
            return false;
        }
        let cell = [(w - 0.1) / nx as f64, (d - 0.1) / ny as f64];
        // Open to the sky on purpose, such as a yard or a canyon.
        let roofed = open * 2 < free;
        for (marks, name, z) in [(&above, "roof", h), (&below, "floor", 0.)] {
            if name == "roof" && !roofed {
                continue;
            }
            for [a, b, c, e, _] in groups(marks, nx) {
                let [x, y] = [
                    0.5 * ((a + b + 1) as f64) / nx as f64 - 0.5,
                    0.5 * ((c + e + 1) as f64) / ny as f64 - 0.5,
                ];
                let at = r.point(x * (w - 0.1), y * (d - 0.1), z);
                let size = vec![(b + 1 - a) as f64 * cell[0], (e + 1 - c) as f64 * cell[1]];
                let fix = format!("{name} is missing here, close it with a box of this size");
                list.push(Finding {
                    size,
                    room: r.name.clone(),
                    ..Finding::new("hole", at, r.line, fix)
                });
            }
        }
        let day = open > 0 || self.windows(r, eye);
        if roofed {
            let seen: Vec<_> = (0..nx * ny)
                .filter(|k| inner[*k])
                .map(|k| r.point(place(k)[0], place(k)[1], eye))
                .collect();
            self.walls(r, rooms, &seen, list);
        }
        day
    }

    /// Cells of a grid at eye height that hang together with the middle. The
    /// corners of a round cave lie in or behind the rock.
    fn inner(
        &self,
        r: &Zone,
        eye: f64,
        [nx, ny]: [usize; 2],
        place: impl Fn(usize) -> [f64; 2],
    ) -> Vec<bool> {
        let at = |k: usize| r.point(place(k)[0], place(k)[1], eye);
        let mut inner = vec![false; nx * ny];
        // The first free place on the way from the middle.
        let mut order: Vec<_> = (0..nx * ny).collect();
        let far = |k: &usize| place(*k)[0].hypot(place(*k)[1]);
        order.sort_by(|a, b| far(a).total_cmp(&far(b)));
        let free = |k: &usize| {
            [Vec3::Z, -Vec3::Z]
                .into_iter()
                .all(|d| self.see(at(*k), d).is_none_or(|h| h.1))
        };
        let Some(first) = order.into_iter().take(400).find(free) else {
            return inner;
        };
        inner[first] = true;
        let mut stack = vec![first];
        while let Some(k) = stack.pop() {
            let (x, y) = (k % nx, k / nx);
            let next = [
                (x > 0).then(|| k - 1),
                (x + 1 < nx).then_some(k + 1),
                (y > 0).then(|| k - nx),
                (y + 1 < ny).then_some(k + nx),
            ];
            for n in next.into_iter().flatten() {
                if inner[n] || !r.round(place(n)) {
                    continue;
                }
                let (p, q) = (at(k), at(n));
                let long = p.distance(q);
                if self.cast(p, q - p).is_none_or(|h| h.distance > long) {
                    inner[n] = true;
                    stack.push(n);
                }
            }
        }
        inner
    }

    /// Does any ray from the middle parts of a room reach the sky?
    fn windows(&self, r: &Zone, eye: f64) -> bool {
        let [w, d, h] = r.size.to_array();
        [[0., 0.], [0.3, 0.3], [-0.3, 0.3], [0.3, -0.3], [-0.3, -0.3]]
            .into_iter()
            .any(|[x, y]| {
                let p = r.point(x * w, y * d, eye);
                (0..160).any(|i| {
                    // Even over the upper half of a sphere.
                    let z = (i as f64 + 0.5) / 160.;
                    let (s, c) = libm::sincos(i as f64 * 2.399_963);
                    let flat = (1. - z * z).sqrt();
                    let up = Vec3::new(c * flat, s * flat, z * (h / w.max(d)).min(1.));
                    self.cast(p, up).is_none()
                })
            })
    }

    /// Slits at the foot of a wall and below the ceiling. Windows lie between
    /// the two, doorways are as wide as a person.
    fn walls(&self, r: &Zone, rooms: &[Zone], seen: &[Vec3], list: &mut Vec<Finding>) {
        let [w, d, h] = r.size.to_array();
        let doors: Vec<_> = self
            .input
            .zones
            .iter()
            .filter(|z| z.name == "entrance")
            .map(|z| z.at)
            .collect();
        for side in 0..4 {
            let (long, deep) = if side % 2 == 0 { (w, d) } else { (d, w) };
            let turn = |s: f64, out: f64| match side {
                0 => [s, -out],
                1 => [out, s],
                2 => [-s, out],
                _ => [-out, -s],
            };
            let step = 0.05f64.max(long / 2000.);
            let n = ((long - 0.1) / step) as usize;
            for (z, name) in [(0.1, "foot"), (h - 0.08, "top")] {
                let mut run = 0usize;
                // Whether the last place without a slit was a doorway.
                let (mut gate, mut before) = (false, false);
                for i in 0..=n {
                    let s = 0.05 + i as f64 * step - 0.5 * long;
                    let [x, y] = turn(s, 0.5 * deep - 0.25f64.min(0.3 * deep));
                    let p = r.point(x, y, z);
                    let round = r.round([x, y]);
                    let [dx, dy] = turn(0., 1.);
                    let dir = r.point(dx, dy, 0.) - r.at;
                    // Wall above the slit, or below it, so this is no door.
                    let wall = r.point(x, y, if name == "foot" { 1. } else { h - 0.5 });
                    let open = i < n
                        && round
                        && self.seen(p, dir).is_none()
                        && self.see(wall, dir).is_some_and(|h| h.0 < 1.5)
                        && doors.iter().all(|q| q.distance(p) > 2.5)
                        && self.faces(p, seen)
                        // Along a row of doorways out of the front door.
                        && !(1..12).any(|i| {
                            let q = p + dir * f64::from(i);
                            rooms.iter().any(|o| o.holds(q, 0.5) && !o.holds(r.at, 0.))
                        });
                    if open {
                        if run == 0 {
                            before = gate;
                        }
                        run += 1;
                        continue;
                    }
                    let wide = run as f64 * step;
                    run = 0;
                    gate =
                        name == "foot" && i < n && self.see(wall, dir).is_none_or(|h| h.0 >= 1.5);
                    // The mouth of a cave is wider at its foot.
                    if wide < 0.08 || (before || gate) && wide < 0.3 {
                        continue;
                    }
                    let [x, y] = turn(s - 0.5 * wide - 0.5 * step, 0.5 * deep);
                    let fix = format!("the sky shows through the {name} of this wall, close it");
                    list.push(Finding {
                        size: vec![wide],
                        room: r.name.clone(),
                        ..Finding::new("hole", r.point(x, y, z), r.line, fix)
                    });
                }
            }
        }
    }

    /// Whether a place near a wall belongs to the room.
    fn faces(&self, p: Vec3, seen: &[Vec3]) -> bool {
        let near = |q: &&Vec3| (q.x - p.x).hypot(q.y - p.y);
        let close = seen.iter().min_by(|a, b| near(a).total_cmp(&near(b)));
        close.is_some_and(|q| {
            let way = p - *q;
            let hit = self.cast(*q, way);
            hit.is_none_or(|h| h.distance > way.length())
        })
    }

    fn dark(&self, r: &Zone, day: bool, list: &mut Vec<Finding>) {
        if day {
            return;
        }
        let [w, d, h] = r.size.to_array();
        let spots = [
            [0., 0.],
            [0.3, 0.3],
            [-0.3, 0.3],
            [0.3, -0.3],
            [-0.3, -0.3],
            [0., 0.4],
            [0., -0.4],
        ];
        let points: Vec<_> = spots
            .into_iter()
            .map(|[x, y]| r.point(x * w, y * d, 1.4f64.min(0.6 * h)))
            .collect();
        for (at, range) in self.lamps() {
            let lit = points.iter().any(|p| {
                let way = at - *p;
                let far = way.length();
                far < 0.9 * range
                    && self
                        .cast(*p, way)
                        // Its own glass or flame does not count.
                        .is_none_or(|h| h.distance > far - 0.5)
            });
            if lit || r.holds(at, 0.) {
                return;
            }
        }
        let fix = "no lamp or window lights this room, use lamps=1 or a light inside";
        list.push(Finding {
            room: r.name.clone(),
            ..Finding::new("dark", r.at, r.line, fix)
        });
    }
}
impl Scene<'_> {
    /// Triangles that the game draws from the middle of each room.
    fn heavy(&self, rooms: &[Zone], list: &mut Vec<Finding>) {
        let mut eyes: Vec<_> = rooms
            .iter()
            .map(|r| {
                (
                    r.at + Vec3::Z * 1.6,
                    r.name.as_str(),
                    r.line,
                    r.group.as_str(),
                )
            })
            .collect();
        eyes.push((point(self.input.job.view), "", 0, ""));
        // Walls hide what stands in the rooms of other houses.
        let homes: Vec<_> = (self.input.batches.iter())
            .map(|b| {
                let mid = (b.bounds.min + b.bounds.max) * 0.5;
                let room = rooms
                    .iter()
                    .filter(|r| !r.group.is_empty() && r.holds(mid, 0.));
                room.map(|r| r.group.as_str())
                    .find(|_| b.bounds.max.z - b.bounds.min.z < 2.4)
            })
            .collect();
        let size = self.input.bounds.max - self.input.bounds.min;
        let far = Far::wanted(self.input.job, size);
        // Eight directions, each with its share of the batches.
        let look = |eye: &Vec3, group: &str| {
            let mut sums = [0f64; 8];
            let mut parts = vec![[0f64; 8]; self.input.models.len()];
            for (b, home) in self.input.batches.iter().zip(&homes) {
                if home.is_some_and(|h| h != group) {
                    continue;
                }
                let mid = Vec3::from_array(b.center.map(f64::from));
                let (radius, way) = (f64::from(b.radius), mid - *eye);
                let gap = (way.length() - radius).max(0.);
                if gap >= f64::from(self.input.job.far) {
                    continue;
                }
                // From there on one simple model stands for a whole house.
                if far && b.home.is_some() && gap > f64::from(REACH) {
                    continue;
                }
                let model = &self.input.models[b.model];
                // Small things end where they are less than a pixel.
                let scale = b.items.iter().map(|i| i.scale).fold(0., f32::max);
                let size = (model.bounds.max - model.bounds.min).length() * f64::from(scale);
                if gap > SMALL * size {
                    continue;
                }
                let level = model
                    .levels
                    .partition_point(|l| f64::from(l.distance) <= gap);
                let n = model.levels[level.max(1) - 1].triangles * b.items.len();
                let wide = libm::asin((radius / way.length().max(radius)).min(1.));
                for (i, sum) in sums.iter_mut().enumerate() {
                    let turn = TAU * i as f64 / 8.;
                    let angle = libm::atan2(way.y, way.x) - turn;
                    let angle = libm::remainder(angle, TAU).abs();
                    // Half of a view 75 degrees wide.
                    if gap == 0. || angle < 0.65 + wide {
                        *sum += n as f64;
                        parts[b.model][i] += n as f64;
                    }
                }
            }
            (sums, parts)
        };
        let all = theo_geom::try_parts(
            eyes.iter(),
            eyes.len() * self.input.batches.len(),
            |_| 1,
            |_, e| Ok::<_, std::convert::Infallible>(look(&e.0, e.3).0),
        )
        .unwrap_or_else(|e| match e {});
        let mut worst = (0., 0, 0);
        for (k, sums) in all.iter().enumerate() {
            for (i, sum) in sums.iter().enumerate() {
                if *sum > worst.0 {
                    worst = (*sum, k, i);
                }
            }
        }
        if worst.0 > HEAVY {
            let (at, room, _, group) = eyes[worst.1];
            let parts = look(&at, group).1;
            let part = |m: usize| parts[m][worst.2];
            let top = (0..parts.len()).max_by(|a, b| part(*a).total_cmp(&part(*b)));
            let item = self.items.iter().find(|i| Some(i.place.model) == top);
            let Some(item) = item else { return };
            let model = self.name(item);
            let [all, own] = [worst.0, part(item.place.model)].map(|n| say(n / 1e6));
            let fix = format!(
                "{all} million triangles in one view, {own} of them {model}: fewer copies, lod= or quality standard"
            );
            list.push(Finding {
                room: room.to_owned(),
                model,
                ..Finding::new("heavy", at, item.line, fix)
            });
        }
        let mut boxes = HashMap::<usize, usize>::new();
        for i in &self.items {
            *boxes.entry(i.place.model).or_default() +=
                self.input.models[i.place.model].boxes.len();
        }
        let all: usize = boxes.values().sum();
        // Furniture of many houses is spread over the whole place.
        if all > BOXES.max(150 * rooms.len()) {
            let top = boxes.iter().max_by_key(|(m, n)| (**n, **m)).map(|b| *b.0);
            if let Some(item) = self.items.iter().find(|i| Some(i.place.model) == top) {
                let model = self.name(item);
                let fix = format!("{all} collision boxes, give {model} fewer colliders=");
                list.push(Finding {
                    model,
                    ..Finding::new("heavy", item.bounds.min, item.line, fix)
                });
            }
        }
    }
}
