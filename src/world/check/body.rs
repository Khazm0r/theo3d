//! Where a person can stand and go. The same rules as `tools/engine/walk.gd`
//! on the same boxes, slopes and height fields that a game gets, so a script
//! can be checked without an engine.
use super::super::quick::Quick;
use super::{HeightField, Input, Instance, Vec3};
use std::collections::{HashMap, HashSet};

/// Half the width and the height of a person, in metres.
pub(super) const RADIUS: f64 = 0.35;
pub(super) const TALL: f64 = 1.8;
/// Between two places to stand.
pub(super) const CELL: f64 = 0.25;
/// Between two of them, for a gap that the grid just misses.
const ASIDE: [f64; 4] = [0.06, -0.06, 0.12, -0.12];
/// The feet float this much above the ground, as on a slope.
const LIFT: f64 = 0.12;
/// Places of one search. Beyond that the answer stays open.
const LIMIT: usize = 400_000;
const CRACK: f64 = 0.002;
const HASH: f64 = 1.;
/// Metres of one square in the table of grounds.
const LAND: f64 = 16.;

/// A collision box, turned around Z. A ramp fills its lower half along +Y.
#[derive(Clone)]
pub(super) struct Block {
    pub mid: Vec3,
    pub half: Vec3,
    turn: (f64, f64),
    ramp: bool,
    /// Where the origin of a winding step lies beside its middle.
    wind: Option<f64>,
    /// Rise of its upper and lower side along X.
    slope: f64,
    /// Placement it belongs to.
    pub owner: usize,
}
impl Block {
    /// A box of a model, by its middle and size, at a placement.
    pub fn new(item: &Instance, (mid, size): (Vec3, Vec3), ramp: bool, owner: usize) -> Self {
        Self {
            mid: item.transform(mid),
            half: size * (0.5 * f64::from(item.scale)),
            turn: libm::sincos(f64::from(item.yaw).to_radians()),
            ramp,
            wind: None,
            slope: 0.,
            owner,
        }
    }
    /// Where its X and Y point.
    pub fn axes(&self) -> [Vec3; 2] {
        let (s, c) = self.turn;
        [Vec3::new(c, s, 0.), Vec3::new(-s, c, 0.)]
    }
    fn local(&self, x: f64, y: f64) -> [f64; 2] {
        let (s, c) = self.turn;
        let [x, y] = [x - self.mid.x, y - self.mid.y];
        [c * x + s * y, c * y - s * x]
    }
    /// Half the length of a ramp there. Winding steps narrow to the origin.
    fn long(&self, u: f64) -> f64 {
        let part = |o: f64| (u - o).abs() / (o.abs() + self.half.x);
        self.half.y * self.wind.map_or(1., |o| part(o).clamp(0.02, 1.))
    }
    /// Height of its upper side at a position inside its outline.
    fn top(&self, x: f64, y: f64) -> Option<f64> {
        let [u, v] = self.local(x, y);
        // Two boxes that touch leave no crack between them.
        (u.abs() <= self.half.x + CRACK && v.abs() <= self.half.y + CRACK).then(|| {
            let share = if self.ramp {
                let share = (v / self.long(u)).min(1.);
                self.wind.map_or(share, |_| share.max(-1.))
            } else {
                1.
            };
            self.mid.z + self.half.z * share + self.slope * u
        })
    }
    /// Distance to an upright line from `low` to `high`.
    fn distance(&self, x: f64, y: f64, low: f64, high: f64) -> f64 {
        let [u, v] = self.local(x, y);
        let rise = self.slope * u.clamp(-self.half.x, self.half.x);
        let (low, high) = (low - rise, high - rise);
        let side = |d: f64, h: f64| (d.abs() - h).max(0.);
        let flat = side(u, self.half.x).hypot(side(v, self.half.y));
        let top = if self.ramp {
            self.mid.z + self.half.z * (v / self.long(u)).clamp(-1., 1.)
        } else {
            self.mid.z + self.half.z
        };
        let mut up = (low - top).max(self.mid.z - self.half.z - high).max(0.);
        if self.ramp && up > 0. {
            // Straight to the slope instead of straight down.
            let long = self.long(u);
            up *= long / long.hypot(self.half.z);
        }
        flat.hypot(up)
    }
}

/// How a searching body differs from a person. Finding a way only with one
/// of these tells what is wrong with the place it leads through.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Gait {
    pub radius: f64,
    pub tall: f64,
    /// Climbs up to this height without a slope.
    pub climb: f64,
    /// Passes through placed things, but still stands on them.
    pub ghost: bool,
    /// Also steps between the points of the grid.
    pub aside: bool,
}
pub(super) const PERSON: Gait = Gait {
    radius: RADIUS,
    tall: TALL,
    climb: 0.12,
    ghost: false,
    aside: true,
};

#[derive(Clone, Copy)]
pub(super) struct Node {
    pub at: Vec3,
    pub from: usize,
    pub spot: [i32; 2],
}
#[derive(Default)]
pub(super) struct Reach {
    pub nodes: Vec<Node>,
    seen: HashSet<[i32; 3], Quick>,
    pub full: bool,
}
fn key(spot: [i32; 2], z: f64) -> [i32; 3] {
    [spot[0], spot[1], (z / 0.8).round() as i32]
}
impl Reach {
    /// From the start to a node.
    pub fn way(&self, mut i: usize) -> Vec<Vec3> {
        let mut list = vec![self.nodes[i].at];
        while self.nodes[i].from != i {
            i = self.nodes[i].from;
            list.push(self.nodes[i].at);
        }
        list.reverse();
        list
    }
    /// The rest of a way after the last place that was reached here as well.
    pub fn beyond<'w>(&self, way: &'w [Vec3]) -> &'w [Vec3] {
        let base = self.nodes[0].at;
        let known = |p: &Vec3| {
            let spot = [p.x - base.x, p.y - base.y].map(|d| (d / CELL).round() as i32);
            self.seen.contains(&key(spot, p.z))
        };
        &way[way.iter().rposition(known).unwrap_or(0)..]
    }
}

/// A ground. Cells around the way to a cellar are triangles with an opening.
struct Field<'a> {
    map: &'a HeightField,
    mid: Vec3,
    step: f64,
    /// Triangles of each such cell, in rows from the north. Empty without any.
    open: Vec<Option<Vec<[Vec3; 3]>>>,
}
impl<'a> Field<'a> {
    fn new(map: &'a HeightField, mid: Vec3, step: f64) -> Self {
        let mut open = vec![];
        if let Some(p) = &map.patches {
            let n = map.side - 1;
            open.resize(n * n, None);
            let even = |i: usize, j: usize| {
                let j = n - 1 - j;
                p.maps
                    .iter()
                    .any(|[x, y, w, h]| (*x..x + w).contains(&i) && (*y..y + h).contains(&j))
            };
            for i in 0..n {
                for j in 0..n {
                    if !even(i, j) {
                        open[j * n + i] = Some(vec![]);
                    }
                }
            }
            for f in p.faces.chunks_exact(3) {
                // In steps from the north-west corner.
                let f = [f[0], f[1], f[2]].map(|v| {
                    let v = (v - map.center) / map.step;
                    let half = 0.5 * n as f64;
                    Vec3::new(v.x + half, half - v.y, v.z)
                });
                let m = (f[0] + f[1] + f[2]) / 3.;
                let [i, j] = [m.x, m.y].map(|v| (v as usize).min(n - 1));
                open[j * n + i].get_or_insert_with(Vec::new).push(f);
            }
        }
        Self {
            map,
            mid,
            step,
            open,
        }
    }
    fn height(&self, x: f64, y: f64) -> Option<f64> {
        let h = self.map;
        let last = (h.side - 1) as f64;
        // Rows follow -Y.
        let u = (x - self.mid.x) / self.step + 0.5 * last;
        let v = (self.mid.y - y) / self.step + 0.5 * last;
        if !(0.0..=last).contains(&u) || !(0.0..=last).contains(&v) {
            return None;
        }
        let [i, j] = [u, v].map(|t| (t as usize).min(h.side - 2));
        let z = if let Some(Some(list)) = self.open.get(j * (h.side - 1) + i) {
            list.iter().find_map(|[a, b, c]| {
                let (e, f) = (*b - *a, *c - *a);
                let whole = e.x * f.y - e.y * f.x;
                let (du, dv) = (u - a.x, v - a.y);
                let s = (du * f.y - dv * f.x) / whole;
                let t = (e.x * dv - e.y * du) / whole;
                let inside = s >= -1e-6 && t >= -1e-6 && s + t <= 1. + 1e-6;
                inside.then_some(a.z + s * e.z + t * f.z)
            })?
        } else {
            let [u, v] = [u - i as f64, v - j as f64];
            let at = |i: usize, j: usize| h.heights[j * h.side + i];
            let a = at(i, j) * (1. - u) + at(i + 1, j) * u;
            let b = at(i, j + 1) * (1. - u) + at(i + 1, j + 1) * u;
            (a * (1. - v) + b * v) / h.step
        };
        Some(self.mid.z + z * self.step)
    }
}

pub(super) struct Hall<'a> {
    blocks: Vec<Block>,
    cells: HashMap<(i32, i32), Vec<u32>, Quick>,
    fields: Vec<Field<'a>>,
    /// Numbers of the grounds around each square.
    lands: HashMap<(i32, i32), Vec<u32>, Quick>,
    /// Things that somebody could move away.
    pub loose: Vec<bool>,
    /// Lakes and streams of lava.
    lava: Vec<&'a crate::generate::basin::Plan>,
}
fn cell(v: f64) -> i32 {
    (v / HASH).floor() as i32
}
/// Places close to one of the grid: along both axes and across.
fn aside(x: f64, y: f64) -> impl Iterator<Item = [f64; 2]> {
    ASIDE
        .into_iter()
        .flat_map(move |d| [[x + d, y], [x, y + d], [x + d, y + d], [x + d, y - d]])
}

impl<'a> Hall<'a> {
    pub fn new(input: &Input<'a>, loose: Vec<bool>) -> Self {
        let mut hall = Self {
            blocks: vec![],
            cells: HashMap::default(),
            fields: vec![],
            lands: HashMap::default(),
            loose,
            lava: input.job.water.0.iter().filter(|p| p.lava()).collect(),
        };
        let items = input.batches.iter().flat_map(|b| &b.items);
        let lands: Vec<_> = (items.clone())
            .filter_map(|i| Some((i, input.models[i.model].terrain.as_ref()?)))
            .collect();
        let fields = theo_geom::try_parts(
            lands.into_iter(),
            usize::MAX,
            |(_, h)| h.patches.as_ref().map_or(0, |p| p.faces.len()),
            |_, (item, h)| {
                let mid = item.transform(h.center);
                let field = Field::new(h, mid, h.step * f64::from(item.scale));
                Ok::<_, std::convert::Infallible>(field)
            },
        );
        let Ok(fields) = fields;
        fields.into_iter().for_each(|f| hall.lay(f));
        for (owner, item) in items.enumerate() {
            let model = &input.models[item.model];
            let scale = f64::from(item.scale);
            // People open doors on their way.
            let usable = &input.job.prototypes[item.model].usable;
            let open = usable.iter().find_map(|u| u.way.pose(item, 1.));
            let item = open.as_ref().unwrap_or(item);
            for b in &model.boxes {
                let (mid, size) = b.shape();
                hall.add(Block {
                    wind: model.wind.then_some(-mid.x * scale),
                    slope: b.slope,
                    ..Block::new(item, (mid, size), model.ramp, owner)
                });
            }
        }
        hall
    }
    fn lay(&mut self, f: Field<'a>) {
        let id = self.fields.len() as u32;
        let reach = 0.5 * f.step * (f.map.side - 1) as f64 + 0.01;
        let square = |v: f64| (v / LAND).floor() as i32;
        for i in square(f.mid.x - reach)..=square(f.mid.x + reach) {
            for j in square(f.mid.y - reach)..=square(f.mid.y + reach) {
                self.lands.entry((i, j)).or_default().push(id);
            }
        }
        self.fields.push(f);
    }
    fn add(&mut self, b: Block) {
        let (s, c) = b.turn;
        let (s, c) = (s.abs(), c.abs());
        // Large enough for the widest body around it.
        let x = c * b.half.x + s * b.half.y + RADIUS + 0.05;
        let y = s * b.half.x + c * b.half.y + RADIUS + 0.05;
        let id = self.blocks.len() as u32;
        for i in cell(b.mid.x - x)..=cell(b.mid.x + x) {
            for j in cell(b.mid.y - y)..=cell(b.mid.y + y) {
                self.cells.entry((i, j)).or_default().push(id);
            }
        }
        self.blocks.push(b);
    }
    /// Boxes around a place, each of them once.
    pub fn within(&self, p: Vec3, reach: f64) -> Vec<&Block> {
        let mut list: Vec<_> = (cell(p.x - reach)..=cell(p.x + reach))
            .flat_map(|i| (cell(p.y - reach)..=cell(p.y + reach)).map(move |j| (i, j)))
            .filter_map(|c| self.cells.get(&c))
            .flatten()
            .copied()
            .collect();
        list.sort_unstable();
        list.dedup();
        list.into_iter().map(|i| &self.blocks[i as usize]).collect()
    }
    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty() && self.fields.is_empty()
    }
    fn near(&self, x: f64, y: f64, ghost: bool) -> impl Iterator<Item = &Block> {
        let list = self.cells.get(&(cell(x), cell(y)));
        let all = list
            .into_iter()
            .flatten()
            .map(|&i| &self.blocks[i as usize]);
        all.filter(move |b| !ghost || !self.loose[b.owner])
    }
    fn land(&self, x: f64, y: f64) -> Option<f64> {
        let [i, j] = [x, y].map(|v| (v / LAND).floor() as i32);
        let near = self.lands.get(&(i, j)).into_iter().flatten();
        let heights = near.filter_map(|i| self.fields[*i as usize].height(x, y));
        heights.reduce(f64::max)
    }
    /// Lower and upper corner of the terrain.
    pub fn span(&self) -> Option<[f64; 4]> {
        let area = |f: &Field<'_>| {
            let half = 0.5 * (f.map.side - 1) as f64 * f.step;
            [
                f.mid.x - half,
                f.mid.y - half,
                f.mid.x + half,
                f.mid.y + half,
            ]
        };
        self.fields.iter().map(area).reduce(super::ways::join)
    }
    pub fn land_at(&self, [x, y]: [f64; 2]) -> Option<f64> {
        self.land(x, y)
    }
    /// The highest floor at most `deep` below a position.
    pub fn ground(&self, p: Vec3, deep: f64, ghost: bool) -> Option<f64> {
        let tops = self.near(p.x, p.y, ghost).filter_map(|b| b.top(p.x, p.y));
        tops.chain(self.land(p.x, p.y))
            .filter(|z| (p.z - deep..=p.z).contains(z))
            .reduce(f64::max)
    }
    /// What a body with its feet here would touch first.
    pub fn touch(&self, foot: Vec3, g: Gait) -> Option<(usize, f64)> {
        // Who climbs steps passes over their edge.
        let lift = if g.climb > PERSON.climb {
            g.climb
        } else {
            LIFT
        };
        let low = foot.z + lift + g.radius;
        let high = (foot.z + LIFT + g.tall - g.radius).max(low);
        self.near(foot.x, foot.y, g.ghost)
            .map(|b| (b.owner, b.distance(foot.x, foot.y, low, high)))
            .filter(|(_, d)| *d < g.radius)
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }
    pub fn fits(&self, foot: Vec3, g: Gait) -> bool {
        self.touch(foot, g).is_none() && !self.burns(foot)
    }
    /// Whether lava lies below these feet. A bridge leads over it.
    pub fn burns(&self, foot: Vec3) -> bool {
        self.lava.iter().any(|plan| {
            let p = plan.local(foot.x, foot.y);
            let s = plan.spot(p);
            s.inside > -0.2 && foot.z < plan.basin.at[2] + s.level + 0.3
        })
    }
    /// The next place to stand from here, at most a hand's breadth aside.
    pub fn step(&self, p: Vec3, x: f64, y: f64, g: Gait) -> Option<Vec3> {
        let near = || {
            let mut all = aside(x, y).filter(|_| g.aside);
            all.find_map(|[x, y]| self.tread(p, x, y, g))
        };
        self.tread(p, x, y, g).or_else(near)
    }
    fn tread(&self, p: Vec3, x: f64, y: f64, g: Gait) -> Option<Vec3> {
        let climb = g.climb.max(CELL + 0.03);
        let up = climb.max(0.6);
        let z = self.ground(Vec3::new(x, y, p.z + up), 2. * up, false)?;
        let q = Vec3::new(x, y, z);
        if (z - p.z).abs() > climb {
            return None;
        }
        // A slope passes through the middle of both, the edge of a step not.
        if g.climb <= PERSON.climb {
            let mid = (p + q) * 0.5;
            let m = self.ground(mid + Vec3::Z * up, 2. * up, false)?;
            if (m - mid.z).abs() > 0.5 * g.climb {
                return None;
            }
        }
        self.fits(q, g).then_some(q)
    }
    /// A free place to stand close to a position.
    pub fn stand(&self, p: Vec3, reach: f64, g: Gait) -> Option<Vec3> {
        let n = (reach / 0.05).ceil() as usize;
        (0..n).find_map(|i| {
            let (s, c) = libm::sincos(i as f64 * 2.4);
            let r = 0.05 * i as f64;
            let q = p + Vec3::new(c * r, s * r, 1.);
            let z = self.ground(q, 3., false)?;
            let foot = Vec3::new(q.x, q.y, z);
            self.fits(foot, g).then_some(foot)
        })
    }
    /// Everything that can be reached on foot without leaving `area`.
    pub fn flood(&self, start: Vec3, area: [f64; 4], g: Gait) -> Reach {
        self.stride(start, area, g, 1)
    }
    /// The same with places only every so many steps, for a large area.
    pub fn stride(&self, start: Vec3, area: [f64; 4], g: Gait, steps: u32) -> Reach {
        self.wander(start, area, g, steps, |_| true)
    }
    /// The same where `allowed` says so.
    pub fn wander(
        &self,
        start: Vec3,
        area: [f64; 4],
        g: Gait,
        steps: u32,
        allowed: impl Fn([f64; 2]) -> bool,
    ) -> Reach {
        let wide = CELL * f64::from(steps);
        let first = Node {
            at: start,
            from: 0,
            spot: [0; 2],
        };
        let mut r = Reach {
            nodes: vec![first],
            seen: HashSet::from_iter([key([0; 2], start.z)]),
            full: false,
        };
        let mut i = 0;
        while i < r.nodes.len() {
            let n = r.nodes[i];
            for [dx, dy] in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
                let spot = [n.spot[0] + dx, n.spot[1] + dy];
                let x = start.x + f64::from(spot[0]) * wide;
                let y = start.y + f64::from(spot[1]) * wide;
                if r.seen.contains(&key(spot, n.at.z))
                    || x < area[0]
                    || y < area[1]
                    || x > area[2]
                    || y > area[3]
                    || !allowed([x, y])
                {
                    continue;
                }
                let go = |at: Vec3, i: u32| {
                    let t = f64::from(i) / f64::from(steps);
                    let [u, v] = [n.at.x + (x - n.at.x) * t, n.at.y + (y - n.at.y) * t];
                    self.step(at, u, v, g)
                };
                let near = (1..steps).try_fold(n.at, go);
                let Some(at) = near.and_then(|p| self.step(p, x, y, g)) else {
                    continue;
                };
                if r.seen.insert(key(spot, at.z)) {
                    r.nodes.push(Node { at, from: i, spot });
                }
            }
            if r.nodes.len() > LIMIT {
                r.full = true;
                break;
            }
            i += 1;
        }
        r
    }
    /// The first place of a way that a person cannot take, with its cause.
    pub fn trouble(&self, way: &[Vec3]) -> Option<Trouble> {
        for (i, pair) in way.windows(2).enumerate() {
            let [p, q] = [pair[0], pair[1]];
            if let Some((owner, _)) = self.touch(q, PERSON) {
                // The edge of a step is in the way before the step is.
                let next = way[i..].windows(2).take(3);
                let rise = |w: &&[Vec3]| (w[1].z - w[0].z).abs() > CELL + 0.03;
                if let Some(w) = next.into_iter().find(rise) {
                    let top = w[0].z.max(w[1].z);
                    let at = if w[1].z == top { w[1] } else { w[0] };
                    return Some(self.rise(w[0], w[1], at));
                }
                return Some(self.squeeze(&way[i + 1..], owner));
            }
            if self.step(p, q.x, q.y, PERSON).is_none() {
                return Some(self.rise(p, q, if q.z > p.z { q } else { p }));
            }
        }
        None
    }
    /// A step, or a thing as high as a table that nobody climbs.
    fn rise(&self, p: Vec3, q: Vec3, top: Vec3) -> Trouble {
        let rise = (q.z - p.z).abs();
        match self.under(top) {
            Some(i) if self.loose[i] && rise > 0.6 => Trouble::Blocked(q, i),
            under => Trouble::Step(q, rise, under),
        }
    }
    /// The placement whose box carries a position.
    pub fn under(&self, p: Vec3) -> Option<usize> {
        let on = |b: &&Block| b.top(p.x, p.y).is_some_and(|z| (z - p.z).abs() < 0.02);
        self.near(p.x, p.y, false).find(on).map(|b| b.owner)
    }
    /// The tightest place of the way up to the next one with room.
    fn squeeze(&self, way: &[Vec3], owner: usize) -> Trouble {
        let run = way.iter().take_while(|q| !self.fits(**q, PERSON));
        let mut worst = Trouble::Blocked(way[0], owner);
        let mut least = f64::INFINITY;
        let mut low = false;
        for &q in run {
            // Upright room for a very thin body, then the width for a tall one.
            let slim = Gait {
                radius: 0.05,
                ..PERSON
            };
            let head = (4..=36).rev().map(|n| f64::from(n) * 0.05).find(|h| {
                let g = Gait { tall: *h, ..slim };
                self.fits(q, g)
            });
            let Some(head) = head else {
                let owner = self.touch(q, slim).map_or(owner, |t| t.0);
                return Trouble::Blocked(q, owner);
            };
            if head < TALL - 0.01 {
                // Counts more than the width beside it.
                if !low || head < least {
                    low = true;
                    let owner = self.touch(q, slim).map_or(owner, |t| t.0);
                    (least, worst) = (head, Trouble::Low(q, head + LIFT, owner));
                }
                continue;
            }
            let wide = self.width(q);
            if !low && wide < least {
                (least, worst) = (wide, Trouble::Narrow(q, wide, owner));
            }
        }
        worst
    }
    /// Free width around a position, sliding aside to the middle of the gap.
    fn width(&self, q: Vec3) -> f64 {
        let wide = |p: Vec3| {
            let sizes = (1..=18).map(|n| f64::from(n) * 0.02);
            sizes
                .take_while(|r| {
                    let g = Gait {
                        radius: *r,
                        ..PERSON
                    };
                    self.fits(p, g)
                })
                .last()
                .unwrap_or(0.)
        };
        let mut best = 0f64;
        for i in -5..=5 {
            for j in -5..=5 {
                let p = q + Vec3::new(f64::from(i), f64::from(j), 0.) * 0.025;
                best = best.max(wide(p));
            }
        }
        2. * best
    }
}

pub(super) enum Trouble {
    /// Place, free size and the placement in the way.
    Narrow(Vec3, f64, usize),
    Low(Vec3, f64, usize),
    Step(Vec3, f64, Option<usize>),
    Blocked(Vec3, usize),
}
