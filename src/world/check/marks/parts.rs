//! How the rooms of a building hang together: which pieces are one corridor,
//! what lies at the end of the way, which rooms lie beside it and which come
//! first. With that marks spread over a building instead of filling a corner.
use super::*;

/// From so many rooms on a building has a way through it and a goal.
const LARGE: usize = 5;
/// Marks in a room are felt so many doors away.
const NEAR: usize = 3;

/// A room, or a corridor with all of its pieces.
#[derive(Clone, Default)]
pub(super) struct Part {
    pub hall: bool,
    /// Of a building with many rooms.
    pub large: bool,
    /// Rooms of the building, corridors do not count.
    pub rooms: usize,
    pub area: f64,
    /// The area as a share of the largest room.
    pub wide: f64,
    /// 0 where the building begins, 1 at its farthest place.
    pub share: f64,
    /// Where the way through the building ends.
    pub goal: bool,
    /// Off the way to the goal, and with a single way in.
    pub side: bool,
    pub dead: bool,
    /// The first steps, nobody waits here.
    pub calm: bool,
    /// The very first one.
    pub first: bool,
    /// The most metres from the start within the building.
    pub last: f64,
    /// Parts some doors away.
    pub near: Vec<(usize, usize)>,
}
impl Part {
    /// What draws a treasure: rooms off the way, and those at an end.
    pub fn hoard(&self) -> f64 {
        let place = |yes: bool, worth: f64| if yes { worth } else { 0. };
        place(self.side, 1.) + place(self.dead, 0.7) - place(self.calm, 1.)
    }
    /// What draws an enemy: more of them towards the goal, in large rooms.
    pub fn guard(&self) -> f64 {
        self.share + 0.6 * self.wide.sqrt() + if self.goal { 0.6 } else { 0. }
    }
}
pub(super) struct Parts {
    /// The part of each room, a cave is no part of anything.
    of: Vec<Option<usize>>,
    list: Vec<Part>,
}

/// Whether a name is that of a corridor between two rooms.
fn corridor(name: &str, rooms: &HashSet<&str>) -> bool {
    name.match_indices('-')
        .any(|(i, _)| rooms.contains(&name[..i]) && rooms.contains(&name[i + 1..]))
}

impl Parts {
    pub fn new(net: &Net<'_>, zones: &[Zone], kinds: &[Vec<&'static str>], start: Vec3) -> Self {
        let mut of = vec![None; zones.len()];
        let mut list: Vec<Part> = vec![];
        let mut houses = BTreeMap::<&str, Vec<usize>>::new();
        for (i, z) in zones
            .iter()
            .enumerate()
            .filter(|(_, z)| !z.group.is_empty())
        {
            houses.entry(&z.group).or_default().push(i);
        }
        let mut groups = vec![];
        for rooms in houses.values() {
            let first = list.len();
            let names: HashSet<_> = rooms.iter().map(|i| zones[*i].name.as_str()).collect();
            // Further pieces follow the first one: A-B, A-B2, A-B3.
            let mut last: Option<(&str, usize)> = None;
            for i in rooms {
                let z = &zones[*i];
                let next = last.filter(|(n, k)| z.name == format!("{n}{}", k + 1));
                let area = z.size.x * z.size.y;
                if let Some((name, k)) = next {
                    last = Some((name, k + 1));
                    if let Some(p) = list.last_mut() {
                        p.area += area;
                    }
                } else {
                    let hall = corridor(&z.name, &names);
                    last = hall.then_some((&z.name, 1));
                    list.push(Part {
                        hall,
                        area,
                        ..Part::default()
                    });
                }
                of[*i] = Some(list.len() - 1);
            }
            groups.push((first, rooms));
        }
        let mut parts = Self { of, list };
        parts.measure(net, kinds, start, &groups);
        parts
    }
    fn measure(
        &mut self,
        net: &Net<'_>,
        kinds: &[Vec<&'static str>],
        start: Vec3,
        groups: &[(usize, &Vec<usize>)],
    ) {
        let n = self.list.len();
        // Metres from the start to the middle of each part, and its last place.
        let mut far = vec![(0., 0usize); n];
        let mut last: Vec<Option<Place>> = vec![None; n];
        for place in net.places() {
            let Some(p) = net.room(place).and_then(|r| self.of[r]) else {
                continue;
            };
            let d = net.dist(place);
            far[p] = (far[p].0 + d, far[p].1 + 1);
            if last[p].is_none_or(|q| d > net.dist(q)) {
                last[p] = Some(place);
            }
        }
        let far = far.iter().map(|(d, k)| (*k > 0).then(|| d / *k as f64));
        let far: Vec<_> = far.collect();
        let mut doors = vec![HashSet::new(); n];
        for [a, b] in net.doors(&self.of) {
            doors[a].insert(b);
            doors[b].insert(a);
        }
        let begin = net.rooms.at(start, 0.2).and_then(|r| self.of[r]);
        for (k, (first, rooms)) in groups.iter().enumerate() {
            let own = *first..groups.get(k + 1).map_or(n, |g| g.0);
            let known: Vec<_> = own.clone().filter_map(|i| Some((i, far[i]?))).collect();
            let count = own.clone().filter(|i| !self.list[*i].hall).count();
            let low = known.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
            let high = known.iter().map(|p| p.1).fold(0., f64::max);
            let end = own.clone().filter_map(|i| last[i]).map(|p| net.dist(p));
            let end = end.fold(0., f64::max);
            let wide = own.clone().filter(|i| !self.list[*i].hall);
            let wide = wide.map(|i| self.list[i].area).fold(1., f64::max);
            for i in own.clone() {
                let p = &mut self.list[i];
                p.large = count >= LARGE;
                p.rooms = count;
                p.wide = (p.area / wide).min(1.);
                p.share = far[i].map_or(0., |d| (d - low) / (high - low).max(1.));
                p.last = end;
                p.dead = !p.hall && doors[i].len() < 2;
            }
            for i in own.clone() {
                self.list[i].near = around(&doors, i);
            }
            if count < LARGE || known.is_empty() {
                continue;
            }
            // The goal is far away, large and made for it.
            let mut worth = vec![0f64; own.len()];
            for r in *rooms {
                let kind = |k: &&str| match *k {
                    "throne" => 0.4,
                    "treasury" | "crypt" | "shrine" | "church" => 0.25,
                    _ => 0.,
                };
                let best = kinds[*r].iter().map(kind).fold(0., f64::max);
                if let Some(p) = self.of[*r] {
                    worth[p - first] = worth[p - first].max(best);
                }
            }
            let rooms = known.iter().filter(|(i, _)| !self.list[*i].hall);
            let value = |i: usize| {
                let p = &self.list[i];
                let end = if p.dead { 0.2 } else { 0. };
                p.share + 0.5 * p.wide + worth[i - first] + end
            };
            let goal = rooms
                .map(|(i, _)| *i)
                .max_by(|a, b| value(*a).total_cmp(&value(*b)).then(b.cmp(a)));
            let Some(goal) = goal else { continue };
            let way: HashSet<_> = (last[goal].iter())
                .flat_map(|p| net.trail(*p))
                .filter_map(|r| self.of[r])
                .collect();
            let entry = known.iter().min_by(|a, b| a.1.total_cmp(&b.1));
            let entry = begin.filter(|b| own.contains(b)).or(entry.map(|e| e.0));
            for i in own {
                let p = &mut self.list[i];
                p.goal = i == goal;
                p.side = i != goal && !way.contains(&i);
                p.first = Some(i) == entry;
                p.calm = p.first
                    || p.share < 0.15
                    || p.share < 0.3 && entry.is_some_and(|e| doors[e].contains(&i));
            }
        }
    }
    pub fn at(&self, room: Option<usize>) -> Option<usize> {
        self.of[room?]
    }
    pub fn get(&self, room: Option<usize>) -> Option<&Part> {
        self.at(room).map(|i| &self.list[i])
    }
}

/// All parts that are a few doors away, the nearest first.
fn around(doors: &[HashSet<usize>], from: usize) -> Vec<(usize, usize)> {
    let mut all = vec![(from, 0)];
    let mut i = 0;
    while let Some(&(p, k)) = all.get(i) {
        i += 1;
        if k == NEAR {
            continue;
        }
        let mut next: Vec<_> = doors[p].iter().copied().collect();
        next.sort_unstable();
        for q in next {
            if all.iter().all(|a| a.0 != q) {
                all.push((q, k + 1));
            }
        }
    }
    all.remove(0);
    all
}
