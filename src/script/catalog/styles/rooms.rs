//! `building` ... `end`: rooms find their place beside, above and below each
//! other. This file reads the block and solves the floor plan, `house` builds
//! it. X runs to the right, Y to the back, the front looks towards -Y.
use super::gate::{self, Gate};
use super::own::Own;
use super::round::{Round, Spiral};
use super::*;
use std::collections::{HashSet, VecDeque};

/// Ceiling and floor between two storeys, each half as thick.
pub(super) const STOREY: f64 = 0.6;
/// Free width of a corridor, and of the zone kept clear before a doorway.
const CORRIDOR: f64 = 3.;
const CLEAR: f64 = 1.2;
const DOOR: f64 = 1.4;
/// Half the width of the free line from a door across a room, and how much
/// better another place for stairs has to be.
const SIGHT: f64 = 1.2;
const BETTER: f64 = 1.;
/// The pieces of a corridor, and side and place of its two doorways.
type Legs<'a> = Vec<Room<'a>>;
type Ends = [(usize, f64); 2];
const SIDES: [&str; 4] = ["front", "right", "behind", "left"];

/// x0, x1, y0, y1 in the plan of the building.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Rect(pub [f64; 4]);
impl Rect {
    fn around([x, y]: [f64; 2], a: f64, b: f64) -> Self {
        Self([x - a, x + a, y - b, y + b])
    }
    pub fn grow(self, d: f64) -> Self {
        let [a, b, c, e] = self.0;
        Self([a - d, b + d, c - d, e + d])
    }
    fn meet(self, o: Self) -> Self {
        let ([a, b, c, d], [e, f, g, h]) = (self.0, o.0);
        Self([a.max(e), b.min(f), c.max(g), d.min(h)])
    }
    pub fn hits(self, o: Self) -> bool {
        let [a, b, c, d] = self.meet(o).0;
        b - a > 1e-4 && d - c > 1e-4
    }
    pub fn holds(self, o: Self) -> bool {
        let ([a, b, c, d], [e, f, g, h]) = (self.grow(1e-6).0, o.0);
        a <= e && f <= b && c <= g && h <= d
    }
    /// The position of a side across it, and its range along it.
    fn side(self, s: usize) -> (f64, [f64; 2]) {
        let [a, b, c, d] = self.0;
        match s {
            0 => (c, [a, b]),
            1 => (b, [c, d]),
            2 => (d, [a, b]),
            _ => (a, [c, d]),
        }
    }
}
/// Outwards from a side.
pub(super) fn away(s: usize) -> f64 {
    if s == 1 || s == 2 { 1. } else { -1. }
}
/// A box that starts at `from` on side `s` of something and reaches `deep`
/// outwards, over `range` along the side.
fn ahead(s: usize, from: f64, deep: f64, range: [f64; 2]) -> Rect {
    let to = from + away(s) * deep;
    let [a, b] = [from.min(to), from.max(to)];
    if s % 2 == 0 {
        Rect([range[0], range[1], a, b])
    } else {
        Rect([a, b, range[0], range[1]])
    }
}

/// A doorway in one wall.
#[derive(Clone, Copy)]
pub(super) struct Opening {
    pub side: usize,
    /// Middle along the wall, in the plan.
    pub at: f64,
    /// Its outline. The rooms on both sides share it.
    pub hole: Hole,
    pub outside: bool,
    /// The end wall of the style with its own door.
    pub own: bool,
    /// As wide as the wall allows, without a door.
    pub open: bool,
}
/// An own style by its name in the script.
pub(super) type Look<'a> = Option<(&'a str, &'a Arc<Own>)>;
#[derive(Clone)]
pub(super) struct Room<'a> {
    pub name: String,
    pub line: usize,
    pub style: &'static Style,
    pub own: Look<'a>,
    pub set: Setup<'a>,
    /// Width, depth and height of a hall whose depth runs along Y, or along X
    /// if `turn` is set.
    pub size: [f64; 3],
    pub turn: bool,
    pub at: [f64; 3],
    pub thick: f64,
    /// End walls: near and far. A passage ends at the walls of its rooms.
    pub caps: [bool; 2],
    pub passage: bool,
    pub lamps: Option<usize>,
    /// The kind of furniture, if the line names one.
    pub furnish: Option<&'a str>,
    pub openings: Vec<Opening>,
    /// Openings for stairs in the ceiling and in the floor.
    pub up: Vec<Rect>,
    pub down: Vec<Rect>,
    /// Kept clear of furniture of the style.
    pub free: Vec<Rect>,
    /// Columns that would leave no way past the stairs.
    pub bare: Vec<Rect>,
    /// Where people step on or off stairs.
    pub feet: Vec<[f64; 2]>,
    pub covered: bool,
    pub raised: bool,
    roofed: bool,
    /// Collision boxes for one row of bays.
    pub boxes: usize,
    /// Eight or more walls around a middle, inside the square of `size`.
    pub round: Option<Round>,
    /// A low way down in place of a house.
    pub gate: Option<Gate>,
}
impl<'a> Hall<'a> {
    /// A hall in a style, with the options of `w`.
    fn named(name: &'a str, w: &mut Words<'a>, styles: &'a Styles, vaulted: bool) -> Result<Self> {
        let (style, own) = styles_named(name, styles)?;
        if let Some((_, own)) = own {
            own.fill("hall", w);
            w.pop("style");
        }
        let mut set = Setup::parse(w, style)?;
        if let Some((_, own)) = own {
            set.fit = own.fit(style);
        }
        Ok(Self {
            style,
            own,
            set,
            vaulted,
        })
    }
}
impl<'a> Room<'a> {
    pub fn look(&self) -> &'a str {
        self.own.map_or(self.style.name, |o| o.0)
    }
}
impl Room<'_> {
    fn rect(&self, grow: bool) -> Rect {
        let t = if grow { self.thick } else { 0. };
        let [w, d, _] = self.size;
        let [near, far] = self.caps.map(|c| if c { t } else { 0. });
        let [x, y, _] = self.at;
        let (a, b) = (0.5 * w + t, 0.5 * d);
        Rect(if self.turn {
            // The depth runs towards -X.
            [x - b - far, x + b + near, y - a, y + a]
        } else {
            [x - a, x + a, y - b - near, y + b + far]
        })
    }
    pub fn inner(&self) -> Rect {
        self.rect(false)
    }
    pub fn outer(&self) -> Rect {
        self.rect(true)
    }
    /// The range of a wall on this side in which a door may stand.
    fn reach(&self, side: usize) -> [f64; 2] {
        self.face(self.inner(), side)
    }
    /// Only one wall of a round room touches a side of its square.
    pub fn face(&self, square: Rect, side: usize) -> [f64; 2] {
        let (_, [a, b]) = square.side(side);
        match &self.round {
            Some(r) => {
                let half = 0.5 * (b - a) * r.slope();
                [0.5 * (a + b) - half, 0.5 * (a + b) + half]
            }
            None => [a, b],
        }
    }
    /// The largest rectangle inside its walls.
    fn clear(&self) -> Rect {
        match &self.round {
            Some(_) => self.inner().grow(-0.15 * self.size[0]),
            None => self.inner(),
        }
    }
    /// The side of the plan seen from the hall: near, right, far, left.
    pub fn local(&self, side: usize) -> usize {
        if self.turn { (side + 3) % 4 } else { side }
    }
    /// A point of the plan in the hall.
    pub fn within(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        let [x, y] = [x - self.at[0], y - self.at[1]];
        if self.turn { [y, -x] } else { [x, y] }
    }
    pub fn within_rect(&self, r: Rect) -> Rect {
        let [a, b, c, d] = r.0;
        let ([p, q], [r, s]) = (self.within([a, c]), self.within([b, d]));
        Rect([p.min(r), p.max(r), q.min(s), q.max(s)])
    }
    /// Stairs that rise from this floor, seen from the middle of the hall.
    pub fn climbs(&self) -> Vec<[f64; 4]> {
        let lanes = self.free.iter();
        let rising = lanes.filter(|z| self.up.iter().any(|u| u.hits(**z)));
        rising.map(|z| self.within_rect(*z).0).collect()
    }
    /// How far the roof of a room below the ground rises above its walls.
    pub fn hat(&self) -> f64 {
        let [w, _, h] = self.size;
        match self.set.roof {
            _ if self.covered => 0.3,
            "pitched" => (0.38 * h).min(0.44 * w) + 0.5,
            _ if self.style.name == "dwarven" => 1.,
            _ if self.style.name == "temple" => 0.7,
            _ => 0.3,
        }
    }
    fn levels(&self) -> [f64; 2] {
        let [w, _, h] = self.size;
        let above = match self.set.roof {
            _ if self.covered => 0.5 * STOREY,
            "pitched" => 0.3 * w,
            "vault" => self.thick.min(0.6),
            _ => 0.3,
        };
        let z = self.at[2];
        [z - 0.5 * STOREY, z + h + above]
    }
    /// Columns that have to go so that people get from new stairs, which end at
    /// `end`, past `solid` to every doorway.
    fn crowd(&self, solid: Rect, end: [f64; 2]) -> Vec<Rect> {
        if self.passes(solid, end, &[]) {
            return vec![];
        }
        let mut near = self.columns();
        near.retain(|c| c.grow(1.).hits(solid));
        let one = near.iter().find(|c| self.passes(solid, end, &[**c]));
        if let Some(c) = one {
            return vec![*c];
        }
        // Something else is in the way if that does not help.
        if !self.passes(solid, end, &near) {
            near.clear();
        }
        near
    }
    /// Walk from `end` to all doorways and stairs, without some columns.
    fn passes(&self, solid: Rect, end: [f64; 2], gone: &[Rect]) -> bool {
        const STEP: f64 = 0.2;
        // Posts stand before the walls.
        let free = self.inner().grow(-0.5);
        let [x0, x1, y0, y1] = free.0;
        // Large rooms have space on both sides of their columns.
        if [x1 - x0, y1 - y0].iter().any(|v| !(0.0..=30.).contains(v)) {
            return true;
        }
        let mut walls = vec![solid.grow(0.4)];
        let columns = self.columns();
        walls.extend(columns.into_iter().filter(|c| !gone.contains(c)));
        walls.extend(self.up.iter().chain(&self.down).map(|h| h.grow(0.4)));
        let open = |[i, j]: [i32; 2]| {
            let (x, y) = (x0 + STEP * f64::from(i), y0 + STEP * f64::from(j));
            let at = Rect::around([x, y], 1e-3, 1e-3);
            free.grow(1e-2).holds(at) && !walls.iter().any(|q| q.hits(at))
        };
        // The next free place around.
        let near = |[x, y]: [f64; 2]| {
            let [i, j] = [x - x0, y - y0].map(|v| (v / STEP).round() as i32);
            let all = (-3..=3).flat_map(|a| (-3..=3).map(move |b| [a, b]));
            let all = all.map(|[a, b]| [i + a, j + b]).filter(|c| open(*c));
            all.min_by_key(|c| (c[0] - i).pow(2) + (c[1] - j).pow(2))
        };
        let Some(start) = near(end) else {
            return false;
        };
        let mut seen = HashSet::from([start]);
        let mut queue = VecDeque::from([start]);
        while let Some([i, j]) = queue.pop_front() {
            for c in [[i + 1, j], [i - 1, j], [i, j + 1], [i, j - 1]] {
                if open(c) && seen.insert(c) {
                    queue.push_back(c);
                }
            }
        }
        let doors = self.openings.iter().map(|o| {
            let (wall, _) = self.inner().side(o.side);
            let v = wall - away(o.side) * 0.6;
            if o.side % 2 == 0 {
                [o.at, v]
            } else {
                [v, o.at]
            }
        });
        let mut goals = doors.chain(self.feet.iter().copied());
        goals.all(|p| near(p).is_none_or(|c| seen.contains(&c)))
    }
    fn columns(&self) -> Vec<Rect> {
        let [columns, bays] = self.style.grid(self.size, &self.set);
        let [w, d, _] = self.size;
        let bay = d / bays as f64;
        let mut list = vec![];
        for i in 1..=columns {
            for x in [-0.33 * w, 0.33 * w] {
                let y = i as f64 * bay - 0.5 * d;
                let p = if self.turn { [-y, x] } else { [x, y] };
                list.push(Rect::around(
                    [self.at[0] + p[0], self.at[1] + p[1]],
                    0.6,
                    0.6,
                ));
            }
        }
        list
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Door {
    Usual,
    Wide(f64),
    Open,
    None,
}
impl Door {
    fn parse(w: &mut Words<'_>) -> Result<Self> {
        Ok(match w.pop("door") {
            None => Self::Usual,
            Some("none") => Self::None,
            Some("open") => Self::Open,
            Some(s) => {
                let v = w
                    .unit
                    .len(s)
                    .ok()
                    .filter(|v| (0.9..=40.).contains(v))
                    .ok_or_else(|| {
                        error("use door=none, open or a width of at least 0.9 m")
                            .detail("option", "door")
                    })?;
                Self::Wide(v)
            }
        })
    }
}
struct Link {
    pair: [usize; 2],
    door: Door,
    shift: Option<f64>,
    line: usize,
}
#[derive(Clone, Copy)]
struct Hall<'a> {
    style: &'static Style,
    own: Look<'a>,
    set: Setup<'a>,
    /// The script itself asks for a vault.
    vaulted: bool,
}

#[derive(Clone, Copy)]
pub(super) struct Stairs {
    pub lower: usize,
    pub upper: usize,
    pub line: usize,
    /// Lower corner and quarter turns. X runs across, Y ascends.
    pub at: [f64; 2],
    pub quarter: usize,
    pub width: f64,
    pub steps: usize,
    pub tread: f64,
    pub rise: f64,
    /// Two flights with a landing instead of one.
    pub turns: bool,
    /// Opening in the floor above, in the frame of the stairs.
    pub well: Rect,
    /// Which edges of the opening need a rail: -X, +X, start.
    pub rails: [bool; 3],
}
impl Stairs {
    pub fn place(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        let [a, b] = turned([x, y], self.quarter);
        [self.at[0] + a, self.at[1] + b]
    }
    pub fn rect(&self, r: Rect) -> Rect {
        let [a, b, c, d] = r.0;
        let ([p, q], [r, s]) = (self.place([a, c]), self.place([b, d]));
        Rect([p.min(r), p.max(r), q.min(s), q.max(s)])
    }
    pub fn run(&self) -> f64 {
        let n = if self.turns {
            self.steps / 2
        } else {
            self.steps
        };
        n as f64 * self.tread
    }
    /// Width and length on the floor.
    pub fn footprint(&self) -> [f64; 2] {
        if self.turns {
            [2. * self.width + GAP, self.run() + self.width]
        } else {
            [self.width, self.run()]
        }
    }
    fn floor(&self) -> Rect {
        let [w, long] = self.footprint();
        self.rect(Rect([0., w, 0., long]))
    }
    /// Where people step on below and off above.
    fn ends(&self) -> [[f64; 2]; 2] {
        let w = self.width;
        let top = if self.turns {
            [1.5 * w + GAP, -0.55]
        } else {
            [0.5 * w, self.run() + 0.55]
        };
        [[0.5 * w, -0.55], top].map(|p| self.place(p))
    }
}
/// The larger of two rooms with stairs between them, seen by people who come
/// in.
struct Outlook {
    room: Rect,
    /// The stairs lead down from it and leave a hole with rails.
    down: bool,
    /// From the door to the wall across, and the side of that door.
    line: Option<(Rect, usize)>,
    /// The half of the room across the first doorway, where a throne stands.
    court: Option<(Rect, usize)>,
    /// What a metre in that half costs. Without a throne it only decides
    /// between places that are equally good.
    grace: f64,
}
impl Outlook {
    /// Less is better: metres of the stairs in the line from the door and
    /// before the throne, their breadth from there, and how far they stand
    /// from the nearest wall.
    fn cost(&self, s: &Stairs) -> f64 {
        let body = if self.down { s.rect(s.well) } else { s.floor() };
        let breadth = |r: Rect, side: usize| {
            let [a, b] = r.side(side).1;
            (b - a).max(0.)
        };
        let meets = |l: Option<(Rect, usize)>| {
            l.map_or(0., |(l, side)| {
                let shared = l.meet(body);
                if shared.hits(body) {
                    breadth(shared, side)
                } else {
                    0.
                }
            })
        };
        let broad = self.line.map_or(0., |l| breadth(body, l.1));
        let ([a, b, c, d], [e, f, g, h]) = (self.room.0, body.0);
        let wall = (e - a).min(b - f).min(g - c).min(d - h);
        3. * meets(self.line) + self.grace * meets(self.court) + 0.5 * broad + wall
    }
}
/// Between two flights.
pub(super) const GAP: f64 = 0.16;
fn turned([x, y]: [f64; 2], quarter: usize) -> [f64; 2] {
    match quarter {
        0 => [x, y],
        1 => [-y, x],
        2 => [-x, -y],
        _ => [y, -x],
    }
}

pub(super) struct Plan<'a> {
    pub rooms: Vec<Room<'a>>,
    pub stairs: Vec<Stairs>,
    pub spirals: Vec<Spiral>,
    /// Room and side of the way in.
    pub entrance: Option<(usize, Opening)>,
    links: Vec<[usize; 2]>,
}

fn unknown(name: &str) -> Diagnostic {
    error(format!(
        "unknown room {name}, name a room from the lines above"
    ))
}
/// The shape of a doorway below a ceiling.
fn outline(arch: &str, width: f64, open: bool, height: f64) -> Hole {
    let least = 2.2_f64.min(0.92 * height);
    let top = if open {
        (0.86 * height).max(least)
    } else {
        (1.65 * width).clamp(2.35, 4.5).min(0.8 * height).max(least)
    };
    // A wide opening below a low ceiling needs a beam.
    let flat = arch == "flat" || width > 0.7 * top || top < 2.3;
    let arch = if flat { "flat" } else { arch };
    Hole::new(arch, 0., width, 0., top).passable()
}

impl<'a> Plan<'a> {
    /// Read the lines of the block, already without comments.
    pub fn parse(
        head: &mut Words<'a>,
        lines: &[(usize, &'a str)],
        styles: &'a Styles,
    ) -> Result<Self> {
        let usual = head.pop("style").unwrap_or("stone");
        styles_named(usual, styles)?;
        let common = ["windows", "arch", "roof", "glass", "columns"].map(|k| (k, head.pop(k)));
        let unit = head.unit;
        let hall = |w: &mut Words<'a>| -> Result<Hall<'a>> {
            for (k, v) in common {
                if let Some(v) = v {
                    w.usual(k, v);
                }
            }
            let vaulted = w.has_key("roof");
            let name = w.pop("style").unwrap_or(usual);
            Hall::named(name, w, styles, vaulted)
        };
        let mut plan = Self {
            rooms: vec![],
            stairs: vec![],
            spirals: vec![],
            entrance: None,
            links: vec![],
        };
        let mut links: Vec<Link> = vec![];
        let mut passages = vec![];
        let mut entrance = None;
        for &(line, raw) in lines {
            let mut read = || -> Result<()> {
                let (cmd, tail) = super::super::head(raw);
                let mut w = Words::parse(tail, unit)?;
                match cmd {
                    "room" | "tower" => {
                        let name = w.name()?;
                        if name == "entrance" {
                            return Err(error("a room cannot be called entrance"));
                        }
                        if name.len() > 24 {
                            return Err(error("use a room name of at most 24 characters"));
                        }
                        if plan.find(name).is_some() {
                            return Err(error(format!("duplicate room {name}")));
                        }
                        let size = if cmd == "tower" {
                            let size = w.next("a width and the height of a floor")?;
                            let [x, z] = unit.list(size)?;
                            [x, x, z]
                        } else {
                            w.point()?.to_array()
                        };
                        let own_roof = w.has_key("roof");
                        let mut hall = hall(&mut w)?;
                        let along = option(&mut w, "along", &["y", "x"], "y")?;
                        let round = Round::parse(&mut w, cmd == "tower", size, hall.style.name)?;
                        let gate = Gate::parse(&mut w)?;
                        if gate.is_some() && (round.is_some() || along == "x") {
                            return Err(error("gate= is for a room without sides= and along=")
                                .detail("option", "gate"));
                        }
                        let floors = match cmd {
                            "tower" => w.whole("floors", 3, 12)?.max(1),
                            _ => 1,
                        };
                        if let Some(r) = &round {
                            hall.set.columns = Some(0);
                            if !own_roof {
                                hall.set.roof = r.ceiling(hall.set.roof);
                            }
                        }
                        let lamps = w.pop("lamps").map(|s| match s {
                            "0" => Ok(0),
                            _ => count(s, 4),
                        });
                        let lamps = lamps.transpose().map_err(|e| e.detail("option", "lamps"))?;
                        let turn = along == "x" && round.is_none();
                        if gate.is_some() {
                            hall.set.columns = Some(0);
                            hall.set.roof = "open";
                        }
                        let mut room = if gate.is_some() {
                            plan.gate(name, line, hall, size)?
                        } else {
                            plan.room(name, line, hall, size, turn)?
                        };
                        room.gate = gate;
                        if round.is_some() {
                            // Steps and edges need some depth.
                            room.thick = room.thick.max(0.5);
                        }
                        room.round = round;
                        room.lamps = lamps.or(gate.map(|_| 0));
                        room.furnish = w.pop("furnish");

                        let mut anchor = None;
                        for (k, s) in [
                            ("right", 1),
                            ("left", 3),
                            ("front", 0),
                            ("behind", 2),
                            ("above", 4),
                            ("under", 5),
                        ] {
                            if let Some(v) = w.pop(k) {
                                if anchor.is_some() {
                                    return Err(error(
                                        "use only one of right, left, front, behind, above and under. link A B opens a door to a second room",
                                    ));
                                }
                                anchor = Some((s, v));
                            }
                        }
                        let door = Door::parse(&mut w)?;
                        let shift = w.pop("shift");
                        let gap = w.limited_len("gap", 0., 0., 200.)?;
                        w.finish()?;
                        let Some((side, name)) = anchor else {
                            if !plan.rooms.is_empty() {
                                return Err(error(format!(
                                    "place {} beside another room, for example right={}",
                                    room.name, plan.rooms[0].name
                                )));
                            }
                            links.extend(plan.storeys(room, floors)?);
                            return Ok(());
                        };
                        let i = plan.find(name).ok_or_else(|| unknown(name))?;
                        plan.attach(&mut room, i, side, shift, gap, unit)?;
                        let j = plan.rooms.len();
                        let floors = plan.storeys(room, floors)?;
                        if gap > 0. && side < 4 && door != Door::None {
                            passages.push(([i, j], None, door, line));
                        } else if door != Door::None {
                            links.push(Link {
                                pair: [i, j],
                                door,
                                shift: None,
                                line,
                            });
                        }
                        links.extend(floors);
                    }
                    "link" | "corridor" => {
                        let mut pair = [0; 2];
                        for p in &mut pair {
                            let name = w.next("two rooms")?;
                            *p = plan.find(name).ok_or_else(|| unknown(name))?;
                        }
                        if pair[0] == pair[1] {
                            return Err(error("name two different rooms"));
                        }
                        let door = Door::parse(&mut w)?;
                        if door == Door::None {
                            return Err(error(format!("leave out this line for no {cmd}")));
                        }
                        if cmd == "link" {
                            let shift = w.pop("shift").map(|s| unit.len(s)).transpose()?;
                            links.push(Link {
                                pair,
                                door,
                                shift,
                                line,
                            });
                        } else {
                            let width = w.limited_len("width", CORRIDOR, 2., 20.)?;
                            let low = pair.map(|i| plan.rooms[i].size[2]);
                            let low = low[0].min(low[1]);
                            let height =
                                w.limited_len("height", (1.05 * width).max(3.).min(low), 2.4, low)?;
                            let own = w.pop("style");
                            // What the line itself says counts in any style.
                            let words = common.map(|(k, _)| (k, w.pop(k)));
                            for (k, v) in words {
                                if let Some(v) = v {
                                    w.usual(k, v);
                                }
                            }
                            let mut hall = hall(&mut w)?;
                            let plain = |name| {
                                let mut w = Words::default();
                                for (k, v) in words {
                                    if let Some(v) = v {
                                        w.usual(k, v);
                                    }
                                }
                                Hall::named(name, &mut w, styles, hall.vaulted)
                            };
                            // Both rooms in one style give it to their corridor.
                            let [a, b] = pair.map(|i| plan.rooms[i].look());
                            if let Some(s) = own.or(Some(a).filter(|a| *a == b)) {
                                hall = plain(s)?;
                            }
                            passages.push((pair, Some((hall, width, height)), door, line));
                        }
                        w.finish()?;
                    }
                    "entrance" => {
                        if entrance.is_some() {
                            return Err(error("use one entrance line"));
                        }
                        let name = w.next("a room or none")?;
                        if name == "none" {
                            entrance = Some(None);
                            return w.finish();
                        }
                        let i = plan.find(name).ok_or_else(|| unknown(name))?;
                        let side = if w.has() {
                            let s = w.next("a side")?;
                            Some(SIDES.iter().position(|k| *k == s).ok_or_else(|| {
                                error("use the side front, right, behind or left")
                            })?)
                        } else {
                            None
                        };
                        let door = Door::parse(&mut w)?;
                        let shift = w.pop("shift").map(|s| unit.len(s)).transpose()?;
                        entrance = Some(Some((i, side, door, shift, line)));
                        w.finish()?;
                    }
                    _ => {
                        return Err(error(format!(
                            "unknown line {cmd:.24} in a building, use room, tower, link, corridor or entrance"
                        )));
                    }
                }
                Ok(())
            };
            read().map_err(|e| at_line(e, line))?;
        }
        if plan.rooms.is_empty() {
            return Err(error("a building needs a line room NAME W,D,H"));
        }
        plan.stack()?;
        plan.apart()?;
        // Straight passages first, corridors then find a way around them.
        passages.sort_by_key(|p| p.1.is_some());
        for (pair, hall, door, line) in passages {
            plan.passage(pair, hall, door, line)
                .map_err(|e| at_line(e, line))?;
        }
        let (flat, steep): (Vec<_>, Vec<_>) = links.into_iter().partition(|l| {
            let [a, b] = l.pair.map(|i| &plan.rooms[i]);
            !a.outer().hits(b.outer())
        });
        for l in flat {
            plan.join(&l).map_err(|e| at_line(e, l.line))?;
        }
        match entrance {
            Some(None) => {}
            Some(Some((i, side, door, shift, line))) => plan
                .enter(i, side, door, shift)
                .map_err(|e| at_line(e, line))?,
            None => plan.enter_somewhere()?,
        }
        // A better place for some stairs may leave none for the next ones.
        let (rooms, doors) = (plan.rooms.clone(), plan.links.len());
        if steep.iter().any(|l| plan.climb(l, true).is_err()) {
            plan.rooms = rooms;
            plan.links.truncate(doors);
            plan.stairs.clear();
            plan.spirals.clear();
            for l in steep {
                plan.climb(&l, false).map_err(|e| at_line(e, l.line))?;
            }
        }
        plan.reach()?;
        Ok(plan)
    }
    /// A room and the floors of its tower above it, with stairs between them.
    fn storeys(&mut self, room: Room<'a>, floors: usize) -> Result<Vec<Link>> {
        let line = room.line;
        let deck = room.round.as_ref().is_some_and(Round::walked);
        let first = self.rooms.len();
        for k in 0..floors + usize::from(deck && floors > 0) {
            let mut r = room.clone();
            r.at[2] += k as f64 * (room.size[2] + STOREY);
            if k > 0 {
                r.name = if k == floors {
                    format!("{}_top", room.name)
                } else {
                    format!("{}_{}", room.name, k + 1)
                };
                if self.find(&r.name).is_some() {
                    return Err(error(format!("duplicate room {}", r.name)));
                }
            }
            if k + 1 < floors || deck {
                r.roofed = false;
                r.set.roof = "beams";
            }
            if k == floors {
                r.crowned();
            }
            self.rooms.push(r);
        }
        let pairs = (first + 1..self.rooms.len()).map(|i| Link {
            pair: [i - 1, i],
            door: Door::Usual,
            shift: None,
            line,
        });
        Ok(pairs.collect())
    }
    fn find(&self, name: &str) -> Option<usize> {
        self.rooms.iter().position(|r| r.name == name)
    }
    fn room(
        &self,
        name: &str,
        line: usize,
        hall: Hall<'a>,
        [x, y, h]: [f64; 3],
        turn: bool,
    ) -> Result<Room<'a>> {
        let size = if turn { [y, x, h] } else { [x, y, h] };
        super::super::spaces::within(size.into(), [3., 3., 2.4], [200., 600., 100.])?;
        Ok(Self::shell(name, line, hall, size, turn))
    }
    /// A room with `gate=`, as wide as its stairs.
    fn gate(
        &self,
        name: &str,
        line: usize,
        hall: Hall<'a>,
        [x, y, h]: [f64; 3],
    ) -> Result<Room<'a>> {
        if (x - gate::WIDE).abs() > 1e-6 || !(3.5..=30.).contains(&y) || !(2.2..=6.).contains(&h) {
            return Err(error(format!(
                "a room with gate= is {} m wide, 3.5 to 30 m deep and 2.2 to 6 m high",
                gate::WIDE
            ))
            .detail("option", "gate"));
        }
        let mut room = Self::shell(name, line, hall, [x, y, h], false);
        room.thick = gate::THICK;
        Ok(room)
    }
    fn shell(name: &str, line: usize, hall: Hall<'a>, size: [f64; 3], turn: bool) -> Room<'a> {
        let [share, lo, hi] = hall.set.fit.2;
        let mut hall = hall;
        // The side walls below a vault must have room for a door.
        let [w, _, h] = size;
        if !hall.vaulted && hall.set.roof == "vault" && h - vault_rise("vault", w, h) < 2.6 {
            hall.set.roof = "beams";
        }
        Room {
            name: name.to_owned(),
            line,
            style: hall.style,
            own: hall.own,
            set: hall.set,
            size,
            turn,
            at: [0.; 3],
            thick: (share * size[0]).clamp(lo, hi),
            caps: [true; 2],
            passage: false,
            lamps: None,
            furnish: None,
            openings: vec![],
            up: vec![],
            down: vec![],
            free: vec![],
            bare: vec![],
            feet: vec![],
            covered: false,
            raised: false,
            roofed: hall.vaulted,
            // A building of twenty rooms shares the boxes of a scene.
            boxes: 240,
            round: None,
            gate: None,
        }
    }

    /// Put a room beside, above or below one that has its place.
    fn attach(
        &self,
        room: &mut Room<'a>,
        i: usize,
        side: usize,
        shift: Option<&str>,
        gap: f64,
        unit: Unit,
    ) -> Result<()> {
        let anchor = &self.rooms[i];
        let (o, own) = (anchor.outer(), room.outer());
        room.at = anchor.at;
        let gate = anchor.gate.is_some() || room.gate.is_some();
        if gate && side < 4 {
            return Err(error("a room with gate= only has a room under it"));
        }
        let gap_below = if gate { STOREY + gate::EARTH } else { STOREY };
        if side > 3 {
            if gap > 0. {
                return Err(error("gap= is for rooms on one floor").detail("option", "gap"));
            }
            let [x, y] = match shift {
                None => [0., 0.],
                Some(s) if s.contains(',') => unit.list(s)?,
                Some(s) => [unit.len(s)?, 0.],
            };
            room.at[0] += x;
            room.at[1] += y;
            room.at[2] += if side == 4 {
                anchor.size[2] + gap_below
            } else {
                -room.size[2] - gap_below
            };
            return Ok(());
        }
        let axis = side % 2;
        // Across the shared wall, then along it.
        let (wall, range) = o.side(side);
        let (back, _) = own.side((side + 2) % 4);
        let along = 1 - axis;
        let (out, place) = if axis == 1 { (0, 1) } else { (1, 0) };
        debug_assert_eq!(out, along);
        room.at[out] = wall + away(side) * gap - back;
        let [low, high] = own.side(side).1;
        room.at[place] = match shift {
            None => anchor.at[place],
            // The outer walls end in one line.
            Some(s) if SIDES.contains(&s) => {
                let s = SIDES.iter().position(|k| *k == s).unwrap_or(0);
                if s % 2 == axis {
                    let names = if axis == 1 {
                        "front or behind"
                    } else {
                        "left or right"
                    };
                    return Err(error(format!("use shift={names} or a length here"))
                        .detail("option", "shift"));
                }
                if away(s) < 0. {
                    range[0] - low
                } else {
                    range[1] - high
                }
            }
            Some(s) => anchor.at[place] + unit.len(s).map_err(|e| e.detail("option", "shift"))?,
        };
        Ok(())
    }

    /// Rooms below others get a flat ceiling.
    fn stack(&mut self) -> Result<()> {
        for i in 0..self.rooms.len() {
            for j in 0..self.rooms.len() {
                let (a, b) = (&self.rooms[i], &self.rooms[j]);
                let space = b.at[2] - a.at[2] - a.size[2];
                if i == j || !a.outer().hits(b.outer()) || !(0. ..2.).contains(&space) {
                    continue;
                }
                if a.roofed && !matches!(a.set.roof, "beams" | "flat") {
                    let why = format!(
                        "{} lies under {}, use roof=beams or roof=flat",
                        a.name, b.name
                    );
                    return Err(at_line(error(why).detail("option", "roof"), a.line));
                }
                self.rooms[i].covered = true;
                self.rooms[j].raised = true;
            }
        }
        for r in self.rooms.iter_mut().filter(|r| r.covered) {
            r.set.roof = "open";
        }
        Ok(())
    }
    fn clash(&self, i: usize, r: &Room<'_>) -> bool {
        let o = &self.rooms[i];
        let ([a, b], [c, d]) = (o.levels(), r.levels());
        o.outer().hits(r.outer()) && b.min(d) - a.max(c) > 1e-3
    }
    fn apart(&self) -> Result<()> {
        for (j, b) in self.rooms.iter().enumerate() {
            for (i, a) in self.rooms[..j].iter().enumerate() {
                if self.clash(i, b) {
                    let ([p, q, r, s], [lo, hi]) = (a.outer().meet(b.outer()).0, a.levels());
                    let high = hi.min(b.levels()[1]) - lo.max(b.levels()[0]);
                    let why = format!(
                        "{} and {} overlap by {} m (width, depth and height with their walls). Use shift=, gap= or another side",
                        a.name,
                        b.name,
                        show([q - p, s - r, high].map(|v| (v * 100.).round() / 100.))
                    );
                    return Err(at_line(error(why), b.line)
                        .detail("rooms", serde_json::json!([a.name, b.name])));
                }
            }
        }
        Ok(())
    }

    /// The side of `a` at which `b` stands, and the wall both share inside.
    fn touching(&self, [a, b]: [usize; 2]) -> Option<(usize, [f64; 2])> {
        let [a, b] = [a, b].map(|i| &self.rooms[i]);
        (0..4).find_map(|s| {
            let (p, _) = a.outer().side(s);
            let (q, _) = b.outer().side((s + 2) % 4);
            let ([c, d], [e, f]) = (a.reach(s), b.reach(s));
            let range = [c.max(e), d.min(f)];
            ((p - q).abs() < 1e-3 && range[1] - range[0] > 0.).then_some((s, range))
        })
    }
    /// The best middle for a doorway: near `mid`, inside one bay of every wall
    /// and away from other doorways.
    fn choose(&self, walls: &[(usize, usize)], range: [f64; 2], mid: f64, width: f64) -> f64 {
        let half = 0.5 * width;
        let [lo, hi] = [range[0] + half + 0.12, range[1] - half - 0.12];
        if lo >= hi {
            return 0.5 * (range[0] + range[1]);
        }
        let mid = mid.clamp(lo, hi);
        let cost = |x: f64| {
            let mut sum = 0.15 * (x - mid).abs();
            for &(i, side) in walls {
                let r = &self.rooms[i];
                for o in r.openings.iter().filter(|o| o.side == side) {
                    let space = (x - o.at).abs() - half - o.hole.half;
                    sum += (30. * (1.2 - space)).max(0.);
                }
                if r.local(side) % 2 == 1 && r.round.is_none() {
                    let [_, bays] = r.style.grid(r.size, &r.set);
                    let bay = r.size[1] / bays as f64;
                    let axis = usize::from(!r.turn);
                    for k in 1..bays {
                        let line = r.at[axis] - 0.5 * r.size[1] + k as f64 * bay;
                        sum += (half + 0.3 - (x - line).abs()).max(0.);
                    }
                }
            }
            sum
        };
        let n = ((hi - lo) / 0.1).ceil().clamp(1., 2000.) as usize;
        let mut best = (cost(mid), mid);
        for i in 0..=n {
            let x = lo + (hi - lo) * i as f64 / n as f64;
            let c = cost(x);
            if c < best.0 - 1e-9 {
                best = (c, x);
            }
        }
        neat(best.1)
    }
    fn width(door: Door, room: f64) -> f64 {
        match door {
            Door::Wide(w) => w,
            Door::Open => (room - 0.5).max(1.),
            // Larger rooms get larger doors.
            _ => (0.2 * room).clamp(DOOR, 2.4).min(room - 0.4).max(1.),
        }
    }
    /// Open a door in the wall between two rooms that touch.
    fn join(&mut self, l: &Link) -> Result<()> {
        let [a, b] = l.pair.map(|i| self.rooms[i].name.clone());
        if (self.rooms[l.pair[0]].at[2] - self.rooms[l.pair[1]].at[2]).abs() > 1e-6 {
            return Err(error(format!(
                "{a} and {b} have floors at different heights"
            )));
        }
        let Some((side, range)) = self.touching(l.pair) else {
            return Err(error(format!(
                "{a} and {b} do not touch, use a smaller shift= or, with door=none, corridor {a} {b}"
            )));
        };
        if self
            .links
            .iter()
            .any(|p| *p == l.pair || [p[1], p[0]] == l.pair)
            && l.shift.is_none()
        {
            return Err(error(format!(
                "{a} and {b} have a door already, give a second one shift="
            )));
        }
        let room = range[1] - range[0];
        let width = Self::width(l.door, room);
        if width + 0.24 > room {
            return Err(error(format!(
                "{a} and {b} share only {} m of wall inside, a door of {} m needs {} m. Change shift= or door=",
                (room * 100.).round() / 100.,
                neat(width),
                neat(width + 0.24)
            )));
        }
        let [p, q] = l.pair;
        let mid = 0.5 * (range[0] + range[1]);
        let walls = [(p, side), (q, (side + 2) % 4)];
        let at = match l.shift {
            Some(s) => mid + s,
            None if l.door == Door::Open => mid,
            None => self.choose(&walls, range, mid, width),
        };
        self.pierce(
            &walls,
            range,
            at,
            width,
            l.door == Door::Open,
            f64::INFINITY,
        )?;
        self.links.push(l.pair);
        Ok(())
    }
    /// The same opening in all given walls.
    fn pierce(
        &mut self,
        walls: &[(usize, usize)],
        range: [f64; 2],
        at: f64,
        width: f64,
        open: bool,
        low: f64,
    ) -> Result<()> {
        if at - 0.5 * width < range[0] + 0.1 || at + 0.5 * width > range[1] - 0.1 {
            return Err(error("this shift= moves the door beyond the shared wall")
                .detail("option", "shift"));
        }
        let height = walls
            .iter()
            .map(|&(i, side)| {
                let r = &self.rooms[i];
                // Side walls of a vault are lower than the room.
                if r.local(side) % 2 == 1 || r.round.is_some() {
                    r.size[2] - vault_rise(r.set.roof, r.size[0], r.size[2])
                } else {
                    r.size[2]
                }
            })
            .fold(low, f64::min);
        if height < 2.15 {
            return Err(error(format!(
                "a side wall of {} is only {} m high below its vault, use roof=beams or more height",
                self.rooms[walls[0].0].name,
                (height * 100.).round() / 100.
            )));
        }
        let hole = outline(self.rooms[walls[0].0].set.arch, width, open, height);
        for &(i, side) in walls {
            for o in self.rooms[i].openings.iter().filter(|o| o.side == side) {
                if (o.at - at).abs() < 0.5 * width + o.hole.half + 0.3 {
                    return Err(error(format!(
                        "two doors of {} meet in one wall, use shift= to move one",
                        self.rooms[i].name
                    )));
                }
            }
            self.rooms[i].openings.push(Opening {
                side,
                at,
                hole,
                outside: walls.len() == 1,
                own: false,
                open,
            });
        }
        Ok(())
    }

    /// Rooms that stand at a wall, nearer than `deep`: their ranges along it.
    pub fn neighbours(&self, i: usize, side: usize, deep: f64) -> Vec<(usize, [f64; 2])> {
        let r = &self.rooms[i];
        let (wall, _) = r.outer().side(side);
        let zone = ahead(side, wall, deep, r.face(r.outer(), side));
        let [a, b] = r.levels();
        self.rooms
            .iter()
            .enumerate()
            .filter(|(j, o)| {
                let [c, d] = o.levels();
                *j != i && o.outer().hits(zone) && b.min(d) - a.max(c) > STOREY
            })
            .map(|(j, o)| (j, o.face(o.outer(), side)))
            .collect()
    }
    /// Free ground before a part of a wall, at most `most`.
    pub fn open_ground(&self, i: usize, side: usize, range: [f64; 2], most: f64) -> f64 {
        let r = &self.rooms[i];
        let (wall, _) = r.outer().side(side);
        let zone = ahead(side, wall, most, range);
        let [a, b] = r.levels();
        let rooms = self.rooms.iter().enumerate().filter(|(j, o)| {
            let [c, d] = o.levels();
            *j != i && o.outer().hits(zone) && b.min(d) - a.max(c) > STOREY
        });
        rooms
            .map(|(_, o)| away(side) * (o.outer().side((side + 2) % 4).0 - wall))
            .fold(most, f64::min)
            .max(0.)
    }
    /// The largest room without another one above it.
    pub fn main(&self) -> Option<usize> {
        let area = |i: usize| self.rooms[i].size[0] * self.rooms[i].size[1];
        let list = (0..self.rooms.len()).filter(|i| {
            let r = &self.rooms[*i];
            !r.covered && !r.passage
        });
        list.reduce(|a, b| if area(b) > area(a) + 1e-6 { b } else { a })
    }
    fn enter(
        &mut self,
        i: usize,
        side: Option<usize>,
        door: Door,
        shift: Option<f64>,
    ) -> Result<()> {
        let name = self.rooms[i].name.clone();
        if let Some(gate) = self.rooms[i].gate {
            if side.is_some_and(|s| s != 0) {
                return Err(error(format!(
                    "{name} opens to the front, use yaw= to turn it"
                )));
            }
            let o = Opening {
                side: 0,
                at: self.rooms[i].at[0],
                hole: gate.hole(0.),
                outside: true,
                own: true,
                open: true,
            };
            self.rooms[i].openings.push(o);
            self.entrance = Some((i, o));
            return Ok(());
        }
        let sides = side.map_or(vec![0, 1, 3, 2], |s| vec![s]);
        // A place right before the wall of another room, where no way fits,
        // comes later, a narrow one beside it last.
        let tries = [(1.8_f64, 5.2), (1.8, 1.6), (1.4, 1.6)].into_iter();
        for ((least, reach), s) in tries.flat_map(|w| sides.iter().map(move |s| (w, *s))) {
            let r = &self.rooms[i];
            let range = r.reach(s);
            let mid = 0.5 * (range[0] + range[1]);
            // A small tower has narrow walls.
            let least = match r.round {
                Some(_) => least.min(range[1] - range[0]),
                None => least,
            };
            let near: Vec<_> = self
                .neighbours(i, s, reach)
                .into_iter()
                .map(|n| n.1)
                .collect();
            // A door of the style in the middle of a free end wall.
            let third = 0.22 * (range[1] - range[0]) + 0.6;
            let clear = |p: [f64; 2]| near.iter().all(|n| n[1] <= p[0] || p[1] <= n[0]);
            if door == Door::Usual
                && shift.is_none()
                && r.round.is_none()
                && r.local(s) % 2 == 0
                && r.caps[r.local(s) / 2]
                && !r.openings.iter().any(|o| o.side == s)
                && clear([mid - third, mid + third])
            {
                let o = Opening {
                    side: s,
                    at: mid,
                    hole: Hole::new("flat", 0., 2. * third - 1.2, 0., 2.2),
                    outside: true,
                    own: true,
                    open: false,
                };
                self.rooms[i].openings.push(o);
                self.entrance = Some((i, o));
                return Ok(());
            }
            // Otherwise the widest free part of the wall.
            let mut cuts = vec![range[0]];
            for n in &near {
                cuts.extend(n.map(|v| v.clamp(range[0], range[1])));
            }
            cuts.push(range[1]);
            cuts.sort_by(f64::total_cmp);
            let free = cuts
                .windows(2)
                .map(|p| [p[0], p[1]])
                .filter(|p| clear(*p))
                .max_by(|a, b| (a[1] - a[0]).total_cmp(&(b[1] - b[0])));
            let Some(free) = free.filter(|p| p[1] - p[0] >= least) else {
                continue;
            };
            let width = Self::width(door, free[1] - free[0]);
            let walls = [(i, s)];
            let at = match shift {
                Some(v) => mid + v,
                None => self.choose(&walls, free, mid, width),
            };
            self.pierce(&walls, free, at, width, door == Door::Open, f64::INFINITY)?;
            let o = *self.rooms[i].openings.last().expect("opening");
            self.entrance = Some((i, o));
            return Ok(());
        }
        Err(error(match side {
            Some(s) => format!(
                "the {} wall of {name} has no free place for an entrance",
                SIDES[s]
            ),
            None => format!("{name} has no free outer wall for an entrance"),
        }))
    }
    fn enter_somewhere(&mut self) -> Result<()> {
        let floor = self.rooms[0].at[2];
        let n = self.rooms.len();
        for i in 0..n {
            let r = &self.rooms[i];
            if (i == 0 || !r.passage && r.at[2] == floor)
                && self.enter(i, None, Door::Usual, None).is_ok()
            {
                return Ok(());
            }
        }
        Err(error(
            "no room has a free outer wall for an entrance, name one with entrance ROOM SIDE or use entrance none",
        ))
    }

    /// A passage between two rooms that do not touch.
    fn passage(
        &mut self,
        pair: [usize; 2],
        hall: Option<(Hall<'a>, f64, f64)>,
        door: Door,
        line: usize,
    ) -> Result<()> {
        let [a, b] = pair.map(|i| &self.rooms[i]);
        let [na, nb] = [a.name.clone(), b.name.clone()];
        if (a.at[2] - b.at[2]).abs() > 1e-6 {
            return Err(error(format!(
                "{na} and {nb} have floors at different heights, use above= or under= for stairs"
            )));
        }
        if self.touching(pair).is_some() {
            return Err(error(format!("{na} and {nb} touch, use link {na} {nb}")));
        }
        let straight = hall.is_none();
        let low = a.size[2].min(b.size[2]);
        let (mut hall, mut width, height) = hall.unwrap_or((
            Hall {
                style: a.style,
                own: a.own,
                set: a.set,
                vaulted: false,
            },
            CORRIDOR,
            3_f64.min(low).max(2.4),
        ));
        let z = a.at[2];
        hall.set.columns = Some(0);
        if matches!(hall.set.roof, "pitched" | "open") {
            hall.set.roof = "beams";
        }
        // A gap leaves only the wall that both rooms share.
        if straight {
            let shared = (0..4).filter_map(|s| {
                let (p, _) = a.outer().side(s);
                let (q, _) = b.outer().side((s + 2) % 4);
                let ([c, d], [e, f]) = (a.reach(s), b.reach(s));
                (away(s) * (q - p) > 0.).then_some(d.min(f) - c.max(e))
            });
            let shared = shared.fold(0., f64::max);
            if let Door::Wide(w) = door {
                width = width.max(w + 0.4);
            }
            width = width.min(shared).max(2.);
        }
        // A door as wide as the passage needs all of it before the wall.
        let need = if door == Door::Usual { DOOR } else { width };
        let mut best: Option<(f64, Legs<'a>, Ends)> = None;
        let mut barrier = None;
        for sa in 0..4 {
            for sb in 0..4 {
                for bend in 0..11 {
                    if straight && ((2..5).contains(&bend) || (sa + 2) % 4 != sb) {
                        continue;
                    }
                    let Some((legs, at)) =
                        self.route(pair, [sa, sb], bend, (hall, width, height, need), line)
                    else {
                        continue;
                    };
                    let long: f64 = legs.iter().map(|r| r.size[1]).sum();
                    let cost = long + 3. * legs.len() as f64;
                    if best.as_ref().is_some_and(|b| b.0 <= cost + 1e-9) {
                        continue;
                    }
                    let hit = legs
                        .iter()
                        .find_map(|r| (0..self.rooms.len()).find(|i| self.clash(*i, r)));
                    if hit.is_some() {
                        barrier = barrier.or(hit);
                    } else if legs.iter().all(|r| r.size[1] >= 1.) {
                        best = Some((cost, legs, at));
                    }
                }
            }
        }
        let Some((_, mut legs, at)) = best else {
            let what = barrier.map(|i| self.rooms[i].name.as_str());
            return Err(error(if let (true, Some(other)) = (straight, what) {
                format!(
                    "{other} stands in the way between {na} and {nb}, move one with shift= or use door=none and corridor {na} {nb}"
                )
            } else if straight {
                format!(
                    "no straight way between {na} and {nb}, they need {} m of facing walls and gap=1 or more",
                    neat(width)
                )
            } else {
                format!(
                    "no free way for a corridor of {} m between {na} and {nb}, leave more space between the rooms or use width=",
                    neat(width)
                )
            }));
        };
        let first = self.rooms.len();
        for (k, r) in legs.iter_mut().enumerate() {
            r.at[2] = z;
            r.name = format!(
                "{na}-{nb}{}",
                if k == 0 {
                    String::new()
                } else {
                    (k + 1).to_string()
                }
            );
        }
        let n = legs.len();
        self.rooms.extend(legs);
        // Doors into the two rooms. The passage itself is open there.
        for (i, (side, at)) in pair.into_iter().zip(at) {
            let r = &self.rooms[i];
            let leg = if i == pair[0] { first } else { first + n - 1 };
            let range = r.reach(side);
            let other = self.rooms[leg].reach(side);
            let range = [range[0].max(other[0]), range[1].min(other[1])];
            let wide = Self::width(door, range[1] - range[0]);
            let most = 2. * (at - range[0]).min(range[1] - at) - 0.2;
            if wide > most + 1e-6 {
                return Err(error(format!(
                    "a door of {} m does not fit between {} and its passage, there is room for {} m",
                    neat(wide),
                    self.rooms[i].name,
                    (most * 100.).floor() / 100.
                ))
                .detail("option", "door"));
            }
            let low = self.rooms[leg].size[2];
            self.pierce(&[(i, side)], range, at, wide, door == Door::Open, low)?;
            if let Some(o) = self.rooms[i].openings.last_mut() {
                o.outside = false;
            }
            self.links.push([i, leg]);
        }
        // Corners: the next leg starts at the side wall of the last one.
        for k in 1..n {
            let [p, q] = [first + k - 1, first + k];
            // Which of the two is open at its end?
            let Some((side, range)) = self.touching([p, q]) else {
                return Err(error("the corridor has a gap at its corner"));
            };
            let mid = 0.5 * (range[0] + range[1]);
            let wide = range[1] - range[0] - 0.4;
            for (i, s) in [(p, side), (q, (side + 2) % 4)] {
                if self.rooms[i].local(s) % 2 == 1 {
                    self.pierce(&[(i, s)], range, mid, wide, true, f64::INFINITY)?;
                    if let Some(o) = self.rooms[i].openings.last_mut() {
                        o.outside = false;
                    }
                }
            }
            self.links.push([p, q]);
        }
        Ok(())
    }
    /// The legs of a corridor from side `sa` of one room to side `sb` of the
    /// other, and where they meet the two rooms.
    fn route(
        &self,
        pair: [usize; 2],
        [sa, sb]: [usize; 2],
        bend: usize,
        (hall, width, height, need): (Hall<'a>, f64, f64, f64),
        line: usize,
    ) -> Option<(Legs<'a>, Ends)> {
        let [a, b] = pair.map(|i| &self.rooms[i]);
        let (pa, ra) = (a.outer().side(sa).0, a.reach(sa));
        let (pb, rb) = (b.outer().side(sb).0, b.reach(sb));
        let half = 0.5 * width;
        let t = Self::shell("", line, hall, [width, 3., height], false).thick;
        // A leg along one axis from `from` to `to`, closed at given ends.
        let leg = |axis: usize, from: f64, to: f64, across: f64, closed: [bool; 2]| {
            let [lo, hi] = [from.min(to), from.max(to)];
            let turn = axis == 0;
            let mut r = Self::shell("", line, hall, [width, neat(hi - lo), height], turn);
            r.at = if turn {
                [0.5 * (lo + hi), across, a.at[2]]
            } else {
                [across, 0.5 * (lo + hi), a.at[2]]
            };
            r.passage = true;
            // Low end, high end. A turned hall begins at the high one.
            let closed = if from <= to {
                closed
            } else {
                [closed[1], closed[0]]
            };
            r.caps = if turn { [closed[1], closed[0]] } else { closed };
            r
        };
        let (axis_a, axis_b) = (1 - sa % 2, 1 - sb % 2);
        let mid = |r: [f64; 2]| 0.5 * (r[0] + r[1]);
        if bend == 0 || bend > 4 {
            let range = [ra[0].max(rb[0]), ra[1].min(rb[1])];
            if (sa + 2) % 4 != sb || away(sa) * (pb - pa) < 1. || range[1] - range[0] < 1.3 {
                return None;
            }
            // Six other places may pass a room that stands in the way.
            let at = if bend == 0 {
                self.choose(&[(pair[0], sa), (pair[1], sb)], range, mid(range), need)
            } else {
                let k = (bend - 5) as f64 / 5.;
                let edge = if need > DOOR { half } else { 1. };
                range[0] + edge + (range[1] - range[0] - 2. * edge).max(0.) * k
            };
            let way = vec![leg(axis_a, pa, pb, at, [false; 2])];
            return Some((way, [(sa, at), (sb, at)]));
        }
        let ya = self.choose(&[(pair[0], sa)], ra, mid(ra), need);
        let yb = self.choose(&[(pair[1], sb)], rb, mid(rb), need);
        let at = [(sa, ya), (sb, yb)];
        let out = half + t;
        let last = |from: f64| {
            (away(sb) * (from - pb) >= 1.).then(|| leg(axis_b, from, pb, yb, [false; 2]))
        };
        if bend == 1 {
            // The first leg runs past the corner, the second one meets its side.
            if axis_a == axis_b || away(sa) * (yb - pa) < out {
                return None;
            }
            let end = yb + away(sa) * half;
            let first = leg(axis_a, pa, end, ya, [false, true]);
            return Some((vec![first, last(ya - away(sb) * out)?], at));
        }
        if axis_a != axis_b {
            return None;
        }
        let m = if sa == sb {
            let far = if away(sa) > 0. {
                pa.max(pb)
            } else {
                pa.min(pb)
            };
            far + away(sa) * (out + [1., 4., 8.][bend - 2])
        } else {
            pa + (pb - pa) * [0.5, 0.25, 0.75][bend - 2]
        };
        let d = (yb - ya).signum();
        if away(sa) * (m - pa) < out || (yb - ya).abs() < t + 1. {
            return None;
        }
        let first = leg(axis_a, pa, m + away(sa) * half, ya, [false, true]);
        let second = leg(1 - axis_a, ya + d * out, yb + d * half, m, [false, true]);
        Some((vec![first, second, last(m - away(sb) * out)?], at))
    }

    /// What people see of new stairs between two rooms.
    fn outlook(&self, lower: usize, upper: usize) -> Outlook {
        let area = |i: usize| self.rooms[i].size[0] * self.rooms[i].size[1];
        let down = area(upper) >= area(lower);
        let i = if down { upper } else { lower };
        let r = &self.rooms[i];
        let room = r.inner();
        let [a, b, c, d] = room.0;
        let line = |o: Opening, share: f64| {
            let across = (o.side + 2) % 4;
            let deep = share * if o.side % 2 == 0 { d - c } else { b - a };
            let range = [o.at - SIGHT, o.at + SIGHT];
            (ahead(across, room.side(across).0, -deep, range), o.side)
        };
        let first = r.openings.first().copied();
        let way_in = self.entrance.filter(|e| e.0 == i).map(|e| e.1);
        Outlook {
            room,
            down,
            line: way_in.or(first).map(|o| line(o, 1.)),
            court: first.map(|o| line(o, 0.5)),
            grace: if r.furnish == Some("throne") {
                0.5
            } else {
                0.1
            },
        }
    }
    /// Another place for stairs that stand in the open middle of a large room,
    /// if one is clearly better and takes neither a column nor a way.
    fn aside(&self, s: Stairs, cost: f64, mut others: Vec<(f64, Stairs)>) -> Stairs {
        others.retain(|o| o.0 < cost - BETTER);
        others.sort_by(|a, b| a.0.total_cmp(&b.0));
        let better = others.into_iter().map(|o| o.1).find(|s| {
            let [foot, top] = s.ends();
            self.rooms[s.lower].passes(s.floor(), foot, &[])
                && self.rooms[s.upper].passes(s.rect(s.well), top, &[])
        });
        better.unwrap_or(s)
    }

    /// Stairs between two rooms above each other, out of the way if `aside`.
    fn climb(&mut self, l: &Link, aside: bool) -> Result<()> {
        let [p, q] = l.pair;
        let (lower, upper) = if self.rooms[p].at[2] < self.rooms[q].at[2] {
            (p, q)
        } else {
            (q, p)
        };
        let (a, b) = (&self.rooms[lower], &self.rooms[upper]);
        let rise = b.at[2] - a.at[2];
        if b.gate.is_some() {
            return self.descend(lower, upper, l.line);
        }
        if (rise - a.size[2] - STOREY).abs() > 1e-6 {
            return Err(error(format!(
                "{} does not lie right above {}, use above= or under=",
                b.name, a.name
            )));
        }
        let width = match l.door {
            Door::Wide(w) => w,
            _ => 1.2,
        };
        if a.above_alike(b) {
            let s = self.wind(lower, upper)?;
            self.links.push([lower, upper]);
            self.spirals.push(s);
            return Ok(());
        }
        let room = a.clear().meet(b.clear()).grow(-0.3);
        // Zones that stay free: before doors, around columns and other stairs.
        let mut busy = vec![];
        for (r, holes) in [(a, &a.down), (b, &b.up)] {
            for o in &r.openings {
                let half = o.hole.half + 0.2;
                let (wall, _) = r.inner().side(o.side);
                busy.push(ahead(o.side, wall, -CLEAR, [o.at - half, o.at + half]));
            }
            busy.extend(r.columns());
            busy.extend(holes.iter().map(|h| h.grow(0.8)));
            busy.extend(r.free.iter().copied());
        }
        let view = self.outlook(lower, upper);
        let mut others = vec![];
        let mut best: Option<(f64, Stairs)> = None;
        for (k, (width, tread)) in [(width, 0.28), (width, 0.25), (width.min(1.), 0.23)]
            .into_iter()
            .enumerate()
        {
            for turns in [false, true] {
                let mut steps = (rise / 0.18).ceil() as usize;
                if turns {
                    steps = 2 * steps.div_ceil(2);
                }
                let mut s = Stairs {
                    lower,
                    upper,
                    line: l.line,
                    at: [0.; 2],
                    quarter: 0,
                    width,
                    steps,
                    tread,
                    rise,
                    turns,
                    well: Rect([0.; 4]),
                    rails: [true; 3],
                };
                let [w, long] = s.footprint();
                // People need 2.1 m below the edge of the opening.
                let open = if turns {
                    0.
                } else {
                    ((a.size[2] - 2.1) / rise * long - tread).max(0.)
                };
                s.well = Rect([-0.04, w + 0.04, open, long + if turns { 0.04 } else { 0. }]);
                let whole = Rect([0., w, -1.1, long + if turns { 0. } else { 1.1 }]);
                for quarter in 0..4 {
                    s.quarter = quarter;
                    s.at = [0.; 2];
                    // Move the footprint through the room.
                    let [x0, x1, y0, y1] = s.rect(whole).0;
                    let [a0, a1, b0, b1] = room.0;
                    let space = [(a1 - a0) - (x1 - x0), (b1 - b0) - (y1 - y0)];
                    if space[0] < 0. || space[1] < 0. {
                        continue;
                    }
                    let n = space.map(|v| (v / 0.4).ceil().min(80.) as usize);
                    for i in 0..=n[0] {
                        for j in 0..=n[1] {
                            let f = |v: f64, i: usize, n: usize| v * i as f64 / n.max(1) as f64;
                            let [dx, dy] = [f(space[0], i, n[0]), f(space[1], j, n[1])];
                            s.at = [a0 - x0 + dx, b0 - y0 + dy];
                            let edge = dx.min(space[0] - dx) + dy.min(space[1] - dy);
                            let cost = edge + 4. * k as f64 + if turns { 3. } else { 0. };
                            let r = s.rect(whole);
                            if busy.iter().any(|o| o.hits(r)) {
                                continue;
                            }
                            // No rail where nobody fits between it and a wall.
                            let inner = b.inner();
                            let [u, v, o, _] = s.well.0;
                            let strip = |r: [f64; 4]| inner.holds(s.rect(Rect(r)));
                            let e = long;
                            let rails =
                                [strip([u - 0.6, u, o, e]), strip([v, v + 0.6, o, e]), true];
                            let s = Stairs { rails, ..s };
                            if best.as_ref().is_none_or(|b| cost < b.0 - 1e-9) {
                                best = Some((cost, s));
                            }
                            others.push((view.cost(&s) + 0.1 * cost, s));
                        }
                    }
                }
            }
        }
        let Some((usual, s)) = best else {
            let n = (rise / 0.18).ceil() / 2.;
            return Err(error(format!(
                "no place for stairs between {} and {}, they need about {} x {} m free in both. Make the rooms larger, use shift= or door=none",
                a.name,
                b.name,
                neat(2. * width + GAP + 0.6),
                ((n * 0.25 + width + 1.7) * 10.).ceil() / 10.
            )));
        };
        // A width from the script stays.
        if l.door != Door::Usual {
            others.retain(|o| o.1.width == s.width);
        }
        let s = if aside {
            self.aside(s, view.cost(&s) + 0.1 * usual, others)
        } else {
            s
        };
        let (well, body) = (s.rect(s.well), s.footprint());
        let lane = s.rect(Rect([
            0.,
            body[0],
            -1.1,
            body[1] + if s.turns { 0. } else { 1.1 },
        ]));
        let [foot, top] = s.ends();
        for (i, solid, end) in [(lower, s.floor(), foot), (upper, well, top)] {
            let bare = self.rooms[i].crowd(solid, end);
            self.rooms[i].bare.extend(bare);
        }
        self.rooms[lower].up.push(well);
        self.rooms[upper].down.push(well);
        self.rooms[lower].free.push(lane);
        self.rooms[lower].feet.push(foot);
        self.rooms[upper].feet.push(top);
        self.rooms[upper].free.push(lane);
        self.stairs.push(s);
        self.links.push([lower, upper]);
        Ok(())
    }

    /// Straight stairs from behind the sill of a gate into the room below.
    fn descend(&mut self, lower: usize, upper: usize, line: usize) -> Result<()> {
        let (a, b) = (&self.rooms[lower], &self.rooms[upper]);
        let rise = b.at[2] - a.at[2];
        let [_, _, near, far] = b.inner().0;
        let (steps, tread) = gate::steps(rise);
        let long = steps as f64 * tread;
        let top = near + gate::SILL;
        let need = gate::depth(a.size[2]);
        if far - near < need - 1e-6 {
            return Err(error(format!(
                "{} needs a depth of {} m for stairs down to {}",
                b.name,
                neat(need),
                a.name
            )));
        }
        let w = gate::WAY;
        let s = Stairs {
            lower,
            upper,
            line,
            at: [b.at[0] + 0.5 * w, top + long],
            quarter: 2,
            width: w,
            steps,
            tread,
            rise,
            turns: false,
            well: Rect([-0.04, w + 0.04, long - (far - top), long]),
            rails: [false; 3],
        };
        let floor = s.floor();
        let room = a.inner().grow(1e-3);
        let landing = Rect([floor.0[0], floor.0[1], floor.0[2], floor.0[3] + 1.4]);
        if a.round.is_some() || !room.holds(landing) {
            return Err(error(format!(
                "stairs of {} m from {} do not fit into {}, make it deeper or move it with shift=",
                neat(long),
                b.name,
                a.name
            )));
        }
        for o in &a.openings {
            let half = o.hole.half + 0.2;
            let (wall, _) = a.inner().side(o.side);
            if ahead(o.side, wall, -CLEAR, [o.at - half, o.at + half]).hits(landing) {
                return Err(error(format!("stairs stand before a door of {}", a.name)));
            }
        }
        let well = s.rect(s.well);
        let lane = s.rect(Rect([0., w, -1.1, long + gate::SILL]));
        let [foot, top] = s.ends();
        self.rooms[lower].up.push(well);
        self.rooms[upper].down.push(well);
        for (i, end) in [(lower, foot), (upper, top)] {
            self.rooms[i].free.push(lane);
            self.rooms[i].feet.push(end);
        }
        self.stairs.push(s);
        self.links.push([lower, upper]);
        Ok(())
    }

    /// Every room needs a way from the entrance.
    fn reach(&self) -> Result<()> {
        let start = self.entrance.as_ref().map_or(0, |e| e.0);
        let mut seen = vec![false; self.rooms.len()];
        seen[start] = true;
        let mut queue = VecDeque::from([start]);
        while let Some(i) = queue.pop_front() {
            for [a, b] in &self.links {
                for (p, q) in [(*a, *b), (*b, *a)] {
                    if p == i && !seen[q] {
                        seen[q] = true;
                        queue.push_back(q);
                    }
                }
            }
        }
        if let Some(i) = seen.iter().position(|s| !s) {
            let (r, from) = (&self.rooms[i], &self.rooms[start].name);
            let touching = (0..seen.len()).find(|j| seen[*j] && self.touching([i, *j]).is_some());
            let hint = match touching {
                Some(j) => format!("link {} {}", self.rooms[j].name, r.name),
                None => format!("corridor {from} {}", r.name),
            };
            let why = format!("no way leads from {from} to {}, add {hint}", r.name);
            return Err(
                at_line(error(why), r.line).detail("rooms", serde_json::json!([from, r.name]))
            );
        }
        Ok(())
    }
}
fn at_line(e: Diagnostic, line: usize) -> Diagnostic {
    if e.field("line").is_null() {
        e.detail("line", line)
    } else {
        e
    }
}
fn styles_named<'a>(name: &'a str, own: &'a Styles) -> Result<(&'static Style, Look<'a>)> {
    #[cfg(test)]
    if name == "hooked" {
        return Ok((&house::tests::HOOKED, None));
    }
    let look = own::chosen(own, name)?.map(|o| (name, o));
    let name = look.map_or(name, |o| o.1.base());
    if name == "stone" {
        return Ok((&stone::STYLE, look));
    }
    STYLES
        .iter()
        .find(|s| s.name == name)
        .map(|s| (s, look))
        .ok_or_else(|| error(UNKNOWN).detail("option", "style"))
}
