//! `furnish Hall tavern` fills a room, hall, cave or a piece of ground with
//! furniture. It works after all other lines, so that everything the script
//! builds and places stays free. `map` knows the floor and its ways, `kinds`
//! what belongs into a room, and this file reads the lines and writes the
//! placements.
mod bath;
mod deck;
pub(super) mod hang;
mod kinds;
mod map;
use super::spaces::{neat, show};
use super::*;
use crate::keep::Keep;
use crate::script::compile::Templates;
use map::{Map, Quad, World};
use std::collections::HashMap;

/// A larger room is furnished around its middle.
const MOST: [f64; 2] = [40., 60.];
/// Rooms that are furnished at the same time.
const GROUP: usize = 64;
/// Candles and fires of one room.
const MOST_LAMPS: usize = 14;
/// Work of one room for the scheduler, in triangles.
const WORK: usize = 4096;
/// Free depth before a doorway.
const DOOR: f64 = 1.4;
pub(super) const KINDS: [&str; 20] = [
    "tavern",
    "kitchen",
    "bedroom",
    "dormitory",
    "dining",
    "study",
    "library",
    "store",
    "treasury",
    "crypt",
    "shrine",
    "cells",
    "throne",
    "guard",
    "workshop",
    "bath",
    "camp",
    "passage",
    "empty",
    "auto",
];

/// A doorway: side of the floor, middle and half its width. Sides are 0 near
/// (-Y), 1 right, 2 far and 3 left.
#[derive(Clone, Copy, Debug)]
pub(super) struct Door {
    pub side: usize,
    pub at: f64,
    pub half: f64,
    /// It leads out of the building.
    pub outside: bool,
}
/// A window: side, range along it and its lower edge.
#[derive(Clone, Copy, Debug)]
pub(super) struct Pane {
    pub side: usize,
    pub range: [f64; 2],
    pub sill: f64,
}
/// The inside of a space, seen from the middle of its floor.
#[derive(Clone, Debug, Default)]
pub(super) struct Floor {
    pub at: Vec3,
    pub yaw: f64,
    pub size: [f64; 3],
    pub style: String,
    /// The building it belongs to.
    pub house: String,
    pub doors: Vec<Door>,
    pub panes: Vec<Pane>,
    /// Under and around stairs: x0, x1, y0, y1.
    pub lanes: Vec<[f64; 4]>,
    pub holes: Vec<[f64; 4]>,
    /// Lower or upper ends of stairs.
    pub feet: Vec<[f64; 2]>,
    /// Straight walls all around.
    pub shut: bool,
    /// More space between pieces.
    pub apart: f64,
    /// The uneven floor of a cave.
    pub rough: bool,
    pub passage: bool,
    pub snap: bool,
    /// The line of the ruin around it, or nothing.
    pub ruin: String,
    /// Where the leaves of doors pass: x0, x1, y0, y1.
    pub swings: Vec<[f64; 4]>,
    /// Open leaves from the hinge to the free edge. People walk around them.
    pub leaves: Vec<[[f64; 2]; 2]>,
    /// Chests open here.
    pub lids: bool,
}
impl Floor {
    /// A point `deep` metres inside a doorway.
    fn before(&self, d: &Door, deep: f64) -> [f64; 2] {
        let k = 0.5 * self.size[1 - d.side % 2] - deep;
        match d.side {
            0 => [d.at, -k],
            1 => [k, d.at],
            2 => [d.at, k],
            _ => [-k, d.at],
        }
    }
    /// One window in each bay of both side walls.
    pub fn windows(&mut self, bays: usize, bay: f64, half: f64, sill: f64) {
        for side in [1, 3] {
            for i in 0..bays {
                let mid = (i as f64 + 0.5) * bay - 0.5 * self.size[1];
                self.panes.push(Pane {
                    side,
                    range: [mid - half, mid + half],
                    sill,
                });
            }
        }
    }
}
pub(super) struct Wish {
    line: usize,
    name: String,
    kind: &'static str,
    density: f64,
    seed: u32,
    floor: Floor,
}

/// One piece of furniture on a floor.
#[derive(Clone, Debug)]
struct Item {
    thing: &'static str,
    /// Another form of it on board of a station, 0 for the usual one.
    form: usize,
    at: [f64; 3],
    yaw: f64,
    /// Stands on the floor and takes its place there.
    base: bool,
    /// People sit or sleep here.
    seat: bool,
}
impl Item {
    fn shape(&self) -> &'static goods::Thing {
        goods::shape(self.thing, self.form)
    }
}

fn known(kind: &str) -> Result<&'static str> {
    KINDS.iter().find(|k| **k == kind).copied().ok_or_else(|| {
        error(format!(
            "unknown room kind {kind:.24}, use {} or none",
            KINDS.join(", ")
        ))
        .detail("option", "furnish")
    })
}

impl Area {
    /// `furnish=` of a room or building.
    pub(super) fn wish(&mut self, line: usize, name: &str, kind: &str) -> Result<()> {
        let floor = self.insides[name].clone();
        if kind == "none" {
            self.bare.insert([floor.house, name.to_owned()]);
            return Ok(());
        }
        let kind = known(kind)?;
        self.wishes.push(Wish {
            line,
            name: name.to_owned(),
            kind,
            density: 1.,
            seed: 0,
            floor,
        });
        Ok(())
    }
    pub(super) fn furnish(&mut self, w: &mut Words<'_>) -> Result<()> {
        let target = w.next("a room, for example furnish Hall tavern")?;
        let free = target.contains(',');
        let kind = if w.has() {
            known(w.next("a kind of room")?)?
        } else if free {
            return Err(error(format!(
                "name what belongs there: {}",
                KINDS.join(", ")
            )));
        } else {
            "auto"
        };
        let density = w.limited("density", 1., 0.1, 2.)?;
        let sd = w.whole("seed", 0, 1_000_000)? as u32;
        let own = w.pop("style").map(str::to_owned);
        if let Some(style) = &own {
            self.chosen(style)?;
            if goods::prefix(self.styles.get(style).map_or(style, |o| o.hall())).is_none() {
                return Err(error("use the style of a hall, for example style=nordic")
                    .detail("option", "style"));
            }
        }
        let mut list = vec![];
        if free {
            let at = w.unit.place(target)?;
            let size = w.pop("size").ok_or_else(|| {
                error("a free place needs size=width,depth").detail("option", "size")
            })?;
            let [x, y] = w.unit.list(size).map_err(|e| e.detail("option", "size"))?;
            if !(2. ..=MOST[0]).contains(&x) || !(2. ..=MOST[1]).contains(&y) {
                let [a, b] = MOST;
                let why = format!("use a size from 2,2 to {a},{b} metres");
                return Err(error(why).detail("option", "size"));
            }
            let snap = w.switch("snap")?.unwrap_or(self.grounded && at.z == 0.);
            let style = if self.mood.is_empty() {
                "stone"
            } else {
                &self.mood
            };
            let name = format!("{},{},{}", neat(at.x), neat(at.y), neat(at.z));
            let floor = Floor {
                at,
                yaw: w.opt("yaw", 0.)?,
                size: [x, y, 6.],
                style: style.to_owned(),
                snap,
                ..Floor::default()
            };
            list.push((name, floor));
        } else {
            if let Some(floor) = self.insides.get(target) {
                list.push((target.to_owned(), floor.clone()));
                // Rooms of the same name in the buildings before, unless
                // another line has decided about them.
                for (key, other) in &self.dwellings {
                    let [house, name] = key;
                    let known = |w: &Wish| w.name == *name && w.floor.house == *house;
                    if name == target
                        && *house != floor.house
                        && !self.bare.contains(key)
                        && !self.wishes.iter().any(known)
                    {
                        list.push((target.to_owned(), other.clone()));
                    }
                }
            } else {
                let rooms = self.dwellings.iter().filter(|([h, _], _)| h == target);
                list.extend(rooms.map(|([_, n], f)| (n.clone(), f.clone())));
            }
            if list.is_empty() {
                let names: Vec<_> = self.insides.keys().take(12).map(String::as_str).collect();
                let all = if names.is_empty() {
                    "build a hall, cave or building above this line".to_owned()
                } else {
                    format!("use {}", names.join(", "))
                };
                return Err(error(format!("unknown room {target:.48}, {all}")));
            }
        }
        for (name, mut floor) in list {
            // A later line for the same room replaces the word on its header.
            self.wishes
                .retain(|w| w.name != name || w.floor.house != floor.house);
            if let Some(style) = &own {
                floor.style.clone_from(style);
            }
            self.wishes.push(Wish {
                line: self.line,
                name,
                kind,
                density,
                seed: sd,
                floor,
            });
        }
        Ok(())
    }

    /// Fill all rooms at the end of the script.
    pub(super) fn fulfil(&mut self, link: Link<'_>, memory: Option<&Memory>) -> Result<()> {
        let mut wishes = std::mem::take(&mut self.wishes);
        if wishes.is_empty() && self.gates.is_empty() {
            return Ok(());
        }
        let line = self.line;
        // Rooms of a building in the order of their size.
        let built = |w: &Wish| self.styles.get(&w.floor.style).map(|o| o.hall());
        let built = |w: &Wish| built(w).unwrap_or(&w.floor.style) == "station";
        let decks: Vec<_> = (0..wishes.len())
            .filter(|i| wishes[*i].kind == "auto" && built(&wishes[*i]))
            .collect();
        let baths = bath::named_so(&wishes);
        kinds::guess(&mut wishes);
        deck::guess(&mut wishes, &decks);
        // Afterwards, so that a bath changes nothing for the other rooms.
        for i in baths {
            wishes[i].kind = "bath";
        }
        for w in &wishes {
            let zone = crate::world::Zone {
                group: w.floor.house.clone(),
                name: w.name.clone(),
                at: w.floor.at,
                size: Vec3::from_array(w.floor.size),
                sides: None,
                yaw: w.floor.yaw,
                line: w.line,
            };
            self.known.rooms.push((zone, w.kind));
        }
        let read = |text: Cow<'_, str>, made: Templates| {
            World::read(&link(Source {
                text,
                origins: self.origins.clone(),
                linked: false,
                quality: "",
                styles: Styles::new(),
                spaces: vec![],
                frames: vec![],
                known: Known::default(),
                stage: None,
                made,
            })?)
        };
        let (world, made) = read(Cow::Borrowed(&self.text), Templates::default())?;
        // Doors were made for the house as it was, not for its rubble.
        let whole = if self.gates.iter().any(|g| !g.ruin.is_empty()) {
            let lines = self.text.split_inclusive('\n');
            let lines = lines.map(|l| if head(l).0 == "crumble" { "#\n" } else { l });
            Some(read(Cow::Owned(lines.collect()), made.clone())?.0)
        } else {
            None
        };
        self.lowered = made;
        self.hang(whole.as_ref().unwrap_or(&world), &mut wishes)?;
        for wish in &mut wishes {
            wish.floor.lids = self.uses("chest");
        }
        let mats = |l: &&str| matches!(head(l).0, "mat" | "material");
        self.paints = Some(self.text.lines().filter(mats).count());
        let sd = self.world_seed;
        let told = |e: Diagnostic, line: usize| {
            if e.field("line").is_null() {
                e.detail("line", line)
            } else {
                e
            }
        };
        // Surfaces of a style, and the built-in one behind it.
        let mut tops: BTreeMap<String, (World, String)> = BTreeMap::new();
        for wish in &wishes {
            self.line = wish.line;
            if !tops.contains_key(&wish.floor.style) {
                let made = self.surfaces(&wish.floor.style);
                let made = made.map_err(|e| told(e, wish.line))?;
                let own = self.styles.get(&wish.floor.style);
                let base = own
                    .map_or(wish.floor.style.as_str(), |o| o.hall())
                    .to_owned();
                tops.insert(wish.floor.style.clone(), (made, base));
            }
        }
        // Rooms depend on each other only by the lamps that are left. Those of a
        // group are furnished at the same time with what is left before it, and
        // once more where that has changed what a room may take.
        if let Some(memory) = memory {
            memory.lock().retain(|_, (_, idle)| {
                *idle += 1;
                *idle <= IDLE
            });
        }
        let mut rest = &wishes[..];
        while !rest.is_empty() {
            let before = self.left_lamps();
            let scarce = (1..GROUP * MOST_LAMPS).contains(&before);
            let n = if scarce { GROUP / 8 } else { GROUP };
            let (group, later) = rest.split_at(n.min(rest.len()));
            rest = later;
            let all = theo_geom::try_parts(
                group.iter(),
                WORK * group.len(),
                |w| (w.floor.size[0] * w.floor.size[1]) as usize,
                |_, w| Ok::<_, Diagnostic>(kept(w, &world, &tops, sd, before, memory)),
            )?;
            for (wish, mut room) in group.iter().zip(all) {
                self.line = wish.line;
                let left = self.left_lamps();
                if left.min(room.most) != before.min(room.most) {
                    room = kept(wish, &world, &tops, sd, left, memory);
                }
                self.lamps += room.used;
                let ruin = &wish.floor.ruin;
                if !ruin.is_empty() {
                    self.emit(ruin)?;
                }
                self.deliver(&wish.floor, &room)
                    .map_err(|e| told(e, wish.line))?;
                if !ruin.is_empty() {
                    self.emit("crumble off")?;
                }
            }
        }
        self.line = line;
        self.paints = None;
        Ok(())
    }
    /// The pieces on which others stand, to measure their upper sides.
    fn surfaces(&self, style: &str) -> Result<World> {
        let mut bench = Area {
            styles: self.styles.clone(),
            overrides: self.overrides.clone(),
            quality: self.quality,
            line: self.line,
            ..Area::default()
        };
        bench.emit("world Bench")?;
        // Own materials of the script do not change a shape.
        bench.overrides.clear();
        for name in kinds::SURFACES {
            let thing = goods::find(name).unwrap();
            let own = bench.chosen(style)?;
            bench.wear(style, own, "put")?;
            bench.good(name, thing, Some(style), " at=0,0", 0)?;
            bench.skin = None;
        }
        let bench = Source {
            text: Cow::Owned(bench.text),
            origins: bench.origins,
            linked: false,
            quality: "",
            styles: Styles::new(),
            spaces: vec![],
            frames: vec![],
            known: Known::default(),
            stage: None,
            made: Templates::default(),
        };
        Ok(World::read(&bench)?.0)
    }
    fn deliver(&mut self, floor: &Floor, room: &Filled) -> Result<()> {
        let mut turn = BTreeMap::new();
        let mut text = String::new();
        let place = |[x, y]: [f64; 2]| {
            let (s, c) = libm::sincos(floor.yaw.to_radians());
            [floor.at.x + x * c - y * s, floor.at.y + x * s + y * c]
        };
        let mut shelves: Vec<([f64; 2], usize)> = vec![];
        for item in &room.items {
            let thing = item.shape();
            let all = goods::variants(item.thing);
            // Neighbours never look the same.
            let next = turn
                .entry(item.thing)
                .or_insert_with(|| seed(item.thing, room.turn) as usize);
            *next += 1;
            let which = match item.thing {
                _ if item.form > 0 => item.form,
                "shelf" => {
                    // The copy whose twin is farthest from here.
                    let p = [item.at[0], item.at[1]];
                    let far = |copy: usize| {
                        let same = shelves.iter().filter(|s| s.1 == copy);
                        same.map(|(q, _)| (q[0] - p[0]).hypot(q[1] - p[1]))
                            .fold(f64::INFINITY, f64::min)
                    };
                    let mut copy = *next % all;
                    for i in 1..all {
                        let other = (*next + i) % all;
                        if far(other) > far(copy) {
                            copy = other;
                        }
                    }
                    shelves.push((p, copy));
                    room.shelves.variant(copy)
                }
                _ => *next % all,
            };
            let model = self.ware(thing, &floor.style, which)?;
            let mut p = [item.at[0], item.at[1]];
            if item.thing == "chest" && floor.lids {
                // Its lid needs room behind the hinge.
                let off = turned(item.yaw, [0., -LID]);
                p = [p[0] + off[0], p[1] + off[1]];
            }
            let [x, y] = place(p);
            let at = show([x, y, floor.at.z + item.at[2]]);
            let yaw = neat((item.yaw + floor.yaw).rem_euclid(360.));
            let snap = if floor.snap { " snap=true" } else { "" };
            text += &format!("put {model} {at} yaw={yaw}{snap}\n");
        }
        // Notes for tools/engine/walk.py. The compiler skips them.
        for door in &floor.doors {
            for deep in [0.7, -0.9] {
                let [x, y] = place(floor.before(door, deep));
                text += &format!("# door {}\n", show([x, y, floor.at.z]));
            }
        }
        for item in room.items.iter().filter(|i| i.seat) {
            let [x, y] = place([item.at[0], item.at[1]]);
            let [w, d, _] = item.shape().size;
            text += &format!(
                "# seat {} {}{}\n",
                show([x, y, floor.at.z + item.at[2]]),
                neat(0.5 * w.max(d.min(1.))),
                if floor.snap { " snap" } else { "" }
            );
        }
        self.metric(|s| s.emit(&text))
    }
}
/// What stands in a finished room.
#[derive(Clone)]
struct Filled {
    items: Vec<Item>,
    turn: u32,
    shelves: goods::Hold,
    used: usize,
    most: usize,
}
impl Keep for Filled {
    fn write(&self, out: &mut Vec<u8>) {
        self.items.len().write(out);
        for i in &self.items {
            i.thing.len().write(out);
            out.extend(i.thing.bytes());
            (i.form, i.at).write(out);
            (i.yaw, [i.base, i.seat]).write(out);
        }
        (self.turn, self.shelves.number()).write(out);
        (self.used, self.most).write(out);
    }
    fn read(from: &mut &[u8]) -> Option<Self> {
        let mut items = vec![];
        for _ in 0..usize::read(from)? {
            let n = usize::read(from)?;
            let (name, rest) = from.split_at_checked(n)?;
            *from = rest;
            let thing = goods::find(std::str::from_utf8(name).ok()?)?.name;
            let (form, at) = Keep::read(from)?;
            let (yaw, [base, seat]) = Keep::read(from)?;
            items.push(Item {
                thing,
                form,
                at,
                yaw,
                base,
                seat,
            });
        }
        let (turn, shelves) = <(u32, u8)>::read(from)?;
        let (used, most) = Keep::read(from)?;
        Some(Self {
            items,
            turn,
            shelves: goods::Hold::numbered(shelves)?,
            used,
            most,
        })
    }
}
/// Finished rooms of the last revisions of a script. Each one is known by
/// everything that its furniture depends on.
#[derive(Default)]
pub(in crate::script) struct Memory(std::sync::Mutex<Rooms>);
/// With the number of revisions that had no use for it.
type Rooms = HashMap<u128, (Filled, u32)>;
/// A room is forgotten after so many of them.
const IDLE: u32 = 16;
impl Memory {
    /// How many rooms it knows.
    pub fn len(&self) -> usize {
        self.lock().len()
    }
    fn lock(&self) -> std::sync::MutexGuard<'_, Rooms> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}
impl Keep for Memory {
    fn write(&self, out: &mut Vec<u8>) {
        self.lock().write(out);
    }
    fn read(from: &mut &[u8]) -> Option<Self> {
        Some(Self(Rooms::read(from)?.into()))
    }
}

/// Furnish a room, or take it from the memory if nothing around it changed.
fn kept(
    wish: &Wish,
    world: &World,
    tops: &BTreeMap<String, (World, String)>,
    sd: u32,
    left: usize,
    memory: Option<&Memory>,
) -> Filled {
    let make = || {
        let (den, used, most) = plan(wish, world, tops, sd, left);
        Filled {
            items: den.items,
            turn: den.rng.0,
            shelves: den.shelves,
            used,
            most,
        }
    };
    let Some(memory) = memory else {
        return make();
    };
    let (tops, base) = &tops[&wish.floor.style];
    // Without `..`, so that nothing new is forgotten here.
    let Wish {
        line: _,
        name,
        kind,
        density,
        seed,
        floor,
    } = wish;
    // Numbers print with all of their digits.
    let left = left.min(MOST_LAMPS);
    let mut key = format!("{name} {kind} {density} {sd} {seed} {left} {base} {floor:?}");
    world.around(&wish.floor, &mut key);
    tops.all(&mut key);
    let mut print = theo_geom::Print::default();
    print.text(&key);
    let key = print.finish();
    if let Some((room, idle)) = memory.lock().get_mut(&key) {
        *idle = 0;
        return room.clone();
    }
    let room = make();
    memory.lock().insert(key, (room.clone(), 0));
    room
}
/// Furnish one room with at most `left` lamps. Returns the lamps it uses and
/// how many it would take at most.
fn plan<'a>(
    wish: &'a Wish,
    world: &World,
    tops: &'a BTreeMap<String, (World, String)>,
    sd: u32,
    left: usize,
) -> (Den<'a>, usize, usize) {
    let floor = &wish.floor;
    let start = seed(&format!("{} {}", floor.house, wish.name), sd ^ 0xf0_12)
        .wrapping_add(wish.seed.wrapping_mul(0x9e37_79b1));
    let (tops, base) = &tops[&floor.style];
    let empty = Den::new(floor, base, world, tops, Rng(start));
    let fresh = |whole: bool| {
        let mut den = empty.clone();
        den.density = wish.density;
        let most = (den.area() / 9.).clamp(3., MOST_LAMPS as f64) as usize;
        den.flames = left.min(most);
        den.map.whole = whole;
        let before = den.flames;
        den.furnish(wish.kind);
        let used = before - den.flames;
        (den, used, most)
    };
    let mut done = fresh(false);
    if done.0.map.split() {
        // Once more with an eye on the parts of the floor between things.
        done = fresh(true);
    }
    done.0.align();
    done
}
/// Adds the models of libraries to a script.
pub(in crate::script) type Link<'a> = &'a dyn for<'b> Fn(Source<'b>) -> Result<Source<'b>>;

/// A room while it is being furnished.
#[derive(Clone)]
struct Den<'a> {
    floor: &'a Floor,
    /// The built-in style behind an own one.
    base: &'a str,
    map: Map,
    tops: &'a World,
    rng: Rng,
    density: f64,
    /// Candles and fires that may still burn.
    flames: usize,
    items: Vec<Item>,
    quads: Vec<Quad>,
    /// What its shelves hold.
    shelves: goods::Hold,
    /// Middles of the groups, to spread them.
    groups: Vec<[f64; 2]>,
    rugs: Vec<Quad>,
    doors: Vec<Door>,
    keep: Vec<Quad>,
    panes: Vec<Pane>,
    /// Half the furnished part of the floor.
    half: [f64; 2],
}
/// Where a group should stand.
#[derive(Clone, Copy)]
enum Spot {
    Any,
    Corner,
    /// The middle of a wall, best the one opposite the entrance.
    Far,
    /// Along the side walls, one after the other.
    Row,
    Near([f64; 2]),
    Side(usize),
    /// Away from other groups.
    Spread,
    Middle,
}
/// A group in its own frame: Y 0 is the wall behind it.
#[derive(Default, Clone)]
struct Group {
    items: Vec<Item>,
    rugs: Vec<Item>,
    /// Places a person needs: point and reach.
    marks: Vec<([f64; 2], f64)>,
}
impl Group {
    fn put(&mut self, thing: &'static str, at: [f64; 2], yaw: f64) -> usize {
        self.form(thing, 0, at, yaw)
    }
    fn form(&mut self, thing: &'static str, form: usize, at: [f64; 2], yaw: f64) -> usize {
        self.items.push(Item {
            thing,
            form,
            at: [at[0], at[1], 0.],
            yaw,
            base: true,
            seat: false,
        });
        self.items.len() - 1
    }
    /// People come to the front of this piece.
    fn used(&mut self, i: usize) {
        let item = &self.items[i];
        let d = item.shape().size[1];
        let p = turned(item.yaw, [0., -0.5 * d - 0.5]);
        self.marks
            .push(([item.at[0] + p[0], item.at[1] + p[1]], 0.4));
    }
    fn seat(&mut self, thing: &'static str, at: [f64; 2], yaw: f64) -> usize {
        let i = self.put(thing, at, yaw);
        self.items[i].seat = true;
        let [w, d, _] = goods::find(thing).unwrap().size;
        // From any side, but not across a table.
        self.marks.push((at, 0.5 * w.max(d.min(1.)) + 0.55));
        i
    }
    fn rug(&mut self, thing: &'static str, at: [f64; 2], yaw: f64) {
        let i = self.put(thing, at, yaw);
        let mut item = self.items.remove(i);
        item.base = false;
        self.rugs.push(item);
    }
}
fn turned(yaw: f64, [x, y]: [f64; 2]) -> [f64; 2] {
    let (s, c) = libm::sincos(yaw.to_radians());
    [x * c - y * s, x * s + y * c]
}
/// Things with a flame count as lamps.
fn burns(item: &Item) -> bool {
    item.form == 0 && matches!(item.thing, "candle" | "stove" | "campfire" | "brazier")
}
/// How far a chest with a lid stands before its place, for the hinge.
const LID: f64 = goods::uses::BEHIND + 0.02;
fn quad(item: &Item) -> Quad {
    let [w, d, h] = item.shape().size;
    Quad::new(
        [item.at[0], item.at[1]],
        [0.5 * w, 0.5 * d],
        item.yaw,
        item.at[2] + h,
    )
}

impl<'a> Den<'a> {
    fn quad(&self, item: &Item) -> Quad {
        let mut q = quad(item);
        if item.thing == "chest" && self.floor.lids {
            q.at = q.point([0., -0.5 * LID]);
            // Its bands pass close to whatever stands beside it.
            q.half = [q.half[0] + 0.05, q.half[1] + 0.5 * LID];
        }
        q
    }
    fn new(floor: &'a Floor, base: &'a str, world: &World, tops: &'a World, rng: Rng) -> Self {
        let mut map = Map::new(world, floor);
        let mut half = [0, 1].map(|i| 0.5 * floor.size[i]);
        let mut doors = floor.doors.clone();
        if !floor.shut {
            for (side, [a, b]) in map.openings() {
                let half = 0.5 * (b - a);
                // Wider ones are no doorways but open ground.
                if half <= 2. || floor.rough && half < 0.3 * floor.size[side % 2] {
                    doors.push(Door {
                        side,
                        at: 0.5 * (a + b),
                        half,
                        outside: false,
                    });
                }
            }
        }
        for i in 0..2 {
            half[i] = half[i].min(0.5 * MOST[i]);
        }
        let mut den = Self {
            floor,
            base,
            tops,
            rng,
            density: 1.,
            flames: 0,
            items: vec![],
            quads: vec![],
            shelves: goods::Hold::Mixed,
            groups: vec![],
            rugs: vec![],
            keep: vec![],
            panes: floor.panes.clone(),
            half,
            doors: vec![],
            map: Map::new(&World::none(), &Floor::default()),
        };
        let mut gates: Vec<_> = doors.iter().map(|d| den.before(d, 0.6)).collect();
        for [a, b, c, d] in floor.lanes.iter().chain(&floor.swings) {
            let mid = [0.5 * (a + b), 0.5 * (c + d)];
            let half = [0.5 * (b - a), 0.5 * (d - c)];
            den.keep.push(Quad::new(mid, half, 0., 0.));
        }
        for p in &floor.feet {
            den.keep.push(Quad::new(*p, [0.7, 0.7], 0., 0.));
            gates.push(*p);
        }
        if !floor.shut && !floor.rough {
            // People come from all sides of an open floor.
            let [x, y] = [0, 1].map(|i| 0.5 * floor.size[i] + 0.6);
            gates.extend([[0., -y], [x, 0.], [0., y], [-x, 0.]]);
        }
        if gates.is_empty() {
            gates.extend([[0., -0.42 * floor.size[1]], [0., 0.]]);
        }
        let open = floor.leaves.iter().map(|[p, q]| {
            let [x, y] = [q[0] - p[0], q[1] - p[1]];
            let mid = [0.5 * (p[0] + q[0]), 0.5 * (p[1] + q[1])];
            let half = [0.5 * libm::hypot(x, y), 0.03];
            Quad::new(mid, half, libm::atan2(y, x).to_degrees(), 2.)
        });
        map.add(&open.collect::<Vec<_>>(), &[]);
        map.enter(&gates);
        for d in &doors {
            let deep = DOOR.min(0.4 * floor.size[1 - d.side % 2]);
            let mid = den.before(d, 0.5 * deep);
            let across = d.half.min(3.) + 0.1;
            let size = if d.side % 2 == 0 {
                [across, 0.5 * deep]
            } else {
                [0.5 * deep, across]
            };
            den.keep.push(Quad::new(mid, size, 0., 0.));
        }
        den.doors = doors;
        den.panes.extend(map.panes());
        // The end walls of these styles are pictures themselves.
        let share = match base {
            "station" => 0.4,
            "desert" | "dwarven" | "temple" | "nordic" | "underworld" => 0.2,
            _ => 0.,
        };
        for side in [0, 2] {
            if floor.shut && share > 0. && den.doors.iter().all(|d| d.side != side) {
                let half = share * floor.size[0];
                den.panes.push(Pane {
                    side,
                    range: [-half, half],
                    sill: 1.2,
                });
            }
        }
        den.map = map;
        den
    }
    fn before(&self, d: &Door, deep: f64) -> [f64; 2] {
        self.floor.before(d, deep)
    }
    fn area(&self) -> f64 {
        4. * self.half[0] * self.half[1]
    }
    /// How many of something, one for each `per` square metres.
    fn many(&mut self, per: f64) -> usize {
        let n = self.area() * self.density / per;
        (n + self.rng.between(-0.25, 0.35)).round().max(0.) as usize
    }
    /// The piece that makes the room what it is. It stands before a window
    /// if there is no other place.
    fn must(&mut self, place: impl Fn(&mut Self) -> bool) {
        if !place(self) {
            let panes = std::mem::take(&mut self.panes);
            place(self);
            self.panes = panes;
        }
    }
    fn chance(&mut self, p: f64) -> bool {
        self.rng.unit() < p
    }
    /// Whether a piece may stand before the windows and doors behind it.
    fn allowed(&self, q: &Quad) -> bool {
        !self.panes.iter().any(|p| {
            let k = 0.5 * self.floor.size[1 - p.side % 2] - 0.4;
            let (mid, half) = (
                0.5 * (p.range[0] + p.range[1]),
                0.5 * (p.range[1] - p.range[0]),
            );
            let zone = match p.side {
                0 => Quad::new([mid, -k], [half, 0.4], 0., 0.),
                1 => Quad::new([k, mid], [0.4, half], 0., 0.),
                2 => Quad::new([mid, k], [half, 0.4], 0., 0.),
                _ => Quad::new([-k, mid], [0.4, half], 0., 0.),
            };
            // The windows of a station begin low, and consoles belong there.
            let sill = if self.base == "station" {
                p.sill.max(1.22)
            } else {
                p.sill
            };
            q.top > sill - 0.02 && zone.hits(q)
        })
    }
    /// The group moved to a place on the floor.
    fn moved(group: &Group, at: [f64; 2], yaw: f64) -> Group {
        let place = |[x, y]: [f64; 2]| {
            let [x, y] = turned(yaw, [x, y]);
            [at[0] + x, at[1] + y]
        };
        let item = |i: &Item| {
            let [x, y] = place([i.at[0], i.at[1]]);
            Item {
                at: [x, y, i.at[2]],
                yaw: i.yaw + yaw,
                ..i.clone()
            }
        };
        Group {
            items: group.items.iter().map(item).collect(),
            rugs: group.rugs.iter().map(item).collect(),
            marks: group.marks.iter().map(|(p, r)| (place(*p), *r)).collect(),
        }
    }
    /// Whether a group has room there, without a look at the ways.
    fn fits(&self, g: &Group) -> bool {
        let inside = |q: &Quad| {
            // Rounded corners stay inside the walls as well.
            [-1., 1.].iter().all(|a| {
                [-1., 1.].iter().all(|b| {
                    let p = q.point([a * q.half[0], b * q.half[1]]);
                    (0..2).all(|i| p[i].abs() <= self.half[i] + 1e-6)
                })
            })
        };
        // In a large room people walk around a table and a rail.
        let table = self.area() > 70. && g.items.iter().any(|i| i.thing == "table");
        let near = |q: &Quad| {
            table
                && self.floor.holes.iter().any(|[a, b, c, d]| {
                    let half = [b - a, d - c].map(|l| 0.5 * l + 0.8);
                    let mid = [0.5 * (a + b), 0.5 * (c + d)];
                    Quad::new(mid, half, 0., 0.).hits(q)
                })
        };
        // Boards of this style stick out a little.
        let more = self.floor.apart + if self.base == "castle" { 0.01 } else { 0. };
        g.items.iter().filter(|i| i.base).all(|i| {
            let q = self.quad(i);
            let wide = Quad {
                half: q.half.map(|h| h + more),
                ..q
            };
            inside(&q)
                && q.top < self.floor.size[2] - 0.05
                && !self.keep.iter().any(|k| k.hits(&q))
                && !near(&q)
                && (i.thing == "throne" || self.allowed(&q))
                && !self.quads.iter().any(|o| o.hits(&wide))
                && self.map.free(&q)
        })
    }
    /// Whether a group that slid away from the wall stands before furniture
    /// that was there first.
    fn hides(&self, g: &Group, off: f64) -> bool {
        let deep = 0.5 * off.min(0.45);
        off > 0.
            && g.items.iter().filter(|i| i.base).any(|i| {
                let q = self.quad(i);
                let back = Quad {
                    at: q.point([0., q.half[1] + deep]),
                    half: [q.half[0], deep],
                    ..q
                };
                // Side by side in a corner is fine.
                let same = |o: &&Quad| {
                    let ([a, b], [c, d]) = (<[f64; 2]>::from(o.turn), <[f64; 2]>::from(q.turn));
                    a * c + b * d > 0.9
                };
                self.quads.iter().filter(same).any(|o| o.hits(&back))
            })
    }
    /// Place a group if all ways stay open.
    fn settle(&mut self, g: Group) -> bool {
        let base = g.items.iter().filter(|i| i.base);
        let quads: Vec<_> = base.map(|i| self.quad(i)).collect();
        if !self.map.passes(&quads, &g.marks) {
            return false;
        }
        self.map.add(&quads, &g.marks);
        let lit = g.items.iter().filter(|i| burns(i)).count();
        self.flames = self.flames.saturating_sub(lit);
        let n = quads.len().max(1) as f64;
        let sum = quads
            .iter()
            .fold([0.; 2], |s, q| [s[0] + q.at[0], s[1] + q.at[1]]);
        self.groups.push(sum.map(|v| v / n));
        for r in g.rugs {
            let q = quad(&r);
            let flat = !self.floor.rough && !self.floor.snap;
            let inner = [q.half[0] - 0.05, q.half[1] - 0.05];
            let within = Quad { half: inner, ..q };
            if flat && self.map.free(&within) && !self.rugs.iter().any(|o| o.hits(&q)) {
                self.rugs.push(q);
                self.items.push(r);
            }
        }
        let base = self.items.len();
        self.items.extend(g.items);
        self.quads.extend(quads);
        if self.floor.rough {
            // Things on a table follow it.
            let group = &mut self.items[base..];
            let feet = group.iter().filter(|i| i.base).map(quad);
            let feet: Vec<_> = feet.map(|q| (self.map.level(&q), q)).collect();
            for i in group {
                let away = |q: &Quad| q.distance([i.at[0], i.at[1]]);
                let below = feet.iter().min_by(|a, b| away(&a.1).total_cmp(&away(&b.1)));
                i.at[2] += below.map_or(0., |b| b.0);
            }
        }
        true
    }
    /// The way into the room: from outside if there is one.
    fn entry(&self) -> Option<Door> {
        let mut doors = self.doors.iter();
        doors.clone().find(|d| d.outside).or(doors.next()).copied()
    }
    /// Try a group at a wall, its back to it.
    fn wall(&mut self, width: f64, group: &Group, spot: Spot) -> bool {
        let entry = self.doors.first().copied();
        let mut list = vec![];
        for side in 0..4 {
            if matches!(spot, Spot::Side(s) if s != side) {
                continue;
            }
            let along = self.half[side % 2];
            let room = along - 0.5 * width;
            if room < 0. {
                continue;
            }
            let n = (2. * room / 0.15).ceil().max(1.) as usize;
            for i in 0..=n {
                let s = -room + 2. * room * i as f64 / n as f64;
                let edge = room - s.abs();
                let mut cost = self.rng.between(0., 1.);
                let deep = self.half[1 - side % 2];
                let p = self.at_wall(side, s, 0.);
                match spot {
                    Spot::Corner => cost += edge.min(3.),
                    Spot::Far => {
                        cost += 2. * s.abs() / along;
                        cost += match entry {
                            Some(d) if d.side == side => 6.,
                            Some(d) if (d.side + 2) % 4 != side => 1.5 + 2. / deep.max(1.),
                            _ => 0.,
                        };
                    }
                    Spot::Side(_) => cost += 2. * s.abs() / along,
                    Spot::Row => cost += 0.4 * (edge / width).fract(),
                    Spot::Near(q) => cost += libm::hypot(p[0] - q[0], p[1] - q[1]),
                    Spot::Spread => {
                        let near = self
                            .groups
                            .iter()
                            .map(|q| libm::hypot(p[0] - q[0], p[1] - q[1]));
                        cost -= near.fold(4., f64::min);
                    }
                    Spot::Any | Spot::Middle => {}
                }
                list.push((cost, side, s));
            }
        }
        list.sort_by(|a, b| a.0.total_cmp(&b.0));
        // Rock and pilasters keep furniture away from the straight line.
        let slides = if self.floor.rough { 40 } else { 9 };
        let step = if self.floor.rough { 0.1 } else { 0.05 };
        let mut tests = 0;
        for (_, side, s) in list {
            for k in 0..slides {
                let off = k as f64 * step;
                let at = self.at_wall(side, s, off);
                let g = Self::moved(group, at, [180., -90., 0., 90.][side]);
                if self.fits(&g) && !self.hides(&g, off) {
                    tests += 1;
                    if self.settle(g) {
                        return true;
                    }
                    break;
                }
            }
            if tests > 24 {
                break;
            }
        }
        false
    }
    /// Boards with pans and herbs on free walls, first above the counters or
    /// only there.
    fn hang(&mut self, n: usize, only: bool) {
        let [w, d, h] = goods::find("hooks").unwrap().size;
        let (low, half) = (1.42, 0.5 * w);
        if self.floor.rough || self.floor.snap || self.floor.size[2] < low + h + 0.2 {
            return;
        }
        let mut list = vec![];
        for side in 0..4 {
            let along = self.half[side % 2] - half;
            for i in 0..=(2. * along / 0.1).max(0.) as usize {
                let s = 0.1 * i as f64 - along;
                let Some(back) = self.map.flat(side, [s - half, s + half], [low, low + h]) else {
                    continue;
                };
                let at = self.at_wall(side, s, 0.5 * d - back);
                let yaw = [180., -90., 0., 90.][side];
                let q = Quad::new(at, [half, 0.5 * d], yaw, low + h);
                let deep = Quad::new(
                    at,
                    [
                        half + 0.05 + self.floor.apart,
                        0.5 * d + 0.1 + self.floor.apart,
                    ],
                    yaw,
                    low + h,
                );
                let shut = |p: &Pane| {
                    p.side == side
                        && p.sill < low + h
                        && p.range[0] < s + half + 0.05
                        && p.range[1] > s - half - 0.05
                };
                let tall = |o: &&Quad| o.top > low - 0.1 && o.hits(&deep);
                if self.panes.iter().any(shut)
                    || self.keep.iter().any(|k| k.hits(&q))
                    || self.quads.iter().any(|o| tall(&o))
                {
                    continue;
                }
                let counters = self.items.iter().filter(|i| i.thing == "counter");
                let away = counters
                    .map(|i| libm::hypot(i.at[0] - at[0], i.at[1] - at[1]))
                    .fold(1., f64::min);
                if only && away > 0.8 {
                    continue;
                }
                let cost = 4. * away;
                let board = Pane {
                    side,
                    range: [s - half, s + half],
                    sill: low,
                };
                list.push((cost + self.rng.unit(), at, yaw, deep, board));
            }
        }
        list.sort_by(|a, b| a.0.total_cmp(&b.0));
        // Boards from before may hang around the corner.
        let old = self.items.iter().filter(|i| i.thing == "hooks");
        let old: Vec<_> = old
            .map(|i| Quad::new([i.at[0], i.at[1]], [half, 0.5 * d], i.yaw, low + h))
            .collect();
        let mut done: Vec<Quad> = vec![];
        for (_, at, yaw, q, board) in list {
            if done.len() == n {
                break;
            }
            if done.iter().chain(&old).all(|o| !o.hits(&q)) {
                done.push(q);
                // Nothing tall stands before it later on.
                self.panes.push(board);
                self.items.push(Item {
                    thing: "hooks",
                    form: 0,
                    at: [at[0], at[1], low],
                    yaw,
                    base: false,
                    seat: false,
                });
            }
        }
    }
    /// A second crate stands askew only where it touches nothing.
    fn align(&mut self) {
        let ups: Vec<_> = (0..self.items.len())
            .filter(|i| {
                let item = &self.items[*i];
                item.thing == "crate" && !item.base
            })
            .collect();
        for &i in &ups {
            // It follows the crate below.
            let q = quad(&self.items[i]);
            let below = i - 1;
            let hit = self.items.iter().enumerate().any(|(k, o)| {
                let o = quad(o);
                k != i && k != below && o.top > self.items[i].at[2] + 0.01 && o.hits(&q)
                    || ups.contains(&(k + 1)) && k != below && o.hits(&q)
            });
            if hit || !self.map.free(&q) {
                self.items[i].yaw = self.items[below].yaw;
            }
        }
    }
    fn at_wall(&self, side: usize, s: f64, off: f64) -> [f64; 2] {
        let k = self.half[1 - side % 2] - off;
        match side {
            0 => [s, -k],
            1 => [k, s],
            2 => [s, k],
            _ => [-k, s],
        }
    }
    /// Try a group on the open floor.
    fn open(&mut self, group: &Group, yaws: &[f64], spot: Spot) -> bool {
        let [a, b] = self.half;
        let n = [a, b].map(|h| (2. * h / 0.3).round().max(1.) as usize);
        let mut list = vec![];
        for i in 0..=n[0] {
            for j in 0..=n[1] {
                let p = [
                    -a + 2. * a * i as f64 / n[0] as f64,
                    -b + 2. * b * j as f64 / n[1] as f64,
                ];
                let near = self
                    .groups
                    .iter()
                    .map(|q| libm::hypot(p[0] - q[0], p[1] - q[1]))
                    .fold(9., f64::min);
                let mut cost = self.rng.between(0., 1.2);
                match spot {
                    Spot::Near(q) => cost += libm::hypot(p[0] - q[0], p[1] - q[1]),
                    Spot::Middle => cost += libm::hypot(p[0], p[1]),
                    // Close enough to feel like one room, but not crowded.
                    _ => cost += (3.1 - near).abs(),
                }
                list.push((cost, p));
            }
        }
        list.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut tests = 0;
        for (_, p) in list {
            let first = (self.rng.unit() * yaws.len() as f64) as usize;
            for k in 0..yaws.len() {
                let yaw = yaws[(first + k) % yaws.len()];
                let g = Self::moved(group, p, yaw);
                if self.fits(&g) {
                    tests += 1;
                    if self.settle(g) {
                        return true;
                    }
                }
            }
            if tests > 24 {
                break;
            }
        }
        false
    }
    /// Stand something on piece `i` of a group, at a point of its own frame.
    fn top(&mut self, g: &mut Group, i: usize, thing: &'static str, at: [f64; 2], yaw: f64) {
        // Nothing lies on a lid that opens.
        let lid = self.floor.lids && g.items[i].thing == "chest";
        if self.floor.snap && at != [0.; 2] || lid {
            return;
        }
        let lit = g.items.iter().filter(|i| burns(i)).count();
        let thing = if thing == "candle" && lit >= self.flames {
            "cup"
        } else {
            thing
        };
        let base = g.items[i].clone();
        let [w, deep, _] = goods::find(thing).unwrap().size;
        let mut at = at;
        for _ in 0..12 {
            let spots = [[0., 0.], [-0.5, -0.5], [0.5, -0.5], [0.5, 0.5], [-0.5, 0.5]];
            let up = |[u, v]: [f64; 2]| {
                let p = turned(yaw, [u * w * 0.8, v * deep * 0.8]);
                self.tops.top(base.thing, at[0] + p[0], at[1] + p[1])
            };
            let z = spots.map(up);
            let near = |i: &Item| {
                let p = turned(base.yaw, at);
                let [a, b, _] = i.shape().size;
                let d = libm::hypot(i.at[0] - base.at[0] - p[0], i.at[1] - base.at[1] - p[1]);
                !i.base && d < 0.5 * (a.max(b) + w.max(deep)) + 0.005
            };
            if g.items.iter().any(near) {
                return;
            }
            // Its whole foot needs the flat part of the surface.
            let first = z[0].unwrap_or(f64::NAN);
            // An iron strap of a lid may run between its corners.
            let strap = || {
                let mut inner = spots[1..].iter().map(|p| up(p.map(|v| 0.5 * v)));
                let over = |z: Option<f64>| z.is_some_and(|z| z > first + 0.012);
                let row = |k: usize| k as f64 / 12. - 0.5;
                let mut fine = (0..169).map(|k| up([row(k % 13), row(k / 13)]));
                inner.any(over) || base.thing == "chest" && fine.any(over)
            };
            if z.iter()
                .all(|z| z.is_some_and(|z| (z - first).abs() < 0.012))
                && !strap()
            {
                // It lies on the boards, not in the joint between two.
                let m = z.into_iter().flatten().fold(first, f64::max);
                let p = turned(base.yaw, at);
                g.items.push(Item {
                    thing,
                    form: 0,
                    at: [base.at[0] + p[0], base.at[1] + p[1], base.at[2] + m],
                    yaw: base.yaw + yaw,
                    base: false,
                    seat: false,
                });
                return;
            }
            at = at.map(|v| 0.88 * v);
        }
    }
}
