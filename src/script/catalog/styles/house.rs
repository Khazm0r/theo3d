//! Builds the rooms that `rooms` has placed. A style draws every room as a
//! hall of its own. Here its parts are sorted: walls beside another room come
//! from a drawing without windows, the pieces around doorways and stairs are
//! replaced, and equal models are shared by all rooms.
use super::super::furnish::{Door, Floor, Pane};
use super::drafts::{Drafts, Placed};
use super::openings::{Around, Draw, Edge, Place, Plain};
use super::rooms::{GAP, Plan, Rect, Room, STOREY, Stairs};
use super::*;
use std::collections::BTreeMap;

/// Parts of an end wall that belong to the roof above it or to its corners.
const ABOVE: [&str; 8] = [
    "Gable", "Seam", "Cap", "Ledge", "Rampart", "Crown", "NookL", "NookR",
];
/// The upper edge of walls without a roof. A ceiling covers it.
const CREST: [&str; 6] = ["Parapet", "Rampart", "Coping", "Ledge", "Crest", "Crown"];
const FLOORS: [&str; 4] = ["Paving", "Floor", "Flags", "Lines"];
/// Below this height a doorway and the way before it stay free.
const HEAD: f64 = 2.05;

/// Finished models by their content. All buildings of a scene share them, so
/// that a street of equal houses costs as much as one.
pub(super) struct Shelf {
    pub name: String,
    /// Own style of the current room. Its models have other materials.
    look: String,
    models: BTreeMap<String, String>,
    taken: BTreeMap<String, usize>,
    old: Drafts,
}
impl Placed {
    /// The ground below a box of the model.
    fn rect(&self, a: &[f64; 3], b: &[f64; 3]) -> Rect {
        let (s, c) = libm::sincos(self.yaw.to_radians());
        let [p, q] = [[a[0], a[1]], [b[0], b[1]]]
            .map(|[x, y]| [self.at[0] + x * c - y * s, self.at[1] + x * s + y * c]);
        let ends = |i: usize| [p[i].min(q[i]), p[i].max(q[i])];
        let ([a, b], [c, d]) = (ends(0), ends(1));
        Rect([a, b, c, d])
    }
    /// Lower and upper corner of an area in the frame of the model.
    fn local(&self, r: Rect) -> [[f64; 2]; 2] {
        let (s, c) = libm::sincos(self.yaw.to_radians());
        let [a, b, e, f] = r.0;
        let [p, q] = [[a, e], [b, f]].map(|[x, y]| {
            let [x, y] = [x - self.at[0], y - self.at[1]];
            [x * c + y * s, y * c - x * s]
        });
        [
            [p[0].min(q[0]), p[1].min(q[1])],
            [p[0].max(q[0]), p[1].max(q[1])],
        ]
    }
}
/// A model without its flat parts over an opening in the floor. None if it
/// has no such parts. The slabs of a floor are cut along the opening.
fn spare(body: &str, p: &Placed, holes: &[Rect], floor: bool) -> Option<String> {
    let hit = |line: &str, h: &Rect| {
        let mut list = extents(line).into_iter();
        list.any(|[a, b]| a[2] > -0.5 && b[2] < 0.15 && h.hits(p.rect(&a, &b)))
    };
    let within = |line: &str, h: &Rect| {
        let mut list = extents(line).into_iter();
        list.all(|[a, b]| h.holds(p.rect(&a, &b)))
    };
    let over = |line: &str| {
        holes
            .iter()
            .any(|h| hit(line, h) && (!floor || within(line, h)))
    };
    let met: Vec<_> = holes
        .iter()
        .filter(|h| body.lines().any(|l| hit(l, h)))
        .collect();
    if met.is_empty() {
        return None;
    }
    let rest = body.lines().filter(|l| !over(l));
    let mut rest: String = rest.map(|l| format!("{l}\n")).collect();
    if floor && !rest.is_empty() {
        for h in met {
            let [a, b] = p.local(*h);
            let [x, y] = [0, 1].map(|i| neat(0.5 * (a[i] + b[i])));
            let [w, d] = [0, 1].map(|i| neat(b[i] - a[i]));
            rest += &format!("  cut {x},{y},-0.2 {w},{d},1\n");
        }
    }
    Some(rest)
}
/// Where a hall stands in the world.
pub(super) struct Spot<'a> {
    pub site: &'a Site,
    pub at: [f64; 3],
    pub yaw: f64,
}
impl Spot<'_> {
    pub fn put(&self, name: &str, [x, y]: [f64; 2], z: f64, yaw: f64) -> String {
        let (s, c) = libm::sincos(self.yaw.to_radians());
        let [a, b] = [x * c - y * s, x * s + y * c].map(neat);
        let p = self
            .site
            .point(self.at[0] + a, self.at[1] + b, self.at[2] + z);
        let yaw = (self.site.yaw + self.yaw + yaw).rem_euclid(360.);
        format!("put {name} {p} yaw={}\n", neat(yaw))
    }
}

/// The boxes of the parts of a model, long ones piece by piece.
pub(super) fn extents(body: &str) -> Vec<[[f64; 3]; 2]> {
    let mut list = vec![];
    for line in body.lines() {
        let words: Vec<_> = line.split_ascii_whitespace().collect();
        let Some(kind) = words.first() else { continue };
        let read = |s: &str| -> Vec<f64> { s.split(',').filter_map(|v| v.parse().ok()).collect() };
        let mut cover = |points: &[Vec<f64>], grow: [f64; 3]| {
            let mut b = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
            for p in points.iter().filter(|p| p.len() >= 3) {
                for i in 0..3 {
                    b[0][i] = b[0][i].min(p[i] - grow[i]);
                    b[1][i] = b[1][i].max(p[i] + grow[i]);
                }
            }
            if b[0][0] <= b[1][0] {
                list.push(b);
            }
        };
        let points: Vec<_> = words
            .iter()
            .skip(2)
            .filter(|w| !w.contains(['=', '|']))
            .map(|w| read(w))
            .collect();
        let size = |i: usize| -> f64 {
            points
                .iter()
                .filter(|p| p.len() == 1)
                .nth(i)
                .map_or(0., |p| p[0])
        };
        match *kind {
            "box" if points.len() > 1 && points[1].len() == 3 => {
                let s = &points[1];
                cover(&points[..1], [0.5 * s[0], 0.5 * s[1], 0.5 * s[2]]);
            }
            // Middle and radii.
            "orb" if points.len() > 1 && points[1].len() == 3 => {
                let s = &points[1];
                cover(&points[..1], [s[0], s[1], s[2]]);
            }
            "loft" => {
                let rings: Vec<Vec<_>> = words[2..]
                    .iter()
                    .filter(|w| w.contains('|'))
                    .map(|w| w.split('|').map(read).collect())
                    .collect();
                for pair in rings.windows(2) {
                    cover(&pair.concat(), [0.; 3]);
                }
            }
            "beam" => {
                let r = 0.5 * size(0).max(size(1));
                // A slanted beam in pieces.
                if let [a, b, ..] = &points[..] {
                    for i in 0..8 {
                        let at = |k: f64| (0..3).map(|j| a[j] + (b[j] - a[j]) * k / 8.).collect();
                        cover(&[at(i as f64), at(i as f64 + 1.)], [0.5 * r; 3]);
                    }
                }
            }
            "tube" => {
                for pair in points.windows(2) {
                    let r = pair[0].get(3).copied().unwrap_or(0.);
                    cover(pair, [r; 3]);
                }
            }
            "lathe" => {
                let r = points.iter().skip(1).map(|p| p[0]).fold(0., f64::max);
                let z = points.iter().skip(1).filter_map(|p| p.get(1));
                let (lo, hi) = z.fold((f64::MAX, f64::MIN), |a, z| (a.0.min(*z), a.1.max(*z)));
                if let Some(p) = points.first().filter(|p| p.len() == 3 && lo <= hi) {
                    let mid = vec![p[0], p[1], p[2] + 0.5 * (lo + hi)];
                    cover(&[mid], [r, r, 0.5 * (hi - lo)]);
                }
            }
            "cylinder" => {
                let (r, h) = (size(0), 0.5 * size(1));
                let grow = if line.contains(" angle=0,90,0") {
                    [h, r, r]
                } else if line.contains(" rot=") || line.contains(" angle=") {
                    [r.max(h); 3]
                } else {
                    [r, r, h]
                };
                cover(&points[..1.min(points.len())], grow);
            }
            // From a corner, with counts and the size of one slab.
            "paving" if points.len() > 2 && points[2].len() == 3 => {
                let at = words.iter().find_map(|w| w.strip_prefix("at="));
                let at = at.map_or(vec![0.; 3], read);
                let (n, s) = (|i| size(i), &points[2]);
                let far = vec![at[0] + n(0) * s[0], at[1] + n(1) * s[1], at[2] - s[2]];
                cover(&[at, far], [0.; 3]);
            }
            _ => {
                let at: Vec<_> = words
                    .iter()
                    .filter_map(|w| w.strip_prefix("at="))
                    .map(read)
                    .collect();
                let r = size(0).max(size(1));
                cover(if at.is_empty() { &points } else { &at }, [r, 0.1, r]);
            }
        }
    }
    list
}
/// `r` without the holes, as rectangles.
fn around(r: Rect, holes: &[Rect]) -> Vec<Rect> {
    let mut list = vec![r];
    for h in holes {
        let [e, f, g, i] = h.0;
        list = list
            .into_iter()
            .flat_map(|r| {
                if !r.hits(*h) {
                    return vec![r];
                }
                let [a, b, c, d] = r.0;
                let (lo, hi) = (g.max(c), i.min(d));
                [[a, b, c, lo], [a, b, hi, d], [a, e, lo, hi], [f, b, lo, hi]]
                    .into_iter()
                    .filter(|r| r[1] - r[0] > 1e-4 && r[3] - r[2] > 1e-4)
                    .map(Rect)
                    .collect()
            })
            .collect();
    }
    list
}
/// The same for plain numbers.
pub(super) fn around_all(r: [f64; 4], holes: &[[f64; 4]]) -> Vec<[f64; 4]> {
    let holes: Vec<_> = holes.iter().map(|h| Rect(*h)).collect();
    around(Rect(r), &holes).into_iter().map(|r| r.0).collect()
}
fn slabs(mat: &str, rects: &[Rect], z: [f64; 2]) -> String {
    rects
        .iter()
        .map(|r| {
            let [a, b, c, d] = r.0;
            block(mat, [a, c, z[0]], [b, d, z[1]])
        })
        .collect()
}

impl Shelf {
    /// The name of a model with this content. New ones go to `text`.
    pub fn share(&mut self, part: &str, options: &str, body: &str, text: &mut String) -> String {
        let key = format!("{} {options}\n{body}", self.look);
        if let Some(name) = self.models.get(&key) {
            return name.clone();
        }
        let part = format!("{}{part}", self.name);
        let n = self.taken.entry(part.clone()).or_default();
        *n += 1;
        let name = if *n == 1 { part } else { format!("{part}_{n}") };
        *text += &format!("model {name}{options}\n{}end\n", slim(options, body));
        self.models.insert(key, name.clone());
        name
    }
    fn solid(&mut self, part: &str, body: &str, text: &mut String) -> String {
        let n = body.lines().count().min(256);
        self.share(part, &format!(" colliders={n}"), body, text)
    }
}

/// The drawings of one room.
pub(super) struct Sheet<'a> {
    pub kit: Kit<'a>,
    pub placed: Arc<Vec<Placed>>,
}
impl<'a> Sheet<'a> {
    fn new(
        site: &'a Site,
        room: &Room<'a>,
        quality: Quality,
        windows: &'a str,
        (own, lamps, [bowls, hinged, dim], overhang, large): (
            [bool; 2],
            usize,
            [bool; 3],
            f64,
            f64,
        ),
        old: &Drafts,
    ) -> Result<Self> {
        let set = Setup {
            windows,
            ..room.set
        };
        let mut kit = Kit::new(site, room.style, quality, room.size, set)?;
        // Nothing may stand before a second door or on the way to the stairs.
        let busy = !room.free.is_empty() || room.openings.iter().any(|o| room.local(o.side) == 2);
        kit.doors = if busy { 2 } else { 1 };
        kit.entries = Some(own);
        kit.overhang = overhang;
        kit.large = large;
        kit.bowls = bowls;
        kit.hinged = hinged;
        kit.dim = dim;
        kit.boxes = room.boxes;
        kit.place = Place {
            covered: room.covered,
            raised: room.raised,
            passage: room.passage,
            z: room.at[2],
            ..Place::default()
        };
        if room.covered || room.set.roof != "open" {
            kit.hang(lamps, &room.climbs());
        }
        let placed = old.hall(&mut kit, set, Self::copies);
        Ok(Self { kit, placed })
    }
    /// The copies that a drawn hall consists of.
    pub fn copies(kit: &Kit<'_>) -> Vec<Placed> {
        let mut placed = vec![];
        for line in kit.text.lines() {
            let w: Vec<_> = line.split_ascii_whitespace().collect();
            // The slab has no name. It is built below.
            let Some(model) = kit.models.iter().position(|m| m.0 == w[1]) else {
                continue;
            };
            let read = |s: &str| {
                let mut v = s.split(',').filter_map(|v| v.parse::<f64>().ok());
                [v.next().unwrap_or(0.), v.next().unwrap_or(0.)]
            };
            let yaw = w
                .last()
                .and_then(|s| s.strip_prefix("yaw="))
                .and_then(|s| s.parse::<f64>().ok())
                .unwrap_or(0.)
                .rem_euclid(360.);
            let (n, at, step) = if w[0] == "row" {
                (w[2].parse().unwrap_or(1), read(w[3]), read(w[4]))
            } else {
                (1, read(w[2]), [0.; 2])
            };
            placed.extend((0..n).map(|i| Placed {
                model,
                at: [0, 1].map(|k| at[k] + i as f64 * step[k]),
                yaw,
            }));
        }
        placed
    }
    /// The bay of a part of a side wall: right is 1, left 3.
    pub fn bay(&self, p: &Placed) -> Option<(usize, usize)> {
        let k = &self.kit;
        let near = |a: f64, b: f64| (a - b).abs() < 1e-4;
        let side = if near(p.at[0], k.half[0]) && near(p.yaw, 270.) {
            (1, k.half[1] - p.at[1])
        } else if near(p.at[0], -k.half[0]) && near(p.yaw, 90.) {
            (3, k.half[1] + p.at[1])
        } else {
            return None;
        };
        if k.between.contains(&k.models[p.model].0) {
            return None;
        }
        Some((side.0, (side.1 / k.bay).round().max(0.) as usize))
    }
    /// The end wall of a part: near is 0, far 2.
    fn end(&self, p: &Placed) -> Option<usize> {
        let k = &self.kit;
        let name = k.models[p.model].0.as_str();
        if !k.across.iter().any(|a| a == name)
            && !["Strip", "Panel", "NookL", "NookR"].contains(&name)
        {
            return None;
        }
        let near = |a: f64, b: f64| (a - b).abs() < 1e-4;
        if near(p.at[1], -k.half[1]) && near(p.yaw, 180.) {
            Some(0)
        } else if near(p.at[1], k.half[1]) && near(p.yaw, 0.) {
            Some(2)
        } else {
            None
        }
    }
}

/// Positions along a wall, from where X starts on it.
fn along(kit: &Kit<'_>, side: usize, [x, y]: [f64; 2]) -> f64 {
    let out = kit.half[0] + kit.thick;
    match side {
        0 => out - x,
        1 => kit.half[1] - y,
        2 => out + x,
        _ => kit.half[1] + y,
    }
}
/// The point on a wall after `s` metres, `out` metres behind its face, and
/// the turn of a model there.
fn on_wall(kit: &Kit<'_>, side: usize, s: f64, out: f64) -> ([f64; 2], f64) {
    let ([x, y], e) = (kit.half, kit.half[0] + kit.thick);
    match side {
        0 => ([e - s, -y - out], 180.),
        1 => ([x + out, y - s], 270.),
        2 => ([s - e, y + out], 0.),
        _ => ([-x - out, s - y], 90.),
    }
}

/// How far a roof may reach at its near and far end, and where it runs into
/// the slope of another one.
type Roofs = ([f64; 2], [Option<[f64; 2]>; 2]);
/// Rooms behind each wall of a hall: their range along it and their height.
type Near = [Vec<([f64; 2], f64)>; 4];
/// A doorway in the frame of its wall and the piece of wall drawn with it.
struct Cut {
    side: usize,
    from: f64,
    to: f64,
    /// None is a plain wall behind stairs.
    hole: Option<Hole>,
    outside: bool,
}

impl Plan<'_> {
    /// Rooms that stand on this one.
    fn over(&self, i: usize) -> Vec<Rect> {
        let r = &self.rooms[i];
        let stands = |o: &&Room<'_>| {
            let space = o.at[2] - r.at[2] - r.size[2];
            (0. ..2.).contains(&space) && r.outer().hits(o.outer())
        };
        let list = self.rooms.iter().filter(stands);
        list.map(Room::outer).collect()
    }
    /// How far the roof of a room may rise above its named height, where it
    /// ends at a higher wall.
    fn crest(&self, i: usize) -> f64 {
        let r = &self.rooms[i];
        let [width, depth, height] = r.size;
        let up = 0.025 * width;
        let flat = (0.025 * width).clamp(0.2, 1.) + 0.1;
        match r.set.roof {
            _ if r.covered => 0.5,
            "open" => 0.1,
            "pitched" => (0.3 * width).min(0.26 * height).max(0.3) + 0.6 + up,
            "vault" => 0.7 + up,
            "beams" if r.style.name == "industrial" => {
                let bays = r.style.grid(r.size, &r.set)[1];
                let beams = (0.07 * width).clamp(0.3, 3.).min(0.2 * height);
                // Saw teeth stand on the beams.
                let teeth = (0.46 * depth / bays as f64).clamp(0.9, 3.);
                beams + 0.46 + if width >= 6. { teeth } else { 0. }
            }
            _ => flat,
        }
    }
    /// What the roof of a room meets at both ends.
    fn roofs(&self, i: usize) -> Roofs {
        let r = &self.rooms[i];
        let mut out: Roofs = ([f64::INFINITY; 2], [None; 2]);
        for side in 0..4 {
            let l = r.local(side);
            if l % 2 == 1 {
                continue;
            }
            for (j, [a, b]) in self.neighbours(i, side, 0.05) {
                let o = &self.rooms[j];
                let top = o.at[2] - r.at[2] + o.size[2];
                let level = top >= r.size[2] - 0.05;
                // A lower room lets the roof hang over it.
                if level || top + 1. > r.size[2] {
                    let deep = if r.caps[l / 2] {
                        r.thick
                    } else {
                        0.4 * o.thick
                    };
                    out.0[l / 2] = deep;
                }
                let [c, d] = {
                    let [p, q, s, t] = r.outer().0;
                    if side % 2 == 0 { [p, q] } else { [s, t] }
                };
                let across = o.local((side + 2) % 4) % 2 == 1;
                let whole = a - 1e-3 <= c && d <= b + 1e-3;
                let same = o.style.name == r.style.name && !o.covered && o.set.roof != "open";
                if level && across && whole && same {
                    out.1[l / 2] = Some([neat(top), neat(o.size[0])]);
                }
            }
        }
        out
    }
}

impl Area {
    /// A whole building. `lines` are those between `building` and `end`.
    pub(in crate::script::catalog) fn building(
        &mut self,
        tail: &str,
        lines: &[(usize, &str)],
    ) -> Result<()> {
        let mut w = Words::parse(tail, self.unit)?;
        let name = w.name()?;
        if name.len() > 20 {
            return Err(error("use a name of at most 20 characters for a building"));
        }
        let high = super::super::plots::high(tail);
        let mut site = Site::parse(&mut w, name)?;
        let base = match w.pop("base") {
            Some(s) => self.unit.len(s)?,
            None => 0.,
        };
        let usual = w.pop("furnish");
        let ruin = w.limited("ruin", 0., 0., 1.)?;
        let decay = if ruin > 0. { w.pop("seed") } else { None };
        let lit = ruin > 0. && w.flag("lit")?;
        let decay = decay.map_or(Ok(self.world_seed), crate::script::compile::to_seed)?;
        let hinged = w.flag("doors")?;
        let styles = self.styles.clone();
        let mut plan = Plan::parse(&mut w, lines, &styles)?;
        w.finish()?;
        if !(0. ..=3.).contains(&base) {
            return Err(error("base takes 0 to 3 metres"));
        }
        let door = plan.entrance.as_ref().map_or(0, |e| e.0);
        if base > 0. && !plan.rooms[door].style.hooks.terrace {
            return Err(error(
                "only temple and desert have steps for base=, leave it out",
            ));
        }
        let header = self.line;
        let ask = plan.ask(base, self.sparse);
        site.at.z += base;
        let land = self.settle(&mut site, high, &ask)?;
        self.lift = if land.is_some() { base } else { site.at.z };
        if land.is_some() {
            // Behind the walls of a cellar lies earth.
            for r in plan.rooms.iter_mut().filter(|r| r.at[2] < -base - 1.) {
                r.set.windows = "none";
            }
        }
        if self.sparse {
            // Winding stairs need walls whose boxes stay close to them.
            let winds = |i: usize| plan.spirals.iter().any(|s| i == s.lower || i == s.upper);
            let round: Vec<_> = (0..plan.rooms.len()).map(winds).collect();
            for (r, _) in plan.rooms.iter_mut().zip(round).filter(|(_, w)| !w) {
                r.boxes = 60;
            }
        }
        self.frames
            .push([header, lines.last().map_or(header, |l| l.0)]);
        let mut shelf = Shelf {
            name: name.to_owned(),
            look: String::new(),
            models: std::mem::take(&mut self.parts),
            taken: BTreeMap::new(),
            old: self.drafts.clone(),
        };
        if ruin > 0. {
            self.falling = super::super::spaces::crumble(ruin, decay, lit, &site);
            self.emit(&self.falling.clone())?;
        }
        let lights = self.share_lamps(&plan);
        for (i, lit) in lights.iter().enumerate() {
            self.line = plan.rooms[i].line;
            // Lamps of all rooms come before bowls in their corners.
            let later: usize = lights[i..].iter().map(|l| l[1]).sum();
            let bowls = lit[1] > 0 && self.left_lamps() >= later + CORNERS;
            if plan.rooms[i].gate.is_some() {
                self.raise_gate(&site, &plan, i, &mut shelf)?;
            } else if plan.rooms[i].round.is_some() {
                self.raise_round(&site, &plan, i, (lit[1], hinged), &mut shelf)?;
            } else {
                self.raise(&site, &plan, i, (*lit, bowls, hinged), &mut shelf)?;
            }
        }
        for s in &plan.stairs {
            self.line = s.line;
            self.stairs(&site, &plan, s, &mut shelf)?;
        }
        self.parts = shelf.models;
        if ruin > 0. {
            self.falling.clear();
            self.emit("crumble off")?;
        }
        for r in &plan.rooms {
            if let Some(kind) = r.furnish.or(usual) {
                self.wish(r.line, &r.name, kind)
                    .map_err(|e| e.detail("line", r.line))?;
            }
        }
        self.line = header;
        self.zones(&site, &plan)?;
        self.houses.push(plan.house(&site, base));
        if let Some(land) = land {
            return self.overview(land, &site);
        }
        // Look into the building from its entrance.
        let (i, side) = plan.entrance.map_or((0, 0), |(i, o)| (i, o.side));
        let r = &plan.rooms[i];
        let mut view = Site {
            id: String::new(),
            at: Vec3::ZERO,
            yaw: site.yaw + 90. * side as f64,
        };
        let [a, b, c, d] = r.inner().0;
        let mid = [0.5 * (a + b), 0.5 * (c + d)];
        let p = site.turn(mid[0], mid[1]);
        view.at = site.at + Vec3::new(p[0], p[1], r.at[2]);
        let [w, l] = if side % 2 == 0 {
            [b - a, d - c]
        } else {
            [d - c, b - a]
        };
        if r.gate.is_some() {
            return self.stand(&view, [3.2, -0.5 * l - 6.5, 1.7], [0., -0.2 * l, 0.9], 55.);
        }
        if r.round.is_some() {
            // Stairs fill the way in, and a tower looks best from outside.
            let tops = plan
                .rooms
                .iter()
                .filter(|o| o.name.starts_with(r.name.as_str()));
            let high = tops.fold(0., |h, o| f64::max(h, o.at[2] - r.at[2] + o.size[2])) + 0.3 * w;
            let far = 0.5 * w + 1.25 * high;
            return self.stand(
                &view,
                [0.45 * far, -far, 1.7],
                [0., -0.4 * w, 0.52 * high],
                58.,
            );
        }
        self.welcome(&view, [w, l, r.size[2]])
    }

    /// How many lamps of a building give light, bowls in its corners aside.
    pub(in crate::script::catalog) fn lit(
        &self,
        tail: &str,
        lines: &[(usize, &str)],
    ) -> Result<usize> {
        let mut w = Words::parse(tail, self.unit)?;
        let name = w.name()?;
        Site::parse(&mut w, name)?;
        w.pop("base");
        w.pop("furnish");
        let plan = Plan::parse(&mut w, lines, &self.styles)?;
        Ok(self.share_lamps(&plan).iter().map(|l| l[1]).sum())
    }

    /// Lamps that hang in each room and those that give light. The largest
    /// rooms come first where the scene has fewer lights.
    fn share_lamps(&self, plan: &Plan<'_>) -> Vec<[usize; 2]> {
        let mut list: Vec<_> = plan
            .rooms
            .iter()
            .map(|r| {
                let [w, d, _] = r.size;
                let usual = if r.set.roof == "open" && !r.covered {
                    0
                } else {
                    ((d / (1.6 * w)).round() as usize).clamp(1, 3)
                };
                [r.lamps.unwrap_or(usual), 0]
            })
            .collect();
        let mut order: Vec<_> = (0..list.len()).collect();
        let area = |i: &usize| {
            let r = &plan.rooms[*i];
            // A lamp named in the script is never the one to miss.
            let named = if r.lamps.is_some() { 1e6 } else { 0. };
            named + r.size[0] * r.size[1] * if r.passage { 0.4 } else { 1. }
        };
        order.sort_by(|a, b| area(b).total_cmp(&area(a)).then(a.cmp(b)));
        let mut left = self.left_lamps();
        for round in 0..4 {
            for &i in &order {
                if left > 0 && list[i][0] > round {
                    list[i][1] += 1;
                    left -= 1;
                }
            }
        }
        list
    }

    fn raise(
        &mut self,
        site: &Site,
        plan: &Plan<'_>,
        index: usize,
        ([hung, lit], bowls, hinged): ([usize; 2], bool, bool),
        shelf: &mut Shelf,
    ) -> Result<()> {
        let r = &plan.rooms[index];
        self.enter(r, shelf)?;
        let spot = Spot {
            site,
            at: r.at,
            yaw: if r.turn { 90. } else { 0. },
        };
        let blank = Site {
            id: String::new(),
            at: Vec3::ZERO,
            yaw: 0.,
        };
        // Rooms beside this one, by side of the hall.
        let mut beside: Near = Default::default();
        let mut crests: [Vec<f64>; 4] = Default::default();
        let mut overhang = f64::INFINITY;
        for side in 0..4 {
            for (j, range) in plan.neighbours(index, side, 0.05) {
                let o = &plan.rooms[j];
                overhang = overhang.min(0.6 * o.thick);
                let top = o.at[2] - r.at[2] + o.size[2];
                beside[r.local(side)].push((range, top));
                crests[r.local(side)].push(top + plan.crest(j));
            }
        }
        let own = [0, 2].map(|s| r.openings.iter().any(|o| o.own && r.local(o.side) == s));
        // Twenty rooms have to fit into one world, a cottage may be finer.
        let ground: f64 = plan.rooms.iter().map(|r| r.size[0] * r.size[1]).sum();
        let large = (ground / 350.).sqrt().clamp(1., 1.7);
        let dim = self.uses("lamp");
        let opts = (own, hung, [bowls, hinged, dim], overhang, large);
        let main = Sheet::new(&blank, r, self.quality, r.set.windows, opts, &shelf.old)?;
        let closed = (r.set.windows != "none" && beside.iter().any(|b| !b.is_empty()))
            .then(|| Sheet::new(&blank, r, self.quality, "none", opts, &shelf.old))
            .transpose()?;
        let kit = &main.kit;
        let mut near: Near = Default::default();
        for side in 0..4 {
            let l = r.local(side);
            near[l] = beside[l]
                .iter()
                .map(|&([a, b], top)| {
                    let at = |v: f64| {
                        let p = if side % 2 == 0 {
                            [v, r.at[1]]
                        } else {
                            [r.at[0], v]
                        };
                        along(kit, l, r.within(p))
                    };
                    let (a, b) = (at(a), at(b));
                    ([a.min(b), a.max(b)], top)
                })
                .collect();
        }
        let mut cuts = Self::cuts(r, kit);
        // Passages show the back of the walls where they end.
        let mut ways = vec![];
        for side in 0..4 {
            let l = r.local(side);
            for ((j, _), ([a, b], top)) in plan.neighbours(index, side, 0.05).iter().zip(&near[l]) {
                let o = &plan.rooms[*j];
                if o.passage && r.at[2] == o.at[2] {
                    ways.push((l, [a + o.thick, b - o.thick, *top]));
                }
            }
        }

        // Zones without furniture of the style.
        let mut free: Vec<(Rect, f64)> = vec![];
        for o in r.openings.iter().filter(|o| !o.own) {
            let l = r.local(o.side);
            let p = if o.side % 2 == 0 {
                [o.at, r.at[1]]
            } else {
                [r.at[0], o.at]
            };
            let s = along(kit, l, r.within(p));
            let half = o.hole.half - 0.02;
            let ([a, b], _) = on_wall(kit, l, s - half, kit.thick);
            let ([c, d], _) = on_wall(kit, l, s + half, -1.1);
            let zone = Rect([a.min(c), a.max(c), b.min(d), b.max(d)]);
            free.push((zone, HEAD));
        }
        for z in &r.free {
            let high = if r.up.is_empty() {
                HEAD
            } else {
                r.size[2] - 0.05
            };
            free.push((r.within_rect(*z), high));
        }
        free.extend(r.bare.iter().map(|z| (r.within_rect(z.grow(-0.4)), HEAD)));
        let wells = r.up.iter().map(|w| r.within_rect(*w)).collect::<Vec<_>>();
        let holes = r.down.iter().map(|w| r.within_rect(*w)).collect::<Vec<_>>();

        // Whether a copy stands on a way that must stay free.
        let blocks = |boxes: &[[[f64; 3]; 2]], p: &Placed, name: &str| {
            boxes.iter().any(|[a, b]| {
                let r = p.rect(a, b);
                // Plates of a ceiling only leave the opening free.
                name != "Ceiling"
                    && free
                        .iter()
                        .any(|(z, high)| a[2] < *high && b[2] > 0.15 && r.hits(*z))
                    || ["Lamp", "Ceiling"].contains(&name) && wells.iter().any(|w| w.hits(r))
            })
        };
        // A wall with a bench or a console gives way to a plain one there.
        let bodies: Vec<_> = (kit.models.iter())
            .map(|m| shelf.old.extents(&m.1))
            .collect();
        for p in main.placed.iter() {
            let (name, _) = &kit.models[p.model];
            let body = &bodies[p.model];
            let (side, from, to) = match (name.as_str(), main.bay(p), main.end(p)) {
                ("Bay", Some((side, i)), _) => (side, i as f64 * kit.bay, (i + 1) as f64 * kit.bay),
                ("End" | "Back", _, Some(side)) if r.caps[side / 2] => (side, 0., kit.end_length()),
                _ => continue,
            };
            let taken = cuts
                .iter()
                .any(|c| c.side == side && c.from < to - 1e-3 && from + 1e-3 < c.to);
            // Nor may the deep benches there narrow the way beside stairs.
            let narrow = r.style.name == "nordic" && {
                let mut deep = body
                    .iter()
                    .filter(|[a, b]| a[1] < -0.3 && a[2] < HEAD && b[2] > 0.15);
                deep.any(|[a, b]| {
                    let bench = p.rect(a, b);
                    let mut lanes = r.free.iter().map(|z| r.within_rect(*z).grow(1.3));
                    lanes.any(|z| z.hits(bench))
                })
            };
            if !taken && (blocks(body, p, name) || narrow) {
                cuts.push(Cut {
                    side,
                    from,
                    to,
                    hole: None,
                    outside: false,
                });
            }
        }

        let (mut models, mut lines) = (String::new(), String::new());
        let has_cut = |side: usize, a: f64, b: f64| {
            cuts.iter()
                .any(|c| c.side == side && c.from < b - 1e-3 && a + 1e-3 < c.to)
        };
        let sheets = [Some(&main), closed.as_ref()];
        for (which, sheet) in sheets.into_iter().enumerate() {
            let Some(sheet) = sheet else { continue };
            let k = &sheet.kit;
            let boxes: Vec<_> = (k.models.iter()).map(|m| shelf.old.extents(&m.1)).collect();
            let mut names: Vec<Option<String>> = vec![None; k.models.len()];
            for p in sheet.placed.iter() {
                let (name, body) = &k.models[p.model];
                let name = name.as_str();
                // The drawing without windows only gives walls beside rooms.
                let mut from = 0;
                if let Some((side, i)) = sheet.bay(p) {
                    let [a, b] = [i as f64 * k.bay, (i + 1) as f64 * k.bay];
                    if has_cut(side, a, b) && !CREST.contains(&name) {
                        continue;
                    }
                    if near[side]
                        .iter()
                        .any(|([c, d], _)| *c < b - 1e-3 && a + 1e-3 < *d)
                    {
                        from = 1;
                    }
                } else if let Some(side) = sheet.end(p) {
                    if !r.caps[side / 2] {
                        continue;
                    }
                    if has_cut(side, 0., f64::MAX) && !ABOVE.contains(&name) {
                        continue;
                    }
                    if !near[side].is_empty() {
                        from = 1;
                    }
                }
                if closed.is_none() {
                    from = 0;
                }
                if from != which || r.covered && CREST.contains(&name) {
                    continue;
                }
                if blocks(&boxes[p.model], p, name) {
                    continue;
                }
                // The text starts with its name and ends with `end`.
                let text = &body["model ".len() + name.len()..body.len() - "end\n".len()];
                let (options, body) = text.split_once('\n').unwrap_or(("", ""));
                let part = format!("{}{name}", &r.style.prefix[2..]);
                let floor = FLOORS.contains(&name);
                if let Some(rest) = spare(body, p, &holes, floor) {
                    if !rest.is_empty() {
                        let id = shelf.share(&part, options, &rest, &mut models);
                        lines += &spot.put(&id, p.at, 0., p.yaw);
                    }
                    continue;
                }
                let id = names[p.model]
                    .get_or_insert_with(|| shelf.share(&part, options, body, &mut models));
                lines += &spot.put(id, p.at, 0., p.yaw);
            }
        }

        // The hooks draw with a fresh kit of the same measures.
        let mut kit = main.kit;
        kit.place = Place {
            z: r.at[2],
            raised: r.raised,
            covered: r.covered,
            passage: r.passage,
            caps: r.caps,
            near: near.clone(),
            crests,
            above: plan
                .rooms
                .iter()
                .filter(|o| {
                    let gap = o.at[2] - r.at[2] - r.size[2];
                    (0. ..2.).contains(&gap) && r.outer().hits(o.outer())
                })
                .map(|o| r.within_rect(o.outer()).0)
                .collect(),
        };
        let plain = kit.plain();
        // Some styles raise their walls behind a beam or a frieze.
        let tall = |names: &[&str], least: f64| {
            let walls = kit.models.iter().zip(&bodies);
            let walls = walls.filter(|(m, _)| names.contains(&m.0.as_str()));
            let tops = walls.flat_map(|(_, b)| b.iter()).map(|b| b[1][2]);
            tops.fold(least, f64::max)
        };
        let heights = [
            tall(&["End", "Door"], kit.ends_top()),
            tall(&["Bay"], kit.top),
        ];
        let prefix = &r.style.prefix[2..];
        for c in &cuts {
            let end = c.side % 2 == 0;
            let span = Span {
                length: c.to - c.from,
                height: heights[usize::from(!end)],
                thick: kit.thick,
                low: 0.,
                hole: c.hole,
                door: c.hole.is_some(),
                end,
                outside: c.outside,
                at: [
                    c.from,
                    if end {
                        kit.end_length()
                    } else {
                        2. * kit.half[1]
                    },
                ],
                way: ways
                    .iter()
                    .find(|(side, w)| *side == c.side && w[0] < c.to && c.from < w[1])
                    .filter(|_| c.hole.is_some())
                    .map(|(_, [a, b, h])| [a.max(c.from) - c.from, b.min(c.to) - c.from, *h]),
                from: neat(c.from),
                whole: neat(if end {
                    kit.end_length()
                } else {
                    2. * kit.half[1]
                }),
                ..Span::WALL
            };
            let drawn = kit.doorway(&span);
            let (at, yaw) = on_wall(&kit, c.side, c.from, 0.);
            for (part, body, solid) in [("Way", drawn.solid, true), ("Frame", drawn.trim, false)] {
                if body.is_empty() {
                    continue;
                }
                let part = format!("{prefix}{part}");
                let id = if solid {
                    shelf.solid(&part, &body, &mut models)
                } else {
                    shelf.share(&part, "", &body, &mut models)
                };
                lines += &spot.put(&id, at, 0., yaw);
            }
        }
        // What the outside has to know about the rest of the building.
        let place = Around {
            lift: self.lift,
            main: plan.main() == Some(index),
            ..Around::default()
        };
        let mut porch = [0.; 4];
        for o in r.openings.iter().filter(|o| o.outside) {
            let half = if o.own { 0.5 * kit.end_length() } else { 2.4 };
            let range = [o.at - half, o.at + half];
            porch[r.local(o.side)] = plan.open_ground(index, o.side, range, 12.);
        }
        let upper: Vec<_> = plan
            .rooms
            .iter()
            .filter(|o| r.covered && o.at[2] > r.at[2] && o.at[2] < r.at[2] + r.size[2] + 2.)
            .map(|o| r.within_rect(o.outer()))
            .collect();
        // A cellar has no outside.
        let ground = plan.entrance.map_or(0., |(i, _)| plan.rooms[i].at[2]);
        if r.at[2] > ground - 0.5 {
            let over = plan.over(index);
            self.outside(
                (r, &over, plan.roofs(index)),
                &mut kit,
                (place, porch, &upper, &cuts),
                (&near, heights),
                (&spot, shelf),
                (&mut models, &mut lines),
            );
        }

        // Floor below everything, and the ceiling between two storeys.
        let whole = r.within_rect(r.outer());
        let paved = self.quality != Quality::Blockout;
        let deep = if r.raised { 0.5 * STOREY } else { STOREY };
        let top = if paved { -0.015 } else { 0. };
        let body = slabs(&plain.base, &around(whole, &holes), [-deep, top]);
        let id = shelf.solid(&format!("{prefix}Slab"), &body, &mut models);
        lines += &spot.put(&id, [0.; 2], 0., 0.);
        if r.covered {
            let h = r.size[2];
            // The floor of a terrace beside the upper storey.
            let bare = around(whole, &upper);
            if kit.style.hooks.terrace && !bare.is_empty() {
                let top = h + 0.5 * STOREY;
                let body = slabs(&plain.floor, &bare, [top - 0.01, top + 0.02]);
                let id = shelf.share(&format!("{prefix}Terrace"), "", &body, &mut models);
                lines += &spot.put(&id, [0.; 2], 0., 0.);
            }
            let z = [h, h + 0.5 * STOREY];
            let body = slabs(&plain.ceiling, &around(whole, &wells), z);
            let id = shelf.solid(&format!("{prefix}Ceiling"), &body, &mut models);
            lines += &spot.put(&id, [0.; 2], 0., 0.);
            if h >= 2.7 && r.set.roof == "open" {
                let b = (0.012 * r.size[0]).clamp(0.07, 0.2);
                let joists: Vec<_> = (0..=kit.bays)
                    .flat_map(|i| {
                        let y = (i as f64 * kit.bay - kit.half[1])
                            .clamp(b - kit.half[1], kit.half[1] - b);
                        around(Rect([-kit.half[0], kit.half[0], y - b, y + b]), &wells)
                    })
                    .collect();
                let body = slabs(&plain.joist, &joists, [h - 2.2 * b, h]);
                let id = shelf.share(&format!("{prefix}Joists"), "", &body, &mut models);
                lines += &spot.put(&id, [0.; 2], 0., 0.);
            }
        }
        if bowls {
            self.lamps += lit_corners(&kit.models, &lines);
        }
        self.emit(&(models + &lines))?;

        let p = site.turn(r.at[0], r.at[1]);
        let place = Site {
            id: String::new(),
            at: site.at + Vec3::new(p[0], p[1], r.at[2]),
            yaw: site.yaw + spot.yaw,
        };
        let mut panes = vec![];
        for side in [1, 3] {
            for i in 0..kit.bays {
                let [a, b] = [i as f64 * kit.bay, (i + 1) as f64 * kit.bay];
                let shut = near[side]
                    .iter()
                    .any(|([c, d], _)| *c < b - 1e-3 && a + 1e-3 < *d);
                if let Some(h) = kit.light.filter(|_| !shut && !has_cut(side, a, b)) {
                    let [y0, y1] = [a + h.mid - h.half, a + h.mid + h.half]
                        .map(|s| on_wall(&kit, side, s, 0.).0[1]);
                    panes.push(Pane {
                        side,
                        range: [y0.min(y1), y0.max(y1)],
                        sill: h.sill,
                    });
                }
            }
        }
        let doors = r.openings.iter().map(|o| {
            let side = r.local(o.side);
            let p = if o.side % 2 == 0 {
                [o.at, r.at[1]]
            } else {
                [r.at[0], o.at]
            };
            Door {
                side,
                at: r.within(p)[side % 2],
                half: o.hole.half,
                outside: o.outside,
            }
        });
        // A leg of a corridor is open where it meets a room or the next one.
        let open = |k: &usize| self.sparse && r.passage && !r.caps[*k];
        let ends = (0..2).filter(open).map(|k| Door {
            side: 2 * k,
            at: 0.,
            half: 0.7,
            outside: false,
        });
        for o in r.openings.iter().filter(|o| hinged && !o.open) {
            let l = r.local(o.side);
            let p = if o.side % 2 == 0 {
                [o.at, r.at[1]]
            } else {
                [r.at[0], o.at]
            };
            let (at, yaw) = on_wall(&kit, l, along(&kit, l, r.within(p)), 0.);
            let hole = kit.gate.get().filter(|_| o.own).unwrap_or(o.hole);
            let mut gate = kit.passage(&place, (at, yaw), &hole);
            r.look().clone_into(&mut gate.style);
            gate.outside = o.outside;
            gate.room = [shelf.name.clone(), r.name.clone()];
            gate.line = self.line;
            gate.ruin.clone_from(&self.falling);
            self.gates.push(gate);
        }
        let rects = |list: &[Rect]| list.iter().map(|z| r.within_rect(*z).0).collect();
        let floor = Floor {
            at: place.at,
            yaw: place.yaw,
            size: r.size,
            style: r.look().to_owned(),
            house: shelf.name.clone(),
            doors: doors.chain(ends).collect(),
            panes,
            lanes: rects(&r.free),
            holes: rects(&r.down),
            feet: r.feet.iter().map(|p| r.within(*p)).collect(),
            shut: true,
            passage: r.passage,
            apart: if self.sparse { 0.03 } else { 0. },
            ruin: self.falling.clone(),
            ..Floor::default()
        };
        let key = [floor.house.clone(), r.name.clone()];
        self.dwellings.insert(key, floor.clone());
        self.insides.insert(r.name.clone(), floor);
        let lamp = r.style.lamp;
        let high = LAMP * r.size[2];
        self.lamps(lit, &place, r.size, high, lamp.0, lamp.1, &r.climbs())?;
        self.skin = None;
        Ok(())
    }
    /// Define the materials of a room, in its own style if it has one.
    pub(super) fn enter(&mut self, r: &Room<'_>, shelf: &mut Shelf) -> Result<()> {
        shelf.look.clear();
        if let Some((name, own)) = r.own {
            self.wear(name, Some(own.clone()), "hall")?;
            shelf.look.push_str(name);
        }
        if r.style.name == "stone" {
            self.rocks()?;
        }
        self.dress(r.style.name, r.style.prefix, r.style.materials)?;
        let more = r.style.hooks.materials;
        if more.is_empty() {
            return Ok(());
        }
        self.dress(&format!("{} outside", r.style.name), r.style.prefix, more)
    }

    /// Doorways of a hall and the piece of wall that goes with each: whole
    /// bays of a side wall, or the whole end wall.
    fn cuts(r: &Room<'_>, kit: &Kit<'_>) -> Vec<Cut> {
        let mut cuts = vec![];
        for side in 0..4 {
            let mut doors: Vec<_> = r
                .openings
                .iter()
                .filter(|o| !o.own && r.local(o.side) == side)
                .map(|o| {
                    let p = if o.side % 2 == 0 {
                        [o.at, r.at[1]]
                    } else {
                        [r.at[0], o.at]
                    };
                    (along(kit, side, r.within(p)), o)
                })
                .collect();
            doors.sort_by(|a, b| a.0.total_cmp(&b.0));
            let edge = |s: f64, up: bool| {
                if side % 2 == 0 {
                    return if up { kit.end_length() } else { 0. };
                }
                let k = s / kit.bay;
                let k = if up {
                    (k - 1e-6).ceil()
                } else {
                    (k + 1e-6).floor()
                };
                k.clamp(0., kit.bays as f64) * kit.bay
            };
            let mut last = f64::NEG_INFINITY;
            for (i, (s, o)) in doors.iter().enumerate() {
                let need = o.hole.half + 0.25;
                let mut from = edge(s - need, false);
                let mut to = edge(s + need, true);
                // Two doorways in the same bays share the wall between them.
                if from < last {
                    from = last;
                }
                if let Some((next, n)) = doors.get(i + 1) {
                    if edge(next - n.hole.half - 0.25, false) < to {
                        to = 0.5 * (s + o.hole.half + next - n.hole.half);
                    }
                }
                last = to;
                cuts.push(Cut {
                    side,
                    from,
                    to,
                    hole: Some(Hole {
                        mid: s - from,
                        ..o.hole
                    }),
                    outside: o.outside,
                });
            }
        }
        cuts
    }

    /// Everything the style draws outdoors. By default it draws nothing.
    fn outside(
        &self,
        (r, over, roofs): (&Room<'_>, &[Rect], Roofs),
        kit: &mut Kit<'_>,
        (place, porch, upper, cuts): (Around, [f64; 4], &[Rect], &[Cut]),
        (near, heights): (&Near, [f64; 2]),
        (spot, shelf): (&Spot<'_>, &mut Shelf),
        (models, lines): (&mut String, &mut String),
    ) {
        let hooks = kit.style.hooks;
        let prefix = &r.style.prefix[2..];
        // Everything that the drawings of a hook follow from.
        let room = shelf.old.room(kit.describe(r.set));
        let mut set =
            |kit: &mut Kit<'_>, draw: Draw, part: &str, span: &Span, at: [f64; 2], z, yaw| {
                let drawn = shelf.old.draw(room, kit, (draw, part), span);
                // Steps rise towards the wall, seen from its other end.
                let steps = drawn.steps;
                if !steps.is_empty() {
                    let options = " colliders=1 ramp=true";
                    let id = shelf.share(&format!("{prefix}Steps"), options, &steps, models);
                    let (s, c) = libm::sincos(f64::to_radians(yaw));
                    let at = [at[0] + c * span.length, at[1] + s * span.length];
                    *lines += &spot.put(&id, at, z, yaw + 180.);
                }
                for (end, body, solid) in [("", drawn.solid, true), ("Trim", drawn.trim, false)] {
                    if body.is_empty() {
                        continue;
                    }
                    let part = format!("{prefix}{part}{end}");
                    let id = if solid {
                        shelf.solid(&part, &body, models)
                    } else {
                        shelf.share(&part, "", &body, models)
                    };
                    *lines += &spot.put(&id, at, z, yaw);
                }
            };
        let t = kit.thick;
        let out = kit.half[0] + t;
        // Rooms at a corner: the highest one hides its hook.
        let corner = |kit: &Kit<'_>, [e, s]: [usize; 2]| {
            let at = [
                if s == 1 { out } else { -out },
                (kit.half[1] + t) * if e == 2 { 1. } else { -1. },
            ];
            [s, e].map(|side| {
                let v = along(kit, side, at);
                let list = near[side].iter();
                list.filter(|([a, b], _)| *a - 0.1 < v && v < *b + 0.1)
                    .map(|n| n.1)
                    .fold(0., f64::max)
            })
        };
        let edge = |kit: &Kit<'_>, e: usize, s: usize| {
            let [a, b] = corner(kit, [e, s]);
            match r.caps[e / 2] {
                false => Edge::Inside,
                true if a.max(b) < heights[0] => Edge::Corner,
                true => Edge::Blunt,
            }
        };
        for side in 0..4 {
            let end = side % 2 == 0;
            if end && !r.caps[side / 2] {
                continue;
            }
            let height = heights[usize::from(!end)];
            // The corners at the start and at the end of this wall.
            let ends = match side {
                0 => [edge(kit, 0, 1), edge(kit, 0, 3)],
                1 => [edge(kit, 2, 1), edge(kit, 0, 1)],
                2 => [edge(kit, 2, 3), edge(kit, 2, 1)],
                _ => [edge(kit, 0, 3), edge(kit, 2, 3)],
            };
            // Bays with their window, then the pieces around doorways.
            let long = if end {
                kit.end_length()
            } else {
                2. * kit.half[1]
            };
            let base = Span {
                height,
                thick: t,
                end,
                outside: true,
                whole: neat(long),
                raised: r.raised && r.at[2] > 0.,
                covered: r.covered,
                around: place,
                ..Span::WALL
            };
            // The range above which another room stands.
            let above: Vec<_> = over
                .iter()
                .map(|o| r.within_rect(*o))
                .filter(|o| {
                    let ([x, y], _) = on_wall(kit, side, 0.5 * long, 0.5 * t);
                    let [a, b, c, d] = o.0;
                    let (v, lo, hi) = if end { (y, c, d) } else { (x, a, b) };
                    lo < v && v < hi
                })
                .map(|o| {
                    let [a, b, c, d] = o.0;
                    let [p, q] = [[a, c], [b, d]].map(|p| along(kit, side, p));
                    [p.min(q), p.max(q)]
                })
                .collect();
            let bays = (long / kit.bay).round().max(1.);
            let mut pieces: Vec<(f64, f64, Option<Hole>, bool)> = vec![];
            if end {
                let gate = r
                    .openings
                    .iter()
                    .find(|o| o.own && r.local(o.side) == side)
                    .and_then(|_| kit.gate.get());
                // A free end wall may have a window of the style instead.
                let view = kit.view.filter(|_| near[side].is_empty());
                let door = gate.is_some();
                let gate = gate.or(view);
                let n = (long / kit.bay).round().max(1.);
                match gate {
                    // The bay of the entrance lies in the middle.
                    Some(g) => {
                        let half = (g.half + 0.4).max(0.5 * kit.bay).min(0.5 * long);
                        let rest = 0.5 * long - half;
                        let n = (rest / kit.bay).round().max(1.);
                        for i in 0..n as usize {
                            let [a, b] = [i, i + 1].map(|i| rest * i as f64 / n);
                            pieces.push((a, b, None, false));
                            pieces.push((long - b, long - a, None, false));
                        }
                        pieces.push((rest, long - rest, Some(g), door));
                    }
                    None => pieces.extend((0..n as usize).map(|i| {
                        let [a, b] = [i, i + 1].map(|i| long * i as f64 / n);
                        (a, b, None, false)
                    })),
                }
            } else {
                pieces.extend((0..kit.bays).map(|i| {
                    let a = i as f64 * kit.bay;
                    let hole = kit.light.map(|h| Hole {
                        mid: a + h.mid,
                        ..h
                    });
                    (a, a + kit.bay, hole, false)
                }));
            }
            let mine: Vec<_> = cuts.iter().filter(|c| c.side == side).collect();
            for c in &mine {
                pieces.retain(|p| p.1 <= c.from + 1e-6 || c.to <= p.0 + 1e-6);
                let hole = c.hole.filter(|_| c.outside).map(|h| Hole {
                    mid: c.from + h.mid,
                    ..h
                });
                pieces.push((c.from, c.to, hole, c.outside));
            }
            for (a, b, hole, door) in pieces {
                // Another room may hide a part of the piece.
                let mut marks = vec![a, b];
                for ([c, d], _) in &near[side] {
                    marks.extend(
                        [*c, *d]
                            .into_iter()
                            .filter(|v| a + 0.02 < *v && *v < b - 0.02),
                    );
                }
                if r.covered {
                    let ends = above.iter().flatten().copied();
                    marks.extend(ends.filter(|v| a + 0.3 < *v && *v < b - 0.3));
                }
                marks.sort_by(f64::total_cmp);
                // Two neighbours may end at the same place.
                marks.dedup_by(|b, a| *b - *a < 0.02);
                for m in marks.windows(2) {
                    // A wide entrance leaves nothing beside it.
                    if m[1] - m[0] < 0.01 {
                        continue;
                    }
                    let mid = 0.5 * (m[0] + m[1]);
                    let hides = |([c, d], _): &&([f64; 2], f64)| *c < mid && mid < *d;
                    let low = near[side]
                        .iter()
                        .filter(hides)
                        .map(|n| n.1)
                        .fold(0., f64::max);
                    if low >= height - 0.05 {
                        continue;
                    }
                    let crest = near[side]
                        .iter()
                        .zip(&kit.place.crests[side])
                        .filter(|(n, _)| hides(n))
                        .map(|(_, z)| *z)
                        .fold(0., f64::max);
                    let whole = m.len() == 2 && m[0] == a && m[1] == b && low == 0.;
                    let span = Span {
                        length: neat(m[1] - m[0]),
                        low: neat(low),
                        crest: neat(crest),
                        hole: hole.filter(|_| whole).map(|h| Hole {
                            mid: neat(h.mid - a),
                            ..h
                        }),
                        door: door && whole,
                        at: [neat(m[0]), long],
                        from: neat(m[0]),
                        reach: [0, 1].map(|k| {
                            let last = [m[0], long - m[1]][k] < 1e-6;
                            // The right wall runs from the far end to the near one.
                            let k = if side == 1 { 1 - k } else { k };
                            if last && !end { roofs.0[k] } else { 0. }
                        }),
                        deck: r.covered && !above.iter().any(|[c, d]| *c < mid && mid < *d),
                        around: Around {
                            porch: if door && whole { neat(porch[side]) } else { 0. },
                            ends: [
                                if m[0] < 1e-6 { ends[0] } else { Edge::Inside },
                                if m[1] > long - 1e-6 {
                                    ends[1]
                                } else {
                                    Edge::Inside
                                },
                            ],
                            bay: [
                                ((mid / long * bays) as usize).min(bays as usize - 1),
                                bays as usize,
                            ],
                            over: {
                                let ([x, y], _) = on_wall(kit, side, mid, t - 0.4);
                                let p = Rect([x - 0.01, x + 0.01, y - 0.01, y + 0.01]);
                                upper.iter().any(|u| u.hits(p))
                            },
                            ..place
                        },
                        ..base
                    };
                    let (at, yaw) = on_wall(kit, side, m[0], t);
                    if let Some(draw) = hooks.facade {
                        set(kit, draw, "Facade", &span, at, 0., yaw);
                    }
                    // Beside a room of about this height two roofs meet instead.
                    let hangs = !end && !r.covered && low < height - 0.6;
                    if let Some(draw) = hooks.eaves.filter(|_| hangs) {
                        set(kit, draw, "Eaves", &span, at, 0., yaw);
                    }
                }
            }
            if let Some(draw) = hooks.gable.filter(|_| end && !r.covered) {
                let low = near[side].iter().map(|n| n.1).fold(0., f64::max);
                if low < height {
                    let y = (kit.half[1] + t) * (side as f64 - 1.);
                    let beside = [(side + 1) % 4, (side + 3) % 4].map(|next| {
                        let v = along(kit, next, [0., y]);
                        let near = near[next].iter();
                        let near = near.filter(|([a, b], _)| *a - 0.1 < v && v < *b + 0.1);
                        neat(near.map(|n| n.1).fold(0., f64::max))
                    });
                    let span = Span {
                        length: long,
                        low,
                        door: r.openings.iter().any(|o| r.local(o.side) == side),
                        ends: [side == 0, side == 2],
                        at: [0., long],
                        beside,
                        around: Around {
                            porch: neat(porch[side]),
                            beside: if side == 0 {
                                [corner(kit, [0, 1])[0], corner(kit, [0, 3])[0]]
                            } else {
                                [corner(kit, [2, 3])[0], corner(kit, [2, 1])[0]]
                            },
                            ..place
                        },
                        ..base
                    };
                    let (at, yaw) = on_wall(kit, side, 0., t);
                    set(kit, draw, "GableOut", &span, at, 0., yaw);
                }
            }
        }
        let base = Span {
            height: heights[0],
            thick: t,
            end: true,
            outside: true,
            raised: r.raised && r.at[2] > 0.,
            covered: r.covered,
            around: place,
            ..Span::WALL
        };
        if let Some(draw) = hooks.corner {
            // Each corner with the sides that meet there.
            let y = kit.half[1] + t;
            for (at, yaw, [e, s]) in [
                ([out, y], 0., [2, 1]),
                ([-out, y], 90., [2, 3]),
                ([-out, -y], 180., [0, 3]),
                ([out, -y], 270., [0, 1]),
            ] {
                if !r.caps[e / 2] {
                    continue;
                }
                let [a, b] = corner(kit, [e, s]);
                let low = a.max(b);
                if low < base.height {
                    // X of the corner runs along the end wall or the side wall.
                    let beside = if yaw % 180. == 0. { [a, b] } else { [b, a] };
                    let [x, y] = at.map(|v| v - v.signum() * 0.4);
                    let p = Rect([x - 0.01, x + 0.01, y - 0.01, y + 0.01]);
                    let place = Around {
                        beside,
                        over: upper.iter().any(|u| u.hits(p)),
                        ..place
                    };
                    let span = Span {
                        low,
                        around: place,
                        ..base
                    };
                    set(kit, draw, "Corner", &span, at, 0., yaw);
                }
            }
        }
        if let Some(draw) = hooks.roof.filter(|_| !r.covered) {
            let span = Span {
                length: kit.bay,
                height: kit.top,
                end: false,
                whole: 2. * kit.half[1],
                ..base
            };
            // An end wall below the roof, with its gable or behind a higher room.
            let end = |e: usize| {
                let tops = near[e].iter().map(|n| n.1);
                match r.caps[e / 2] {
                    false => Edge::Inside,
                    true if tops.fold(0., f64::max) < heights[0] => Edge::Corner,
                    true => Edge::Blunt,
                }
            };
            let [first, last] = [end(0), end(2)];
            for i in 0..kit.bays {
                let y = i as f64 * kit.bay - kit.half[1];
                let edges = [
                    if i == 0 { first } else { Edge::Inside },
                    if i + 1 == kit.bays {
                        last
                    } else {
                        Edge::Inside
                    },
                ];
                let place = Around {
                    ends: edges,
                    bay: [i, kit.bays],
                    ..place
                };
                let last = [i == 0, i + 1 == kit.bays];
                let span = Span {
                    from: neat(i as f64 * kit.bay),
                    ends: [r.caps[0] && last[0], r.caps[1] && last[1]],
                    at: [i as f64 * kit.bay, 2. * kit.half[1]],
                    reach: [0, 1].map(|k| if last[k] { roofs.0[k] } else { 0. }),
                    valley: [0, 1].map(|k| roofs.1[k].filter(|_| last[k])),
                    beside: [3, 1].map(|side| {
                        let [a, b] = [y, y + kit.bay].map(|y| along(kit, side, [0., y]));
                        let [a, b] = [a.min(b), a.max(b)];
                        let near = near[side].iter();
                        let near = near.filter(|([c, d], _)| *c < b - 0.01 && a + 0.01 < *d);
                        neat(near.map(|n| n.1).fold(0., f64::max))
                    }),
                    around: place,
                    ..span
                };
                set(kit, draw, "RoofOut", &span, [0., y], 0., 0.);
            }
        }
        if let Some(draw) = hooks.below.filter(|_| !r.raised) {
            for i in 0..kit.bays {
                let y = i as f64 * kit.bay;
                let span = Span {
                    length: kit.bay,
                    height: kit.top,
                    end: false,
                    at: [y, 2. * kit.half[1]],
                    ..base
                };
                set(kit, draw, "Below", &span, [0., y - kit.half[1]], 0., 0.);
            }
        }
        if let Some(draw) = hooks.whole {
            let span = Span {
                length: 2. * kit.half[1],
                height: heights[0].max(heights[1]),
                ..base
            };
            set(kit, draw, "Outside", &span, [0.; 2], 0., 0.);
        }
    }

    /// Steps with a smooth ramp for collisions, and a rail around the opening.
    fn stairs(
        &mut self,
        site: &Site,
        plan: &Plan<'_>,
        s: &Stairs,
        shelf: &mut Shelf,
    ) -> Result<()> {
        let r = &plan.rooms[s.lower];
        self.enter(r, shelf)?;
        let blank = Site {
            id: String::new(),
            at: Vec3::ZERO,
            yaw: 0.,
        };
        let kit = Kit::new(&blank, r.style, self.quality, r.size, r.set)?;
        let p: Plain = kit.plain();
        let prefix = &r.style.prefix[2..];
        let spot = Spot {
            site,
            at: [s.at[0], s.at[1], r.at[2]],
            yaw: 90. * s.quarter as f64,
        };
        let (mut models, mut lines) = (String::new(), String::new());
        let n = if s.turns { s.steps / 2 } else { s.steps };
        let step = s.rise / s.steps as f64;
        let (run, w) = (s.run(), s.width);
        // Styles with a side of their own close the space below the steps with
        // it, in front of a core. Beside a wall nobody would see it.
        let side = r.style.hooks.side.filter(|_| kit.q != Quality::Blockout);
        let [far, long] = s.footprint();
        let seen = |x: f64, y: f64| {
            let near = s.rect(Rect([x - 0.45, x + 0.45, y - 0.45, y + 0.45]));
            side.is_some() && r.inner().holds(near)
        };
        let [mx, my] = [0.5 * far, 0.5 * long];
        // Left, right, start and end.
        let open = [
            seen(0., my),
            seen(far, my),
            s.turns && seen(mx, 0.),
            seen(mx, long),
        ];
        let back = open.map(|o| if o { flights::DEEP } else { 0. });
        // The second flight shows its inner side above the first one.
        let inner = side.map_or(0., |_| flights::DEEP);
        let mut flight = String::new();
        for i in 0..n {
            let (y, z) = (i as f64 * s.tread, i as f64 * step);
            let (end, top) = (y + s.tread, z + step - 0.04);
            let low = if side.is_some() { z } else { 0. };
            flight += &block(&p.stairs, [0., y, low], [w, end, top]);
            flight += &block(&p.trim, [-0.01, y - 0.02, top], [w + 0.01, end, z + step]);
        }
        let more = r.style.hooks.steps;
        let more = more.map_or(String::new(), |draw| {
            draw(&kit, [w, run, n as f64 * step], n)
        });
        let steps = format!("{prefix}Steps");
        if !more.is_empty() {
            let id = shelf.share(&steps, "", &more, &mut models);
            lines += &spot.put(&id, [0.; 2], 0., 0.);
        }
        // Below the steps, between `x` across and up to `end`.
        let wedge = |x: [f64; 2], end: f64| {
            if side.is_none() {
                return String::new();
            }
            let top = n as f64 * step * end / run;
            let ring = |x: f64| vec![[x, 0., 0.], [x, end, 0.], [x, end, top]];
            loft(&p.stairs, &[ring(x[0]), ring(x[1])])
        };
        let ramp = " colliders=1 ramp=true";
        let part = format!("{prefix}Flight");
        let body = if s.turns {
            wedge([back[0], w], run)
        } else {
            wedge([back[0], w - back[1]], run - back[3])
        };
        let id = shelf.share(&part, ramp, &(flight.clone() + &body), &mut models);
        lines += &spot.put(&id, [0.; 2], 0., 0.);
        let mid = n as f64 * step;
        if s.turns {
            let landing = format!("{prefix}Landing");
            let slab = block(&p.trim, [0., run, mid - 0.04], [far, run + w, mid]);
            if side.is_some() {
                // One box each, as large as its slab or its foot.
                let mut put = |body: String| {
                    let id = shelf.share(&landing, " colliders=1", &body, &mut models);
                    lines += &spot.put(&id, [0.; 2], 0., 0.);
                };
                let [a, b] = [
                    [back[0], run, 0.],
                    [far - back[1], long - back[3], mid - 0.04],
                ];
                put(block(&p.stairs, a, b) + &slab);
                let a = [w + GAP + inner, back[2], 0.];
                let body = block(&p.stairs, a, [far - back[1], run, mid]);
                let foot = block(&p.stairs, [w + GAP, 0., 0.], [far, run, 0.02]);
                put(foot + &body);
            } else {
                let mut body = block(&p.stairs, [0., run, 0.], [far, run + w, mid - 0.04]);
                body += &slab;
                // The second flight stands on a wall.
                body += &block(&p.stairs, [w + GAP, 0., 0.], [far, run, mid]);
                let id = shelf.solid(&landing, &body, &mut models);
                lines += &spot.put(&id, [0.; 2], 0., 0.);
            }
            let end = run - back[2];
            let id = shelf.share(
                &part,
                ramp,
                &(flight + &wedge([back[1], w - inner], end)),
                &mut models,
            );
            lines += &spot.put(&id, [far, run], mid, 180.);
            if !more.is_empty() {
                let id = shelf.share(&steps, "", &more, &mut models);
                lines += &spot.put(&id, [far, run], mid, 180.);
            }
        }
        if let Some(draw) = side {
            let flat = mid - 0.04;
            let bend = 0.04 * run / mid;
            // The ceiling hides the rest.
            let high = r.size[2];
            // The long sides own the corners, both ends lie between them.
            let across = |x: [f64; 2], z: f64| vec![[x[0], z], [x[1], z]];
            let [left, right] = if s.turns {
                [
                    vec![[0., flat], [w + bend, flat], [long, 0.]],
                    vec![[0., 2. * mid], [run + bend, flat], [long, flat]],
                ]
            } else {
                [vec![[0., mid], [run, 0.]], vec![[0., 0.], [run, mid]]]
            };
            let start = across([inner, w - back[1]], high);
            let between = vec![[0., mid], [run, 2. * mid]];
            let top = if s.turns { flat } else { high };
            let end = across([back[1], far - back[0]], top);
            for (i, (line, at, yaw)) in [
                (left, [0., long], 270.),
                (right, [far, 0.], 90.),
                (start, [w + GAP, 0.], 0.),
                (end, [far, long], 180.),
                (between, [w + GAP, run], 270.),
            ]
            .into_iter()
            .enumerate()
            {
                if open.get(i).copied().unwrap_or(s.turns) {
                    let body = draw(&kit, &flights::Side(line));
                    let id = shelf.share(&format!("{prefix}Side"), "", &body, &mut models);
                    lines += &spot.put(&id, at, 0., yaw);
                }
            }
        }
        // Rails: along both sides and before the start of the opening. They
        // stand on the upper floor and look like it.
        let o = &plan.rooms[s.upper];
        for text in [&mut models, &mut lines] {
            *text = self.renamed(text).unwrap_or(std::mem::take(text));
        }
        self.skin = None;
        self.enter(o, shelf)?;
        let above = Kit::new(&blank, o.style, self.quality, o.size, o.set)?;
        let prefix = &o.style.prefix[2..];
        let [a, b, c, d] = s.well.0;
        let mut rails = vec![];
        let g = 0.05;
        if s.rails[0] {
            rails.push([[a - g, c - g], [a - g, d + g]]);
        }
        if s.rails[1] {
            rails.push([[b + g, c - g], [b + g, d + g]]);
        }
        if s.turns {
            rails.push([[a - g, d + g], [b + g, d + g]]);
            rails.push([[a - g, c - g], [w + 0.5 * GAP, c - g]]);
        } else if s.rails[2] {
            rails.push([[a - g, c - g], [b + g, c - g]]);
        }
        for [p0, p1] in rails {
            let long = (p1[0] - p0[0]).abs().max((p1[1] - p0[1]).abs());
            let draw = o.style.hooks.rail.unwrap_or(|k, long| k.plain_rail(long));
            let body = draw(&above, long);
            let id = shelf.share(&format!("{prefix}Rail"), " colliders=1", &body, &mut models);
            let yaw = if (p1[0] - p0[0]).abs() > 0.01 {
                0.
            } else {
                90.
            };
            lines += &spot.put(&id, p0, s.rise, yaw);
        }
        self.emit(&(models + &lines))?;
        self.skin = None;
        Ok(())
    }

    /// Named places for games and checks: all rooms and the way in.
    fn zones(&mut self, site: &Site, plan: &Plan<'_>) -> Result<()> {
        let header = self.line;
        for r in &plan.rooms {
            let [a, b, c, d] = r.inner().0;
            let [x, y] = [0.5 * (a + b), 0.5 * (c + d)];
            let size = [b - a, d - c, r.size[2]];
            let p = site.turn(x, y);
            self.spots.insert(
                r.name.clone(),
                (site.at + Vec3::new(p[0], p[1], r.at[2]), site.yaw),
            );
            self.line = r.line;
            self.emit(&format!(
                "zone {} {} {} {} yaw={}{}\n",
                site.id,
                r.name,
                site.point(x, y, r.at[2]),
                show(size),
                neat(site.yaw),
                r.round
                    .map_or(String::new(), |r| format!(" sides={}", r.sides))
            ))?;
        }
        self.line = header;
        if let Some((i, o)) = &plan.entrance {
            let r = &plan.rooms[*i];
            let [a, b, c, d] = r.outer().0;
            let t = 0.5 * r.thick;
            let (p, yaw) = match o.side {
                0 => ([o.at, c + t], 0.),
                1 => ([b - t, o.at], 90.),
                2 => ([o.at, d - t], 180.),
                _ => ([a + t, o.at], 270.),
            };
            self.emit(&format!(
                "zone {} entrance {} 0,0,0 yaw={}\n",
                site.id,
                site.point(p[0], p[1], r.at[2]),
                neat((site.yaw + yaw).rem_euclid(360.))
            ))?;
        }
        Ok(())
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::super::expand;
    use super::super::openings::{Drawn, Hooks};
    use super::*;

    fn board(kit: &mut Kit<'_>, s: &Span) -> Drawn {
        let wall = kit.mat("Wall");
        assert!(s.length > 0. && s.low < s.height && s.outside);
        if let Some(o) = s.hole {
            assert!(o.mid - o.half > 0. && o.mid + o.half < s.length && o.top() < s.height);
        }
        Drawn {
            solid: block(&wall, [0., 0., s.low], [s.length, 0.1, s.height]),
            trim: String::new(),
        }
    }
    fn edge(kit: &mut Kit<'_>, s: &Span) -> Drawn {
        let wall = kit.mat("Wall");
        Drawn {
            solid: String::new(),
            trim: block(&wall, [0., 0., s.height], [s.length, 0.4, s.height + 0.1]),
        }
    }
    fn end(kit: &mut Kit<'_>, s: &Span) -> Drawn {
        let wall = kit.mat("Wall");
        Drawn {
            solid: block(&wall, [0., 0., s.height], [s.length, 0.2, s.height + 1.]),
            trim: String::new(),
        }
    }
    fn post(kit: &mut Kit<'_>, s: &Span) -> Drawn {
        let wall = kit.mat("Wall");
        Drawn {
            solid: String::new(),
            trim: block(&wall, [0., 0., s.low], [0.1, 0.1, s.height]),
        }
    }
    fn cover(kit: &mut Kit<'_>, s: &Span) -> Drawn {
        let wall = kit.mat("Wall");
        let x = kit.half[0] + s.thick;
        Drawn {
            solid: String::new(),
            trim: block(
                &wall,
                [-x, 0., s.height + 1.],
                [x, s.length, s.height + 1.1],
            ),
        }
    }
    fn gate(kit: &mut Kit<'_>, s: &Span) -> Drawn {
        let wall = kit.mat("Wall");
        Drawn {
            solid: kit.wall(&wall, s.length, s.height, [0., s.thick], s.hole, 0.),
            trim: String::new(),
        }
    }
    pub(in crate::script::catalog::styles) static HOOKED: Style = Style {
        hooks: Hooks {
            doorway: Some(gate),
            facade: Some(board),
            corner: Some(post),
            eaves: Some(edge),
            gable: Some(end),
            roof: Some(cover),
            ..Hooks::NONE
        },
        ..STYLES[0]
    };

    #[test]
    fn equal_buildings_share_their_parts() {
        let house = |id: &str, x: i32, w: i32| {
            format!(
                "building {id} style=timber at={x},0\nroom R {w},8,3\nroom K 5,6,3 left=R\nend\n"
            )
        };
        let models = |houses: &str| {
            let text = format!("world A\nquality blockout\n{houses}");
            let out = expand(&text, &Default::default())
                .unwrap()
                .text
                .into_owned();
            out.lines().filter(|l| l.starts_with("model ")).count()
        };
        let one = models(&house("A", 0, 7));
        assert_eq!(models(&(house("A", 0, 7) + &house("B", 40, 7))), one);
        // Another size brings its own walls.
        assert!(models(&(house("A", 0, 7) + &house("B", 40, 9))) > one);
    }

    #[test]
    fn hooks_draw_outdoors_only() {
        let text = "world A\nquality blockout\nbuilding B style=hooked\nroom Low 8,8,3\nroom High 6,6,8 right=Low\nroom Top 6,7,3 above=Low\nend\n";
        let out = expand(text, &Default::default()).unwrap().text.into_owned();
        let count = |part: &str| {
            let name = format!("BCastle{part}");
            let puts = out.lines().filter_map(|l| l.strip_prefix("put "));
            puts.filter(|l| {
                let id = l.split(' ').next().unwrap();
                id == name || id.strip_prefix(&name).is_some_and(|r| r.starts_with('_'))
            })
            .count()
        };
        // Both leaves of the only doorway. The way in belongs to the style.
        assert_eq!(count("Way"), 2);
        // Low is covered, so only High and Top have a roof and gables.
        assert_eq!(count("GableOut"), 4);
        assert!(count("RoofOutTrim") > 0 && count("EavesTrim") > 0);
        assert!(count("Facade") > 9);
        // A wall that a higher room hides has no outside.
        assert!(count("CornerTrim") > 6);
        // The part above a lower neighbour starts at its height.
        assert!(out.contains("model BCastleFacade"));
    }
    #[test]
    fn boxes_of_parts_cover_turned_and_long_shapes() {
        let b = extents("  cylinder M 0,0,7 0.2 6 angle=0,90,0\n")[0];
        assert_eq!([b[0][2], b[1][2], b[1][0]], [6.8, 7.2, 3.]);
        let b = extents("  loft M 0,0,0|1,0,0|1,1,0 0,0,2|1,0,2|1,1,2\n");
        assert_eq!(b, [[[0., 0., 0.], [1., 1., 2.]]]);
        let b = extents("  orb M 1,2,4 0.2,0.2,0.1 sides=12\n")[0];
        assert_eq!([b[0][2], b[1][0]], [3.9, 1.2]);
        assert!(extents("  paving M 1 2 3\n").is_empty());
    }
}
