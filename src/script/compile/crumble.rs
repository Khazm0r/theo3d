//! `crumble .5` ... `crumble off`: everything placed between both lines
//! becomes a ruin. Roofs fall first, then the upper parts of the walls. What
//! is left keeps its shape and place, large parts get a ragged edge, and
//! nothing stays in the air. A larger value takes more of the same ruin.
mod past;
use super::distribution::Placement;
use super::*;
use crate::script::build::{Origin, cut};
use crate::script::words::seed as salted;
pub(super) use past::Past;
use std::cell::RefCell;
use std::collections::HashMap;
use theo_geom::{BooleanOp, Mesh, Quick, Solid};

/// Between two samples of the broken edge.
const STEP: f64 = 0.24;
/// Parts of at most this size fall as a whole.
const SMALL: f64 = 0.8;
/// Changed parts of one place share models of this size.
const PLACE: f64 = 8.;
/// Nothing below this height falls.
const FLOOR: f64 = 0.3;
/// Further than this a part does not hold its neighbour.
const TOUCH: f64 = 0.06;

/// Cells in which the hold of roofs is looked at.
const CAP: f64 = 0.4;
/// How far a broken roof stands out from the only wall that holds it.
const REACH: f64 = 1.3;
/// A ceiling that is held is not asked again at walls this much higher, such as
/// the corner posts that end between it and the next floor.
const SAME: f64 = 0.7;
/// The broken edge climbs at most this much per metre, else masonry would be
/// left in tall spikes. A piece is so at least half as wide as high.
const CLIMB: f64 = 1.6;
/// Cells across the narrowest piece of a roof, with the wall below it.
const NECK: i64 = 4;
/// From here on nobody lives in a ruin and its fires are out.
const COLD: f64 = 0.3;

/// The placements between both lines and what happens to them.
#[derive(Clone)]
pub(super) struct Crumble {
    pub ruin: f64,
    pub seed: u32,
    pub at: Vec3,
    pub yaw: f64,
    /// Its lamps burn at any age.
    lit: bool,
    /// First and last placement of each stretch. The last one is still open
    /// without its end.
    spans: Vec<(usize, Option<usize>)>,
}
impl Crumble {
    pub fn parse(tail: &str, unit: Unit, first: usize) -> Result<Self> {
        let mut w = Words::parse(tail, unit)?;
        let ruin = num(w.next("a share such as .5, or off")?)?;
        if !(0. ..=1.).contains(&ruin) {
            return Err(error("crumble takes 0 to 1, or off"));
        }
        let c = Self {
            ruin,
            seed: w.pop("seed").map_or(Ok(1), to_seed)?,
            at: w.position("at", Vec3::ZERO)?,
            yaw: w.opt("yaw", 0.)?,
            lit: w.flag("lit")?,
            spans: vec![(first, None)],
        };
        w.finish()?;
        Ok(c)
    }
    fn hash(&self, salt: u32, a: i64, b: i64) -> f64 {
        crate::script::build::barrier::hash(self.seed.wrapping_add(salt), a, b)
    }
    fn wave(&self, x: f64, y: f64, long: f64, salt: u32) -> f64 {
        let (x, y) = (x / long, y / long);
        let (i, j) = (x.floor(), y.floor());
        let ease = |t: f64| t * t * (3. - 2. * t);
        let (s, t) = (ease(x - i), ease(y - j));
        let at = |a: i64, b: i64| self.hash(salt, i as i64 + a, j as i64 + b);
        let low = at(0, 0) + (at(1, 0) - at(0, 0)) * s;
        let high = at(0, 1) + (at(1, 1) - at(0, 1)) * s;
        low + (high - low) * t
    }
    /// What is left of the height at a place, as a share.
    fn left(&self, x: f64, y: f64) -> f64 {
        let n = 0.58 * self.wave(x, y, 6.5, 1)
            + 0.3 * self.wave(x, y, 2.3, 2)
            + 0.12 * self.wave(x, y, 0.7, 3);
        let n = ((n - 0.5) * 1.7 + 0.5).clamp(0., 0.98);
        let wall = ((1.35 * self.ruin - 0.9 * (1. - n)) / 0.6).clamp(0., 0.93);
        // A roof has already gone where the wall below it begins to fall.
        let roof = (1.9 * self.ruin - 0.9 * (1. - n)).clamp(0., 0.4);
        (1. - wall).min(1. - 1.15 * roof)
    }
}

/// A part of a model with its corners.
struct Part {
    mat: String,
    value: Value,
    body: Solid,
    origin: Origin,
}
struct Model {
    parts: Vec<Part>,
    /// Whether it had collision boxes, the hulls of its parts, or one slope.
    solid: bool,
    hull: bool,
    ramp: bool,
    /// The parts of its first leaf if it is a door.
    leaf: Option<std::ops::Range<usize>>,
}
/// A box in the axes of the ruin.
#[derive(Clone, Copy)]
struct Bounds {
    lo: Vec3,
    hi: Vec3,
}
impl Bounds {
    /// Around nothing. As a pair of points it would be around everything.
    const NONE: Self = Self {
        lo: Vec3::INFINITY,
        hi: Vec3::NEG_INFINITY,
    };
    fn new(points: impl Iterator<Item = Vec3>) -> Self {
        points.fold(Self::NONE, |b, p| b.join(&Self { lo: p, hi: p }))
    }
    fn join(&self, o: &Self) -> Self {
        Self {
            lo: self.lo.min(o.lo),
            hi: self.hi.max(o.hi),
        }
    }
    fn meets(&self, o: &Self, gap: f64) -> bool {
        let gap = Vec3::splat(gap);
        (self.lo - gap).cmple(o.hi).all() && (o.lo - gap).cmple(self.hi).all()
    }
}
/// What is left of a part.
struct Rest {
    owner: usize,
    part: usize,
    /// None as long as the part is whole.
    mesh: Option<Mesh>,
    bounds: Bounds,
}

/// Turn around Z, scale and move.
#[derive(Clone, Copy)]
struct Frame {
    at: Vec3,
    sin: f64,
    cos: f64,
    scale: f64,
}
impl Frame {
    fn new(at: Vec3, yaw: f64, scale: f64) -> Self {
        let (sin, cos) = libm::sincos(yaw.to_radians());
        Self {
            at,
            sin,
            cos,
            scale,
        }
    }
    fn to(&self, p: Vec3) -> Vec3 {
        let (s, c) = (self.sin, self.cos);
        self.at + Vec3::new(c * p.x - s * p.y, s * p.x + c * p.y, p.z) * self.scale
    }
    fn back(&self, p: Vec3) -> Vec3 {
        let (s, c, p) = (self.sin, self.cos, (p - self.at) / self.scale);
        Vec3::new(c * p.x + s * p.y, c * p.y - s * p.x, p.z)
    }
}

/// Heights over a grid.
struct Tops {
    cell: f64,
    map: HashMap<(i64, i64), f64, Quick>,
}
/// A wall seen from above: its extent, its length and the cells below it.
struct Wall {
    bounds: Bounds,
    long: f64,
    cells: BTreeSet<(i64, i64)>,
}
impl Wall {
    /// A part that is high and thin, whichever way it runs or bends.
    fn new(bounds: &Bounds, mesh: &Mesh, to: impl Fn(Vec3) -> Vec3) -> Option<Self> {
        let place = |v: f64| (v / CAP).floor() as i64;
        let size = bounds.hi - bounds.lo;
        if size.z <= 1. {
            return None;
        }
        let mut cells = BTreeSet::new();
        if size.x.min(size.y) < 1.3 {
            for i in place(bounds.lo.x)..=place(bounds.hi.x) {
                cells.extend((place(bounds.lo.y)..=place(bounds.hi.y)).map(|j| (i, j)));
            }
            return Some(Self {
                bounds: *bounds,
                long: size.x.max(size.y),
                cells,
            });
        }
        let (mut six, mut steep) = (0., 0.);
        for t in &mesh.triangles {
            let [a, b, c] = t.map(|i| to(mesh.vertices[i as usize]));
            let up = (b - a).cross(c - a);
            let mid = bounds.lo;
            six += (a - mid).dot((b - mid).cross(c - mid));
            if up.z.abs() > 0.2 * up.length() {
                continue;
            }
            steep += 0.5 * up.length();
            let long = (b - a).length().max((c - a).length()).max((c - b).length());
            let n = ((long / 0.2).ceil() as usize).clamp(1, 100);
            for i in 0..=n {
                for j in 0..=n - i {
                    let p = a + (b - a) * (i as f64 / n as f64) + (c - a) * (j as f64 / n as f64);
                    cells.insert((place(p.x), place(p.y)));
                }
            }
        }
        let thick = six.abs() / 3. / steep.max(1e-9);
        (thick < 1.3).then_some(Self {
            bounds: *bounds,
            long: 0.5 * steep / size.z,
            cells,
        })
    }
}
impl Tops {
    fn key(&self, x: f64, y: f64) -> (i64, i64) {
        (
            (x / self.cell).floor() as i64,
            (y / self.cell).floor() as i64,
        )
    }
    fn new(all: &[Bounds]) -> Self {
        let mut tops = Self {
            cell: 0.6,
            map: HashMap::default(),
        };
        for b in all {
            let (a, c) = (tops.key(b.lo.x, b.lo.y), tops.key(b.hi.x, b.hi.y));
            for i in a.0 - 1..=c.0 + 1 {
                for j in a.1 - 1..=c.1 + 1 {
                    let z = tops.map.entry((i, j)).or_insert(b.hi.z);
                    *z = z.max(b.hi.z);
                }
            }
        }
        tops
    }
    fn at(&self, x: f64, y: f64) -> Option<f64> {
        self.map.get(&self.key(x, y)).copied()
    }
}

struct Ruin<'a> {
    c: &'a Crumble,
    tops: Tops,
    /// Height below ceilings and roofs that have lost their walls.
    caps: HashMap<(i64, i64), f64, Quick>,
    /// Height up to which walls stand without any help of a ceiling.
    firm: HashMap<(i64, i64), f64, Quick>,
    /// Share of the height that is left at the corners of a grid.
    shares: HashMap<(i64, i64), f64, Quick>,
}
impl Ruin<'_> {
    /// Take down what would stand as a spike beside a deeper gap.
    fn slopes(&mut self) {
        let mut spots = BTreeMap::new();
        for ((i, j), top) in &self.tops.map {
            let at = |v: i64| ((v as f64 + 0.5) * self.tops.cell / CAP).round() as i64;
            for a in at(*i) - 1..=at(*i) + 1 {
                for b in at(*j) - 1..=at(*j) + 1 {
                    let z = spots.entry((a, b)).or_insert(*top);
                    *z = z.max(*top);
                }
            }
        }
        let raw = |p: &(i64, i64)| self.c.left(p.0 as f64 * CAP, p.1 as f64 * CAP);
        let raw: BTreeMap<_, _> = spots.keys().map(|p| (*p, raw(p))).collect();
        let slow = |(p, top): (&(i64, i64), &f64)| {
            let own = raw[p];
            let rise = CLIMB * CAP / top.max(1.);
            // No gap further away can matter.
            let far = (own / rise).ceil() as i64;
            let mut best = own;
            for i in -far..=far {
                for (q, left) in raw.range((p.0 + i, p.1 - far)..=(p.0 + i, p.1 + far)) {
                    let d = (i as f64).hypot((q.1 - p.1) as f64);
                    best = best.min(left + rise * d);
                }
            }
            (*p, best)
        };
        self.shares = spots.iter().map(slow).collect();
    }
    /// What is left of the height at a place, as a share.
    fn left(&self, x: f64, y: f64) -> f64 {
        let (u, v) = (x / CAP, y / CAP);
        let (i, j) = (u.floor(), v.floor());
        let (s, t) = (u - i, v - j);
        let at = |a: i64, b: i64| self.shares.get(&(i as i64 + a, j as i64 + b)).copied();
        match (at(0, 0), at(1, 0), at(0, 1), at(1, 1)) {
            (Some(a), Some(b), Some(c), Some(d)) => {
                let (low, high) = (a + (b - a) * s, c + (d - c) * s);
                low + (high - low) * t
            }
            _ => self.c.left(x, y),
        }
    }
    /// Ceilings and roofs need walls that still reach them: one on both
    /// sides, or one within arm's reach.
    fn overhead(&mut self, all: &[Bounds], walls: &[Wall]) {
        let place = |v: f64| (v / CAP).floor() as i64;
        // Columns, walls of one storey after the other, then the eaves.
        let mut sizes: BTreeMap<i64, f64> = BTreeMap::new();
        for w in walls {
            let level = (w.bounds.hi.z / 0.3).round() as i64;
            *sizes.entry(level).or_default() += w.long;
        }
        let levels = sizes.into_iter().filter(|l| l.0 > 6 && l.1 > 4.);
        // Walls of two storeys on each other are one. The walls of the next room
        // may end between them.
        let mut stacks: BTreeMap<(i64, i64), Vec<(f64, f64)>> = BTreeMap::new();
        let mut rising: Vec<_> = walls.iter().collect();
        rising.sort_by(|a, b| a.bounds.lo.z.total_cmp(&b.bounds.lo.z));
        for w in rising {
            let (lo, hi) = (w.bounds.lo.z, w.bounds.hi.z);
            for p in &w.cells {
                let all = stacks.entry(*p).or_default();
                match all.last_mut() {
                    Some(l) if lo < l.1 + SAME => l.1 = l.1.max(hi),
                    _ => all.push((lo, hi)),
                }
            }
        }
        let (mut caps, mut firm) = (
            HashMap::<_, _, Quick>::default(),
            HashMap::<_, _, Quick>::default(),
        );
        // The middle of a cell is looked at from many others. No caps yet.
        let known = RefCell::new(HashMap::<_, _, Quick>::default());
        let sky = |p: (i64, i64)| {
            *known.borrow_mut().entry(p).or_insert_with(|| {
                let [x, y] = [p.0, p.1].map(|v| (v as f64 + 0.5) * CAP);
                self.edge(x, y)
            })
        };
        let mut held: BTreeMap<(i64, i64), f64> = BTreeMap::new();
        for level in levels.map(|l| l.0 as f64 * 0.3) {
            let mut strong = BTreeSet::new();
            let reach = |&(lo, hi): &(f64, f64)| hi > level - 0.3 && lo < level - 0.6;
            for (p, _) in stacks.iter().filter(|s| s.1.iter().any(reach)) {
                if sky(*p) > level - 0.4 {
                    strong.insert(*p);
                }
            }
            firm.extend(strong.iter().map(|p| (*p, level)));
            let whole = Bounds::new(all.iter().flat_map(|b| [b.lo, b.hi]));
            let (a, c) = (whole.lo, whole.hi);
            let mut open = vec![];
            let mut spans = [BTreeMap::new(), BTreeMap::new()];
            let mut near = BTreeSet::new();
            for i in place(a.x)..=place(c.x) {
                for j in place(a.y)..=place(c.y) {
                    if strong.contains(&(i, j)) || caps.contains_key(&(i, j)) {
                        continue;
                    }
                    // How far the next standing wall is, without a hole between.
                    let far = |(u, v): (i64, i64)| {
                        for n in 1..=(24. / CAP) as i64 {
                            let p = (i + n * u, j + n * v);
                            if strong.contains(&p) {
                                return Some(n as f64 * CAP);
                            }
                            if sky(p) < level {
                                return None;
                            }
                        }
                        None
                    };
                    let ends = [[(1, 0), (-1, 0)], [(0, 1), (0, -1)]].map(|w| w.map(far));
                    // Both ends of a gap in a wall do not hold the strip over it.
                    let holds = |ends: &[Option<f64>; 2]| {
                        let [a, b] = ends.map(|d| d.is_some_and(|d| d < REACH));
                        let gap = ends.iter().flatten().sum::<f64>();
                        a != b || a && gap < 1.1
                    };
                    if ends.iter().any(holds) {
                        near.insert((i, j));
                        continue;
                    }
                    for (way, ends) in ends.iter().enumerate() {
                        if let [Some(a), Some(b)] = ends {
                            spans[way].insert((i, j), a + b);
                        }
                    }
                    open.push((i, j));
                }
            }
            // A strip between two walls holds only when it is as wide as long.
            let wide = |way: usize, (i, j): (i64, i64)| {
                let Some(long) = spans[way].get(&(i, j)) else {
                    return false;
                };
                let on = |n: &i64| {
                    let p = if way == 0 { (i, j + n) } else { (i + n, j) };
                    let [x, y] = [p.0, p.1].map(|v| (v as f64 + 0.5) * CAP);
                    let held = spans[way].contains_key(&p) || near.contains(&p);
                    (held || strong.contains(&p)) && self.tops.at(x, y).is_some()
                };
                let need = 4.max((long / CAP).round() as i64 - 1);
                let run = |sign: i64| (1..=need).take_while(|n| on(&(sign * n))).count();
                (run(1) + run(-1)) as i64 >= need
            };
            let loose: BTreeSet<_> = (open.iter().copied())
                .filter(|p| !wide(0, *p) && !wide(1, *p))
                .collect();
            // Overhangs of two walls may meet in a neck. It falls as well, a
            // roof is a square of cells wide everywhere.
            let holds = |p: (i64, i64)| {
                let [x, y] = [p.0, p.1].map(|v| (v as f64 + 0.5) * CAP);
                let roof = || self.tops.at(x, y).is_some() && sky(p) > level - 0.4;
                strong.contains(&p) || !loose.contains(&p) && !caps.contains_key(&p) && roof()
            };
            let neck = |(i, j): (i64, i64)| {
                !(0..NECK * NECK).any(|n| {
                    let (a, b) = (i - n % NECK, j - n / NECK);
                    (0..NECK * NECK).all(|n| holds((a + n % NECK, b + n / NECK)))
                })
            };
            let asked = |p: &(i64, i64)| held.get(p).is_none_or(|z| level - z > SAME);
            let here: Vec<_> = (open.iter().chain(&near))
                .filter(|p| asked(p) && (loose.contains(p) || neck(**p)))
                .map(|p| (*p, level - 0.7))
                .collect();
            caps.extend(here);
            let stands = open.into_iter().chain(near).chain(strong);
            let stands: Vec<_> = stands
                .filter(|p| asked(p) && !caps.contains_key(p))
                .collect();
            held.extend(stands.into_iter().map(|p| (p, level)));
        }
        (self.caps, self.firm) = (caps, firm);
    }
    /// Height up to which everything stands.
    fn sky(&self, x: f64, y: f64) -> f64 {
        // An uneven edge.
        let [u, v] = [71, 72].map(|s| 0.8 * (self.c.wave(x, y, 0.5, s) - 0.5));
        let place = |v: f64| (v / CAP).floor() as i64;
        let firm = self.firm.get(&(place(x), place(y))).copied();
        let cap = self.caps.get(&(place(x + u), place(y + v)));
        let cap = cap.filter(|z| firm.is_none_or(|f| **z > f));
        self.edge(x, y).min(cap.copied().unwrap_or(f64::INFINITY))
    }
    fn edge(&self, x: f64, y: f64) -> f64 {
        let left = self.left(x, y);
        match self.tops.at(x, y) {
            Some(top) if left < 1. => (left * top).max(FLOOR),
            _ => f64::INFINITY,
        }
    }
    fn samples(b: &Bounds, step: f64) -> Vec<[f64; 2]> {
        let size = b.hi - b.lo;
        let n = [size.x, size.y].map(|v| ((v / step).ceil() as usize).clamp(1, 60));
        let mut all = Vec::with_capacity(n[0] * n[1]);
        for j in 0..n[1] {
            for i in 0..n[0] {
                all.push([
                    b.lo.x + size.x * (i as f64 + 0.5) / n[0] as f64,
                    b.lo.y + size.y * (j as f64 + 0.5) / n[1] as f64,
                ]);
            }
        }
        all
    }
    /// Everything above the broken edge over a part, as one solid.
    fn tool(&self, b: &Bounds, salt: u32) -> Option<Solid> {
        let size = b.hi - b.lo + Vec3::splat(0.3);
        let step = STEP.max((size.x * size.y / 500.).sqrt());
        let [nx, ny] = [size.x, size.y].map(|v| (v / step).ceil().max(1.) as usize);
        let from = b.lo - Vec3::splat(0.15);
        let top = b.hi.z + 1.;
        let mut points = vec![];
        for up in [false, true] {
            for j in 0..=ny {
                for i in 0..=nx {
                    let mut x = from.x + size.x * i as f64 / nx as f64;
                    let mut y = from.y + size.y * j as f64 / ny as f64;
                    // The edge belongs to the place, not to the part.
                    let place = ((x * 97.).round() as i64, (y * 97.).round() as i64);
                    let rough = [11, 12, 13].map(|s| self.c.hash(salt + s, place.0, place.1) - 0.5);
                    if i > 0 && i < nx && j > 0 && j < ny {
                        x += 0.5 * size.x / nx as f64 * rough[0];
                        y += 0.5 * size.y / ny as f64 * rough[1];
                    }
                    let z = if up {
                        top
                    } else {
                        (self.sky(x, y) + 0.3 * rough[2]).clamp(b.lo.z - 0.5, b.hi.z + 0.4)
                    };
                    points.push(Vec3::new(x, y, z));
                }
            }
        }
        let id = |i: usize, j: usize, up: usize| (((up * (ny + 1)) + j) * (nx + 1) + i) as u32;
        let mut faces: Vec<[u32; 3]> = vec![];
        let mut quad = |q: [u32; 4]| faces.extend([[q[0], q[1], q[2]], [q[0], q[2], q[3]]]);
        for j in 0..ny {
            for i in 0..nx {
                quad([
                    id(i, j, 1),
                    id(i + 1, j, 1),
                    id(i + 1, j + 1, 1),
                    id(i, j + 1, 1),
                ]);
                quad([
                    id(i, j, 0),
                    id(i, j + 1, 0),
                    id(i + 1, j + 1, 0),
                    id(i + 1, j, 0),
                ]);
            }
        }
        for i in 0..nx {
            quad([id(i, 0, 0), id(i + 1, 0, 0), id(i + 1, 0, 1), id(i, 0, 1)]);
            quad([
                id(i + 1, ny, 0),
                id(i, ny, 0),
                id(i, ny, 1),
                id(i + 1, ny, 1),
            ]);
        }
        for j in 0..ny {
            quad([id(0, j + 1, 0), id(0, j, 0), id(0, j, 1), id(0, j + 1, 1)]);
            quad([
                id(nx, j, 0),
                id(nx, j + 1, 0),
                id(nx, j + 1, 1),
                id(nx, j, 1),
            ]);
        }
        Mesh {
            vertices: points,
            triangles: faces,
        }
        .validate()
        .ok()
    }
    /// What is left of a part, whose corners are in the axes of the ruin.
    /// None means that all of it stands.
    fn weather(
        &self,
        body: &Solid,
        (frame, turn): (&Frame, f64),
        soft: bool,
        b: &Bounds,
    ) -> Option<Vec<Mesh>> {
        let samples = Self::samples(b, STEP);
        let sky: Vec<_> = samples.iter().map(|p| self.sky(p[0], p[1])).collect();
        let low = sky.iter().copied().fold(f64::INFINITY, f64::min);
        let high = sky.iter().copied().fold(0., f64::max);
        if low >= b.hi.z || b.hi.z <= FLOOR {
            return None;
        }
        let size = b.hi - b.lo;
        let mid = 0.5 * (b.lo + b.hi);
        let place = |v: f64| (v * 100.).round() as i64;
        let jitter = 0.2 * (self.c.hash(21, place(mid.x), place(mid.y + 3. * mid.z)) - 0.5);
        // Most of its place has to be left, nothing balances on a tip.
        let edge = mid.z - jitter * size.z.min(1.);
        let stands = 4 * sky.iter().filter(|z| **z > edge).count() >= 3 * sky.len();
        if high <= b.lo.z {
            return Some(vec![]);
        }
        let whole = |yes: bool| if yes { None } else { Some(vec![]) };
        if soft || size.max_element() < SMALL {
            return whole(stands);
        }
        let mesh = body.mesh();
        let mesh = Mesh {
            vertices: mesh.vertices.iter().map(|p| frame.to(*p)).collect(),
            triangles: mesh.triangles.clone(),
        };
        let Ok(mesh) = mesh.validate() else {
            return whole(stands);
        };
        // A cut can leave slivers that do not survive the way into the axes of
        // their model. Another edge avoids them.
        let cut = (0..4).find_map(|n| {
            let rest = mesh.boolean(BooleanOp::Difference, &self.tool(b, 100 * n)?);
            let rest = rest.ok()?;
            let parts = rest.components().iter().filter(|c| c.cavities().is_empty());
            // Splinters are not worth their triangles.
            let all = parts.map(|c| c.outer().solid().mesh()).filter(|m| {
                let b = Bounds::new(m.vertices.iter().copied());
                let size = b.hi - b.lo;
                size.max_element() > 0.12 && size.x * size.y * size.z > 1e-3
            });
            let all: Vec<Mesh> = all.cloned().collect();
            let fits = all.iter().all(|m| {
                let axes = shared(key(turn, &Bounds::new(m.vertices.iter().copied())));
                written(m, |v| axes.back(v)).validate().is_ok()
            });
            fits.then_some(all)
        });
        cut.or_else(|| whole(stands))
    }
}

fn carries(b: &Bounds, [x, y, z]: [f64; 3]) -> bool {
    (b.hi.z - z).abs() < 0.1 && b.lo.x <= x && x <= b.hi.x && b.lo.y <= y && y <= b.hi.y
}
/// Whether the upper side of a part is there at a place. A box around it also
/// spans its holes and corners.
fn bears(mesh: &Mesh, to: impl Fn(Vec3) -> Vec3, p: [f64; 3]) -> bool {
    mesh.triangles.iter().any(|t| {
        let [a, b, c] = t.map(|i| to(mesh.vertices[i as usize]));
        let side = |a: Vec3, b: Vec3| (b.x - a.x) * (p[1] - a.y) - (b.y - a.y) * (p[0] - a.x);
        let [u, v, w] = [side(b, c), side(c, a), side(a, b)];
        let all = u + v + w;
        all > 1e-9
            && u.min(v).min(w) >= 0.
            && ((u * a.z + v * b.z + w * c.z) / all - p[2]).abs() < 0.1
    })
}
/// Middle and corners of the foot of a thing.
fn feet(b: &Bounds) -> [[f64; 3]; 5] {
    let (mid, half) = (0.5 * (b.lo + b.hi), 0.35 * (b.hi - b.lo));
    let ends = [[0., 0.], [1., 1.], [-1., 1.], [1., -1.], [-1., -1.]];
    ends.map(|[x, y]| [mid.x + x * half.x, mid.y + y * half.y, b.lo.z])
}

/// Between two points on a surface that is looked at closely.
const SKIN: f64 = 0.1;
/// Points on the surface of a part within a box.
fn skin(mesh: &Mesh, within: &Bounds, to: impl Fn(Vec3) -> Vec3) -> Vec<Vec3> {
    let mut points = vec![];
    for t in &mesh.triangles {
        let [a, b, c] = t.map(|i| to(mesh.vertices[i as usize]));
        if !Bounds::new([a, b, c].into_iter()).meets(within, 0.) {
            continue;
        }
        let long = (b - a).length().max((c - a).length()).max((c - b).length());
        let n = ((long / SKIN).ceil() as usize).clamp(1, 120);
        let step = 1. / n as f64;
        for i in 0..=n {
            for j in 0..=n - i {
                let p = a + (b - a) * (i as f64 * step) + (c - a) * (j as f64 * step);
                if (p.cmpge(within.lo) & p.cmple(within.hi)).all() {
                    points.push(p);
                }
            }
        }
    }
    points
}
/// Whether two surfaces come close to each other.
fn close(a: &[Vec3], b: &[Vec3]) -> bool {
    let far = 0.8 * SKIN;
    let key = |p: Vec3| (p / far).floor().to_array().map(|v| v as i64);
    let mut map: HashMap<[i64; 3], Vec<Vec3>, Quick> = HashMap::default();
    for p in a {
        map.entry(key(*p)).or_default().push(*p);
    }
    b.iter().any(|p| {
        let [x, y, z] = key(*p);
        (0..27).any(|n| {
            let near = map.get(&[x + n % 3 - 1, y + n / 3 % 3 - 1, z + n / 9 - 1]);
            near.is_some_and(|l| l.iter().any(|q| q.distance_squared(*p) < far * far))
        })
    })
}

/// Marks what hangs together with the ground. The box of a broken part says
/// little about its shape, `skin` gives the points of its surface.
fn held(all: &[Rest], skin: impl Fn(&Rest, &Bounds) -> Vec<Vec3> + Sync) -> Vec<bool> {
    let joined = |a: &Rest, b: &Rest| {
        if a.mesh.is_none() && b.mesh.is_none() {
            return a.bounds.meets(&b.bounds, 0.5 * TOUCH);
        }
        let gap = Vec3::splat(TOUCH);
        let both = Bounds {
            lo: a.bounds.lo.max(b.bounds.lo) - gap,
            hi: a.bounds.hi.min(b.bounds.hi) + gap,
        };
        close(&skin(a, &both), &skin(b, &both))
    };
    let cell = 1.5;
    let range = |b: &Bounds| {
        let key = |v: f64| (v / cell).floor() as i64;
        let lo = [b.lo.x, b.lo.y].map(|v| key(v - TOUCH));
        let hi = [b.hi.x, b.hi.y].map(|v| key(v + TOUCH));
        (lo[0]..=hi[0]).flat_map(move |i| (lo[1]..=hi[1]).map(move |j| (i, j)))
    };
    let mut map: BTreeMap<(i64, i64), Vec<usize>> = BTreeMap::new();
    for (n, r) in all.iter().enumerate() {
        for k in range(&r.bounds) {
            map.entry(k).or_default().push(n);
        }
    }
    let mut seen: Vec<bool> = all.iter().map(|r| r.bounds.lo.z <= FLOOR).collect();
    // From what is held to all that it touches, wave after wave.
    let mut wave: Vec<usize> = (0..all.len()).filter(|i| seen[*i]).collect();
    while !wave.is_empty() {
        let mut next: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
        for &n in &wave {
            for &o in range(&all[n].bounds).flat_map(|k| &map[&k]) {
                if !seen[o] && all[n].bounds.meets(&all[o].bounds, TOUCH) {
                    next.entry(o).or_default().insert(n);
                }
            }
        }
        let work = 400 * next.len();
        let held = theo_geom::try_parts(
            next.into_iter(),
            work,
            |_| 1,
            |_, (o, near)| {
                let held = near.into_iter().any(|n| joined(&all[n], &all[o]));
                Ok::<_, std::convert::Infallible>(held.then_some(o))
            },
        );
        let held = held.unwrap_or_else(|e| match e {});
        wave = held.into_iter().flatten().collect();
        wave.iter().for_each(|o| seen[*o] = true);
    }
    seen
}

/// Lost stone or timber below one place.
#[derive(Default)]
struct Loss {
    stone: f64,
    mats: BTreeMap<String, f64>,
}
/// One new part in the axes of a shared model.
struct Piece {
    mat: String,
    value: Value,
    origin: Origin,
    boxes: Vec<Bounds>,
    /// Its own hull stops a body instead of the boxes.
    hull: bool,
}
/// Pieces of a ruin do not need to fit together.
fn broken(from: Origin) -> Origin {
    Origin {
        vine: None,
        nature: match from.nature {
            Nature::Built => Nature::Stone,
            other => other,
        },
        ..from
    }
}
/// Turn in thousandths of a degree and place of a shared model.
type Key = (i64, i64, i64);

impl State {
    pub(super) fn crumble(&mut self, tail: &str) -> Result<()> {
        let mut spans = self.crumbles.iter_mut().flat_map(|c| &mut c.spans);
        let open = spans.find(|s| s.1.is_none());
        let now = self.layout.members.len();
        if tail == "off" {
            let span = open.ok_or_else(|| error("crumble off without crumble above it"))?;
            span.1 = Some(now);
            return Ok(());
        }
        if open.is_some() {
            return Err(error("end the ruin above with crumble off first"));
        }
        // The same line again goes on with the same ruin.
        let new = Crumble::parse(tail, self.unit, now)?;
        let key = |c: &Crumble| (c.ruin, c.seed, c.at.to_array(), c.yaw, c.lit);
        match self.crumbles.iter_mut().find(|c| key(c) == key(&new)) {
            Some(c) => c.spans.extend(new.spans),
            None => self.crumbles.push(new),
        }
        Ok(())
    }
    /// Let all ruins fall, once every placement is known.
    pub(super) fn decay(&mut self) -> Result<Vec<crate::world::check::Ruin>> {
        let all = std::mem::take(&mut self.crumbles);
        if all.iter().all(|c| c.ruin <= 0.) {
            return Ok(vec![]);
        }
        self.layout.assign(&self.families, self.seed);
        let mut areas = vec![];
        // The ruin of each placement, 0 for none.
        let count = self.layout.members.len();
        let mut marks = vec![0; count];
        for (n, c) in all.iter().enumerate() {
            for (first, last) in &c.spans {
                marks[*first..last.unwrap_or(count)].fill(n + 1);
            }
        }
        for (n, c) in all.iter().enumerate().filter(|c| c.1.ruin > 0.) {
            areas.extend(self.fall(c, n + 1, &mut marks)?);
        }
        self.unused();
        self.layout.settled();
        Ok(areas)
    }
    fn model(&self, id: &str) -> Result<Option<Model>> {
        let mut model = Model {
            parts: vec![],
            solid: false,
            hull: false,
            ramp: false,
            leaf: None,
        };
        for name in self.aliases.get(id).into_iter().flatten() {
            let at = self.locations.models.iter().position(|m| m.id == *name);
            let Some(at) = at else { return Ok(None) };
            let data: Value = serde_json::from_str(self.prototypes[at].get())
                .map_err(|e| error(e.to_string()))?;
            let Some(parts) = data["model"]["parts"].as_array() else {
                return Ok(None);
            };
            model.solid |= data["colliders"].as_u64().is_some_and(|n| n > 0);
            model.solid |= data["boxes"].is_array();
            model.hull |= data["hull"] == json!(true);
            // Also `wind`, a step of winding stairs.
            model.ramp |= matches!(&data["ramp"], Value::Bool(true) | Value::String(_));
            let usage = data["usable"].as_array();
            if model.leaf.is_none()
                && usage.is_some_and(|u| {
                    u.iter()
                        .any(|u| matches!(u["kind"].as_str(), Some("door" | "gate")))
                })
            {
                let from = model.parts.len();
                model.leaf = Some(from..from + parts.len());
            }
            for (part, origin) in parts.iter().zip(&self.locations.models[at].parts) {
                let id = part["id"].as_str().unwrap_or_default();
                let mat = id.rsplit_once('-').map_or(id, |s| s.0).to_owned();
                let mut value = part.clone();
                value.as_object_mut().expect("a part").remove("id");
                model.parts.push(Part {
                    mat,
                    body: cut::solid(&value)?,
                    value,
                    origin: *origin,
                });
            }
        }
        Ok(Some(model))
    }
    fn timber(&self, mat: &str) -> Option<bool> {
        let m = self.materials.get(mat)?;
        if m.get("transmission").is_some() || m.get("emission").is_some() {
            return None;
        }
        match m["detail"]["pattern"].as_str() {
            Some("wood") => Some(true),
            Some("weave" | "fabric" | "metal" | "oxide" | "leather") => None,
            _ if m["metal"].as_f64().is_some_and(|v| v > 0.2) => None,
            _ => Some(false),
        }
    }

    fn fall(
        &mut self,
        c: &Crumble,
        number: usize,
        marks: &mut Vec<usize>,
    ) -> Result<Option<crate::world::check::Ruin>> {
        let frame = Frame::new(c.at, c.yaw, 1.);
        let mut names = vec![];
        let mut known = BTreeSet::new();
        for i in (0..marks.len()).filter(|i| marks[*i] == number) {
            let p = &self.layout.members[i];
            let id = p.variant.as_ref().unwrap_or(&p.id);
            if known.insert(id) {
                names.push(id.clone());
            }
        }
        let made = theo_geom::try_parts(
            names.iter(),
            2000 * names.len(),
            |_| 1,
            |_, id| self.model(id),
        )?;
        let models: BTreeMap<String, Option<Model>> = names.into_iter().zip(made).collect();
        let mut places = vec![];
        for i in (0..marks.len()).filter(|i| marks[*i] == number) {
            let p = &self.layout.members[i];
            let id = p.variant.as_ref().unwrap_or(&p.id).clone();
            // The height above a terrain is not known here.
            if p.snap || models[&id].is_none() {
                continue;
            }
            let turn = p.yaw - c.yaw;
            let local = Frame::new(frame.back(p.at), turn, p.scale);
            places.push((i, id, local, turn));
        }
        // All parts with their bounds.
        let mut rests: Vec<Rest> = vec![];
        let mut changed = vec![false; places.len()];
        // Flames and glowing panes, unless somebody keeps them burning.
        let cold = c.ruin >= COLD && !c.lit;
        let mut fires = vec![];
        for (owner, (_, id, local, _)) in places.iter().enumerate() {
            let model = models[id].as_ref().expect("a known model");
            // Doors stand or fall with the wall around them.
            if model.leaf.is_some() {
                continue;
            }
            for (part, p) in model.parts.iter().enumerate() {
                let points = p.body.mesh().vertices.iter().map(|v| local.to(*v));
                let bounds = Bounds::new(points);
                let glows = |m: &Value| m.get("emission").is_some();
                if cold && self.materials.get(&p.mat).is_some_and(glows) {
                    changed[owner] = true;
                    fires.push(bounds);
                    continue;
                }
                rests.push(Rest {
                    owner,
                    part,
                    mesh: None,
                    bounds,
                });
            }
        }
        if rests.is_empty() {
            return Ok(None);
        }
        let bounds: Vec<_> = rests.iter().map(|r| r.bounds).collect();
        // Lamps and small furniture stay whole or go.
        let mut sizes = vec![Bounds::NONE; places.len()];
        let mut counts = vec![0; places.len()];
        for r in &rests {
            sizes[r.owner] = sizes[r.owner].join(&r.bounds);
            counts[r.owner] += 1;
        }
        let long = |i: usize| (sizes[i].hi - sizes[i].lo).max_element();
        let lamps: Vec<bool> = (0..places.len())
            .map(|i| {
                let model = models[&places[i].1].as_ref().expect("a known model");
                // A pane is a plate or two and breaks with its wall.
                let made = model.parts.len() > 3;
                let mut parts = model.parts.iter();
                made && !model.solid
                    && long(i) < 3.5
                    && parts.all(|p| self.timber(&p.mat).is_none())
            })
            .collect();
        let mut ruin = Ruin {
            c,
            tops: Tops::new(&bounds),
            caps: HashMap::default(),
            firm: HashMap::default(),
            shares: HashMap::default(),
        };
        ruin.slopes();
        let walls = rests.iter().filter_map(|r| {
            let (_, id, local, _) = &places[r.owner];
            let mesh = models[id].as_ref()?.parts[r.part].body.mesh();
            Wall::new(&r.bounds, mesh, |v| local.to(v))
        });
        let walls: Vec<_> = walls.collect();
        ruin.overhead(&bounds, &walls);
        let whole = Bounds::new(bounds.iter().flat_map(|b| [b.lo, b.hi]));
        let past = self.previous.2.iter().find(|p| p.fits(c));
        // Parts that loose something, one after the other or side by side.
        let done = theo_geom::try_parts(
            rests.iter(),
            20_000,
            |r| {
                let model = models[&places[r.owner].1].as_ref().expect("a known model");
                40 * model.parts[r.part].body.mesh().triangles.len()
            },
            |_, r| {
                let (_, id, local, turn) = &places[r.owner];
                let model = models[id].as_ref().expect("a known model");
                let p = &model.parts[r.part];
                let soft = p.origin.nature == Nature::Soft || lamps[r.owner];
                if model.ramp {
                    // Stairs stand or fall as a whole.
                    let b = &sizes[r.owner];
                    let mid = 0.5 * (b.lo + b.hi);
                    let edge = 0.4 * b.lo.z.max(0.) + 0.6 * b.hi.z;
                    let stands = ruin.sky(mid.x, mid.y) > edge;
                    return Ok((None, if stands { None } else { Some(vec![]) }));
                }
                let print = past::print(p.body.mesh(), local, *turn, soft);
                let old = past.and_then(|p| p.find(print, &r.bounds, &ruin));
                let left = old
                    .cloned()
                    .unwrap_or_else(|| ruin.weather(&p.body, (local, *turn), soft, &r.bounds));
                Ok::<_, std::convert::Infallible>((Some(print), left))
            },
        )
        .unwrap_or_else(|e| match e {});
        let carried = |rests: &[Rest], i: usize, p: &[f64; 3]| {
            rests.iter().any(|r| {
                let (_, id, local, _) = &places[r.owner];
                r.owner != i
                    && carries(&r.bounds, *p)
                    && match (&r.mesh, &models[id]) {
                        (Some(m), _) => bears(m, |v| v, *p),
                        (_, Some(m)) => bears(m.parts[r.part].body.mesh(), |v| local.to(v), *p),
                        _ => false,
                    }
            })
        };
        // Furniture falls with the floor below it, a shelf does not hang on the
        // wall behind it. Walls hold on to each other.
        let props = places.iter().enumerate().map(|(i, place)| {
            let up = place.1.starts_with("Th_") && sizes[i].lo.z > FLOOR;
            let all = feet(&sizes[i]).into_iter();
            all.filter(|p| up && carried(&rests, i, p)).collect()
        });
        let props: Vec<Vec<_>> = props.collect();
        let mut left = vec![];
        let mut lost: Vec<(usize, usize, Bounds)> = vec![];
        let mut again = HashMap::<_, _, Quick>::default();
        for (r, (print, done)) in rests.into_iter().zip(done) {
            if let Some(print) = print.filter(|_| self.cache) {
                again.insert(print, done.clone());
            }
            let Some(meshes) = done else {
                left.push(r);
                continue;
            };
            changed[r.owner] = true;
            lost.push((r.owner, r.part, r.bounds));
            left.extend(meshes.into_iter().map(|m| Rest {
                bounds: Bounds::new(m.vertices.iter().copied()),
                mesh: Some(m),
                ..r
            }));
        }
        let mut kept = left;
        loop {
            let held = held(&kept, |r, within| {
                let (_, id, local, _) = &places[r.owner];
                match (&r.mesh, &models[id]) {
                    (Some(m), _) => skin(m, within, |v| v),
                    (_, Some(m)) => skin(m.parts[r.part].body.mesh(), within, |v| local.to(v)),
                    _ => vec![],
                }
            });
            let count = kept.len();
            let mut drop = |r: Rest| {
                changed[r.owner] = true;
                if r.mesh.is_none() {
                    lost.push((r.owner, r.part, r.bounds));
                }
            };
            let mut rest = vec![];
            for (r, held) in kept.into_iter().zip(held) {
                if held { rest.push(r) } else { drop(r) }
            }
            let mut left = vec![0; places.len()];
            rest.iter().for_each(|r: &Rest| left[r.owner] += 1);
            let loose: Vec<bool> = props
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let small = lamps[i] || !p.is_empty() && long(i) < 2.;
                    let ramp = models[&places[i].1].as_ref().is_some_and(|m| m.ramp);
                    if (small || ramp) && left[i] < counts[i] {
                        return true;
                    }
                    p.iter()
                        .any(|p| ruin.sky(p[0], p[1]) < p[2] - 0.12 || !carried(&rest, i, p))
                })
                .collect();
            kept = vec![];
            for r in rest {
                if loose[r.owner] {
                    drop(r)
                } else {
                    kept.push(r)
                }
            }
            if kept.len() == count {
                break;
            }
        }
        // Furniture that only went out stays what it is, a chest still opens.
        let mut sound = vec![0; places.len()];
        for r in kept.iter().filter(|r| r.mesh.is_none()) {
            sound[r.owner] += 1;
        }
        for (i, place) in places.iter().enumerate() {
            let whole = counts[i] > 0 && sound[i] == counts[i];
            if changed[i] && whole && place.1.starts_with("Th_") {
                let id = self.dark(&place.1)?;
                let member = &mut self.layout.members[place.0];
                (member.id, member.variant) = (id, None);
                changed[i] = false;
            }
        }
        // Loose ends that still touch the ground keep their models.
        let mut pools: BTreeMap<Key, Vec<Piece>> = BTreeMap::new();
        let mut edges = vec![];
        for r in kept.iter().filter(|r| changed[r.owner]) {
            let (_, id, local, turn) = &places[r.owner];
            let model = models[id].as_ref().expect("a known model");
            let p = &model.parts[r.part];
            let key = key(*turn, &r.bounds);
            let axes = shared(key);
            let mut boxes = vec![];
            if model.solid {
                boxes = match &r.mesh {
                    Some(m) if model.hull => {
                        vec![Bounds::new(m.vertices.iter().map(|v| axes.back(*v)))]
                    }
                    None if model.hull => {
                        let all = p.body.mesh().vertices.iter();
                        vec![Bounds::new(all.map(|v| axes.back(local.to(*v))))]
                    }
                    Some(m) => columns(m, |v| axes.back(v)),
                    None => columns(p.body.mesh(), |v| axes.back(local.to(v))),
                };
            }
            if r.mesh.is_some() && self.timber(&p.mat) == Some(false) {
                edges.extend(r.mesh.iter().flat_map(|m| breaks(m, &ruin)));
            }
            let mesh = match &r.mesh {
                Some(m) => written(m, |v| axes.back(v)),
                None => written(p.body.mesh(), |v| axes.back(local.to(v))),
            };
            // A whole part that only moves keeps its shape. Rounded corners
            // of fine relief could cross each other.
            let whole = r.mesh.is_none();
            let sculpted = p.value.get("sculpt").is_some();
            let value = if whole && !(sculpted && mesh.clone().validate().is_ok()) {
                let mut v = p.value.clone();
                let mut ops = v["ops"].as_array().cloned().unwrap_or_default();
                if local.scale != 1. {
                    let by = [local.scale; 3];
                    ops.push(json!({"scale":by}));
                }
                ops.push(json!({"move":point(axes.back(local.at))}));
                v["ops"] = Value::Array(ops);
                v
            } else {
                let points: Vec<_> = mesh.vertices.iter().map(|v| v.to_array()).collect();
                json!({"shape":{"mesh":{"vertices":points,"triangles":mesh.triangles}}})
            };
            pools.entry(key).or_default().push(Piece {
                mat: p.mat.clone(),
                value,
                origin: broken(p.origin),
                boxes,
                hull: model.hull,
            });
        }
        let standing: Vec<Bounds> = kept
            .iter()
            .filter(|r| r.bounds.hi.z > 0.45 && r.bounds.lo.z < 1.4)
            .map(|r| r.bounds)
            .collect();
        for (owner, (_, id, local, _)) in places.iter().enumerate() {
            let model = models[id].as_ref().expect("a known model");
            let Some(leaf) = &model.leaf else { continue };
            let glows = |p: &Part| {
                let m = self.materials.get(&p.mat);
                m.is_some_and(|m| m.get("emission").is_some())
            };
            let hash = |s: u32| {
                let [x, y] = [local.at.x, local.at.y].map(|v| (v * 100.).round() as i64);
                c.hash(s, x, y)
            };
            let old = c.ruin >= COLD && hash(51) < 0.45;
            let dead = cold && model.parts.iter().any(glows);
            if !old && !dead && hangs(model, local, &ruin, &kept) {
                continue;
            }
            changed[owner] = true;
            if hash(52) < 0.6 {
                let parts = model.parts[leaf.clone()].iter();
                let parts = parts.filter(|p| !(cold && glows(p))).collect::<Vec<_>>();
                lay(&parts, local, hash(53) - 0.5, &standing, &mut pools);
            }
        }
        // Slabs and paving. Outside, rubble lies on the terrain.
        let floors: Vec<Bounds> = kept
            .iter()
            .map(|r| r.bounds)
            .filter(|b| b.hi.z.abs() < 0.3 && (b.hi - b.lo).truncate().min_element() > 0.25)
            .collect();
        let line = places.first().map_or(0, |p| self.layout.members[p.0].line);
        let mut fresh = vec![];
        self.beams(c, &lost, &places, &models, &standing, &mut pools);
        let mut count = 0;
        for (key, pieces) in pools {
            let axes = shared(key);
            let (hulls, boxes) = pieces.into_iter().partition(|p| p.hull);
            for pieces in chunks(boxes).into_iter().chain(chunks(hulls)) {
                count += 1;
                let id = format!("ThRuin{number}_{count}");
                self.shared(&id, line, pieces)?;
                let at = frame.to(axes.at);
                fresh.push(Placement::fixed(
                    &id,
                    at,
                    c.yaw + key.0 as f64 / 1000.,
                    line,
                ));
            }
        }
        let heaps = self.heaps(
            c,
            number,
            line,
            &lost,
            &places,
            &models,
            [&standing, &floors],
        )?;
        fresh.extend(heaps);
        fresh.extend(self.moss(c, line, &edges)?);
        if self.cache {
            self.templates.2.push(Arc::new(Past::new(ruin, again)));
        }
        self.lights(&frame, &kept, &fires, &whole);
        // Untouched copies stay where they are.
        let mut gone: BTreeSet<usize> = BTreeSet::new();
        for (i, p) in places.iter().enumerate() {
            if changed[i] {
                gone.insert(p.0);
            }
        }
        let mut i = 0;
        self.layout.members.retain(|_| {
            i += 1;
            !gone.contains(&(i - 1))
        });
        let mut i = 0;
        marks.retain(|_| {
            i += 1;
            !gone.contains(&(i - 1))
        });
        self.layout.members.extend(fresh);
        marks.resize(self.layout.members.len(), 0);
        let [lo, hi] = [whole.lo, whole.hi];
        Ok(Some(crate::world::check::Ruin {
            at: c.at,
            yaw: c.yaw,
            lo,
            hi,
        }))
    }
    /// The same model without its flames and glowing panes.
    fn dark(&mut self, id: &str) -> Result<String> {
        let dark = format!("{id}_dark");
        if self.aliases.contains_key(&dark) {
            return Ok(dark);
        }
        let mut names = vec![];
        for (n, name) in self.aliases[id].clone().iter().enumerate() {
            let all = &self.locations.models;
            let at = all.iter().position(|m| m.id == *name);
            let at = at.expect("a known model");
            let mut proto: Value = serde_json::from_str(self.prototypes[at].get())
                .map_err(|e| error(e.to_string()))?;
            let mut from = all[at].clone();
            let mut out = BTreeSet::new();
            if let Some(look) = proto["look"]["materials"].as_array_mut() {
                look.retain(|m| {
                    let glows = m.get("emission").is_some();
                    if glows {
                        let all = m["parts"].as_array().into_iter().flatten();
                        out.extend(all.filter_map(|v| v.as_str().map(str::to_owned)));
                    }
                    !glows
                });
            }
            let stays = |p: &Value| p["id"].as_str().is_none_or(|id| !out.contains(id));
            let Some(parts) = proto["model"]["parts"].as_array_mut() else {
                continue;
            };
            let mut left = parts.iter().map(stays).collect::<Vec<_>>().into_iter();
            from.parts.retain(|_| left.next().unwrap_or(true));
            parts.retain(stays);
            if parts.is_empty() {
                continue;
            }
            if let Some(all) = proto.get_mut("usable").and_then(Value::as_array_mut) {
                all.retain(|u| u["kind"] != "lamp");
                if all.is_empty() {
                    proto.as_object_mut().expect("a model").remove("usable");
                }
            }
            from.id = if n == 0 {
                dark.clone()
            } else {
                format!("{name}_dark")
            };
            from.continued = !names.is_empty();
            names.push(from.id.clone());
            self.register(proto, from)?;
        }
        self.aliases.insert(dark.clone(), names);
        Ok(dark)
    }
    /// Register a model of finished parts with its collision boxes.
    fn shared(&mut self, id: &str, line: usize, pieces: Vec<Piece>) -> Result<()> {
        let mut parts = vec![];
        let mut lines = vec![];
        let mut boxes = vec![];
        let hull = pieces.first().is_some_and(|p| p.hull);
        let mut used: BTreeMap<String, Vec<Value>> = BTreeMap::new();
        for p in pieces {
            let mut v = p.value;
            v["id"] = json!(format!("{}-{}", p.mat, parts.len()));
            used.entry(p.mat).or_default().push(v["id"].clone());
            parts.push(v);
            lines.push(p.origin);
            boxes.extend(p.boxes);
        }
        let mut look = vec![];
        for (m, parts) in used {
            let mut value = self.materials[&m].clone();
            value["parts"] = Value::Array(parts);
            look.push(value);
        }
        let count = parts.len();
        let mut proto = json!({"model":{"v":1,"parts":parts},"look":{"materials":look}});
        if hull {
            proto["colliders"] = json!(count);
            proto["hull"] = json!(true);
        } else if !boxes.is_empty() {
            let all = fewer(boxes).into_iter();
            let all = all.map(|b| json!({"lo":point(b.lo),"hi":point(b.hi)}));
            proto["boxes"] = all.collect();
        }
        self.register(
            proto,
            Located {
                id: id.to_owned(),
                line,
                unit: 1.,
                parts: lines,
                continued: false,
                nature: Nature::Built,
            },
        )?;
        self.aliases.insert(id.to_owned(), vec![id.to_owned()]);
        Ok(())
    }
    /// Long pieces of timber come to lie on the floor below their place.
    fn beams(
        &self,
        c: &Crumble,
        lost: &[(usize, usize, Bounds)],
        places: &[(usize, String, Frame, f64)],
        models: &BTreeMap<String, Option<Model>>,
        standing: &[Bounds],
        pools: &mut BTreeMap<Key, Vec<Piece>>,
    ) {
        let mut found = vec![];
        for (n, (owner, part, b)) in lost.iter().enumerate() {
            let (_, id, local, _) = &places[*owner];
            let p = &models[id].as_ref().expect("a known model").parts[*part];
            let size = b.hi - b.lo;
            if b.lo.z < 1.5 || self.timber(&p.mat) != Some(true) || size.max_element() < 1.3 {
                continue;
            }
            found.push((c.hash(31, n as i64, 0), n, p, local));
        }
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut taken: Vec<Bounds> = vec![];
        for (_, n, p, local) in found {
            if taken.len() >= 16 {
                break;
            }
            let mesh = p.body.mesh();
            let points: Vec<_> = mesh.vertices.iter().map(|v| local.to(*v)).collect();
            let mid = points.iter().copied().sum::<Vec3>() / points.len() as f64;
            let far = |from: Vec3| {
                let all = points.iter().copied();
                all.max_by(|a, b| {
                    a.distance_squared(from)
                        .total_cmp(&b.distance_squared(from))
                })
                .expect("corners")
            };
            let end = far(mid);
            let along = end - far(end);
            let long = along.length();
            // Boards and beams, no plates.
            let thick = points
                .iter()
                .map(|v| (*v - mid).cross(along).length() / long)
                .fold(0., f64::max);
            if thick > 0.3 || thick > 0.2 * long || long > 7. {
                continue;
            }
            let r = [1, 2, 3].map(|s| c.hash(31 + s, n as i64, 7) - 0.5);
            let flat = libm::atan2(along.y, along.x) + 1.1 * r[0];
            let tilt = (6. + 10. * (r[1] + 0.5)).to_radians().min(0.5 / long);
            let to = Vec3::new(
                libm::cos(flat) * libm::cos(tilt),
                libm::sin(flat) * libm::cos(tilt),
                libm::sin(tilt),
            );
            let turn = arc(along / long, to);
            let mut points: Vec<_> = points.into_iter().map(|v| turn(v - mid)).collect();
            let low = points.iter().map(|v| v.z).fold(f64::INFINITY, f64::min);
            let at = Vec3::new(mid.x + r[2], mid.y - r[1], -low + 0.01);
            points.iter_mut().for_each(|v| *v += at);
            let place = Bounds::new(points.iter().copied());
            // Upper floors may hold it as well, but nobody would see why.
            let hit = |o: &Bounds| place.meets(o, 0.05);
            if standing.iter().any(hit) || taken.iter().any(|o| place.meets(o, -0.2)) {
                continue;
            }
            taken.push(place);
            let key = (
                0,
                (at.x / PLACE).floor() as i64,
                (at.y / PLACE).floor() as i64,
            );
            let axes = shared(key);
            let points: Vec<_> = points.into_iter().map(|v| point(axes.back(v))).collect();
            pools.entry(key).or_default().push(Piece {
                mat: p.mat.clone(),
                value: json!({"shape":{"mesh":{"vertices":points,"triangles":mesh.triangles}}}),
                origin: broken(p.origin),
                boxes: vec![],
                hull: false,
            });
        }
    }
    /// Rubble where stone has fallen. It is low enough to walk over.
    #[allow(clippy::too_many_arguments)]
    fn heaps(
        &mut self,
        c: &Crumble,
        number: usize,
        line: usize,
        lost: &[(usize, usize, Bounds)],
        places: &[(usize, String, Frame, f64)],
        models: &BTreeMap<String, Option<Model>>,
        [standing, floors]: [&[Bounds]; 2],
    ) -> Result<Vec<Placement>> {
        let cell = 1.1;
        let mut grid: BTreeMap<(i64, i64), Loss> = BTreeMap::new();
        let mut all: BTreeMap<String, f64> = BTreeMap::new();
        let mut wood: BTreeMap<String, f64> = BTreeMap::new();
        for (owner, part, b) in lost {
            let p = &models[&places[*owner].1]
                .as_ref()
                .expect("a known model")
                .parts[*part];
            let timber = self.timber(&p.mat);
            if timber == Some(true) {
                *wood.entry(p.mat.clone()).or_default() += volume(p.body.mesh());
            }
            if timber != Some(false) || p.origin.nature == Nature::Soft {
                continue;
            }
            let samples = Ruin::samples(b, 0.6);
            let volume = volume(p.body.mesh()) / samples.len() as f64;
            for [x, y] in samples {
                let gone = (b.hi.z - c.left(x, y) * b.hi.z) / (b.hi.z - b.lo.z).max(0.1);
                let v = volume * gone.clamp(0., 1.);
                let place = ((x / cell).floor() as i64, (y / cell).floor() as i64);
                let loss = grid.entry(place).or_default();
                loss.stone += v;
                *loss.mats.entry(p.mat.clone()).or_default() += v;
                *all.entry(p.mat.clone()).or_default() += v;
            }
        }
        let mut mats: Vec<_> = all.into_iter().collect();
        mats.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        let Some((main, _)) = mats.first().cloned() else {
            return Ok(vec![]);
        };
        let more = |i: usize| mats.get(i).map_or(&main, |m| &m.0).clone();
        // A framed house leaves plaster, tiles and timber, no round stones.
        let sum = |all: &mut dyn Iterator<Item = f64>| all.fold(0., |a, b| a + b);
        let stone = sum(&mut mats.iter().map(|m| m.1));
        let framed = sum(&mut wood.values().copied()) > 0.6 * stone
            || self.materials[&main]["detail"]["pattern"] == "plaster";
        let beam = wood
            .iter()
            .max_by(|a, b| a.1.total_cmp(b.1).then(b.0.cmp(a.0)));
        let beam = beam.filter(|_| framed).map_or(&main, |b| b.0).clone();
        let kind = if framed { "shards" } else { "loose" };
        let palette = [main.clone(), more(1), more(2), beam, main.clone()].join("/");
        let ground = self.job.get("ground").is_some();
        let frame = Frame::new(c.at, c.yaw, 1.);
        let mut put = vec![];
        let mut made = BTreeSet::new();
        for ((i, j), loss) in grid {
            let hash = |s: u32| c.hash(40 + s, i, j);
            if loss.stone < 0.05 || hash(0) > 0.35 + 0.5 * c.ruin {
                continue;
            }
            let size = if loss.stone > 0.5 && hash(1) < 0.7 {
                1
            } else {
                0
            };
            let reach = [0.5, 0.75][size];
            let mid = [i, j].map(|v| (v as f64 + 0.5) * cell);
            let free = |x: f64, y: f64| {
                let b = Bounds {
                    lo: Vec3::new(x - reach, y - 0.7 * reach, 0.),
                    hi: Vec3::new(x + reach, y + 0.7 * reach, 0.4),
                };
                !standing.iter().any(|o| b.meets(o, -0.12))
            };
            // Beside a wall that still stands, on either side of it.
            let turn = (4. * hash(2)) as usize;
            let ways = [[0., 0.], [1., 0.], [0., 1.], [-1., 0.], [0., -1.]];
            let tries = (0..9).map(|n| {
                let way = ways[if n == 0 { 0 } else { 1 + (n - 1 + turn) % 4 }];
                let far = if n < 5 { 0.8 } else { 1.3 };
                [mid[0] + way[0] * far, mid[1] + way[1] * far]
            });
            let Some([x, y]) = tries.into_iter().find(|p| free(p[0], p[1])) else {
                continue;
            };
            let look = (3. * hash(3)) as usize;
            let id = format!("ThRubble{number}_{}", 3 * size + look + 1);
            if made.insert(id.clone()) {
                let dims = [[1., 0.75, 0.24], [1.6, 1.15, 0.36]][size].map(|v: f64| v.to_string());
                let shape = format!("heap {kind} {palette}/Moss {}", dims.join(","));
                let input = GroupInput {
                    seed: salted("rubble", (3 * size + look) as u32),
                    unit: Unit::Metre,
                    options: json!({}),
                    lines: vec![(0, format!("barrier {shape}"))],
                };
                self.lower(id.clone(), line, input)?;
            }
            // Outside, the ground may lie lower than the floor.
            let outside = ground
                && !floors
                    .iter()
                    .any(|b| x > b.lo.x && y > b.lo.y && x < b.hi.x && y < b.hi.y);
            let at = frame.to(Vec3::new(x, y, if outside { 0. } else { -0.02 }));
            let yaw = c.yaw + 360. * hash(4);
            let mut p = Placement::fixed(&id, at, yaw, line);
            if outside {
                p.at.z = -0.03;
                p.snap = true;
            }
            put.push(p);
        }
        Ok(put)
    }
    /// Cushions of moss on broken stone.
    fn moss(&mut self, c: &Crumble, line: usize, edges: &[(Vec3, f64)]) -> Result<Vec<Placement>> {
        let frame = Frame::new(c.at, c.yaw, 1.);
        let mut put: Vec<Placement> = vec![];
        for (n, (p, area)) in edges.iter().enumerate() {
            let hash = |s: u32| c.hash(60 + s, n as i64, 0);
            if hash(0) > 5. * area || put.len() >= 400 {
                continue;
            }
            if !self.aliases.contains_key("ThRuinMoss") {
                let input = GroupInput {
                    seed: 1,
                    unit: Unit::Metre,
                    options: json!({}),
                    lines: vec![(0, "orb Moss 0,0,0 .13,.1,.045 sides=10".to_owned())],
                };
                self.lower("ThRuinMoss".into(), line, input)?;
            }
            let mut p = Placement::fixed("ThRuinMoss", frame.to(*p), 360. * hash(1), line);
            p.scale = 0.6 + 0.6 * hash(2);
            put.push(p);
        }
        Ok(put)
    }
    /// A lamp that has fallen or gone out gives no light.
    fn lights(&mut self, frame: &Frame, kept: &[Rest], fires: &[Bounds], whole: &Bounds) {
        let lit = |v: &Value| {
            let p: Option<[f64; 3]> = serde_json::from_value(v["at"].clone()).ok();
            let Some(p) = p else { return true };
            let p = frame.back(Vec3::from_array(p));
            let point = Bounds { lo: p, hi: p };
            if fires.iter().any(|b| b.meets(&point, 1.)) {
                return false;
            }
            !whole.meets(&point, 0.) || kept.iter().any(|r| r.bounds.meets(&point, 0.7))
        };
        self.glows.retain(&lit);
        let Some(lights) = self.studio.get_mut("lights").and_then(Value::as_array_mut) else {
            return;
        };
        let mut tags = crate::world::lamps::Tags::default();
        let mut list = vec![];
        for (i, v) in std::mem::take(lights).into_iter().enumerate() {
            let sun = v.get("angle").is_some() || v.get("spot").is_some();
            if !sun && !lit(&v) {
                continue;
            }
            if let Some(tag) = self.tags.remove(&i) {
                tags.insert(list.len(), tag);
            }
            list.push(v);
        }
        *lights = list;
        self.tags = tags;
    }
    /// Models without any copy leave the scene.
    fn unused(&mut self) {
        let mut used = BTreeSet::new();
        for p in &self.layout.members {
            let id = p.variant.as_ref().unwrap_or(&p.id);
            used.extend(self.aliases.get(id).into_iter().flatten().cloned());
        }
        let keep: Vec<_> = self
            .locations
            .models
            .iter()
            .map(|m| used.contains(&m.id))
            .collect();
        let mut k = keep.iter();
        self.prototypes.retain(|_| k.next() == Some(&true));
        let mut k = keep.iter();
        self.locations.models.retain(|_| k.next() == Some(&true));
    }
}
/// Whether the wall still stands on both sides of a door and above it.
fn hangs(door: &Model, local: &Frame, ruin: &Ruin<'_>, kept: &[Rest]) -> bool {
    let corners = door.parts.iter().flat_map(|p| &p.body.mesh().vertices);
    let b = Bounds::new(corners.copied());
    let y = 0.5 * (b.lo.y + b.hi.y);
    let there = |p: Vec3| {
        let point = Bounds { lo: p, hi: p };
        kept.iter().any(|r| r.bounds.meets(&point, 0.1))
    };
    let side = [b.lo.x - 0.1, b.hi.x + 0.1];
    let walls = side.iter().all(|x| {
        let high = [0.3, 0.6, 0.95].map(|k| local.to(Vec3::new(*x, y, k * b.hi.z)));
        high.into_iter().all(there)
    });
    let mid = 0.5 * (b.lo.x + b.hi.x);
    // Steps between both ends show a hole in the lintel.
    let lintel = (0..=8).all(|i| {
        let x = side[0] + (side[1] - side[0]) * f64::from(i) / 8.;
        let p = local.to(Vec3::new(x, y, b.hi.z));
        ruin.sky(p.x, p.y) > p.z + 0.15
    });
    let floor = local.at.z <= FLOOR || there(local.to(Vec3::new(mid, y, -0.1)));
    walls && lintel && floor && there(local.to(Vec3::new(mid, y, b.hi.z + 0.1)))
}
/// A leaf that has come off lies on the floor before its doorway.
fn lay(
    parts: &[&Part],
    local: &Frame,
    turn: f64,
    standing: &[Bounds],
    pools: &mut BTreeMap<Key, Vec<Piece>>,
) {
    if local.at.z > FLOOR {
        return;
    }
    let all = parts.iter().flat_map(|p| &p.body.mesh().vertices);
    let b = Bounds::new(all.copied());
    let down = Frame::new(Vec3::new(0.4 * turn, -0.35, 0.012 - b.lo.y), 50. * turn, 1.);
    let to = |v: Vec3| local.to(down.to(Vec3::new(v.x, -v.z, v.y)));
    let points = parts.iter().flat_map(|p| &p.body.mesh().vertices);
    let place = Bounds::new(points.map(|v| to(*v)));
    if parts.is_empty() || standing.iter().any(|o| place.meets(o, 0.)) {
        return;
    }
    let key = key(0., &place);
    let axes = shared(key);
    for p in parts {
        let mesh = p.body.mesh();
        let points: Vec<_> = mesh
            .vertices
            .iter()
            .map(|v| point(axes.back(to(*v))))
            .collect();
        pools.entry(key).or_default().push(Piece {
            mat: p.mat.clone(),
            value: json!({"shape":{"mesh":{"vertices":points,"triangles":mesh.triangles}}}),
            origin: broken(p.origin),
            boxes: vec![],
            hull: false,
        });
    }
}
/// Middle and size of the flat faces along a broken edge.
fn breaks(mesh: &Mesh, ruin: &Ruin<'_>) -> Vec<(Vec3, f64)> {
    let faces = mesh.triangles.iter().filter_map(|t| {
        let [a, b, c] = t.map(|i| mesh.vertices[i as usize]);
        let (mid, up) = ((a + b + c) / 3., (b - a).cross(c - a));
        let edge = (mid.z - ruin.sky(mid.x, mid.y)).abs() < 0.25;
        (edge && up.z > 0.75 * up.length()).then(|| (mid, 0.5 * up.length()))
    });
    faces.collect()
}
/// A mesh as a model stores it: in other axes and in single precision.
fn written(mesh: &Mesh, to: impl Fn(Vec3) -> Vec3) -> Mesh {
    let single = |v: &Vec3| to(*v).as_vec3().as_dvec3();
    Mesh {
        vertices: mesh.vertices.iter().map(single).collect(),
        triangles: mesh.triangles.clone(),
    }
}
fn volume(mesh: &Mesh) -> f64 {
    let six = mesh.triangles.iter().map(|t| {
        let [a, b, c] = t.map(|i| mesh.vertices[i as usize]);
        a.dot(b.cross(c))
    });
    six.sum::<f64>().abs() / 6.
}
/// The shortest turn from one direction to another one.
fn arc(from: Vec3, to: Vec3) -> impl Fn(Vec3) -> Vec3 {
    let axis = from.cross(to);
    let cos = from.dot(to);
    let k = if cos > -0.9999 { 1. / (1. + cos) } else { 0. };
    move |v| {
        if k == 0. {
            // Half a turn, seen from the end a beam looks the same.
            return v;
        }
        v * cos + axis.cross(v) + axis * (axis.dot(v) * k)
    }
}
fn key(turn: f64, b: &Bounds) -> Key {
    let mid = 0.5 * (b.lo + b.hi);
    (
        (turn * 1000.).round() as i64,
        (mid.x / PLACE).floor() as i64,
        (mid.y / PLACE).floor() as i64,
    )
}
/// Axes of a model that several changed copies share.
fn shared(key: Key) -> Frame {
    let at = Vec3::new(key.1 as f64 * PLACE, key.2 as f64 * PLACE, 0.);
    Frame::new(at, key.0 as f64 / 1000., 1.)
}
/// A model takes this many boxes.
const BOXES: usize = 64;
/// Collision of a part in the axes of its model, in upright slices that follow
/// its surface. A part that nearly fills its box takes that one.
fn columns(mesh: &Mesh, to: impl Fn(Vec3) -> Vec3) -> Vec<Bounds> {
    let points: Vec<Vec3> = mesh.vertices.iter().map(|v| to(*v)).collect();
    let b = Bounds::new(points.iter().copied());
    let size = b.hi - b.lo;
    let faces = mesh.triangles.iter();
    let faces: Vec<_> = faces.map(|t| t.map(|i| points[i as usize])).collect();
    let six: f64 = faces.iter().map(|[a, b, c]| a.dot(b.cross(*c))).sum();
    if six.abs() / 6. > 0.8 * size.x * size.y * size.z {
        return vec![b];
    }
    let step = 0.8_f64.max((size.x * size.y / 40.).sqrt());
    let n = [size.x, size.y].map(|v| ((v / step) as usize).clamp(1, 40));
    // Lines through each slice, and where they enter and leave the part.
    let m = [0, 1].map(|k| (size[k] / n[k] as f64 / 0.12).ceil().clamp(2., 12.) as usize);
    let rows = [0, 1].map(|k| n[k] * m[k]);
    let wide = [0, 1].map(|k| size[k] / rows[k] as f64);
    let mut hits: Vec<Vec<f64>> = vec![vec![]; rows[0] * rows[1]];
    for [p, q, r] in &faces {
        let side =
            |a: Vec3, b: Vec3, x: f64, y: f64| (b.x - a.x) * (y - a.y) - (b.y - a.y) * (x - a.x);
        let all = side(*p, *q, r.x, r.y);
        if all.abs() < 1e-12 {
            continue;
        }
        let range = |k: usize| {
            let ends = Bounds::new([*p, *q, *r].into_iter());
            let at = |v: f64| ((v - b.lo[k]) / wide[k] - 0.5).clamp(-1., rows[k] as f64);
            at(ends.lo[k]).ceil().max(0.) as usize..(at(ends.hi[k]).floor() + 1.).max(0.) as usize
        };
        for j in range(1).filter(|j| *j < rows[1]) {
            for i in range(0).filter(|i| *i < rows[0]) {
                // Never along an edge of a box.
                let x = b.lo.x + (i as f64 + 0.5003) * wide[0];
                let y = b.lo.y + (j as f64 + 0.4998) * wide[1];
                let u =
                    [side(*q, *r, x, y), side(*r, *p, x, y), side(*p, *q, x, y)].map(|v| v / all);
                if u.iter().all(|v| *v >= 0.) {
                    hits[j * rows[0] + i].push(u[0] * p.z + u[1] * q.z + u[2] * r.z);
                }
            }
        }
    }
    let mut slices = vec![];
    for j in 0..n[1] {
        for i in 0..n[0] {
            // What is solid on these lines: place, foot and top.
            let mut solid: Vec<([usize; 2], f64, f64)> = vec![];
            for y in j * m[1]..(j + 1) * m[1] {
                for x in i * m[0]..(i + 1) * m[0] {
                    let line = &mut hits[y * rows[0] + x];
                    line.sort_by(f64::total_cmp);
                    solid.extend(line.chunks_exact(2).map(|z| ([x, y], z[0], z[1])));
                }
            }
            solid.sort_by(|a, b| a.1.total_cmp(&b.1));
            // Free height for a head between two of them parts them.
            let mut tiers: Vec<Vec<([usize; 2], f64, f64)>> = vec![];
            let mut top = f64::NEG_INFINITY;
            for s in solid {
                if s.1 > top + 0.4 {
                    tiers.push(vec![]);
                }
                top = top.max(s.2);
                tiers.last_mut().expect("a tier").push(s);
            }
            slices.push(tiers);
        }
    }
    if slices.iter().map(Vec::len).sum::<usize>() > BOXES {
        slices.iter_mut().for_each(|s| *s = vec![s.concat()]);
        slices.retain(|s| !s[0].is_empty());
    }
    let mut all = vec![];
    let mut next: Vec<_> = slices.into_iter().flatten().collect();
    while let Some(tier) = next.pop() {
        let mut tops: BTreeMap<[usize; 2], f64> = BTreeMap::new();
        let mut foot = f64::INFINITY;
        for (at, lo, hi) in &tier {
            foot = foot.min(*lo);
            let top = tops.entry(*at).or_insert(*hi);
            *top = top.max(*hi);
        }
        let ends = [0, 1].map(|k| {
            let all = tops.keys().map(|p| p[k]);
            let first = all.clone().min().unwrap_or(0);
            [first, all.max().map_or(0, |v| v + 1)]
        });
        // Around a bend a box would be mostly empty, halves of it fit better.
        let lines = ends.map(|e| e[1] - e[0]);
        if 2 * tops.len() < lines[0] * lines[1] && all.len() + next.len() + 2 <= BOXES {
            let k = usize::from(lines[1] as f64 * wide[1] > lines[0] as f64 * wide[0]);
            let mid = (ends[k][0] + ends[k][1]) / 2;
            let halves: (Vec<_>, Vec<_>) = tier.into_iter().partition(|s| s.0[k] < mid);
            next.extend([halves.0, halves.1]);
            continue;
        }
        let top = tops.values().sum::<f64>() / tops.len() as f64;
        if top > foot + 0.05 {
            let at = |e: usize| [0, 1].map(|k| b.lo[k] + ends[k][e] as f64 * wide[k]);
            let ([x0, y0], [x1, y1]) = (at(0), at(1));
            all.push(Bounds {
                lo: Vec3::new(x0, y0, foot),
                hi: Vec3::new(x1, y1, top),
            });
        }
    }
    all
}
/// Join boxes that fill nearly the same space as one, such as the stones of a
/// wall.
fn fewer(mut all: Vec<Bounds>) -> Vec<Bounds> {
    let volume = |b: &Bounds| (b.hi - b.lo).element_product();
    let mut i = 0;
    while i < all.len() {
        let fits = (i + 1..all.len()).find(|j| {
            // What the larger one fills by itself does not pay for a doorway.
            let (a, b) = (&all[i], &all[*j]);
            let shared = (a.hi.min(b.hi) - a.lo.max(b.lo)).max(Vec3::ZERO);
            let filled = volume(a) + volume(b) - shared.element_product();
            volume(&a.join(b)) - filled < 0.08 * volume(a).min(volume(b))
        });
        match fits {
            // The larger box may take in those before it now.
            Some(j) => {
                all[i] = all[i].join(&all[j]);
                all.remove(j);
                i = 0;
            }
            None => i += 1,
        }
    }
    all
}
/// Few enough parts and boxes for one model each.
fn chunks(pieces: Vec<Piece>) -> Vec<Vec<Piece>> {
    let mut all: Vec<Vec<Piece>> = vec![];
    let mut boxes = 0;
    for p in pieces {
        let more = p.boxes.len();
        let fits = all
            .last()
            .is_some_and(|l| l.len() < 250 && boxes + more <= BOXES);
        if !fits {
            all.push(vec![]);
            boxes = 0;
        }
        boxes += more;
        all.last_mut().expect("a list").push(p);
    }
    all
}
