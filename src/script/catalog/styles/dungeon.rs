//! `dungeon`: writes the lines of a building with rooms below the ground. A
//! main way leads from the gate to a goal, side rooms and loops lie beside
//! it. Every line goes through the plan of `building` before it stays, so
//! what it allows is what the rest of the program can build.
use super::gate::{self, GATES, Gate};
use super::rooms::{Plan, Rect};
use super::*;
use crate::script::catalog::deep::Short;

/// Kinds of furniture for side rooms, those of every dungeon first, with the
/// range of their width and depth.
const SIDE: [(&str, &str, [f64; 4]); 11] = [
    ("Store", "store", [5., 7., 5., 8.]),
    ("Cells", "cells", [7., 9., 8., 12.]),
    ("Crypt", "crypt", [7., 9., 9., 12.]),
    ("Guard", "guard", [6., 8., 7., 10.]),
    ("Treasury", "treasury", [5.5, 7.5, 6., 8.]),
    ("Shrine", "shrine", [6.5, 8.5, 8., 11.]),
    ("Barracks", "dormitory", [6., 8., 8., 11.]),
    ("Library", "library", [6., 8., 8., 11.]),
    ("Workshop", "workshop", [6.5, 8.5, 8., 11.]),
    ("Kitchen", "kitchen", [6., 7.5, 7., 9.]),
    ("Study", "study", [5., 6.5, 5.5, 7.5]),
];
/// Rooms on the main way.
const MAIN: [(&str, &str, [f64; 4]); 5] = [
    ("Guardroom", "guard", [7., 9., 8., 11.]),
    ("Hall", "empty", [9., 12., 11., 16.]),
    ("Prison", "cells", [8., 10., 10., 14.]),
    ("Chapel", "shrine", [8., 10., 11., 15.]),
    ("Mess", "dining", [8., 10., 10., 14.]),
];
/// What lies at the end.
const GOAL: [(&str, &str); 4] = [
    ("Throne", "throne"),
    ("Hoard", "treasury"),
    ("Tomb", "crypt"),
    ("Sanctum", "shrine"),
];
/// Up to here rooms have many sizes, a scene holds 1024 models.
const MANY: usize = 16;
/// Up to how many rooms a style keeps the finest edges, and how many of them a
/// scene can hold.
fn load(style: &str) -> [usize; 2] {
    match style {
        "desert" => [8, 12],
        "dwarven" | "elven" | "underworld" => [12, 18],
        "castle" | "nordic" | "temple" => [16, 24],
        _ => [24, 32],
    }
}
/// Free ground between rooms, in which ways can run.
const SPACE: f64 = 2.8;
/// How much deeper than usual a dungeon may lie below other buildings.
const DEEPER: f64 = 5.;
const AROUND: [&str; 4] = ["front", "right", "behind", "left"];

/// What the script asks for.
pub(super) struct Order<'a> {
    pub rooms: usize,
    pub levels: usize,
    pub seed: u32,
    /// A second style for the lowest floor.
    pub deep: Option<&'a str>,
    /// Purpose of the last room.
    pub goal: Option<&'a str>,
    /// What stands over the stairs, or a small house.
    pub gate: Option<Gate>,
    /// Metres that all rooms lie deeper, with longer stairs.
    pub sink: f64,
}
/// A room that has its place.
#[derive(Clone)]
struct Spot {
    name: String,
    level: usize,
    area: Rect,
    ways: usize,
}
struct Digger<'a> {
    order: &'a Order<'a>,
    head: &'a str,
    styles: &'a Styles,
    rng: Rng,
    lines: Vec<String>,
    spots: Vec<Spot>,
    /// Height of the rooms on each floor below the ground.
    high: Vec<f64>,
    /// Sizes are whole numbers of it, equal rooms share their models.
    step: f64,
}

/// The lines between `building` and `end`.
pub(super) fn dig(head: &str, order: &Order<'_>, styles: &Styles) -> Result<Vec<String>> {
    // Unknown styles and options are no matter of other numbers.
    for style in [None, order.deep] {
        let style = style.map_or(String::new(), |s| format!(" style={s}"));
        let room = format!("room Try 8,8,4{style}");
        Plan::parse(&mut Words::parse(head, Unit::Metre)?, &[(1, &room)], styles)?;
    }
    // A plan that runs into a corner starts again with other numbers.
    for turn in 0..24 {
        let mut d = Digger {
            order,
            head,
            styles,
            rng: Rng(seed("dungeon", order.seed.wrapping_mul(0x9e37_79b1) ^ turn)),
            lines: vec![],
            spots: vec![],
            high: vec![],
            step: match order.rooms {
                0..10 => 0.5,
                10..=MANY => 1.,
                _ => 2.,
            },
        };
        if d.dig().is_some() {
            return Ok(d.lines);
        }
    }
    Err(error(format!(
        "no plan for {} rooms on {} floors, use another seed= or levels=",
        order.rooms, order.levels
    )))
}

/// What suits a style and its surroundings. Styles with a finished small house
/// of their own keep it, unless ruins stand around it.
fn fitting(style: &str, goal: Option<&str>, ruins: bool, seed_: u32) -> Option<Gate> {
    let pick = Rng(seed("gate", seed_)).unit();
    match style {
        "nordic" => Some(Gate::Barrow),
        "stone" | "castle" | "dwarven" | "underworld" if ruins => {
            Some(if pick < 0.7 { Gate::Arch } else { Gate::Steps })
        }
        "stone" | "castle" if goal == Some("crypt") => Some(Gate::Tomb),
        "stone" => Some(if pick < 0.5 { Gate::Tomb } else { Gate::Vault }),
        "castle" | "dwarven" | "underworld" => Some(Gate::Vault),
        "industrial" | "station" => None,
        _ if ruins => Some(Gate::Steps),
        _ => None,
    }
}

/// In steps of half a metre.
fn half(x: f64) -> f64 {
    (2. * x).round() / 2. + 0.
}
impl Digger<'_> {
    fn whole(&mut self, n: usize) -> usize {
        ((self.rng.unit() * n as f64) as usize).min(n - 1)
    }
    fn size(&mut self, [a, b, c, d]: [f64; 4]) -> [f64; 2] {
        [[a, b], [c, d]].map(|[a, b]| {
            let x = self.rng.between(a, b);
            (x / self.step).round() * self.step
        })
    }
    fn fresh(&self, name: &str) -> String {
        let taken = |n: &str| self.spots.iter().any(|s| s.name == n);
        if !taken(name) {
            return name.to_owned();
        }
        let mut all = (2..).map(|k| format!("{name}_{k}"));
        all.find(|n| !taken(n)).unwrap_or_default()
    }
    /// Add lines if the plan still holds with them.
    fn keep(&mut self, more: Vec<String>, name: Option<(String, usize)>) -> bool {
        let n = self.lines.len();
        self.lines.extend(more);
        let all: Vec<_> = self.lines.iter().map(|l| (1, l.as_str())).collect();
        let plan = Words::parse(self.head, Unit::Metre)
            .and_then(|mut w| Plan::parse(&mut w, &all, self.styles));
        let area = match (&plan, &name) {
            (Ok(p), Some((name, _))) => p.rooms.iter().find(|r| r.name == *name).map(|r| r.outer()),
            (Ok(_), None) => Some(Rect([0.; 4])),
            _ => None,
        };
        let Some(area) = area else {
            self.lines.truncate(n);
            return false;
        };
        if let Some((name, level)) = name {
            self.spots.push(Spot {
                name,
                level,
                area,
                ways: 0,
            });
        }
        true
    }
    fn dig(&mut self) -> Option<()> {
        let Order { rooms, levels, .. } = *self.order;
        for _ in 0..levels {
            let h = (5. * self.rng.between(3.8, 4.8)).round() / 5.;
            self.high.push(if rooms > MANY { 4.2 } else { h });
        }
        // Long stairs down from a gate would need a long roof.
        if self.order.gate.is_some() {
            self.high[0] = self.high[0].min(4.);
        }
        let mut last = self.gate()?;
        // Rooms of the main way after the gate and the room below it, without
        // the stairs to further floors and the goal.
        let main = ((rooms as f64 * 0.55).round() as usize).max(levels + 2);
        let free = main.saturating_sub(levels + 2);
        for level in 0..levels {
            if level > 0 {
                last = self.down(last, level)?;
            }
            let n = free * (level + 1) / levels - free * level / levels;
            for k in 0..n {
                let pick = if level + k == 0 {
                    0
                } else {
                    self.whole(MAIN.len())
                };
                let (name, kind, size) = MAIN[pick];
                last = self.beside(&[last], name, kind, size, level, false)?;
            }
        }
        let k = self.whole(GOAL.len());
        let (name, kind) = match self.order.goal {
            Some(kind) => *GOAL.iter().find(|g| g.1 == kind)?,
            None => GOAL[k],
        };
        self.beside(&[last], name, kind, [10., 13., 13., 18.], levels - 1, true)?;
        let goal = self.spots.len() - 1;
        self.sides(goal)?;
        self.loops(goal);
        Some(())
    }

    /// The way in above the ground and the room below it.
    fn gate(&mut self) -> Option<usize> {
        let h = self.high[0] + self.order.sink;
        if let Some(kind) = self.order.gate {
            return self.stair_head(kind, h);
        }
        let round = self.rng.unit() < 0.5;
        let kinds = |k: usize| format!("sides={}", ["8", "12", "round"][k]);
        for _ in 0..12 {
            let more = if round {
                let w = half(self.rng.between(6., 8.));
                let k = self.whole(3);
                let k = kinds(k);
                vec![
                    format!("tower Gate {w},3.6 floors=1 {k} windows=tall furnish=none"),
                    format!("room Landing {w},{w},{h} {k} under=Gate furnish=empty"),
                    "entrance Gate front".into(),
                ]
            } else {
                let [w, d] = self.size([6., 7.5, 8., 10.]);
                let [a, b] = [
                    half(self.rng.between(0., 1.5)),
                    half(self.rng.between(0., 2.)),
                ];
                vec![
                    format!("room Gate {w},{d},4 windows=tall furnish=none"),
                    format!(
                        "room Landing {},{},{h} under=Gate furnish=empty",
                        w + a,
                        d + b
                    ),
                    "entrance Gate front".into(),
                ]
            };
            if self.keep(more, Some(("Landing".into(), 0))) {
                return Some(0);
            }
        }
        None
    }
    /// Low walls, a vault or a tomb over straight stairs.
    fn stair_head(&mut self, kind: Gate, h: f64) -> Option<usize> {
        let word = GATES.iter().find(|g| g.1 == kind)?.0;
        let (deep, run) = (gate::depth(h), gate::run(h));
        for _ in 0..12 {
            let w = half(self.rng.between(6.5, 9.));
            let d = half(run + self.rng.between(2.6, 4.6));
            // The stairs begin at the front wall of the room below.
            let shift = neat(0.5 * d - 0.5 * deep + gate::SILL);
            let more = vec![
                format!(
                    "room Gate {},{deep},2.6 gate={word} furnish=none",
                    gate::WIDE
                ),
                format!("room Landing {w},{d},{h} under=Gate shift=0,{shift} furnish=empty"),
                "entrance Gate front".into(),
            ];
            if self.keep(more, Some(("Landing".into(), 0))) {
                return Some(0);
            }
        }
        None
    }
    /// A room one floor below another one.
    fn down(&mut self, above: usize, level: usize) -> Option<usize> {
        let upper = self.spots[above].clone();
        let [a, b, c, d] = upper.area.0;
        let [w, l] = [b - a, d - c];
        // This height sets the floor above. Ceilings of the other rooms rise
        // over their named height and stay below that floor.
        let h = self.high[level] + 0.6;
        let name = self.fresh("Stairwell");
        for k in 0..14 {
            // Under one end of the room or its middle.
            let size = [
                half(self.rng.between(6., 9.).min(w.max(6.))),
                half(self.rng.between(8., 11.).min(l.max(7.))),
            ];
            let shift = [0, 1].map(|i| half(self.rng.between(-0.3, 0.3) * [w, l][i]));
            let shift = if k == 0 { [0.; 2] } else { shift };
            let deep = self.style(level);
            let more = vec![format!(
                "room {name} {},{},{h} under={} shift={},{} furnish=empty{deep}",
                size[0], size[1], upper.name, shift[0], shift[1]
            )];
            if self.keep(more, Some((name.clone(), level))) {
                return Some(self.spots.len() - 1);
            }
        }
        None
    }
    fn style(&self, level: usize) -> String {
        match self.order.deep {
            Some(s) if level + 1 == self.order.levels => format!(" style={s}"),
            _ => String::new(),
        }
    }
    /// A way between two rooms, no two alike.
    fn way(&mut self, a: &str, b: &str, most: f64) -> String {
        let (mut width, mut height) = (self.rng.between(2., 3.4), self.rng.between(1.3, 1.8));
        if self.order.rooms > MANY {
            (width, height) = if width < 2.7 { (2.4, 1.4) } else { (3.2, 1.5) };
        }
        let width = (5. * width).round() / 5.;
        let height = (10. * (width * 0.6 + height).clamp(2.6, most)).floor() / 10.;
        let roof = ["", " roof=vault", " roof=beams", " roof=flat"][self.whole(4)];
        // Earth lies behind these walls too.
        format!("corridor {a} {b} width={width:.1} height={height:.1}{roof} windows=none")
    }
    /// A room somewhere beside one of the given ones.
    fn beside(
        &mut self,
        from: &[usize],
        name: &str,
        kind: &str,
        size: [f64; 4],
        level: usize,
        goal: bool,
    ) -> Option<usize> {
        let name = self.fresh(name);
        for k in 0..70 {
            let i = from[self.whole(from.len())];
            let old = self.spots[i].clone();
            // Cages and coffins stand in rows, which need straight walls.
            let rows = matches!(kind, "cells" | "crypt" | "library" | "dormitory" | "empty");
            let round = !goal && !rows && self.rng.unit() < 0.3;
            let [mut w, mut d] = self.size(size);
            if self.rng.unit() < 0.35 && !round {
                (w, d) = (d, w);
            }
            let most = self.high[level];
            let mut h = 0.1 * (10. * self.rng.between(3.4, most)).round();
            if goal || self.order.rooms > 9 {
                h = most;
            }
            let mut more = String::new();
            if round {
                w = w.max(7.);
                d = w;
                more = " sides=round".into();
            }
            let side = self.whole(4);
            let far = if k < 40 { 9. } else { 22. };
            let gap = self.rng.between(3., far).round();
            let [a, b, c, e] = old.area.0;
            let [long, deep] = if side % 2 == 0 {
                [b - a, d]
            } else {
                [e - c, w]
            };
            let across = if side % 2 == 0 { w } else { d };
            // A straight way, one with bends or one around a corner.
            let reach = match self.whole(3) {
                0 => 0.,
                1 => 0.3 * (long + across),
                _ => 0.5 * (long + across) + 3.,
            };
            let shift = half(self.rng.between(-reach, reach));
            let mid = [0.5 * (a + b), 0.5 * (c + e)];
            let out = 0.5 * deep + gap + 1.;
            let at = match side {
                0 => [mid[0] + shift, c - out],
                1 => [b + out, mid[1] + shift],
                2 => [mid[0] + shift, e + out],
                _ => [a - out, mid[1] + shift],
            };
            let area = Rect([
                at[0] - 0.5 * w - 0.7,
                at[0] + 0.5 * w + 0.7,
                at[1] - 0.5 * d - 0.7,
                at[1] + 0.5 * d + 0.7,
            ]);
            let room = area.grow(SPACE);
            if self
                .spots
                .iter()
                .any(|s| s.level == level && s.area.hits(room))
            {
                continue;
            }
            // What lies on the floor above rests on beams, so nothing here
            // asks for a vault that would not fit below it.
            let style = self.style(level);
            let along = if w > d && !round { " along=x" } else { "" };
            let size = if along.is_empty() { [w, d] } else { [d, w] };
            let line = format!(
                "room {name} {},{},{h:.1} {}={} gap={gap} shift={shift} door=none{along}{more} furnish={kind}{style}",
                size[0], size[1], AROUND[side], old.name
            );
            let way = self.way(&old.name, &name, h.min(3.6));
            if self.keep(vec![line, way], Some((name.clone(), level))) {
                self.spots[i].ways += 1;
                return Some(self.spots.len() - 1);
            }
        }
        None
    }
    /// Rooms with a purpose of their own beside the main way.
    fn sides(&mut self, goal: usize) -> Option<()> {
        let left = self.order.rooms.saturating_sub(self.spots.len() + 1);
        let mut kinds: Vec<usize> = (0..SIDE.len()).collect();
        // The first six belong into every dungeon, in any order.
        for (a, b) in [(0, 6), (6, SIDE.len())] {
            for i in (a + 1..b).rev() {
                let j = a + self.whole(i + 1 - a);
                kinds.swap(i, j);
            }
        }
        for k in 0..left {
            let (name, kind, size) = SIDE[kinds[k % SIDE.len()]];
            // Each floor gets its share, near rooms with few ways first.
            let level = k % self.order.levels;
            let mut near: Vec<_> = (0..self.spots.len())
                .filter(|i| *i != goal && self.spots[*i].level == level)
                .collect();
            near.sort_by_key(|i| self.spots[*i].ways);
            near.truncate(near.len().div_ceil(2).max(2));
            self.beside(&near, name, kind, size, level, false)?;
        }
        Some(())
    }
    /// Further ways between rooms that lie close to each other.
    fn loops(&mut self, goal: usize) {
        let mut pairs = vec![];
        for i in 0..self.spots.len() {
            for j in 0..i {
                let (a, b) = (&self.spots[i], &self.spots[j]);
                let names = [
                    format!("corridor {} {} ", a.name, b.name),
                    format!("corridor {} {} ", b.name, a.name),
                ];
                let known = |l: &String| names.iter().any(|n| l.starts_with(n));
                if a.level != b.level || i == goal || j == goal || self.lines.iter().any(known) {
                    continue;
                }
                let ([a0, a1, a2, a3], [b0, b1, b2, b3]) = (a.area.0, b.area.0);
                let far = (a0 - b1).max(b0 - a1).max(0.) + (a2 - b3).max(b2 - a3).max(0.);
                if far < 24. {
                    pairs.push((far, i, j));
                }
            }
        }
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0).then((a.1, a.2).cmp(&(b.1, b.2))));
        let most = (self.order.rooms / 6).max(1);
        let mut made = 0;
        for (_, i, j) in pairs.into_iter().take(12 * most) {
            if made == most {
                break;
            }
            let [a, b] = [i, j].map(|k| self.spots[k].name.clone());
            let way = self.way(&a, &b, 3.4);
            if self.keep(vec![way], None) {
                made += 1;
            }
        }
    }
}

impl Area {
    /// How far the rooms of a plan would show above the ground.
    fn sound_out(&mut self, head: &str, lines: &[String]) -> Result<Option<Short>> {
        let mut w = Words::parse(head, Unit::Metre)?;
        let name = w.name()?;
        let high = plots::high(head);
        let mut site = Site::parse(&mut w, name)?;
        let base = w.len("base", 0.)?;
        for key in ["furnish", "doors"] {
            w.pop(key);
        }
        let all: Vec<_> = lines.iter().map(|l| (1, l.as_str())).collect();
        let styles = self.styles.clone();
        let ask = Plan::parse(&mut w, &all, &styles)?.ask(base, true);
        site.at.z += base;
        let found = self.place(&mut site, high, &ask)?;
        found.map_or(Ok(None), |(land, line)| {
            self.shows(&site, &ask, &land, &line)
        })
    }
    /// A whole dungeon in one line.
    pub(in crate::script::catalog) fn dungeon(&mut self, tail: &str) -> Result<()> {
        let mut w = Words::parse(tail, self.unit)?;
        let name = if w.has() { w.name()? } else { "Dungeon" };
        let rooms = w.whole("rooms", 12, 60)?;
        let style = w.pop("style").unwrap_or("stone");
        let deep = w.pop("deep");
        let [plain, most] = [Some(style), deep]
            .into_iter()
            .flatten()
            .map(|s| load(self.base(s)))
            .fold([60; 2], |a, b| [a[0].min(b[0]), a[1].min(b[1])]);
        if !(5..=most).contains(&rooms) {
            let why = format!("use 5 to {most} rooms in this style");
            return Err(error(why).detail("option", "rooms"));
        }
        let usual = match rooms {
            0..9 => 1,
            9..26 => 2,
            _ => 3,
        };
        let levels = w.whole("levels", usual, 5)?.max(1);
        if rooms < 3 * levels + 1 {
            let why = format!("{levels} levels need at least {} rooms", 3 * levels + 1);
            return Err(error(why).detail("option", "levels"));
        }
        let number = w.whole("seed", self.world_seed as usize, u32::MAX as usize)?;
        let goal = w.pop("goal");
        if let Some(g) = goal.filter(|g| !GOAL.iter().any(|k| k.1 == *g)) {
            let all = GOAL.map(|g| g.1).join(", ");
            return Err(error(format!("unknown goal {g:.24}, use {all}")).detail("option", "goal"));
        }
        let own = w.pop("gate").unwrap_or("auto");
        let at = tail
            .split_ascii_whitespace()
            .find_map(|s| s.strip_prefix("at="));
        let at = at.map(|s| {
            let v: Vec<_> = s.split(',').filter_map(|v| self.unit.len(v).ok()).collect();
            [0, 1].map(|k| v.get(k).copied().unwrap_or(0.))
        });
        let gate = match own {
            "auto" => {
                let ruins = self.decayed(at.unwrap_or_default());
                fitting(self.base(style), goal, ruins, number as u32)
            }
            "house" => None,
            _ => {
                let known = GATES.iter().find(|g| g.0 == own);
                Some(known.map(|g| g.1).ok_or_else(|| {
                    let all = GATES.map(|g| g.0).join(", ");
                    error(format!("use gate=auto, house, {all}")).detail("option", "gate")
                })?)
            }
        };
        // Places are written in the unit of the script, plans in metres.
        let mut head = format!("{name} style={style}");
        for key in ["at", "base"] {
            if let Some(v) = w.pop(key) {
                let all = v
                    .split(',')
                    .map(|v| self.unit.len(v).map(|v| v.to_string()));
                head += &format!(" {key}={}", all.collect::<Result<Vec<_>>>()?.join(","));
            }
        }
        for key in [
            "yaw", "furnish", "doors", "windows", "arch", "roof", "glass", "columns",
        ] {
            if let Some(v) = w.pop(key) {
                head += &format!(" {key}={v}");
            }
        }
        w.finish()?;
        // Earth lies behind all walls.
        for (key, usual) in [("windows", "none"), ("furnish", "auto")] {
            if !head.contains(&format!(" {key}=")) {
                head += &format!(" {key}={usual}");
            }
        }
        let mut order = Order {
            rooms,
            levels,
            seed: number as u32,
            deep,
            goal,
            gate,
            sink: 0.,
        };
        let bare = head.split(' ').skip(1);
        let bare: Vec<_> = bare
            .filter(|s| {
                !["at=", "base=", "yaw=", "furnish=", "doors="]
                    .iter()
                    .any(|k| s.starts_with(k))
            })
            .collect();
        let mut lines = dig(&bare.join(" "), &order, &self.styles.clone())?;
        // Where the ground above lies lower than at the gate, or a cellar is in
        // the way, the whole dungeon goes deeper.
        while let Some(short) = self.sound_out(&head, &lines)? {
            order.sink += (2. * (short.need + 0.05)).ceil() / 2.;
            let next = (order.sink <= DEEPER)
                .then(|| dig(&bare.join(" "), &order, &self.styles.clone()).ok());
            lines = next.flatten().ok_or_else(|| error(short.why))?;
        }
        // For everyone who unpacks the scene and wants to go on from here.
        let mut note = format!("# building {head}\n");
        for l in &lines {
            note += &format!("#   {l}\n");
        }
        self.emit(&(note + "# end"))?;
        let all: Vec<_> = lines.iter().map(|l| (self.line, l.as_str())).collect();
        let unit = std::mem::replace(&mut self.unit, Unit::Metre);
        let quality = self.quality;
        if rooms > plain && quality == Quality::Hero {
            self.quality = Quality::Standard;
        }
        self.sparse = true;
        let done = self.building(&head, &all);
        self.sparse = false;
        self.quality = quality;
        self.unit = unit;
        done
    }

    /// A tower that stands alone.
    pub(in crate::script::catalog) fn tower(&mut self, tail: &str) -> Result<()> {
        let mut words = tail.split_ascii_whitespace();
        let name = words.next().unwrap_or("");
        let size = words.next().unwrap_or("");
        let (own, rest): (Vec<_>, Vec<_>) = words.partition(|s| {
            let key = s.split('=').next().unwrap_or("");
            ["floors", "sides", "stairs", "top", "lamps"].contains(&key)
        });
        let line = format!("tower {name} {size} {}", own.join(" "));
        let head = format!("{name} {}", rest.join(" "));
        self.building(&head, &[(self.line, &line)])
    }
}
