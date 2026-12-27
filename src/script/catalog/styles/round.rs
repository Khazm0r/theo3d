//! Round rooms and towers: 8, 12 or 16 walls around a middle, with flights of
//! stairs that wind up along the walls or around a newel. The walls are bays
//! of the style, so every style has its own towers. `draw` has the shapes that
//! no bay can give: floors in rings, steps, roofs and battlements.
use super::super::furnish::{Door, Floor};
use super::house::{Sheet, Shelf, Spot, extents};
use super::openings::{Around, Edge, Place};
use super::rooms::{Plan, Rect, Room, STOREY};
use super::*;
mod draw;

/// Free height above every step.
const HEAD: f64 = 2.05;
/// Height of the parapet floor on a tower, which has no ceiling.
const SKY: f64 = 2.4;
/// Depth of a step below its tread.
const SOFFIT: f64 = 0.24;
/// Rooms from this width on have stairs along their walls.
const WIDE: f64 = 5.6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Top {
    Spire,
    Battlements,
    Dome,
    Flat,
}
#[derive(Clone, Copy, Debug)]
pub(super) struct Round {
    pub sides: usize,
    pub top: Top,
    /// The floor behind the battlements of a tower.
    pub deck: bool,
    /// Its lower floors have stairs up to one.
    tower: bool,
    newel: bool,
}
/// Stairs that wind around the middle of two round rooms. All angles are in
/// degrees, counter-clockwise from +X.
#[derive(Clone, Debug)]
pub(super) struct Spiral {
    pub lower: usize,
    pub upper: usize,
    newel: bool,
    steps: usize,
    rise: f64,
    /// Where the first step begins, and how far each one turns.
    from: f64,
    turn: f64,
    /// Inner and outer edge of the steps.
    r: [f64; 2],
    /// Opening in the floor above: its first angle and its size.
    open: [f64; 2],
}
/// The stairs if their opening lies before the wall at an angle.
fn open(s: Option<&Spiral>, a: f64) -> Option<&Spiral> {
    s.filter(|s| meet(s.open, [a - 0.1, 0.2]))
}
/// How far to turn from `a` to `b`, from 0 to 360.
fn ahead(a: f64, b: f64) -> f64 {
    let d = (b - a).rem_euclid(360.);
    if d > 360. - 1e-6 { 0. } else { d }
}
/// Whether two ranges, given by their first angle and their size, meet.
fn meet(a: [f64; 2], b: [f64; 2]) -> bool {
    ahead(a[0], b[0]) < a[1] - 1e-6 || ahead(b[0], a[0]) < b[1] - 1e-6
}

impl Round {
    pub fn parse(
        w: &mut Words<'_>,
        tower: bool,
        [x, y, h]: [f64; 3],
        style: &str,
    ) -> Result<Option<Self>> {
        let sides = w.pop("sides");
        if !tower && sides.is_none() {
            return Ok(None);
        }
        if (x - y).abs() > 1e-9 {
            return Err(error("a round room is as deep as it is wide").detail("option", "sides"));
        }
        if !(3.4..=30.).contains(&x) {
            return Err(error("use a width from 3.4 to 30 m for a round room"));
        }
        if tower && x < 4. {
            return Err(error("use a width of at least 4 m for a tower"));
        }
        if tower && !(2.6..=12.).contains(&h) {
            return Err(error(
                "use a height from 2.6 to 12 m for each floor of a tower",
            ));
        }
        let slope = |n: usize| libm::tan(std::f64::consts::PI / n as f64);
        let sides = match sides.unwrap_or("round") {
            // As many as leave a wall wide enough for a doorway.
            "round" => [16, 12]
                .into_iter()
                .find(|n| x * slope(*n) >= 1.8)
                .unwrap_or(8),
            "8" => 8,
            "12" => 12,
            "16" => 16,
            _ => {
                return Err(error("use sides=8, 12, 16 or round").detail("option", "sides"));
            }
        };
        if x * slope(sides) < 1.24 {
            let why =
                format!("walls of a room with {sides} sides are too narrow for a door, use fewer");
            return Err(error(why).detail("option", "sides"));
        }
        let usual = match style {
            "castle" | "dwarven" => "battlements",
            "desert" | "temple" => "dome",
            "station" | "industrial" => "flat",
            _ => "spire",
        };
        let top = match option(w, "top", &["spire", "battlements", "dome", "flat"], usual)? {
            "spire" => Top::Spire,
            "battlements" => Top::Battlements,
            "dome" => Top::Dome,
            _ => Top::Flat,
        };
        let usual = if x < WIDE { "newel" } else { "wall" };
        let newel = option(w, "stairs", &["wall", "newel"], usual)? == "newel";
        if !newel && x < WIDE {
            let why = "stairs along the wall need a width of 5.6 m, use stairs=newel";
            return Err(error(why).detail("option", "stairs"));
        }
        if newel && x > 7. {
            let why = "stairs around a newel fit into a width of up to 7 m, use stairs=wall";
            return Err(error(why).detail("option", "stairs"));
        }
        Ok(Some(Self {
            sides,
            top,
            deck: false,
            tower,
            newel,
        }))
    }
    /// Half the length of a wall as a share of its distance from the middle.
    pub fn slope(&self) -> f64 {
        libm::tan(std::f64::consts::PI / self.sides as f64)
    }
    /// People can go up to its battlements.
    pub fn walked(&self) -> bool {
        self.tower && self.top == Top::Battlements
    }
    /// The ceiling where the script names none.
    pub fn ceiling<'a>(&self, usual: &'a str) -> &'a str {
        match usual {
            _ if self.tower => "beams",
            "vault" | "beams" | "flat" => usual,
            _ => "vault",
        }
    }
    /// One wall in degrees.
    fn arc(&self) -> f64 {
        360. / self.sides as f64
    }
    /// The way a wall faces. The first one looks to the front.
    fn face(&self, k: usize) -> f64 {
        self.arc() * k as f64 - 90.
    }
    /// The edge between two walls before or at an angle.
    fn edge(&self, a: f64) -> f64 {
        let half = 90. + 0.5 * self.arc();
        ((a + half + 1e-6) / self.arc()).floor() * self.arc() - half
    }
    /// The landing at a newel in degrees: a wall with a door and those beside.
    fn landing(&self) -> f64 {
        self.arc()
            * match self.sides {
                8 => 2.,
                12 => 3.,
                _ => 5.,
            }
    }
}
impl Room<'_> {
    /// The battlements above the last floor.
    pub fn crowned(&mut self) {
        self.size[2] = SKY;
        self.set.roof = "open";
        self.set.windows = "none";
        self.lamps = Some(0);
        self.furnish = Some("none");
        if let Some(r) = &mut self.round {
            r.deck = true;
        }
    }
    /// Both are round and stand right above each other.
    pub fn above_alike(&self, o: &Self) -> bool {
        match (&self.round, &o.round) {
            (Some(a), Some(b)) => {
                let same = |i: usize| (self.at[i] - o.at[i]).abs() < 1e-6;
                a.sides == b.sides && same(0) && same(1) && (self.size[0] - o.size[0]).abs() < 1e-6
            }
            _ => false,
        }
    }
    /// The range of angles of each doorway, with some space beside it, and the
    /// height of its top.
    fn gates(&self) -> Vec<([f64; 2], f64)> {
        let r = 0.5 * self.size[0];
        let list = self.openings.iter().map(|o| {
            let off =
                (o.at - self.at[o.side % 2]) * if o.side == 0 || o.side == 1 { 1. } else { -1. };
            let at = |x: f64| libm::atan2(x, r).to_degrees();
            let half = o.hole.half + 0.3;
            let mid = o.side as f64 * 90. - 90.;
            let [a, b] = [mid + at(off - half), mid + at(off + half)];
            ([a, b - a], o.hole.top())
        });
        list.collect()
    }
}

impl Spiral {
    fn step(&self) -> f64 {
        self.rise / self.steps as f64
    }
    /// First angle and size of the range of steps `a..b`.
    fn range(&self, a: usize, b: usize) -> [f64; 2] {
        let [p, q] = [a, b].map(|i| self.from + self.turn * i as f64);
        [p.min(q), (q - p).abs()]
    }
    /// Steps that hang lower than `need` above a range of angles.
    fn blocks(&self, zone: [f64; 2], need: f64) -> bool {
        (0..self.steps)
            .any(|i| i as f64 * self.step() - SOFFIT < need && meet(self.range(i, i + 1), zone))
    }
    /// Whether people on the flight to its lower floor would hit it.
    fn lies_low(&self, below: &Spiral) -> bool {
        (0..below.steps).any(|i| {
            let foot = (i + 1) as f64 * below.step() - below.rise;
            self.blocks(below.range(i, i + 1), foot + HEAD)
        })
    }
    /// The edge of its opening at which nobody steps off.
    fn other(&self) -> f64 {
        let [from, wide] = self.open;
        if self.turn > 0. { from } else { from + wide }
    }
    /// The steps over a range of angles.
    fn over(&self, zone: [f64; 2]) -> Option<[usize; 2]> {
        let mut list = (0..self.steps).filter(|i| meet(self.range(*i, i + 1), zone));
        let first = list.next()?;
        Some([first, list.next_back().unwrap_or(first)])
    }
    /// Free floor before the first step or behind the last one, `long` metres
    /// along the middle of the steps.
    fn ground(&self, long: f64, top: bool) -> [f64; 2] {
        let mid = 0.5 * (self.r[0] + self.r[1]);
        let wide = (long / mid).to_degrees();
        let i = if top { self.steps } else { 0 };
        let at = self.from + self.turn * i as f64;
        let on = if top { self.turn > 0. } else { self.turn < 0. };
        [if on { at } else { at - wide }, wide]
    }
    fn point(&self, angle: f64, r: f64) -> [f64; 2] {
        let (s, c) = libm::sincos(angle.to_radians());
        [r * c, r * s]
    }
    /// Where people step on below and off above, from the middle.
    fn ends(&self) -> [[f64; 2]; 2] {
        let mid = 0.5 * (self.r[0] + self.r[1]);
        [false, true].map(|top| {
            let [a, wide] = self.ground(1., top);
            self.point(a + 0.5 * wide, mid)
        })
    }
}

impl Plan<'_> {
    /// Stairs from one round room to the one above it.
    pub fn wind(&self, lower: usize, upper: usize) -> Result<Spiral> {
        let (a, b) = (&self.rooms[lower], &self.rooms[upper]);
        let round = a.round.expect("a round room");
        let rise = b.at[2] - a.at[2];
        let half = 0.5 * a.size[0];
        let newel = round.newel;
        let steps = (rise / 0.18).ceil() as usize;
        let mut s = Spiral {
            lower,
            upper,
            newel,
            steps,
            rise,
            from: 0.,
            turn: 0.,
            r: [0.2, half],
            open: [0.; 2],
        };
        if !newel {
            s.r[0] = half - (0.34 * half).clamp((0.5 * half).min(1.55), 1.7);
        }
        if newel {
            // So thick that nobody has to walk where the steps are too steep.
            let sweep = (360. - round.landing()).to_radians();
            s.r[0] = (rise / (0.9 * sweep) - 0.36).clamp(0.2, 0.3 * half);
        }
        let mid = 0.5 * (s.r[0] + half);
        let gates = [a.gates(), b.gates()];
        // The flight from the floor below ends in an opening of this floor.
        let below = self.spirals.iter().find(|o| o.upper == lower);
        let above = self.spirals.iter().find(|o| o.lower == upper);
        // Steps before the one under which people need all of the ceiling.
        let low = ((a.size[2] - HEAD) / s.step()).floor().max(1.) as usize - 1;
        let mut best: Option<(f64, Spiral)> = None;
        for turn in [1., -1.] {
            for (k, tread) in [0.28, 0.3, 0.26, 0.32, 0.24, 0.35, 0.22]
                .into_iter()
                .enumerate()
            {
                // Near the middle a step is short, a foot needs some of it.
                let least = if newel { 0.19 } else { 0.21 };
                if tread * (s.r[0] + 0.4) / mid < least {
                    continue;
                }
                s.turn = turn * (tread / mid).to_degrees();
                let sweep = s.turn * steps as f64;
                // A narrow tower keeps one landing, each floor in its way.
                let ends = if newel { 4 } else { round.sides };
                for e in 0..ends {
                    let end = if newel {
                        // The wall with the door comes first or lies in the middle.
                        let ahead = if round.sides == 8 {
                            round.arc()
                        } else {
                            round.landing()
                        };
                        90. * e as f64 - 0.5 * turn * ahead
                    } else {
                        round.edge(round.face(e))
                    };
                    s.from = end - sweep;
                    if newel {
                        if let Some(o) = below {
                            // Start where the landing ends, on any turn.
                            s.from = o.from + o.turn * o.steps as f64 + turn * round.landing();
                            let around = ahead(turn * s.from, turn * end) + 360.;
                            let around = [around - 360., around, around + 360.];
                            let near = |v: &f64| (v - sweep.abs()).abs();
                            let v = around
                                .into_iter()
                                .min_by(|a, b| near(a).total_cmp(&near(b)));
                            s.turn = turn * v.unwrap_or(360.) / steps as f64;
                            let tread = s.turn.abs().to_radians() * mid;
                            if !(0.21..=0.38).contains(&tread) || o.turn * turn < 0. {
                                continue;
                            }
                        }
                        let free = round.landing();
                        s.open = if turn > 0. {
                            [end + free, 360. - free]
                        } else {
                            [end, 360. - free]
                        };
                    } else {
                        if sweep.abs() > 300. {
                            continue;
                        }
                        let from = s.from + s.turn * low as f64;
                        let from = if turn > 0. {
                            round.edge(from)
                        } else {
                            -round.edge(-from)
                        };
                        s.open = [from.min(end), (end - from).abs()];
                    }
                    // Another turn of the same stairs.
                    let next = 360. / s.turn.abs() * s.step() - SOFFIT;
                    if sweep.abs() > 360. && next < HEAD {
                        continue;
                    }
                    if gates[0].iter().any(|(g, top)| s.blocks(*g, top + 0.05)) {
                        continue;
                    }
                    if gates[1].iter().any(|(g, _)| meet(*g, s.open)) {
                        continue;
                    }
                    // Nobody climbs over the rail beside the opening below.
                    if !newel
                        && (below.is_some_and(|o| s.blocks([o.other() - 3., 6.], 1.1))
                            || above.is_some_and(|o| o.blocks([s.other() - 3., 6.], 1.1)))
                    {
                        continue;
                    }
                    let foot = s.ground(1., false);
                    if below.is_some_and(|o| {
                        let landing = o.ground(1., true);
                        meet(foot, o.open) || s.lies_low(o) || s.blocks(landing, HEAD)
                    }) {
                        continue;
                    }
                    if above.is_some_and(|o| {
                        let landing = s.ground(1., true);
                        meet(o.ground(1., false), s.open)
                            || o.lies_low(&s)
                            || o.blocks(landing, HEAD)
                    }) {
                        continue;
                    }
                    // Go on from the last flight, or begin near the doorway.
                    let start = match (below, gates[0].first()) {
                        (Some(o), _) => {
                            ahead(turn * (o.from + o.turn * o.steps as f64), turn * s.from)
                        }
                        (None, Some((g, _))) => {
                            (ahead(turn * (g[0] + 0.5 * g[1]), turn * s.from) - 70.).abs()
                        }
                        _ => 0.,
                    };
                    let cost = start + 25. * k as f64 + if turn < 0. { 1. } else { 0. };
                    if best.as_ref().is_none_or(|b| cost < b.0 - 1e-6) {
                        best = Some((cost, s.clone()));
                    }
                }
            }
        }
        best.map(|b| b.1).ok_or_else(|| {
            let more = if newel {
                "around the newel leave one side of each floor for doors"
            } else {
                "along the wall need a side without a door"
            };
            error(format!(
                "no place for stairs between {} and {}. Stairs {more}, use another side, a wider tower or door=none",
                a.name, b.name
            ))
        })
    }
}

/// The lines of one room while it is drawn.
struct Work<'a, 'b> {
    spot: Spot<'a>,
    shelf: &'b mut Shelf,
    prefix: &'static str,
    models: String,
    lines: String,
}
impl Work<'_, '_> {
    /// A model that is drawn for a wall looking along +Y, turned to `angle`.
    fn put(&mut self, part: &str, options: &str, body: &str, [x, y, z]: [f64; 3], angle: f64) {
        if body.is_empty() {
            return;
        }
        let part = format!("{}{part}", self.prefix);
        let id = self.shelf.share(&part, options, body, &mut self.models);
        self.lines += &self.spot.put(&id, [x, y], z, angle - 90.);
    }
    /// The part of a floor before one wall. Its boxes would reach over the
    /// slanted edge of an opening, where people come up.
    fn floor(&mut self, part: &str, body: &str, angle: f64) {
        let options = format!(" colliders={} hull=true", body.lines().count());
        self.put(part, &options, body, [0.; 3], angle);
    }
    fn solid(&mut self, part: &str, body: &str, at: [f64; 3], angle: f64) {
        let n = body.lines().count().min(256);
        self.put(part, &format!(" colliders={n}"), body, at, angle);
    }
}
/// Around a point `r` metres from the middle.
fn polar(angle: f64, r: f64, along: f64) -> [f64; 2] {
    let (s, c) = libm::sincos(angle.to_radians());
    [neat(r * c + along * s), neat(r * s - along * c)]
}

impl Area {
    pub(super) fn raise_round(
        &mut self,
        site: &Site,
        plan: &Plan<'_>,
        index: usize,
        (lit, hinged): (usize, bool),
        shelf: &mut Shelf,
    ) -> Result<()> {
        let r = &plan.rooms[index];
        let round = r.round.expect("a round room");
        self.enter(r, shelf)?;
        let blank = Site {
            id: String::new(),
            at: Vec3::ZERO,
            yaw: 0.,
        };
        let kit = |windows| self.bays_of(&blank, r, windows);
        let main = kit(r.set.windows)?;
        let shut = kit("none")?;
        // The hooks draw with a kit of their own.
        let mut kit = kit(r.set.windows)?.kit;
        let plain = kit.plain();
        let fine = self.quality != Quality::Blockout;
        let (half, t, h) = (0.5 * r.size[0], main.kit.thick, r.size[2]);
        let slope = round.slope();
        let long = 2. * half * slope;
        let n = round.sides;
        let up = plan.spirals.iter().find(|s| s.lower == index);
        let down = plan.spirals.iter().find(|s| s.upper == index);
        let mut work = Work {
            spot: Spot {
                site,
                at: r.at,
                yaw: 0.,
            },
            shelf,
            prefix: &r.style.prefix[2..],
            models: String::new(),
            lines: String::new(),
        };
        let ground = plan.entrance.map_or(0., |(i, _)| plan.rooms[i].at[2]);
        let outside = r.at[2] > ground - 0.5;
        let vault = r.set.roof == "vault" && !r.covered;
        let wall_top = if vault {
            h - vault_rise("vault", r.size[0], h)
        } else {
            h
        };

        // Walls: a doorway, a wall above steps or a bay of the style.
        let mut faces = vec![];
        for k in 0..n {
            let angle = round.face(k);
            let side = (4 * k % n == 0).then_some(4 * k / n);
            let zone = [angle - 0.5 * round.arc(), round.arc()];
            let over = up.and_then(|s| Some((s, s.over(zone)?)));
            let mut near = 0f64;
            let mut hides = false;
            let mut way = None;
            if let Some(side) = side {
                for (j, range) in plan.neighbours(index, side, 0.05) {
                    let o = &plan.rooms[j];
                    near = near.max(o.at[2] - r.at[2] + o.size[2]);
                    hides = true;
                    if o.passage && o.at[2] == r.at[2] {
                        let at = |v: f64| self::along(r, side, v) + 0.5 * long;
                        let [a, b] = range.map(at);
                        let [a, b] = [a.min(b) + o.thick, a.max(b) - o.thick];
                        way = Some([a.max(0.), b.min(long), neat(near)]);
                    }
                }
            }
            let gate = r
                .openings
                .iter()
                .find(|o| Some(o.side) == side)
                .map(|o| (o, along(r, o.side, o.at) + 0.5 * long));
            let hole = match (&gate, over) {
                (Some((o, mid)), _) => Some(Hole {
                    mid: neat(*mid),
                    ..o.hole
                }),
                _ if hides || r.set.windows == "none" => None,
                // Windows follow the steps.
                (None, Some((s, [a, b]))) => {
                    let sill = (b + 1) as f64 * s.step() + 1.;
                    let least = a as f64 * s.step() - SOFFIT;
                    let top = (sill + 1.3).min(wall_top - 0.3);
                    (top - sill > 0.6 && (k + index) % 2 == 0 && least < sill)
                        .then(|| Hole::new(r.set.arch, 0.5 * long, 0.5, neat(sill), neat(top)))
                }
                (None, None) => None,
            };
            faces.push(Face {
                angle,
                hole,
                door: gate.is_some(),
                outside: gate.as_ref().is_some_and(|g| g.0.outside),
                stairs: over.is_some(),
                window: gate.is_none() && over.is_none() && !hides && (k + index) % 2 == 0,
                near,
                way,
            });
        }
        if !round.deck {
            self.round_walls(&faces, &main, &shut, &mut kit, &mut work, r);
        }
        let wedge = kit.wedge(
            &plain,
            half,
            t,
            slope,
            [
                -0.5 * STOREY,
                wall_top + if r.covered { 0.5 * STOREY } else { 0. },
            ],
        );
        for k in (0..n).filter(|_| !round.deck) {
            work.solid("Wedge", &wedge, [0.; 3], round.face(k) + 0.5 * round.arc());
        }

        // The floor, with the opening of the flight from below.
        let deep = if r.raised { 0.5 * STOREY } else { STOREY };
        let rim = if round.deck { t + draw::JUT } else { t };
        for (k, f) in faces.iter().enumerate() {
            let gap = open(down, f.angle).map(|s| s.r[0]);
            // Boxes reach into the next wall, which must not have an opening.
            let beside = |s: Option<&Spiral>, a: f64| {
                [-1., 1.]
                    .iter()
                    .any(|v| open(s, a + v * round.arc()).is_some())
            };
            let split = beside(down, f.angle);
            let top = if fine { -0.015 } else { 0. };
            let body = kit.sector(&plain.base, [half, rim], gap, split, [-deep, top], slope);
            if r.down.is_empty() {
                work.floor("Slab", &body, f.angle);
            }
            if fine && r.down.is_empty() {
                let to = if round.deck {
                    half + rim - 0.3
                } else {
                    half + 0.05
                };
                let body = kit.rings(&plain, gap.unwrap_or(to), slope, k % 2);
                work.put("Rings", "", &body, [0.; 3], f.angle);
            }
            if r.covered || !vault && r.set.roof != "open" && r.set.roof != "pitched" {
                let gap = open(up, f.angle).map(|s| s.r[0]);
                let split = beside(up, f.angle);
                let z = [h, h + 0.5 * STOREY];
                let body = kit.sector(&plain.ceiling, [half, t], gap, split, z, slope);
                if r.up.is_empty() {
                    work.floor("Ceiling", &body, f.angle);
                }
                let b = (0.012 * r.size[0]).clamp(0.07, 0.14);
                let z = [h - 2.2 * b, h];
                // The end of the beams lies on a trimmer around an opening.
                let mut body = String::new();
                if let Some(gap) = gap.filter(|g| *g > 0.5) {
                    let x = gap * slope;
                    body += &block(&plain.joist, [-x, gap - 1.6 * b, h - 2.6 * b], [x, gap, h]);
                }
                work.put("Trimmer", "", &body, [0.; 3], f.angle);
                let next = f.angle + round.arc();
                let end = match (gap, open(up, next)) {
                    (None, None) => half / libm::cos(std::f64::consts::PI / n as f64),
                    (Some(g), _) => g,
                    (_, Some(s)) => s.r[0],
                };
                if end > 0.5 && r.up.is_empty() {
                    let body = block(&plain.joist, [-b, 0.2, z[0]], [b, end, z[1]]);
                    work.put("Joist", "", &body, [0.; 3], f.angle + 0.5 * round.arc());
                }
            }
        }
        if !holes_free(r) {
            // Straight stairs have a square opening. Strips of the floor end
            // inside of the walls.
            let holes: Vec<_> = r.down.iter().map(|w| r.within_rect(*w)).collect();
            if !holes.is_empty() {
                let top = 0.;
                let body = draw::strips(&plain.floor, half, t, &round, &holes, [-deep, top]);
                work.solid("Slab", &body, [0.; 3], 90.);
            }
            let wells: Vec<_> = r.up.iter().map(|w| r.within_rect(*w)).collect();
            if !wells.is_empty() && r.covered {
                let z = [h, h + 0.5 * STOREY];
                let body = draw::strips(&plain.ceiling, half, t, &round, &wells, z);
                work.solid("Ceiling", &body, [0.; 3], 90.);
            }
        }
        if (r.covered || !vault && r.set.roof == "beams" || r.set.roof == "flat")
            && !up.is_some_and(|s| s.newel)
            && r.up.is_empty()
            && fine
        {
            let body = kit.boss(&plain, h, 0.32);
            work.put("Boss", "", &body, [0.; 3], 90.);
        }
        if vault {
            let body = kit.dome_inside(&plain, half, t, wall_top, h, slope);
            let rib = kit.dome_rib(&plain, half, wall_top, h, slope);
            for f in &faces {
                work.put("Vault", "", &body, [0.; 3], f.angle);
                work.put("Rib", "", &rib, [0.; 3], f.angle + 0.5 * round.arc());
            }
            let body = kit.boss(&plain, h, 0.4);
            work.put("Boss", "", &body, [0.; 3], 90.);
        }

        if outside {
            let place = Around {
                lift: self.lift,
                main: false,
                ends: [Edge::Inside; 2],
                ..Around::default()
            };
            self.shell(&faces, &mut kit, &mut work, r, place);
        }
        if let Some(s) = up {
            self.flight(s, &round, &kit, &plain, &mut work, down.is_none());
        }
        if let Some(s) = down {
            let last = up.is_none();
            self.guards(s, &round, &kit, &mut work, last);
        }

        // One light: a lamp in the middle or a torch beside the landing.
        let newel = up.or(down).is_some_and(|s| s.newel);
        let mut place = Site {
            id: String::new(),
            at: site.at,
            yaw: site.yaw,
        };
        let p = site.turn(r.at[0], r.at[1]);
        place.at = site.at + Vec3::new(p[0], p[1], r.at[2]);
        let middle = place.at;
        let mut high = LAMP * h;
        if newel && !round.deck {
            // Between two walls, away from the doorways.
            let free = |a: &f64| {
                let z = [a - 8., 16.];
                !r.gates().iter().any(|g| meet(g.0, z))
                    && !up.is_some_and(|s| s.blocks(z, 2.5))
                    && !down.is_some_and(|s| meet(s.open, z))
            };
            let angles = (0..n).map(|k| round.face(k) + 0.5 * round.arc());
            let angle = angles
                .into_iter()
                .find(free)
                .unwrap_or(round.face(0) + 0.5 * round.arc());
            let reach = half / libm::cos(std::f64::consts::PI / n as f64);
            high = 2.1f64.min(0.7 * h);
            let body = kit.sconce(&plain, high);
            let [x, y] = polar(angle, reach, 0.);
            work.put("Sconce", "", &body, [x, y, 0.], angle);
            let [x, y] = polar(angle, reach - 0.42, 0.);
            let [x, y] = site.turn(x, y);
            place.at += Vec3::new(x, y, 0.);
            high += 0.25;
        } else if !round.deck {
            for (name, body) in &main.kit.models {
                if name == "Lamp" {
                    work.put(name, "", &draw::parts(name, body).1, [0.; 3], 90.);
                }
            }
        }
        let text = work.models + &work.lines;
        self.emit(&text)?;

        let doors = r.openings.iter().map(|o| Door {
            side: o.side,
            at: r.within(if o.side % 2 == 0 {
                [o.at, r.at[1]]
            } else {
                [r.at[0], o.at]
            })[o.side % 2],
            half: o.hole.half,
            outside: o.outside,
        });
        for o in r.openings.iter().filter(|o| hinged && !o.open) {
            let (s, c) = libm::sincos((90. * o.side as f64 - 90.).to_radians());
            let out = [c, s].map(|v| v.round() * half);
            let mut at = out;
            at[o.side % 2] = o.at - r.at[o.side % 2];
            let room = Site {
                id: String::new(),
                at: middle,
                yaw: site.yaw,
            };
            let yaw = (180. + 90. * o.side as f64) % 360.;
            let mut gate = main.kit.passage(&room, (at, yaw), &o.hole);
            r.look().clone_into(&mut gate.style);
            gate.outside = o.outside;
            gate.room = [work.shelf.name.clone(), r.name.clone()];
            gate.line = self.line;
            gate.ruin.clone_from(&self.falling);
            gate.area = r.size[0] * r.size[1];
            self.gates.push(gate);
        }
        let mut floor = Floor {
            at: middle,
            yaw: site.yaw,
            size: r.size,
            style: r.look().to_owned(),
            house: work.shelf.name.clone(),
            doors: doors.collect(),
            lanes: r.free.iter().map(|z| r.within_rect(*z).0).collect(),
            holes: r.down.iter().map(|z| r.within_rect(*z).0).collect(),
            feet: r.feet.iter().map(|p| r.within(*p)).collect(),
            shut: true,
            ruin: self.falling.clone(),
            ..Floor::default()
        };
        if let Some(s) = up {
            floor.feet.push(s.ends()[0]);
            floor.lanes.extend(s.squares(s.ground(1., false)));
        }
        if let Some(s) = down {
            floor.feet.push(s.ends()[1]);
            floor.lanes.extend(s.squares(s.ground(1., true)));
            floor.holes.extend(s.squares(s.open));
        }
        let key = [floor.house.clone(), r.name.clone()];
        self.dwellings.insert(key, floor.clone());
        self.insides.insert(r.name.clone(), floor);
        if !round.deck {
            let lamp = r.style.lamp;
            self.lamps(lit, &place, r.size, high, lamp.0, lamp.1, &[])?;
        }
        self.skin = None;
        Ok(())
    }

    /// Two bays of the style as long as a wall of the room.
    fn bays_of<'a>(&self, site: &'a Site, r: &Room<'a>, windows: &'a str) -> Result<Sheet<'a>> {
        let round = r.round.expect("a round room");
        let set = Setup {
            windows,
            roof: if r.set.roof == "vault" && !r.covered {
                "vault"
            } else {
                "flat"
            },
            ..r.set
        };
        let mut kit = Kit::new(site, r.style, self.quality, r.size, set)?;
        kit.thick = r.thick;
        let long = r.size[0] * round.slope();
        kit.bays = 4;
        kit.bay = neat(long);
        kit.size[1] = 4. * kit.bay;
        kit.half[1] = 2. * kit.bay;
        kit.doors = 2;
        kit.entries = Some([false; 2]);
        kit.overhang = 0.;
        kit.dim = self.uses("lamp");
        kit.place = Place {
            covered: r.covered,
            raised: r.raised,
            z: r.at[2],
            caps: [true; 2],
            ..Place::default()
        };
        kit.boxes = r.boxes.min(96);
        kit.hang = vec![[0.; 2]];
        kit.draw();
        let placed = Arc::new(Sheet::copies(&kit));
        Ok(Sheet { kit, placed })
    }

    fn round_walls(
        &self,
        faces: &[Face],
        main: &Sheet<'_>,
        shut: &Sheet<'_>,
        kit: &mut Kit<'_>,
        work: &mut Work<'_, '_>,
        r: &Room<'_>,
    ) {
        let round = r.round.expect("a round room");
        let half = 0.5 * r.size[0];
        let long = r.size[0] * round.slope();
        let top = shut.tall("Bay", shut.kit.top);
        for (k, f) in faces.iter().enumerate() {
            let [x, y] = polar(f.angle, half, -0.5 * long);
            let at = [x, y, 0.];
            if f.door || f.stairs {
                let span = Span {
                    length: neat(long),
                    height: top,
                    thick: kit.thick,
                    hole: f.hole,
                    door: f.door,
                    outside: f.outside,
                    at: [0., neat(long)],
                    way: f.way.filter(|_| f.door),
                    whole: neat(long),
                    ..Span::WALL
                };
                let drawn = if f.door || f.hole.is_none() {
                    kit.doorway(&span)
                } else {
                    kit.hook(|k, s| k.loophole(s), &span)
                };
                work.solid("Way", &drawn.solid, at, f.angle);
                work.put("Frame", "", &drawn.trim, at, f.angle);
                continue;
            }
            let sheet = if f.window { main } else { shut };
            // Two neighbours in the middle, for styles whose bays differ.
            for (name, options, body) in sheet.bay_parts(1 + k % 2) {
                work.put(&name, &options, &body, at, f.angle);
            }
        }
        // What stands between two bays belongs to the edges between walls.
        let n = faces.len();
        for (name, options, body, wide) in shut.posts() {
            // A banner would hang across the corner, away from both walls.
            if name == "Banner" {
                let bare = |f: &&Face| !f.door && !f.stairs && !f.window;
                for f in faces.iter().filter(bare) {
                    let [x, y] = polar(f.angle, half, 0.);
                    work.put(&name, &options, &body, [x, y, 0.], f.angle);
                }
                continue;
            }
            for k in 0..n {
                let (a, b) = (&faces[k], &faces[(k + 1) % n]);
                let tight = |f: &Face| {
                    f.door
                        && f.hole.is_some_and(|o| {
                            0.5 * long - (o.mid - 0.5 * long).abs() - o.half < wide + 0.08
                        })
                };
                if a.stairs || b.stairs || tight(a) || tight(b) {
                    continue;
                }
                let angle = a.angle + 0.5 * round.arc();
                let reach = half / libm::cos(std::f64::consts::PI / n as f64);
                let [x, y] = polar(angle, reach - 0.5 * wide * round.slope(), 0.);
                work.put(&name, &options, &body, [x, y, 0.], angle);
            }
        }
    }

    /// The outside of all walls and what lies above them.
    fn shell(
        &self,
        faces: &[Face],
        kit: &mut Kit<'_>,
        work: &mut Work<'_, '_>,
        r: &Room<'_>,
        place: Around,
    ) {
        let round = r.round.expect("a round room");
        let (half, t, h) = (0.5 * r.size[0], kit.thick, r.size[2]);
        let out = half + t;
        let slope = round.slope();
        let long = neat(2. * out * slope);
        let plain = kit.plain();
        kit.bay = long;
        kit.half[1] = 2. * long;
        for f in faces.iter().filter(|_| !round.deck) {
            if f.near >= h - 0.05 {
                continue;
            }
            let shift = 0.5 * long - half * slope;
            let light = kit.light.map(|o| Hole {
                mid: 0.5 * long,
                ..o
            });
            let hole = if f.door {
                f.hole.filter(|_| f.outside).map(|o| Hole {
                    mid: neat(o.mid + shift),
                    ..o
                })
            } else if f.stairs {
                f.hole.map(|o| Hole {
                    mid: 0.5 * long,
                    ..o
                })
            } else {
                light.filter(|_| f.window)
            };
            let hole = hole.filter(|_| f.near == 0.);
            let old = kit.light;
            if f.stairs && hole.is_some() {
                kit.light = hole;
            }
            let span = Span {
                length: long,
                height: h,
                low: neat(f.near),
                thick: t,
                hole,
                door: f.door && hole.is_some(),
                outside: true,
                at: [0., long],
                whole: long,
                raised: r.raised && r.at[2] > 0.,
                covered: r.covered,
                around: Around {
                    porch: if f.door && hole.is_some() { 1.2 } else { 0. },
                    bay: [1, 4],
                    ..place
                },
                ..Span::WALL
            };
            if let Some(draw) = kit.style.hooks.facade {
                kit.steps.clear();
                let drawn = kit.hook(draw, &span);
                let [x, y] = polar(f.angle, out, -0.5 * long);
                work.solid("Facade", &drawn.solid, [x, y, 0.], f.angle);
                work.put("FacadeTrim", "", &drawn.trim, [x, y, 0.], f.angle);
                let steps = std::mem::take(&mut kit.steps);
                if !steps.is_empty() {
                    let [x, y] = polar(f.angle, out, 0.5 * long);
                    work.put(
                        "Steps",
                        " colliders=1 ramp=true",
                        &steps,
                        [x, y, 0.],
                        f.angle + 180.,
                    );
                }
            }
            kit.light = old;
        }
        let ground = !r.raised;
        for (k, f) in faces.iter().enumerate() {
            let edge = f.angle + 0.5 * round.arc();
            let next = &faces[(k + 1) % faces.len()];
            let low = f.near.max(next.near);
            if !round.deck && low < h {
                let body = kit.pillar(
                    &plain,
                    out,
                    slope,
                    [
                        if low > 0. {
                            low
                        } else if ground {
                            -0.35
                        } else {
                            -0.3
                        },
                        h + if r.covered { 0.3 } else { 0. },
                    ],
                );
                work.put("Pillar", "", &body, [0.; 3], edge);
            }
            if r.covered && f.near < h {
                let body = kit.belt(&plain, out, slope, h);
                work.put("Belt", "", &body, [0.; 3], f.angle);
            }
        }
        if r.covered || r.set.roof == "open" && !round.deck {
            return;
        }
        if round.deck || round.top == Top::Battlements {
            let z = if round.deck { 0. } else { h + 0.5 * STOREY };
            for f in faces {
                let body = kit.battlement(&plain, out, slope);
                work.solid("Battlement", &body, [0., 0., z], f.angle);
                let body = kit.corbels(&plain, out, slope);
                work.put("Corbels", "", &body, [0., 0., z], f.angle);
            }
            return;
        }
        let high = h + if r.set.roof == "vault" {
            0.25
        } else {
            0.5 * STOREY
        };
        for (k, f) in faces.iter().enumerate() {
            let [body, rib] = match round.top {
                Top::Dome => kit.dome(&plain, out, slope, h, high),
                Top::Flat => kit.lid_round(&plain, out, slope, h, high),
                _ => kit.spire(&plain, out, slope, h, k % 2),
            };
            work.put("Cover", "", &body, [0.; 3], f.angle);
            work.put("Ridge", "", &rib, [0.; 3], f.angle + 0.5 * round.arc());
        }
        let body = kit.finial(&plain, out, h, high, round.top);
        work.put("Finial", "", &body, [0.; 3], 90.);
    }

    /// The steps from this floor up, each with its part of the rail.
    fn flight(
        &self,
        s: &Spiral,
        round: &Round,
        kit: &Kit<'_>,
        plain: &super::openings::Plain,
        work: &mut Work<'_, '_>,
        first: bool,
    ) {
        let ramp = " colliders=1 ramp=wind";
        // Into the corners of the room, or the floor above ends in a bare edge.
        let corner = s.r[1] / libm::cos((0.5 * round.arc()).to_radians());
        let wide = [s.r[0], corner.min(s.r[1] + 0.4)];
        for i in 0..s.steps {
            let z = i as f64 * s.step();
            let angle = s.from + s.turn * (i as f64 + 0.5);
            // Models rise along +Y, so the middle lies to their left or right.
            let yaw = if s.turn > 0. { angle } else { angle + 180. };
            let body = kit.tread(plain, wide, s.turn, s.step());
            work.put("Step", ramp, &body, [0., 0., z], yaw + 90.);
            let body = kit.soffit(plain, wide, s.turn, s.step(), z);
            work.put("Soffit", "", &body, [0., 0., z], yaw + 90.);
            if !s.newel {
                let body = kit.baluster(plain, s.r[0], s.turn, s.step(), i + 1 == s.steps);
                work.put("Baluster", " colliders=1", &body, [0., 0., z], yaw + 90.);
            }
        }
        if s.newel {
            let body = kit.newel(plain, s.r[0], [if first { -0.02 } else { 0. }, s.rise]);
            work.solid("Newel", &body, [0.; 3], 90.);
        }
    }

    /// Rails around the opening in this floor.
    fn guards(
        &self,
        s: &Spiral,
        round: &Round,
        kit: &Kit<'_>,
        work: &mut Work<'_, '_>,
        last: bool,
    ) {
        let draw = kit.style.hooks.rail.unwrap_or(|k, long| k.plain_rail(long));
        let mut rail = |a: [f64; 2], b: [f64; 2]| {
            let [dx, dy] = [b[0] - a[0], b[1] - a[1]];
            let long = neat(dx.hypot(dy));
            let yaw = libm::atan2(dy, dx).to_degrees();
            work.put(
                "Rail",
                " colliders=1",
                &draw(kit, long),
                [a[0], a[1], 0.],
                yaw + 90.,
            );
        };
        let cos = |a: f64| libm::cos((a - round.edge(a) - 0.5 * round.arc()).to_radians());
        // A point `r` metres before a wall, on the line to the middle.
        let at = |a: f64, r: f64| s.point(a, r / cos(a));
        let [from, wide] = s.open;
        let other = s.other();
        let wall = 0.5 * (s.r[1] * 2.) - 0.1;
        if s.newel {
            if last {
                rail(at(other + 0.02, s.r[0] + 0.1), at(other, wall));
            }
            let top = kit.newel(&kit.plain(), s.r[0], [0., 0.95]);
            if last {
                work.solid("Newel", &top, [0.; 3], 90.);
            }
            return;
        }
        let g = 0.06;
        let n = (wide / round.arc()).round().max(1.) as usize;
        for k in 0..n {
            let a = from + round.arc() * k as f64;
            rail(at(a, s.r[0] - g), at(a + round.arc() - 1e-6, s.r[0] - g));
        }
        rail(at(other, s.r[0] - g), at(other, wall));
    }
}
/// Whether no straight stairs open a floor or ceiling.
fn holes_free(r: &Room<'_>) -> bool {
    r.up.is_empty() && r.down.is_empty()
}
/// Metres along a wall seen from inside, from its middle to the right.
fn along(r: &Room<'_>, side: usize, v: f64) -> f64 {
    let d = v - r.at[side % 2];
    // The front wall runs from right to left.
    match side {
        0 | 1 => -d,
        _ => d,
    }
}
impl Spiral {
    /// Small rectangles that cover a range of the ring of steps.
    fn squares(&self, [from, wide]: [f64; 2]) -> Vec<[f64; 4]> {
        let n = (wide / 12.).ceil().max(1.) as usize;
        let mut list = vec![];
        let deep = self.r[1] - self.r[0];
        for i in 0..n {
            let a = from + wide * (i as f64 + 0.5) / n as f64;
            for r in [0.2, 0.5, 0.8].map(|k| self.r[0] + k * deep) {
                let [x, y] = self.point(a, r);
                let e = 0.2 * deep;
                list.push([x - e, x + e, y - e, y + e]);
            }
        }
        list
    }
}
/// One wall of a round room.
struct Face {
    /// The way it looks outwards.
    angle: f64,
    hole: Option<Hole>,
    door: bool,
    outside: bool,
    /// Steps run along it.
    stairs: bool,
    window: bool,
    /// Height of the room behind it.
    near: f64,
    way: Option<[f64; 3]>,
}
impl Sheet<'_> {
    /// The highest point of a part of a wall.
    fn tall(&self, name: &str, least: f64) -> f64 {
        let list = self.kit.models.iter().filter(|m| m.0 == name);
        let tops = list.flat_map(|m| extents(&m.1)).map(|b| b[1][2]);
        tops.fold(least, f64::max)
    }
    /// Name, options and lines of all parts of one bay.
    fn bay_parts(&self, i: usize) -> Vec<(String, String, String)> {
        let mine = self.placed.iter().filter(|p| self.bay(p) == Some((1, i)));
        mine.map(|p| {
            let (name, body) = &self.kit.models[p.model];
            let (options, body) = draw::parts(name, body);
            (name.clone(), options, body)
        })
        .collect()
    }
    /// The same for what stands between two bays, with half of its width.
    fn posts(&self) -> Vec<(String, String, String, f64)> {
        let list = self.kit.models.iter();
        list.filter(|m| self.kit.between.contains(&m.0))
            .map(|(name, body)| {
                let boxes = extents(body);
                let ends = boxes.iter().flat_map(|[a, b]| [a[0].abs(), b[0].abs()]);
                let wide = ends.fold(0., f64::max);
                let (options, body) = draw::parts(name, body);
                (name.clone(), options, body, wide)
            })
            .collect()
    }
}
