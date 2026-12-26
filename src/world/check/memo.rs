//! What a check still knows from the last revision of a scene. Most things and
//! rooms have no fault, and after a small edit most of them stand where they
//! stood. Everything that a check looks at on the way to its answer leaves a
//! track: the boxes along its rays and around its neighbours. As long as
//! nothing on that track changed, the answer stays.
//!
//! Only answers without a finding are kept, so no old line, name or number can
//! get into a report. A finding is always made anew.
use super::*;
use crate::keep::{Keep, read_large, write_large};
use std::cell::RefCell;
use theo_geom::Print;

/// Changes at more places than this are a new scene.
const PLACES: usize = 400;
/// Changes this close to each other count as one place, in metres.
const CLOSE: f64 = 8.;
/// Squares along one side of a ground, to tell where it changed.
const SQUARES: usize = 24;
/// Slanted rays longer than this are kept one by one, up to so many.
const LONG: f64 = 12.;
const RAYS: usize = 96;

/// A box in single precision, a little larger than the real one.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Area([[f32; 3]; 2]);
impl Area {
    const NONE: Self = Self([[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]]);
    fn new(a: Vec3, b: Vec3) -> Self {
        let edge = |v: f64, s: f64| (v + s * (2e-3 + v.abs() * 3e-7)) as f32;
        let (lo, hi) = (a.min(b).to_array(), a.max(b).to_array());
        Self([lo.map(|v| edge(v, -1.)), hi.map(|v| edge(v, 1.))])
    }
    fn of(b: Bounds) -> Self {
        Self::new(b.min, b.max)
    }
    fn add(&mut self, o: Self) {
        for k in 0..3 {
            self.0[0][k] = self.0[0][k].min(o.0[0][k]);
            self.0[1][k] = self.0[1][k].max(o.0[1][k]);
        }
    }
    fn meets(&self, o: &Self) -> bool {
        (0..3).all(|k| self.0[0][k] <= o.0[1][k] && o.0[0][k] <= self.0[1][k])
    }
    /// Whether a way touches the box.
    fn crosses(&self, [a, b]: &[[f32; 3]; 2]) -> bool {
        let (mut lo, mut hi) = (0f64, 1f64);
        for k in 0..3 {
            let [p, q] = [a[k], b[k]].map(f64::from);
            let ends = [self.0[0][k], self.0[1][k]].map(f64::from);
            // The ends of the way are rounded as well.
            let pad = 1e-3 + 3e-7 * p.abs().max(q.abs());
            let [c, d] = [ends[0] - pad, ends[1] + pad];
            let way = q - p;
            if way == 0. {
                if p < c || p > d {
                    return false;
                }
                continue;
            }
            let (s, t) = ((c - p) / way, (d - p) / way);
            (lo, hi) = (lo.max(s.min(t)), hi.min(s.max(t)));
        }
        lo <= hi
    }
}

/// Everything that an answer has looked at.
#[derive(Clone, Debug)]
pub(super) struct Track {
    /// Along the axes in both directions, then all around.
    areas: [Area; 7],
    rays: Vec<[[f32; 3]; 2]>,
    /// Under a roof, where the ground does not count.
    inside: bool,
}
impl Default for Track {
    fn default() -> Self {
        Self {
            areas: [Area::NONE; 7],
            rays: vec![],
            inside: false,
        }
    }
}
impl Track {
    fn ray(&mut self, from: Vec3, to: Vec3) {
        let way = to - from;
        let axis = way.abs().max_position();
        let side = (0..3).filter(|k| *k != axis).map(|k| way[k].abs());
        let straight = side.fold(0., f64::max) < 1e-6;
        if !straight && way.length() > LONG && self.rays.len() < RAYS {
            self.rays.push([from, to].map(|p| p.as_vec3().to_array()));
            return;
        }
        let slot = match straight {
            true => 2 * axis + usize::from(way[axis] < 0.),
            false => 6,
        };
        self.areas[slot].add(Area::new(from, to));
    }
    fn meets(&self, places: &[Area]) -> bool {
        places.iter().any(|p| {
            self.areas.iter().any(|a| a.meets(p)) || self.rays.iter().any(|r| p.crosses(r))
        })
    }
}

/// A scene whose rays and neighbours are written down.
pub(super) struct Watch<'a> {
    scene: &'a Scene<'a>,
    track: RefCell<Track>,
}
impl<'a> std::ops::Deref for Watch<'a> {
    type Target = Scene<'a>;
    fn deref(&self) -> &Scene<'a> {
        self.scene
    }
}
impl<'a> Watch<'a> {
    pub fn new(scene: &'a Scene<'a>) -> Self {
        Self {
            scene,
            track: RefCell::default(),
        }
    }
    pub fn cast(&self, p: Vec3, dir: Vec3) -> Option<Contact> {
        self.cast_within(p, dir, f64::INFINITY)
    }
    pub fn cast_within(&self, p: Vec3, dir: Vec3, far: f64) -> Option<Contact> {
        let hit = self.scene.probe.cast_within(p, dir, far);
        let whole = self.input.bounds.max - self.input.bounds.min;
        let end = self.input.bounds.min.distance(p) + 2. * whole.length();
        let long = hit.map_or(far.min(end), |h| h.distance);
        if let Some(dir) = dir.try_normalize() {
            self.track.borrow_mut().ray(p, p + dir * long);
        }
        hit
    }
    /// The answer depends on everything that reaches into this box.
    pub fn near(&self, b: Bounds) {
        self.track.borrow_mut().areas[6].add(Area::of(b));
    }
    fn end(self, inside: bool) -> Track {
        Track {
            inside,
            ..self.track.into_inner()
        }
    }
}

/// The ground square by square.
struct Land {
    corner: [f64; 2],
    step: [f64; 2],
    squares: Vec<(u128, Area)>,
}
impl Land {
    fn new(m: &Model) -> Self {
        let size = m.bounds.max - m.bounds.min;
        let mut land = Self {
            corner: [m.bounds.min.x, m.bounds.min.y],
            step: [size.x, size.y].map(|s| s / SQUARES as f64),
            squares: vec![(0, Area::NONE); SQUARES * SQUARES],
        };
        for (i, part) in m.source.parts().iter().enumerate() {
            let mesh = part.solid.mesh();
            for t in &mesh.triangles {
                let q = t.map(|i| mesh.vertices[i as usize]);
                let mid = (q[0] + q[1] + q[2]) / 3.;
                let at = |v: f64, k: usize| {
                    (((v - land.corner[k]) / land.step[k]) as usize).min(SQUARES - 1)
                };
                let mut print = Print::default();
                print.word(i as u64);
                q.iter().for_each(|v| print.numbers(&v.to_array()));
                let square = &mut land.squares[at(mid.y, 1) * SQUARES + at(mid.x, 0)];
                // The order of the triangles does not matter.
                square.0 = square.0.wrapping_add(print.finish());
                square.1.add(Area::new(
                    q[0].min(q[1]).min(q[2]),
                    q[0].max(q[1]).max(q[2]),
                ));
            }
        }
        land
    }
    fn changes(&self, old: &Self, list: &mut Vec<Area>) {
        for (a, b) in self.squares.iter().zip(&old.squares) {
            if a.0 != b.0 {
                let mut both = a.1;
                both.add(b.1);
                list.push(both);
            }
        }
    }
}

struct Old {
    /// Shape, place and kind, then the same without the shape.
    print: [u128; 2],
    line: usize,
    group: usize,
    area: Area,
    land: Option<Arc<Land>>,
}
/// Answers of the last revision.
pub(crate) struct Known {
    bounds: Bounds,
    items: Vec<Old>,
    /// By the group of a thing.
    things: HashMap<usize, Track>,
    /// By everything of the script that a room depends on.
    rooms: HashMap<u128, Track>,
}

impl Known {
    /// How many placements the scene had.
    pub fn len(&self) -> usize {
        self.items.len()
    }
}
impl Keep for Area {
    fn write(&self, out: &mut Vec<u8>) {
        self.0.write(out);
    }
    fn read(from: &mut &[u8]) -> Option<Self> {
        Keep::read(from).map(Self)
    }
}
impl Keep for Track {
    fn write(&self, out: &mut Vec<u8>) {
        self.areas.write(out);
        // Many rays leave from one point.
        let mut from = vec![];
        let mut ways = vec![];
        for [a, b] in &self.rays {
            let k = from.iter().position(|p| p == a).unwrap_or_else(|| {
                from.push(*a);
                from.len() - 1
            });
            ways.push((k as u8, *b));
        }
        (from, ways).write(out);
        self.inside.write(out);
    }
    fn read(from: &mut &[u8]) -> Option<Self> {
        let areas = Keep::read(from)?;
        let (points, ways) = <(Vec<[f32; 3]>, Vec<(u8, [f32; 3])>)>::read(from)?;
        let ray = |(k, b): (u8, [f32; 3])| Some([*points.get(usize::from(k))?, b]);
        let rays = ways.into_iter().map(ray).collect::<Option<_>>()?;
        Some(Self {
            areas,
            rays,
            inside: Keep::read(from)?,
        })
    }
}
impl Keep for Old {
    fn write(&self, out: &mut Vec<u8>) {
        self.print.write(out);
        [self.line, self.group].write(out);
        self.area.write(out);
        // Tiles lie at one place each, so none of them comes twice.
        let land = self.land.as_deref();
        land.map(|l| ([l.corner, l.step], l.squares.clone()))
            .write(out);
    }
    fn read(from: &mut &[u8]) -> Option<Self> {
        let print = Keep::read(from)?;
        let [line, group] = Keep::read(from)?;
        let area = Keep::read(from)?;
        let land = Option::<([[f64; 2]; 2], Vec<_>)>::read(from)?;
        Some(Self {
            print,
            line,
            group,
            area,
            land: land.map(|([corner, step], squares)| {
                Arc::new(Land {
                    corner,
                    step,
                    squares,
                })
            }),
        })
    }
}
impl Keep for Known {
    fn write(&self, out: &mut Vec<u8>) {
        [self.bounds.min, self.bounds.max].write(out);
        self.items.write(out);
        write_large(&self.things, out);
        self.rooms.write(out);
    }
    fn read(from: &mut &[u8]) -> Option<Self> {
        let [min, max] = Keep::read(from)?;
        Some(Self {
            bounds: Bounds { min, max },
            items: Keep::read(from)?,
            things: read_large(from)?,
            rooms: Keep::read(from)?,
        })
    }
}

/// What stayed since then.
pub(super) struct Memory<'a> {
    old: Option<&'a Known>,
    items: Vec<Old>,
    /// The old group of each group that did not change.
    groups: HashMap<usize, usize>,
    places: Vec<Area>,
}

fn print(input: &Input<'_>) -> Vec<u128> {
    let library = &input.scene.catalog.library;
    let make = |_, m: &Model| {
        let mut print = Print::default();
        for part in m.source.parts() {
            let mesh = part.solid.mesh();
            print.word(mesh.vertices.len() as u64);
            mesh.vertices
                .iter()
                .for_each(|v| print.numbers(&v.to_array()));
            for t in &mesh.triangles {
                print.word(u64::from(t[0]) << 32 | u64::from(t[1]));
                print.word(u64::from(t[2]));
            }
        }
        print.both(library.outline(m.levels[0].mesh));
        Ok::<_, std::convert::Infallible>(print.finish())
    };
    let size = |m: &&Model| m.levels[0].triangles;
    let work = input.models.iter().map(|m| m.levels[0].triangles).sum();
    theo_geom::try_parts(input.models.iter(), work, size, make).unwrap_or_else(|e| match e {})
}

/// The longest row of places that kept their order.
fn ordered(list: &[Option<usize>]) -> Vec<bool> {
    let mut ends: Vec<usize> = vec![];
    let mut before = vec![usize::MAX; list.len()];
    for (i, v) in list.iter().enumerate() {
        let Some(v) = v else { continue };
        let k = ends.partition_point(|e| list[*e].unwrap() < *v);
        if k > 0 {
            before[i] = ends[k - 1];
        }
        if k == ends.len() {
            ends.push(i);
        } else {
            ends[k] = i;
        }
    }
    let mut keep = vec![false; list.len()];
    let mut at = ends.last().copied().unwrap_or(usize::MAX);
    while at != usize::MAX {
        keep[at] = true;
        at = before[at];
    }
    keep
}

impl<'a> Memory<'a> {
    pub fn new(scene: &Scene<'_>, old: Option<&'a Known>) -> Self {
        let input = scene.input;
        let prints = print(input);
        let mut lands = HashMap::new();
        let items: Vec<_> = scene
            .items
            .iter()
            .map(|i| {
                // Without `..`, so that nothing new is forgotten here.
                let Item {
                    place: _,
                    line: _,
                    group: _,
                    bounds: _,
                    frame,
                    ground,
                    built,
                } = *i;
                let mut p = Print::default();
                let (_, place) = self::place(i.place);
                place.iter().for_each(|v| p.word(u64::from(*v)));
                let kind = [frame, ground, built, scene.finished(i)];
                kind.iter().for_each(|k| p.word(u64::from(*k)));
                let m = i.place.model;
                let b = input.models[m].bounds;
                [b.min, b.max].iter().for_each(|v| p.numbers(&v.to_array()));
                let rest = p.finish();
                p.both(prints[m]);
                let land = i.ground.then(|| {
                    lands
                        .entry(m)
                        .or_insert_with(|| Arc::new(Land::new(&input.models[m])))
                        .clone()
                });
                Old {
                    print: [p.finish(), rest],
                    line: i.line,
                    group: i.group,
                    area: Area::of(i.bounds),
                    land,
                }
            })
            .collect();
        let mut memory = Self {
            old: None,
            items,
            groups: HashMap::new(),
            places: vec![],
        };
        if let Some(old) = old.filter(|o| o.bounds == input.bounds) {
            if memory.compare(old) {
                memory.old = Some(old);
            }
        }
        memory
    }
    /// Find everything again that did not change, and the places of the rest.
    fn compare(&mut self, old: &Known) -> bool {
        // Two equal placements follow each other.
        let mut all = HashMap::<_, Vec<usize>>::new();
        for (k, o) in old.items.iter().enumerate().rev() {
            all.entry(o.print[0]).or_default().push(k);
            if o.land.is_some() {
                all.entry(o.print[1]).or_default().push(k);
            }
        }
        let mut found: Vec<Option<usize>> = (self.items.iter())
            .map(|i| all.get_mut(&i.print[0])?.pop())
            .collect();
        let mut used = vec![false; old.items.len()];
        found.iter().flatten().for_each(|k| used[*k] = true);
        for (i, slot) in self.items.iter().zip(&mut found) {
            if i.land.is_some() && slot.is_none() {
                let same = all.get_mut(&i.print[1]).and_then(Vec::pop);
                *slot = same.filter(|k| !std::mem::replace(&mut used[*k], true));
            }
        }
        // The order of things decides between two at the same distance.
        let keep = ordered(&found);
        for (slot, keep) in found.iter_mut().zip(keep) {
            slot.take_if(|_| !keep);
        }
        // Lines may move, but two things keep or do not keep the same one.
        let (mut to, mut from) = (HashMap::new(), HashMap::new());
        for (i, slot) in self.items.iter().zip(&mut found) {
            slot.take_if(|k| {
                let line = old.items[*k].line;
                *to.entry(line).or_insert(i.line) != i.line
                    || *from.entry(i.line).or_insert(line) != line
            });
        }
        // A thing stays only with all of its pieces.
        let count = |list: &[Old]| {
            let mut n = HashMap::<_, usize>::new();
            list.iter()
                .for_each(|i| *n.entry(i.group).or_default() += 1);
            n
        };
        let (new_size, old_size) = (count(&self.items), count(&old.items));
        let mut pairs = HashMap::<_, (usize, usize)>::new();
        for (i, slot) in self.items.iter().zip(&found) {
            let Some(k) = slot else { continue };
            let pair = pairs.entry(i.group).or_insert((old.items[*k].group, 0));
            if pair.0 == old.items[*k].group {
                pair.1 += 1;
            }
        }
        pairs.retain(|new, (group, n)| *n == new_size[new] && *n == old_size[group]);
        self.groups = pairs
            .into_iter()
            .map(|(new, (old, _))| (new, old))
            .collect();
        let kept: HashSet<_> = self.groups.values().copied().collect();
        let mut list = vec![];
        for (i, slot) in self.items.iter().zip(&found) {
            let stays = self.groups.contains_key(&i.group);
            match (stays, slot) {
                (true, Some(k)) => {
                    if let (Some(a), Some(b)) = (&i.land, &old.items[*k].land) {
                        a.changes(b, &mut list);
                    }
                }
                _ => list.push(i.area),
            }
        }
        let gone = old.items.iter().filter(|o| !kept.contains(&o.group));
        list.extend(gone.map(|o| o.area));
        self.places = gathered(list);
        self.places.len() <= PLACES
    }

    /// The answer for a thing, `None` if it has to be looked at.
    pub fn thing(&self, group: usize, inside: bool) -> Option<Track> {
        let old = self.old?;
        let track = old.things.get(self.groups.get(&group)?)?;
        (track.inside == inside && !track.meets(&self.places)).then(|| track.clone())
    }
    pub fn room(&self, key: u128) -> Option<Track> {
        let track = self.old?.rooms.get(&key)?;
        (!track.meets(&self.places)).then(|| track.clone())
    }
    pub fn end(
        self,
        scene: &Scene<'_>,
        things: Vec<(usize, Track)>,
        rooms: Vec<(u128, Track)>,
    ) -> Known {
        Known {
            bounds: scene.input.bounds,
            items: self.items,
            things: things.into_iter().collect(),
            rooms: rooms.into_iter().collect(),
        }
    }
}
/// Changes beside each other as one box, large ones for themselves.
fn gathered(list: Vec<Area>) -> Vec<Area> {
    let mut cells = BTreeMap::<_, Area>::new();
    for a in list {
        let [lo, hi] = a.0.map(|p| p.map(f64::from));
        let key = [0, 1].map(|k| {
            let size = (hi[k] - lo[k]).max(CLOSE).log2().ceil() as i64;
            (
                size,
                (0.5 * (lo[k] + hi[k]) / 2f64.powi(size as i32)).floor() as i64,
            )
        });
        cells.entry(key).or_insert(Area::NONE).add(a);
    }
    cells.into_values().collect()
}

impl Watch<'_> {
    /// Look at something and keep the track if nothing was found.
    pub fn track<T>(
        scene: &Scene<'_>,
        inside: bool,
        look: impl FnOnce(&Watch<'_>) -> T,
        fine: impl FnOnce(&T) -> bool,
    ) -> (T, Option<Track>) {
        let watch = Watch::new(scene);
        let found = look(&watch);
        let keep = fine(&found).then(|| watch.end(inside));
        (found, keep)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thing_that_changed_its_order_counts_as_changed() {
        let list = [Some(0), Some(5), None, Some(1), Some(2), Some(6)];
        assert_eq!(ordered(&list), [true, false, false, true, true, true]);
        assert!(ordered(&[]).is_empty());
    }
    #[test]
    fn a_track_meets_only_what_lies_on_its_way() {
        let mut track = Track::default();
        track.ray(Vec3::ZERO, Vec3::new(0., 0., 50.));
        track.ray(Vec3::ZERO, Vec3::new(40., 40., 0.));
        let at = |x: f64, y: f64, z: f64| {
            let mid = Vec3::new(x, y, z);
            [Area::new(mid - Vec3::splat(0.5), mid + Vec3::splat(0.5))]
        };
        assert!(track.meets(&at(0., 0., 30.)) && track.meets(&at(20., 20., 0.)));
        assert!(!track.meets(&at(0., 0., -3.)) && !track.meets(&at(20., 10., 0.)));
        assert!(!track.meets(&at(20., 20., 3.)));
    }
}
