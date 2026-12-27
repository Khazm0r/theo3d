//! Look at a finished scene the way a player would: walk to every room, look
//! for the sky from inside, for things in the air or in a wall, for faces
//! that flicker and for rooms without light. All findings are advice. They
//! join the hints of a receipt and never change or stop a build.
//!
//! A finding that is wrong costs more trust than one that is missing. In
//! doubt a check stays silent.
mod body;
mod buried;
mod doors;
mod exposed;
pub(crate) mod fit;
mod flood;
mod marks;
mod memo;
pub(crate) mod route;
mod sight;
mod things;
mod twins;
mod ways;
pub(crate) use memo::Known;
use memo::{Memory, Track, Watch};

use super::{Batch, Built, Instance, Job, Model, Result, Zone, plan::Plan, point};
use crate::game::collision::HeightField;
use crate::script::compile::Located;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;
use theo_geom::{Bounds, Vec3};
use theo_render::{Contact, LayoutGroup, LightSpec, Probe};

/// A `path` of the ground.
#[derive(Clone)]
pub(crate) struct Course {
    pub line: usize,
    pub points: Vec<[f64; 2]>,
    pub width: f64,
}
/// What only the script knows.
#[derive(Default)]
pub(crate) struct Facts {
    /// Line of each placement, in the order of the world job.
    pub lines: Vec<usize>,
    pub ways: Vec<Course>,
    /// Metres per length unit.
    pub unit: f64,
    /// Halls, caves and canyons.
    pub spaces: Vec<Zone>,
    /// First and last line of every space and building.
    pub frames: Vec<[usize; 2]>,
    /// Also look for faults of the catalog itself.
    pub all: bool,
    /// Return the way for a walk in a game engine as well.
    pub route: bool,
    pub shores: Vec<route::Shore>,
    pub known: fit::Known,
    pub marks: super::marks::Order,
    pub ruins: Vec<Ruin>,
}
/// Box around a ruin, turned around Z. Its rooms are open on purpose.
pub(crate) struct Ruin {
    pub at: Vec3,
    pub yaw: f64,
    pub lo: Vec3,
    pub hi: Vec3,
}
impl Ruin {
    fn holds(&self, p: Vec3) -> bool {
        let (s, c) = libm::sincos(self.yaw.to_radians());
        let d = p - self.at;
        let p = Vec3::new(c * d.x + s * d.y, c * d.y - s * d.x, d.z);
        p.cmpge(self.lo).all() && p.cmple(self.hi).all()
    }
}
/// An upper room of a ruin that nobody reaches, or whose middle has no floor.
#[derive(Clone)]
pub(crate) struct Fallen {
    pub zone: Zone,
    /// Where a person still stands in it.
    pub stand: Option<Vec3>,
}
type Place = (usize, [u32; 5]);
pub(super) type Lines = HashMap<Place, Vec<usize>>;
fn place(i: &Instance) -> Place {
    let [x, y, z] = i.at;
    (i.model, [x, y, z, i.yaw, i.scale].map(f32::to_bits))
}
impl Facts {
    /// Whether a room lies above or below the ground floor of a ruin.
    fn fallen(&self, r: &Zone) -> bool {
        let floor = r.point(0., 0., 0.1);
        let mut other = self.ruins.iter().filter(|a| (r.at.z - a.at.z).abs() > 1.);
        other.any(|a| a.holds(floor))
    }

    /// Partitioning changes the order, so look a placement up by its values.
    pub(super) fn lines(&self, instances: &[Instance]) -> Lines {
        let mut all = Lines::new();
        for (i, line) in instances.iter().zip(&self.lines) {
            all.entry(place(i)).or_default().push(*line);
        }
        all
    }
}

pub(super) struct Input<'a> {
    pub job: &'a Job,
    pub scene: &'a Built,
    pub models: &'a [Model],
    pub batches: &'a [Batch],
    pub bounds: Bounds,
    pub origins: &'a [Located],
    pub lines: Lines,
    pub zones: &'a [Zone],
    pub plan: Option<&'a Plan>,
    pub facts: &'a Facts,
    pub lights: &'a [LightSpec],
    pub flames: &'a [(Vec3, f64)],
    /// Answers of the last revision, and whether a next one follows.
    pub known: Option<&'a Known>,
    pub keep: bool,
}

/// One placement.
struct Item<'a> {
    place: &'a Instance,
    line: usize,
    /// Pieces of one large model share it.
    group: usize,
    bounds: Bounds,
    /// Part of a hall, cave or building.
    frame: bool,
    ground: bool,
    /// Made of straight parts, neither plant nor boulder.
    built: bool,
}

#[derive(Clone)]
struct Finding {
    why: &'static str,
    at: Vec3,
    line: usize,
    near: Option<usize>,
    model: String,
    room: String,
    /// Metres, or metres of each side.
    size: Vec<f64>,
    fix: String,
}
impl Finding {
    fn new(why: &'static str, at: Vec3, line: usize, fix: impl Into<String>) -> Self {
        Self {
            why,
            at,
            line,
            near: None,
            model: String::new(),
            room: String::new(),
            size: vec![],
            fix: fix.into(),
        }
    }
}

/// The scene with everything that several checks share.
struct Scene<'a> {
    input: &'a Input<'a>,
    items: Vec<Item<'a>>,
    probe: Probe,
    /// Finished things by the squares that they touch.
    squares: HashMap<[i32; 2], Vec<u32>>,
}

/// Squares of four metres below a box.
fn square(b: Bounds) -> impl Iterator<Item = [i32; 2]> {
    let at = |v: f64| (v / 4.).floor() as i32;
    let (x, y) = (at(b.min.x)..=at(b.max.x), at(b.min.y)..=at(b.max.y));
    x.flat_map(move |x| y.clone().map(move |y| [x, y]))
}

impl<'a> Scene<'a> {
    fn new(input: &'a Input<'a>) -> Result<Self> {
        let groups: Vec<_> = input
            .batches
            .iter()
            .map(|b| LayoutGroup {
                name: String::new(),
                nodes: b.layout(input.models, input.job, 0),
            })
            .collect();
        let probe = input.scene.catalog.library.probe(&groups, input.bounds)?;
        let mut names = HashMap::new();
        let mut copies = HashMap::new();
        let mut items = vec![];
        for batch in input.batches {
            for place in &batch.items {
                let from = input.origins.get(place.model);
                // Pieces follow each other in the list of models.
                let mut first = place.model;
                while input.origins.get(first).is_some_and(|o| o.continued) {
                    first -= 1;
                }
                let next = names.len();
                let mut same = self::place(place);
                // Two equal placements stay two things.
                let copy = copies.entry(same).or_insert(0usize);
                *copy += 1;
                let line = input.lines.get(&same).and_then(|l| l.get(*copy - 1));
                let line = line.copied().or(from.map(|f| f.line)).unwrap_or(0);
                same.0 = first;
                let group = *names.entry((same, *copy)).or_insert(next);
                let id = &input.job.prototypes[place.model].id;
                items.push(Item {
                    place,
                    line,
                    group,
                    bounds: place.bounds(input.models[place.model].bounds)?,
                    // Furniture of `furnish=` shares the line of its hall.
                    frame: !id.starts_with("Th_")
                        && (input.facts.frames.iter()).any(|[a, b]| (*a..=*b).contains(&line)),
                    ground: id.starts_with('@'),
                    built: from.is_none_or(things::built),
                });
            }
        }
        let mut scene = Self {
            input,
            items,
            probe,
            squares: HashMap::new(),
        };
        let mut squares = HashMap::<_, Vec<u32>>::new();
        for (k, i) in scene.items.iter().enumerate() {
            if !i.frame && !i.ground && i.built && scene.finished(i) {
                for at in square(i.bounds) {
                    squares.entry(at).or_default().push(k as u32);
                }
            }
        }
        scene.squares = squares;
        Ok(scene)
    }
    fn item(&self, object: u32) -> &Item<'a> {
        &self.items[object as usize - 1]
    }
    /// Name of a model as in the script.
    fn name(&self, item: &Item<'_>) -> String {
        let id = &self.input.job.prototypes[item.place.model].id;
        let cut = id.rfind("__").filter(|i| {
            let tail = &id[i + 2..];
            !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit())
        });
        id[..cut.unwrap_or(id.len())].to_owned()
    }
    /// Halls, caves, canyons, a planned room and the rooms of buildings.
    fn rooms(&self) -> Vec<Zone> {
        let named = |z: &&Zone| z.name != "entrance" && z.size.min_element() > 0.;
        let mut list: Vec<_> = self.input.zones.iter().filter(named).cloned().collect();
        list.extend(self.input.facts.spaces.iter().cloned());
        if let Some(p) = self
            .input
            .plan
            .filter(|p| p.inside && list.is_empty() && p.size.z > 0.)
        {
            list.push(Zone {
                group: String::new(),
                name: "plan".into(),
                at: p.at,
                size: p.size,
                yaw: p.yaw,
                sides: None,
                line: p.line,
            });
        }
        list
    }
}

impl Zone {
    /// A point across, along and above the middle of its floor.
    fn point(&self, x: f64, y: f64, z: f64) -> Vec3 {
        let (s, c) = libm::sincos(self.yaw.to_radians());
        self.at + Vec3::new(c * x - s * y, s * x + c * y, z)
    }
    fn local(&self, p: Vec3) -> [f64; 2] {
        let (s, c) = libm::sincos(self.yaw.to_radians());
        let d = p - self.at;
        [c * d.x + s * d.y, c * d.y - s * d.x]
    }
    /// Whether a place lies before all walls of a round room.
    fn round(&self, [x, y]: [f64; 2]) -> bool {
        self.sides.is_none_or(|n| {
            (0..n).all(|k| {
                let (s, c) = libm::sincos(std::f64::consts::TAU * k as f64 / n as f64);
                x * c + y * s < 0.5 * self.size.x - 0.05
            })
        })
    }
    /// Whether a point is above its floor and below its ceiling.
    pub(super) fn holds(&self, p: Vec3, margin: f64) -> bool {
        let [x, y] = self.local(p);
        x.abs() <= 0.5 * self.size.x + margin
            && y.abs() <= 0.5 * self.size.y + margin
            && (-0.1..self.size.z).contains(&(p.z - self.at.z))
    }
    /// Smallest rectangle along the axes with some room around.
    pub(super) fn area(&self, more: f64) -> [f64; 4] {
        let (s, c) = libm::sincos(self.yaw.to_radians());
        let [w, d] = [0.5 * self.size.x, 0.5 * self.size.y];
        let x = c.abs() * w + s.abs() * d + more;
        let y = s.abs() * w + c.abs() * d + more;
        [self.at.x - x, self.at.y - y, self.at.x + x, self.at.y + y]
    }
}

/// Nobody walks up a steeper hill, whose ground is uneven as well.
pub(crate) const STEEP: f64 = 0.8;

/// A short number for a sentence.
fn say(x: f64) -> f64 {
    (x * 100.).round() / 100. + 0.
}

/// Findings, rooms without a way or floor, the way for a walk, places for a game and what the
/// next revision may use again.
type Answer = (
    Vec<Value>,
    Vec<Fallen>,
    Option<Value>,
    Option<super::marks::Marks>,
    Option<Known>,
);

pub(super) fn inspect(input: &Input<'_>) -> Result<Answer> {
    let scene = Scene::new(input)?;
    let rooms = scene.rooms();
    let memory = input.keep.then(|| Memory::new(&scene, input.known));
    let (mut things, mut places) = (vec![], vec![]);
    let memo = memory.as_ref();
    // Each of them only reads the scene.
    let mut told = vec![];
    let (mut list, closed, marks) = std::thread::scope(|t| {
        let marks = (!input.facts.marks.is_empty())
            .then(|| t.spawn(|| marks::find(&scene, &rooms, &mut told)));
        let ways = t.spawn(|| ways::inspect(&scene, &rooms));
        let sight = t.spawn(|| sight::inspect(&scene, &rooms, memo, &mut places));
        let flood = t.spawn(|| flood::inspect(&scene, &rooms));
        let buried = t.spawn(|| buried::inspect(&scene, &rooms));
        let exposed = t.spawn(|| exposed::inspect(&scene, &rooms));
        let twins = t.spawn(|| twins::inspect(&scene));
        let near = things::inspect(&scene, &rooms, memo, &mut things);
        let done = |h: std::thread::ScopedJoinHandle<'_, _>| h.join().expect("check panicked");
        let (mut list, closed) = ways.join().expect("check panicked");
        list.extend(done(flood));
        list.extend(done(buried));
        list.extend(done(exposed));
        list.extend(done(sight));
        list.extend(near);
        list.extend(things::houses(&rooms));
        list.extend(done(twins));
        let marks = marks.map(|h| h.join().expect("check panicked"));
        (list, closed, marks)
    });
    for (line, at, slope) in &input.facts.known.steep {
        let fix = format!(
            "a person climbs a slope of up to {STEEP}, this hill has {slope}, use slope={STEEP} or less"
        );
        list.push(Finding::new("steep", *at, *line, fix));
    }
    list.extend(fit::inspect(&scene, &rooms));
    // Without a floor nobody gets there, one of the two is enough.
    let holes: Vec<_> = (list.iter().filter(|f| f.why == "hole"))
        .map(|f| f.room.clone())
        .collect();
    list.retain(|f| f.why != "unreachable" || !holes.contains(&f.room));
    let route = (input.facts.route).then(|| route::plan(&scene, &rooms, &closed));
    list.append(&mut told);
    let known = memory.map(|m| m.end(&scene, things, places));
    Ok((report(list, input.facts.unit), closed, route, marks, known))
}

/// Rooms of ruins without a way, for the receipt.
pub(super) fn closed(rooms: &[Fallen], unit: f64) -> Option<Value> {
    let unit = if unit > 0. { unit } else { 1. };
    let show = |x: f64| (x / unit * 1000.).round() / 1000. + 0.;
    let lost = rooms.iter().filter(|f| f.stand.is_none()).map(|f| &f.zone);
    let entry = |r: &Zone| json!({"building":r.group,"room":r.name,"line":r.line,"at":r.at.to_array().map(show)});
    let list: Vec<_> = lost.map(entry).collect();
    (!list.is_empty()).then(|| json!(list))
}

/// The same mistake at many places is one entry with the first of them.
fn report(list: Vec<Finding>, unit: f64) -> Vec<Value> {
    let mut same = BTreeMap::<_, usize>::new();
    let mut entries: Vec<(Finding, usize)> = vec![];
    for f in list {
        let key = (f.why, f.line, f.near, f.model.clone(), f.room.clone());
        if let Some(i) = same.get(&key) {
            entries[*i].1 += 1;
        } else {
            same.insert(key, entries.len());
            entries.push((f, 1));
        }
    }
    let unit = if unit > 0. { unit } else { 1. };
    let show = |x: f64| {
        let digits = 100. * unit;
        (x / unit * digits).round() / digits + 0.
    };
    entries
        .into_iter()
        .map(|(f, count)| {
            let mut v = json!({"why":f.why,"at":f.at.to_array().map(show),"fix":f.fix});
            match f.size[..] {
                [] => {}
                [n] => v["size"] = json!(show(n)),
                _ => v["size"] = json!(f.size.iter().map(|n| show(*n)).collect::<Vec<_>>()),
            }
            if f.line > 0 {
                v["line"] = json!(f.line);
            }
            if let Some(n) = f.near {
                v["near"] = json!(n);
            }
            if !f.model.is_empty() {
                v["model"] = json!(f.model);
            }
            if !f.room.is_empty() {
                v["room"] = json!(f.room);
            }
            if count > 1 {
                v["count"] = json!(count);
            }
            v
        })
        .collect()
}
