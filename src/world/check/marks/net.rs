//! Everything that a person reaches from the start, with the length of the
//! way: open land on a coarse grid, buildings and caves on a fine one.
use super::super::body::{CELL, Gait, Hall, PERSON, Reach};
use super::super::*;
use super::flat;
use crate::generate::basin::Waters;
use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap};
use std::sync::{Mutex, OnceLock};

/// Places of the open land.
const PLACES: f64 = 200_000.;
/// Places of one building or cave.
const INDOORS: f64 = 250_000.;
const NONE: u32 = u32::MAX;
/// Straight on, without a step aside.
pub(super) const STRAIGHT: Gait = Gait {
    aside: false,
    ..PERSON
};
/// Heights at which a body meets something without a collision shape.
const BODY: [f64; 3] = [0.4, 1., 1.6];

/// The scene with what walks need to know.
pub(super) struct Field<'a> {
    pub scene: &'a Scene<'a>,
    pub hall: Hall<'a>,
    water: Option<&'a Waters>,
    /// Flowers and grass, by placement.
    low: Vec<bool>,
    /// Made of water or lava, by placement.
    wet: Vec<bool>,
    any_wet: bool,
}
impl<'a> Field<'a> {
    pub fn new(scene: &'a Scene<'a>, rooms: &[Zone]) -> Self {
        let job = scene.input.job;
        let liquid: Vec<_> = (job.prototypes.iter())
            .map(|p| {
                let all = p.look.iter().flat_map(|l| &l.materials);
                let all = all.filter(|m| {
                    let name = m.name.as_deref().unwrap_or("").to_ascii_lowercase();
                    let flows = theo_render::FinishPattern::Current;
                    ["water", "lava", "magma", "wasser"]
                        .iter()
                        .any(|w| name.contains(w))
                        || m.detail.as_ref().is_some_and(|d| d.pattern == flows)
                });
                all.count() > 0
            })
            .collect();
        let low = |i: &Item<'_>| {
            let size = i.bounds.max - i.bounds.min;
            !i.built && !i.ground && size.z < 0.8
        };
        // A whole hall with a basin in it is not water.
        let wet = |i: &Item<'_>| {
            let size = i.bounds.max - i.bounds.min;
            liquid[i.place.model] && !i.ground && !(i.frame && size.z > 2.)
        };
        let wet: Vec<_> = scene.items.iter().map(wet).collect();
        Self {
            hall: Hall::new(scene.input, ways::loose(scene, rooms)),
            water: Some(&job.water).filter(|w| !w.is_empty()),
            low: scene.items.iter().map(low).collect(),
            any_wet: wet.contains(&true),
            wet,
            scene,
        }
    }
    /// The first thing along a ray that stops a body, and whether the ray
    /// starts inside of it.
    pub fn meets(&self, p: Vec3, dir: Vec3, reach: f64) -> Option<(f64, bool, usize)> {
        let mut gone = 0.;
        for _ in 0..12 {
            let hit = (self.scene.probe).cast_within(p + dir * gone, dir, reach - gone)?;
            gone += hit.distance;
            if gone > reach {
                return None;
            }
            let k = hit.object_id as usize - 1;
            if !self.low[k] {
                return Some((gone, hit.normal.dot(dir) > 0., k));
            }
            gone += 1e-4;
        }
        None
    }
    /// In water or lava, or right beside it.
    pub fn soaked(&self, p: Vec3, margin: f64) -> bool {
        if self.water.is_some_and(|w| w.under(p.x, p.y, margin)) {
            // A bridge or a cave below a lake is dry.
            let land = self.hall.land_at([p.x, p.y]);
            if land.is_none_or(|z| (z - p.z).abs() < 0.35) {
                return true;
            }
        }
        self.any_wet && {
            let hit = (self.scene.probe).cast_within(p + Vec3::Z * 0.9, -Vec3::Z, 1.2);
            hit.is_some_and(|h| self.wet[h.object_id as usize - 1])
        }
    }
    /// Steepest rise around a place, as height by width.
    pub fn slope(&self, p: Vec3, wide: f64) -> f64 {
        let sides = [[1., 0.], [-1., 0.], [0., 1.], [0., -1.]];
        let rise = sides.map(|[x, y]| {
            let q = p + Vec3::new(x * wide, y * wide, wide.max(0.5));
            // Nothing there is steeper than anything.
            let z = self.hall.ground(q, 2. * wide.max(0.5), false);
            z.map_or(9., |z| (z - p.z).abs() / wide)
        });
        rise.into_iter().fold(0., f64::max)
    }
    /// The highest floor below the sky, one step above the terrain at most.
    pub fn open(&self, x: f64, y: f64) -> Option<Vec3> {
        let land = self.hall.land_at([x, y])?;
        let z = self.hall.ground(Vec3::new(x, y, land + 1.), 3., false)?;
        Some(Vec3::new(x, y, z))
    }
    /// Straight from one place to another on foot, by collision alone.
    pub fn walk(&self, a: Vec3, b: Vec3) -> Option<Vec3> {
        let n = ((b.x - a.x).hypot(b.y - a.y) / CELL).ceil().max(1.);
        let mut at = a;
        for i in 1..=n as usize {
            let t = i as f64 / n;
            let (x, y) = (a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
            at = self.hall.step(at, x, y, STRAIGHT)?;
        }
        ((at.z - b.z).abs() < 0.4).then_some(at)
    }
    /// The same past everything that can be seen, and on dry ground.
    pub fn passes(&self, a: Vec3, b: Vec3) -> bool {
        let long = (b.x - a.x).hypot(b.y - a.y);
        let n = (long / 0.75).ceil().max(1.);
        let mut at = a;
        (1..=n as usize).all(|i| {
            let t = i as f64 / n;
            let q = Vec3::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, at.z);
            // Its height follows from the steps up to here.
            let steps = ((q.x - at.x).hypot(q.y - at.y) / CELL).ceil().max(1.);
            let from = at;
            for k in 1..=steps as usize {
                let t = k as f64 / steps;
                let (x, y) = (from.x + (q.x - from.x) * t, from.y + (q.y - from.y) * t);
                let Some(next) = self.hall.step(at, x, y, STRAIGHT) else {
                    return false;
                };
                at = next;
            }
            self.sees(from, at) && !self.soaked(at, 0.1) && !self.perched(at)
        }) && (at.z - b.z).abs() < 0.4
    }
    /// On top of a bench, a crate or a stone instead of the floor.
    pub fn perched(&self, p: Vec3) -> bool {
        let land = self.hall.land_at([p.x, p.y]);
        if land.is_some_and(|z| (z - p.z).abs() < 0.1) {
            return false;
        }
        let down = self.meets(p + Vec3::Z * 0.3, -Vec3::Z, 0.6);
        down.is_some_and(|(far, _, k)| {
            let i = &self.scene.items[k];
            let size = i.bounds.max - i.bounds.min;
            // A rug or a sill is no obstacle, and a bridge is a way.
            let small = size.x.min(size.y) < 3.;
            let top = p.z + 0.3 - far;
            !i.built && !i.ground && !i.frame && small && top - i.bounds.min.z > 0.12
        })
    }
    /// Nothing solid between two places close to each other.
    pub fn sees(&self, a: Vec3, b: Vec3) -> bool {
        let way = b - a;
        let long = way.length();
        if long < 1e-6 {
            return true;
        }
        let dir = way / long;
        let side = Vec3::new(-dir.y, dir.x, 0.).normalize_or_zero() * 0.28;
        let mid = Vec3::Z * BODY[1];
        BODY.iter()
            .all(|h| self.meets(a + Vec3::Z * *h, dir, long).is_none())
            && self.meets(a + mid + side, dir, long).is_none()
            && self.meets(a + mid - side, dir, long).is_none()
    }
    /// Room for something round of this size, in the open and not in a thing.
    pub fn free(&self, p: Vec3, wide: f64) -> bool {
        let up = self.meets(p + Vec3::Z * 0.15, Vec3::Z, 1.75);
        if up.is_some() || !self.hall.fits(p, PERSON) || self.soaked(p, 0.4) {
            return false;
        }
        [0.35, 1.1].iter().all(|h| {
            (0..12).all(|i| {
                let (s, c) = libm::sincos(f64::from(i) * std::f64::consts::TAU / 12.);
                let q = p + Vec3::Z * *h;
                self.meets(q, Vec3::new(c, s, 0.), wide).is_none()
            })
        }) && self.shut(p).is_none()
    }
    /// The closed thing around a place, if its faces look away from here.
    pub fn shut(&self, p: Vec3) -> Option<usize> {
        let q = p + Vec3::Z * 0.5;
        let mut last = None;
        for dir in [Vec3::X, -Vec3::X, Vec3::Y] {
            let hit = self.meets(q, dir, 1e4)?;
            if !hit.1 || self.scene.items[hit.2].ground {
                return None;
            }
            last = Some(hit.2);
        }
        last
    }
}

/// Squares of eight metres with the rooms above them.
pub(super) struct Rooms<'a> {
    pub list: &'a [Zone],
    squares: HashMap<[i32; 2], Vec<usize>>,
}
impl<'a> Rooms<'a> {
    pub fn new(list: &'a [Zone]) -> Self {
        let mut squares = HashMap::<_, Vec<_>>::new();
        for (i, r) in list.iter().enumerate() {
            let [a, b, c, d] = r.area(0.5).map(|v| (v / 8.).floor() as i32);
            for x in a..=c {
                for y in b..=d {
                    squares.entry([x, y]).or_default().push(i);
                }
            }
        }
        Self { list, squares }
    }
    /// The room whose floor a place belongs to.
    pub fn at(&self, p: Vec3, margin: f64) -> Option<usize> {
        let at = [p.x, p.y].map(|v| (v / 8.).floor() as i32);
        let near = self.squares.get(&at)?.iter().copied();
        let up = |i: &usize| (p.z - self.list[*i].at.z).abs();
        near.filter(|i| {
            let r = &self.list[*i];
            let [x, y] = r.local(p);
            // The floor of a cave rises and falls, stairs belong to nobody.
            let play: f64 = if r.group.is_empty() { 3. } else { 0.4 };
            let inside = (-play..play.min(r.size.z)).contains(&(p.z - r.at.z));
            x.abs() <= 0.5 * r.size.x + margin && y.abs() <= 0.5 * r.size.y + margin && inside
        })
        .min_by(|a, b| up(a).total_cmp(&up(b)))
    }
}

/// A place: number of its patch, the last one is open land, and of its node.
pub(super) type Place = (usize, usize);

/// Steps that somebody has looked at closely. Patrols ask again and again.
struct Steps(Vec<Mutex<HashMap<[usize; 2], bool>>>);
impl Steps {
    fn new() -> Self {
        Self((0..64).map(|_| Mutex::default()).collect())
    }
    fn free(&self, from: usize, to: usize, look: impl FnOnce() -> bool) -> bool {
        let part = || self.0[from % self.0.len()].lock().expect("steps");
        let known = part().get(&[from, to]).copied();
        known.unwrap_or_else(|| {
            let free = look();
            part().insert([from, to], free);
            free
        })
    }
}

/// Open land below the sky.
struct Land {
    from: [f64; 2],
    step: f64,
    n: [usize; 2],
    at: Vec<Option<Vec3>>,
    /// Ways to the next place along X, along Y and to both corners.
    ways: Vec<[bool; 4]>,
    dist: Vec<f64>,
    steps: Steps,
}
const TURNS: [[i32; 2]; 4] = [[1, 0], [0, 1], [1, 1], [-1, 1]];

/// One building or cave.
struct Patch {
    /// Its rooms.
    own: Vec<usize>,
    /// The first node lies at its entrance.
    door: bool,
    reach: Reach,
    /// Metres from the first node.
    depth: Vec<f64>,
    area: [f64; 4],
    /// Room of each node.
    room: Vec<u32>,
    /// Metres from the start to the first node.
    first: f64,
    /// Nodes by their spot, for the searches.
    spots: OnceLock<HashMap<[i32; 2], Vec<usize>>>,
    known: Steps,
}

pub(super) struct Net<'a> {
    pub field: &'a Field<'a>,
    pub rooms: &'a Rooms<'a>,
    patches: Vec<Patch>,
    land: Option<Land>,
}

impl<'a> Net<'a> {
    pub fn new(field: &'a Field<'a>, rooms: &'a Rooms<'a>, start: Option<Vec3>) -> Self {
        let zones = field.scene.input.zones;
        let mut starts: Vec<(Vec<usize>, Zone)> = vec![];
        let mut groups: Vec<&str> = zones.iter().map(|z| z.group.as_str()).collect();
        groups.dedup();
        for g in groups {
            let own = |i: &usize| rooms.list[*i].group == g;
            let all: Vec<_> = (0..rooms.list.len()).filter(own).collect();
            let door = zones.iter().find(|z| z.group == g && z.name == "entrance");
            let first = door.or(all.first().map(|i| &rooms.list[*i]));
            if let Some(first) = first.filter(|_| !g.is_empty() && !all.is_empty()) {
                starts.push((all, first.clone()));
            }
        }
        for (i, r) in rooms.list.iter().enumerate() {
            if r.group.is_empty() {
                starts.push((vec![i], r.clone()));
            }
        }
        let made = theo_geom::try_parts(
            starts.iter(),
            starts.len() * 4000,
            |s| s.0.len(),
            |_, (all, first)| {
                Ok::<_, std::convert::Infallible>(Patch::new(field, rooms, all, first, start))
            },
        );
        let made = made.unwrap_or_else(|e| match e {});
        Self {
            field,
            rooms,
            patches: made.into_iter().flatten().collect(),
            land: Land::new(field, rooms),
        }
    }
    pub fn at(&self, (patch, node): Place) -> Vec3 {
        match self.patches.get(patch) {
            Some(p) => p.reach.nodes[node].at,
            None => (self.land.as_ref())
                .and_then(|l| l.at[node])
                .unwrap_or_default(),
        }
    }
    pub fn room(&self, (patch, node): Place) -> Option<usize> {
        let room = self.patches.get(patch).map_or(NONE, |p| p.room[node]);
        (room != NONE).then_some(room as usize)
    }
    /// Metres from the start, infinite for a place that nobody reaches.
    pub fn dist(&self, (patch, node): Place) -> f64 {
        match self.patches.get(patch) {
            Some(p) => p.first + p.depth[node],
            None => self.land.as_ref().map_or(f64::INFINITY, |l| l.dist[node]),
        }
    }
    /// All places inside of rooms and on open land that can be reached.
    pub fn places(&self) -> impl Iterator<Item = Place> + '_ {
        let rooms = (self.patches.iter().enumerate()).filter(|(_, p)| p.first.is_finite());
        let rooms = rooms.flat_map(|(k, p)| {
            let inside = |i: &usize| p.room[*i] != NONE;
            (0..p.room.len()).filter(inside).map(move |i| (k, i))
        });
        let land = self.land.iter().flat_map(|l| {
            let near = |i: &usize| l.dist[*i].is_finite();
            (0..l.dist.len()).filter(near)
        });
        rooms.chain(land.map(|i| (self.patches.len(), i)))
    }
    /// The rooms on the way into a building up to a place, the last one first.
    pub fn trail(&self, (patch, mut node): Place) -> Vec<usize> {
        let Some(p) = self.patches.get(patch) else {
            return vec![];
        };
        let mut rooms = vec![];
        loop {
            let room = p.room[node];
            if room != NONE && rooms.last() != Some(&(room as usize)) {
                rooms.push(room as usize);
            }
            let from = p.reach.nodes[node].from;
            if from == node || node == 0 {
                return rooms;
            }
            node = from;
        }
    }
    /// Pairs of parts that a door, an opening or a stair joins, if `of` names
    /// the part of each room.
    pub fn doors(&self, of: &[Option<usize>]) -> BTreeSet<[usize; 2]> {
        let mut pairs = BTreeSet::new();
        for p in self.patches.iter().filter(|p| p.door) {
            let nodes = &p.reach.nodes;
            let part = |i: usize| match p.room[i] {
                NONE => None,
                r => of[r as usize],
            };
            let mut squares = HashMap::<[i32; 2], Vec<usize>>::new();
            for (i, n) in nodes.iter().enumerate() {
                squares.entry(n.spot).or_default().push(i);
            }
            let beside = |i: usize| {
                let [x, y] = nodes[i].spot;
                let near = [[1, 0], [-1, 0], [0, 1], [0, -1]].map(|[a, b]| [x + a, y + b]);
                let near = near.into_iter().filter_map(|k| squares.get(&k)).flatten();
                let level = move |j: &usize| (nodes[*j].at.z - nodes[i].at.z).abs() < 0.6;
                near.copied().filter(level).collect::<Vec<_>>()
            };
            let mut join = |a: usize, b: usize| {
                if a != b {
                    pairs.insert([a.min(b), a.max(b)]);
                }
            };
            // Doorways and stairs belong to no room. All that lies around one
            // of them is joined by it.
            let mut done = vec![false; nodes.len()];
            for i in 0..nodes.len() {
                if let Some(a) = part(i) {
                    for b in beside(i).into_iter().filter_map(part) {
                        join(a, b);
                    }
                    continue;
                }
                if std::mem::replace(&mut done[i], true) {
                    continue;
                }
                let mut stack = vec![i];
                let mut rim = BTreeSet::new();
                while let Some(k) = stack.pop() {
                    for j in beside(k) {
                        match part(j) {
                            Some(b) => {
                                rim.insert(b);
                            }
                            None if !done[j] => {
                                done[j] = true;
                                stack.push(j);
                            }
                            None => {}
                        }
                    }
                }
                for a in &rim {
                    for b in rim.range(a + 1..) {
                        join(*a, *b);
                    }
                }
            }
        }
        pairs
    }
    /// The next place of a net to a position, by its height too.
    pub fn next(&self, p: Vec3, reach: f64) -> Option<Place> {
        let mut best: Option<(f64, Place)> = None;
        let mut take = |d: f64, place: Place| {
            if d < reach && best.is_none_or(|b| d < b.0) {
                best = Some((d, place));
            }
        };
        for (k, patch) in self.patches.iter().enumerate() {
            let [a, b, c, d] = patch.area;
            if !patch.first.is_finite() || p.x < a || p.y < b || p.x > c || p.y > d {
                continue;
            }
            for (i, n) in patch.reach.nodes.iter().enumerate() {
                if (n.at.z - p.z).abs() < 0.8 {
                    take(n.at.distance(p), (k, i));
                }
            }
        }
        if let Some(land) = &self.land {
            // Between the points of a coarse grid nothing is closer.
            let more = (reach / land.step).ceil().max(1.) as i32;
            for i in land.around([p.x, p.y], more) {
                if let Some(at) = land.at[i].filter(|_| land.dist[i].is_finite()) {
                    if (at.z - p.z).abs() < 1.2 {
                        let d = at.distance(p);
                        // Where both know a place, the fine one is better.
                        take(d + 0.5, (self.patches.len(), i));
                    }
                }
            }
        }
        best.map(|b| b.1)
    }
    /// Whether a person gets from the start to a position.
    pub fn reaches(&self, p: Vec3, far: f64) -> Option<Place> {
        let wide = self.land.as_ref().map_or(0., |l| l.step);
        self.next(p, far.max(1.)).or_else(|| {
            let place = self.next(p, far.max(1.6 * wide) + 0.5)?;
            self.field.walk(self.at(place), p).map(|_| place)
        })
    }

    /// The part of the open land that most places belong to.
    pub fn mainland(&self) -> Option<Vec<bool>> {
        let land = self.land.as_ref()?;
        let mut part = vec![NONE; land.at.len()];
        let mut best = (0, NONE);
        for first in 0..part.len() {
            if part[first] != NONE || land.at[first].is_none() {
                continue;
            }
            let mut size = 0;
            let mut stack = vec![first];
            part[first] = first as u32;
            while let Some(i) = stack.pop() {
                size += 1;
                land.beside(i, |j, _| {
                    if part[j] == NONE {
                        part[j] = first as u32;
                        stack.push(j);
                    }
                });
            }
            if size > best.0 {
                best = (size, first as u32);
            }
        }
        Some(part.iter().map(|p| *p == best.1).collect())
    }
    /// The next place of the open land that `of` marks.
    pub fn ashore(&self, [x, y]: [f64; 2], of: &[bool]) -> Option<Vec3> {
        let land = self.land.as_ref()?;
        let far = |i: &usize| {
            let p = land.at[*i].unwrap_or_default();
            (p.x - x).hypot(p.y - y)
        };
        let near = land.around([x, y], 4).filter(|i| of[*i]);
        let near = near.min_by(|a, b| far(a).total_cmp(&far(b)));
        let all = || (0..of.len()).filter(|i| of[*i]);
        near.or_else(|| all().min_by(|a, b| far(a).total_cmp(&far(b))))
            .and_then(|i| land.at[i])
    }
    pub fn span(&self) -> Option<[f64; 4]> {
        let l = self.land.as_ref()?;
        let [x, y] = l.from;
        let [w, d] = l.n.map(|n| (n - 1) as f64 * l.step);
        Some([x, y, x + w, y + d])
    }

    /// Measure all ways from here.
    pub fn begin(&mut self, start: Vec3) {
        for p in &mut self.patches {
            p.first = f64::INFINITY;
        }
        let mut seeds = vec![];
        for p in &mut self.patches {
            // A search from the start itself knows it as its first node.
            let wide = CELL * f64::from(p.steps());
            let near = |n: &body::Node| n.at.distance(start) < wide;
            if let Some(i) = p.reach.nodes.iter().position(near) {
                // From outside the way in is a matter of the open land.
                if i > 0 && p.room[i] == NONE && self.land.is_some() {
                    continue;
                }
                if i > 0 {
                    p.flood(self.field, self.rooms, start);
                }
                p.first = 0.;
            }
        }
        if let Some(land) = &mut self.land {
            land.dist.fill(f64::INFINITY);
            let near: Vec<_> = land.around([start.x, start.y], 2).collect();
            for i in near {
                let Some(at) = land.at[i] else { continue };
                if self.field.walk(start, at).is_some() {
                    seeds.push((start.distance(at), i));
                }
            }
            land.spread(&seeds);
        }
        // On the doorstep of a building without any land before it.
        if seeds.is_empty() && self.patches.iter().all(|p| p.first.is_infinite()) {
            for p in &mut self.patches {
                let wide = CELL * f64::from(p.steps());
                let near = |n: &body::Node| n.at.distance(start) < wide;
                if p.reach.nodes.iter().any(near) {
                    p.flood(self.field, self.rooms, start);
                    p.first = 0.;
                }
            }
        }
        // Out of one part into the next until nothing new follows.
        loop {
            let mut more = self.ashore_all();
            for k in 0..self.patches.len() {
                if !self.patches[k].first.is_finite() {
                    if let Some((far, i)) = self.enter(k) {
                        let p = &mut self.patches[k];
                        let at = p.reach.nodes[i].at;
                        // A cave is known from its middle, but entered here.
                        if !p.door && p.depth[i] > 2. {
                            p.flood(self.field, self.rooms, at);
                            p.first = far;
                        } else {
                            p.first = far;
                        }
                        more = true;
                    }
                }
            }
            if !more {
                break;
            }
        }
    }
    /// From reached buildings out to land that is not reached yet.
    fn ashore_all(&mut self) -> bool {
        let Some(land) = &self.land else {
            return false;
        };
        let mut seeds = vec![];
        for p in self.patches.iter().filter(|p| p.first.is_finite()) {
            let mut tried = HashSet::new();
            for (i, n) in p.reach.nodes.iter().enumerate() {
                if p.room[i] != NONE {
                    continue;
                }
                let Some(k) = land.index([n.at.x, n.at.y]) else {
                    continue;
                };
                let Some(at) = land.at[k].filter(|_| land.dist[k].is_infinite()) else {
                    continue;
                };
                let near = (n.at.x - at.x).hypot(n.at.y - at.y) < 0.75;
                if near && tried.insert(k) && self.field.walk(n.at, at).is_some() {
                    seeds.push((p.first + p.depth[i], k));
                }
            }
        }
        if let Some(land) = self.land.as_mut().filter(|_| !seeds.is_empty()) {
            land.spread(&seeds);
            return true;
        }
        false
    }
    /// Metres from the start to a building, and the node that is entered.
    fn enter(&self, k: usize) -> Option<(f64, usize)> {
        let p = &self.patches[k];
        // Everybody comes in by the door of a building.
        let inner = |i: usize| if p.door { p.depth[i] } else { 0. };
        let mut links = vec![];
        if let Some(land) = &self.land {
            for (i, n) in p.reach.nodes.iter().enumerate() {
                let Some(j) = land.index([n.at.x, n.at.y]) else {
                    continue;
                };
                if land.dist[j].is_finite() {
                    links.push((land.dist[j] + inner(i), land.at[j]?, i));
                }
            }
        }
        // Two buildings or caves that share a floor.
        for q in self.patches.iter().filter(|q| q.first.is_finite()) {
            let ([a, b, c, d], [e, f, g, h]) = (p.area, q.area);
            if a > g || c < e || b > h || d < f {
                continue;
            }
            let key = |v: Vec3| [v.x, v.y, v.z].map(|x| (x / 0.5).round() as i32);
            let nodes = q.reach.nodes.iter().enumerate();
            let known: HashMap<_, _> = nodes.map(|(i, n)| (key(n.at), i)).collect();
            for (i, n) in p.reach.nodes.iter().enumerate() {
                if let Some(&j) = known.get(&key(n.at)) {
                    links.push((q.first + q.depth[j] + inner(i), q.reach.nodes[j].at, i));
                }
            }
        }
        links.sort_by(|a, b| a.0.total_cmp(&b.0));
        let at = |i: usize| p.reach.nodes[i].at;
        let near = links
            .iter()
            .filter(|l| l.1.distance(at(l.2)) < 1.8)
            .take(60);
        near.map(|l| (l.0 + l.1.distance(at(l.2)), l.1, l.2))
            .find(|l| self.field.walk(l.1, at(l.2)).is_some())
            .map(|l| (l.0, l.2))
    }

    /// A walkable line between two places, corner by corner. Whoever has no
    /// use for a long one ends the search at `most` metres.
    pub fn line(&self, a: Place, b: Place, most: f64) -> Option<Vec<Vec3>> {
        if a == b {
            return Some(vec![self.at(a)]);
        }
        if a.0 != b.0 {
            return None;
        }
        let all = match self.patches.get(a.0) {
            Some(p) => p.line(self.field, a.1, b.1),
            None => self.land.as_ref()?.line(self.field, (a.1, b.1), most)?,
        };
        self.pull(&all)
    }
    /// A line that begins in a building and ends outside, or the other way
    /// round. Places of the building's part around its walls join the two.
    pub fn across(&self, a: Place, b: Place) -> Option<Vec<Vec3>> {
        let land = self.patches.len();
        let (inner, outer, turned) = match (a.0 == land, b.0 == land) {
            (false, true) => (a, b, false),
            (true, false) => (b, a, true),
            _ => return None,
        };
        let goal = self.at(outer);
        let p = &self.patches[inner.0];
        let l = self.land.as_ref()?;
        let nodes = p.reach.nodes.iter().enumerate();
        let doors = nodes
            .filter(|(i, _)| p.room[*i] == NONE)
            .filter_map(|(i, n)| {
                let k = l.index([n.at.x, n.at.y])?;
                let at = l.at[k].filter(|q| q.distance(n.at) < 0.8)?;
                let far = (p.depth[i] - p.depth[inner.1]).abs() + at.distance(goal);
                Some((far, i, k))
            });
        let mut doors: Vec<_> = doors.collect();
        doors.sort_by(|a, b| a.0.total_cmp(&b.0));
        doors
            .iter()
            .step_by(1 + doors.len() / 40)
            .find_map(|(_, i, k)| {
                let at = l.at[*k]?;
                if !self.field.passes(p.reach.nodes[*i].at, at) {
                    return None;
                }
                let mut all = p.line(self.field, inner.1, *i);
                all.extend(l.line(self.field, (*k, outer.1), f64::INFINITY)?);
                if turned {
                    all.reverse();
                }
                self.pull(&all)
            })
    }
    /// Pull a line of many small steps tight.
    pub fn pull(&self, all: &[Vec3]) -> Option<Vec<Vec3>> {
        let (first, last) = (*all.first()?, all.len() - 1);
        if last > 0 && self.field.passes(first, all[last]) {
            return Some(vec![first, all[last]]);
        }
        let mut corners = vec![0];
        let mut i = 0;
        while i < last {
            let mut best = i + 1;
            let mut leap = 2;
            while i + leap <= last && leap <= 64 {
                if !self.field.passes(all[i], all[i + leap]) {
                    break;
                }
                best = i + leap;
                leap *= 2;
            }
            // Between the last good leap and the first bad one.
            let mut bad = (best + (best - i).max(1)).min(all.len());
            while bad - best > 1 {
                let mid = (best + bad) / 2;
                if self.field.passes(all[i], all[mid]) {
                    best = mid;
                } else {
                    bad = mid;
                }
            }
            if best == i + 1 && !self.field.sees(all[i], all[best]) {
                return None;
            }
            corners.push(best);
            i = best;
        }
        let line: Vec<_> = corners.iter().map(|i| all[*i]).collect();
        let long: f64 = line.windows(2).map(|p| p[0].distance(p[1])).sum();
        if corners.len() < 5 && long < 1.06 * first.distance(all[last]) {
            return Some(line);
        }
        // The shortest line with few corners over these and places between.
        let known: HashSet<_> = corners.windows(2).map(|p| (p[0], p[1])).collect();
        let every = (all.len() / 24).max(1);
        let mut list = corners;
        list.extend((0..last).step_by(every));
        list.sort_unstable();
        list.dedup();
        let mut cost = vec![(f64::INFINITY, 0); list.len()];
        cost[0].0 = 0.;
        for i in 0..list.len() {
            if cost[i].0.is_infinite() {
                continue;
            }
            for j in i + 1..list.len() {
                let (a, b) = (all[list[i]], all[list[j]]);
                let far = cost[i].0 + a.distance(b) + 0.5;
                if far < cost[j].0 - 1e-9
                    && (known.contains(&(list[i], list[j]))
                        || a.distance(b) < 30. && self.field.passes(a, b))
                {
                    cost[j] = (far, i);
                }
            }
        }
        let mut out = vec![all[last]];
        let mut i = list.len() - 1;
        while i > 0 {
            i = cost[i].1;
            out.push(all[list[i]]);
        }
        out.reverse();
        Some(out)
    }
}

impl Patch {
    fn new(
        field: &Field<'_>,
        rooms: &Rooms<'_>,
        all: &[usize],
        first: &Zone,
        start: Option<Vec3>,
    ) -> Option<Self> {
        // The passage from a cave into a canyon belongs to neither.
        let more = if first.group.is_empty() { 12. } else { 6. };
        let area = all.iter().map(|i| rooms.list[*i].area(more));
        let area = area.reduce(ways::join)?;
        let within = |p: &Vec3| rooms.at(*p, 0.).is_some_and(|i| all.contains(&i));
        let reach = 1f64.max(0.4 * first.size.x.min(first.size.y));
        let from = match start.filter(within) {
            Some(p) => p,
            None => field.hall.stand(first.at, reach, PERSON)?,
        };
        let mut patch = Self {
            own: all.to_vec(),
            door: first.name == "entrance",
            depth: vec![],
            area,
            room: vec![],
            first: f64::INFINITY,
            spots: OnceLock::new(),
            known: Steps::new(),
            reach: Reach::default(),
        };
        patch.flood(field, rooms, from);
        Some(patch)
    }
    /// Cells from one place to the next, more in a building that is very wide.
    fn steps(&self) -> u32 {
        let [a, b, c, d] = self.area;
        let size = (c - a) * (d - b);
        (size / (CELL * CELL * INDOORS)).sqrt().ceil().max(1.) as u32
    }
    /// All places that somebody reaches from here.
    fn flood(&mut self, field: &Field<'_>, rooms: &Rooms<'_>, from: Vec3) {
        self.reach = (field.hall).stride(from, self.area, PERSON, self.steps());
        (self.spots, self.known) = (OnceLock::new(), Steps::new());
        self.measure();
        let room = |n: &body::Node| {
            let own = rooms.at(n.at, 0.).filter(|i| self.own.contains(i));
            own.map_or(NONE, |i| i as u32)
        };
        self.room = self.reach.nodes.iter().map(room).collect();
    }
    fn measure(&mut self) {
        let nodes = &self.reach.nodes;
        self.depth = vec![0.; nodes.len()];
        // Parents come first.
        for (i, n) in nodes.iter().enumerate() {
            if n.from != i {
                self.depth[i] = self.depth[n.from] + n.at.distance(nodes[n.from].at);
            }
        }
    }
    /// The way along the tree of the search, or a shorter one if that leads
    /// around a pillar or by another door.
    fn line(&self, field: &Field<'_>, a: usize, b: usize) -> Vec<Vec3> {
        let tree = self.branch(a, b);
        let long: f64 = tree.windows(2).map(|p| p[0].distance(p[1])).sum();
        let [from, goal] = [a, b].map(|i| self.reach.nodes[i].at);
        // Steps along the axes are up to 1.42 times as long as a straight way.
        if long < 1.45 * flat(from, goal) + 1.5 {
            return tree;
        }
        self.search(field, a, b).unwrap_or(tree)
    }
    fn search(&self, field: &Field<'_>, a: usize, b: usize) -> Option<Vec<Vec3>> {
        let nodes = &self.reach.nodes;
        let spots = self.spots.get_or_init(|| {
            let mut spots = HashMap::<[i32; 2], Vec<usize>>::new();
            for (i, n) in nodes.iter().enumerate() {
                spots.entry(n.spot).or_default().push(i);
            }
            spots
        });
        let goal = nodes[b].at;
        let whole = |d: f64| (d * 1000.).round() as u64;
        let mut seen = HashMap::from([(a, (0., a))]);
        let mut queue = BinaryHeap::from([Reverse((whole(nodes[a].at.distance(goal)), a))]);
        let mut done = HashSet::new();
        while let Some(Reverse((_, i))) = queue.pop() {
            if i == b {
                let mut way = vec![nodes[b].at];
                let mut i = b;
                while i != a {
                    i = seen[&i].1;
                    way.push(nodes[i].at);
                }
                way.reverse();
                return Some(way);
            }
            if !done.insert(i) {
                continue;
            }
            let ([x, y], from) = (nodes[i].spot, seen[&i].0);
            for spot in [[x + 1, y], [x - 1, y], [x, y + 1], [x, y - 1]] {
                for &j in spots.get(&spot).into_iter().flatten() {
                    let (p, q) = (nodes[i].at, nodes[j].at);
                    let far = from + p.distance(q);
                    let better = seen.get(&j).is_none_or(|s| far < s.0 - 1e-9);
                    if !better || (p.z - q.z).abs() > 1.2 * CELL + p.distance(q) {
                        continue;
                    }
                    let known = nodes[i].from == j || nodes[j].from == i;
                    let walk = || field.walk(p, q).is_some_and(|e| (e.z - q.z).abs() < 0.2);
                    if known || self.known.free(i, j, walk) {
                        seen.insert(j, (far, i));
                        queue.push(Reverse((whole(far + q.distance(goal)), j)));
                    }
                }
            }
        }
        None
    }
    /// Up to the branch that two places share and down again.
    fn branch(&self, a: usize, b: usize) -> Vec<Vec3> {
        let up = |mut i: usize| {
            let mut list = vec![i];
            while self.reach.nodes[i].from != i {
                i = self.reach.nodes[i].from;
                list.push(i);
            }
            list
        };
        let (mut one, mut two) = (up(a), up(b));
        let mut shared = one[one.len() - 1];
        while let (Some(p), Some(q)) = (one.last(), two.last()) {
            if p != q {
                break;
            }
            shared = *p;
            one.pop();
            two.pop();
        }
        one.push(shared);
        one.extend(two.into_iter().rev());
        one.into_iter().map(|i| self.reach.nodes[i].at).collect()
    }
}

impl Land {
    fn new(field: &Field<'_>, rooms: &Rooms<'_>) -> Option<Self> {
        let [a, b, c, d] = field.hall.span()?;
        let [w, h] = [c - a, d - b];
        let step = (w * h / PLACES).sqrt().max(0.5);
        let n = [w, h].map(|s| (s / step).floor() as usize + 1);
        let from = [
            a + 0.5 * (w - (n[0] - 1) as f64 * step),
            b + 0.5 * (h - (n[1] - 1) as f64 * step),
        ];
        let rows = |make: &(dyn Fn(usize) -> Vec<Option<Vec3>> + Sync)| {
            let rows = theo_geom::try_parts(
                0..n[1],
                n[0] * n[1],
                |_| 1,
                |_, j| Ok::<_, std::convert::Infallible>(make(j)),
            );
            rows.unwrap_or_else(|e| match e {}).concat()
        };
        let at = rows(&|j| {
            let y = from[1] + j as f64 * step;
            let place = |i: usize| {
                let p = field.open(from[0] + i as f64 * step, y)?;
                let good = rooms.at(p, 0.3).is_none()
                    && field.hall.fits(p, PERSON)
                    && !field.soaked(p, 0.2);
                good.then_some(p)
            };
            (0..n[0]).map(place).collect()
        });
        let mut land = Self {
            from,
            step,
            n,
            dist: vec![f64::INFINITY; at.len()],
            at,
            ways: vec![],
            steps: Steps::new(),
        };
        let ways = theo_geom::try_parts(
            0..n[1],
            n[0] * n[1] * 4,
            |_| 1,
            |_, j| {
                let row = (0..n[0]).map(|i| {
                    TURNS.map(|t| {
                        let Some((p, q)) = land.at[j * n[0] + i].zip(land.turn(i, j, t)) else {
                            return false;
                        };
                        field.walk(p, q.1).is_some()
                    })
                });
                Ok::<_, std::convert::Infallible>(row.collect::<Vec<_>>())
            },
        );
        land.ways = ways.unwrap_or_else(|e| match e {}).concat();
        Some(land)
    }
    fn turn(&self, i: usize, j: usize, [x, y]: [i32; 2]) -> Option<(usize, Vec3)> {
        let i = i
            .checked_add_signed(x as isize)
            .filter(|i| *i < self.n[0])?;
        let j = j
            .checked_add_signed(y as isize)
            .filter(|j| *j < self.n[1])?;
        let k = j * self.n[0] + i;
        Some((k, self.at[k]?))
    }
    fn index(&self, p: [f64; 2]) -> Option<usize> {
        let [i, j] = [0, 1].map(|k| ((p[k] - self.from[k]) / self.step).round());
        let inside = i >= 0. && j >= 0. && i < self.n[0] as f64 && j < self.n[1] as f64;
        inside.then(|| j as usize * self.n[0] + i as usize)
    }
    /// Places of the grid at most so many steps away.
    fn around(&self, p: [f64; 2], more: i32) -> impl Iterator<Item = usize> + use<> {
        let mid = [0, 1].map(|k| ((p[k] - self.from[k]) / self.step).round() as i32);
        let n = self.n;
        (-more..=more).flat_map(move |y| {
            (-more..=more).filter_map(move |x| {
                let [i, j] = [mid[0].saturating_add(x), mid[1].saturating_add(y)];
                let inside = i >= 0 && j >= 0 && (i as usize) < n[0] && (j as usize) < n[1];
                inside.then(|| j as usize * n[0] + i as usize)
            })
        })
    }
    /// All neighbours with a way, and its length.
    fn beside(&self, k: usize, mut each: impl FnMut(usize, f64)) {
        let (i, j) = (k % self.n[0], k / self.n[0]);
        for (t, turn) in TURNS.into_iter().enumerate() {
            let long = self.step * f64::from(turn[0].abs() + turn[1].abs()).sqrt();
            if self.ways[k][t] {
                if let Some((next, _)) = self.turn(i, j, turn) {
                    each(next, long);
                }
            }
            if let Some((last, _)) = self.turn(i, j, turn.map(|v| -v)) {
                if self.ways[last][t] {
                    each(last, long);
                }
            }
        }
    }
    /// Shortest ways from some places with their own length.
    fn spread(&mut self, seeds: &[(f64, usize)]) {
        // Whole millimetres have a total order.
        let whole = |d: f64| (d * 1000.).round() as u64;
        let mut queue = BinaryHeap::new();
        for (d, i) in seeds {
            if *d < self.dist[*i] {
                self.dist[*i] = *d;
                queue.push(Reverse((whole(*d), *i)));
            }
        }
        while let Some(Reverse((d, i))) = queue.pop() {
            if d > whole(self.dist[i]) {
                continue;
            }
            let from = self.dist[i];
            let mut next = vec![];
            self.beside(i, |j, long| next.push((j, from + long)));
            for (j, d) in next {
                if d < self.dist[j] - 1e-9 {
                    self.dist[j] = d;
                    queue.push(Reverse((whole(d), j)));
                }
            }
        }
    }
    /// Whether a step between two neighbours is free.
    fn passes(&self, field: &Field<'_>, i: usize, j: usize) -> bool {
        let at = |i: usize| self.at[i].unwrap_or_default();
        self.steps.free(i, j, || field.passes(at(i), at(j)))
    }
    /// The shortest way past things that can only be seen.
    fn line(&self, field: &Field<'_>, (a, b): (usize, usize), most: f64) -> Option<Vec<Vec3>> {
        let at = |i: usize| self.at[i].unwrap_or_default();
        let goal = at(b);
        let whole = |d: f64| (d * 1000.).round() as u64;
        let mut seen = HashMap::from([(a, (0., a))]);
        let mut queue = BinaryHeap::from([Reverse((whole(at(a).distance(goal)), a))]);
        let mut done = HashSet::new();
        while let Some(Reverse((long, i))) = queue.pop() {
            if long as f64 > 1000. * most {
                return None;
            }
            if i == b {
                let mut way = vec![at(b)];
                let mut i = b;
                while i != a {
                    i = seen[&i].1;
                    way.push(at(i));
                }
                way.reverse();
                return Some(way);
            }
            if !done.insert(i) {
                continue;
            }
            if done.len() > 6000 {
                return None;
            }
            let from = seen[&i].0;
            let mut next = vec![];
            self.beside(i, |j, long| next.push((j, from + long)));
            for (j, d) in next {
                if done.contains(&j) || seen.get(&j).is_some_and(|s: &(f64, usize)| s.0 <= d) {
                    continue;
                }
                if self.passes(field, i, j) {
                    seen.insert(j, (d, i));
                    queue.push(Reverse((whole(d + at(j).distance(goal)), j)));
                }
            }
        }
        None
    }
}
