//! What stands in a room and where people walk. The finished models of the
//! script are drawn into a plan of the floor, together with their collision
//! boxes, so furniture keeps away from everything a player can touch.
use super::*;
use crate::script::compile;
use std::collections::BTreeSet;
use theo_io::Scene;

/// Cells of the plan, and those of the map that people walk on.
const FINE: f64 = 0.05;
const STEP: f64 = 0.1;
/// Beside an open floor there is this much ground to walk around it.
const EDGE: f64 = 1.2;
/// So many triangles of a model are left out at once.
const FEW: usize = 24;
/// A model that reaches farther than this is known by its parts.
const WIDE: f64 = 30.;
/// Farther than this no obstacle matters.
const FAR: f32 = 1.5;
/// Rows of the pictures of the walls, one step each.
const TALL: usize = 20;
/// Walls of a style stand back this far at most.
const BEHIND: f64 = 1.2;
/// Half the width of a way of one metre.
const WAY: f32 = 0.5;
/// The same for the last steps to a seat.
const SLIM: f32 = 0.43;
/// What narrow places of the building itself still allow.
const NARROW: [f32; 5] = [0.43, 0.37, 0.3, 0.2, 0.1];
/// Half the width of a person.
const BODY: f32 = 0.35;
/// One step of the walk through a finished scene.
const STRIDE: f64 = 0.25;
/// Furniture may close off one part in so many of the free floor, such as a
/// corner.
const LOST: usize = 14;

/// Everything placed by the script so far.
pub(super) struct World {
    place: Vec<Placed>,
    models: BTreeMap<String, Shape>,
}
#[derive(serde::Deserialize)]
struct Placed {
    id: String,
    at: [f64; 3],
    #[serde(default)]
    yaw: f64,
    #[serde(default = "one")]
    scale: f64,
    #[serde(default)]
    snap: bool,
}
fn one() -> f64 {
    1.
}
#[derive(serde::Deserialize)]
struct Head {
    id: String,
    #[serde(default)]
    colliders: usize,
}
/// Triangles and collision boxes of a model.
struct Shape {
    /// Fingerprint of what it is made of.
    recipe: u128,
    mesh: Vec<[Vec3; 3]>,
    /// A ball around each few triangles, neighbours in most models.
    balls: Vec<(Vec3, f64)>,
    boxes: Vec<[Vec3; 2]>,
    reach: f64,
    z: [f64; 2],
}
impl Shape {
    fn new(scene: &Scene, head: &Head, recipe: &str) -> Result<Self> {
        let mut mesh = vec![];
        let (mut reach, mut z) = (0_f64, [f64::INFINITY, f64::NEG_INFINITY]);
        for part in scene.parts() {
            let m = part.solid.mesh();
            for p in &m.vertices {
                reach = reach.max(p.truncate().length());
                z = [z[0].min(p.z), z[1].max(p.z)];
            }
            let corners = |t: &[u32; 3]| t.map(|i| m.vertices[i as usize]);
            mesh.extend(m.triangles.iter().map(corners));
        }
        let boxes = crate::game::collision::groups(scene, head.colliders, None)?
            .iter()
            .map(|g| [g.bounds.min, g.bounds.max])
            .collect();
        let ball = |all: &[[Vec3; 3]]| {
            let ends = [Vec3::INFINITY, Vec3::NEG_INFINITY];
            let points = || all.iter().flatten();
            let [lo, hi] = points().fold(ends, |[a, b], p| [a.min(*p), b.max(*p)]);
            let mid = (lo + hi) * 0.5;
            (mid, points().fold(0., |r: f64, p| r.max(mid.distance(*p))))
        };
        Ok(Self {
            recipe: {
                let mut print = theo_geom::Print::default();
                print.text(recipe);
                print.finish()
            },
            balls: mesh.chunks(FEW).map(ball).collect(),
            mesh,
            boxes,
            reach,
            z,
        })
    }
    /// The highest surface above a point.
    pub fn top(&self, x: f64, y: f64) -> Option<f64> {
        let mut best: Option<f64> = None;
        for [a, b, c] in &self.mesh {
            let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
            if area < 1e-9 {
                continue;
            }
            let u = ((b.x - x) * (c.y - y) - (b.y - y) * (c.x - x)) / area;
            let v = ((c.x - x) * (a.y - y) - (c.y - y) * (a.x - x)) / area;
            let w = 1. - u - v;
            if u.min(v).min(w) >= -1e-9 {
                let z = u * a.z + v * b.z + w * c.z;
                best = Some(best.map_or(z, |b| b.max(z)));
            }
        }
        best
    }
}
impl World {
    /// Build the script as it stands. Also returns its lowered models.
    pub fn read(source: &Source<'_>) -> Result<(Self, compile::Templates)> {
        #[derive(serde::Deserialize)]
        struct Job<'a> {
            #[serde(default)]
            place: Vec<Placed>,
            #[serde(borrow, default)]
            prototypes: Vec<&'a serde_json::value::RawValue>,
        }
        let built = compile::compile(source, true, None, true)?;
        let bad = |e: serde_json::Error| error(e.to_string());
        let job: Job<'_> = serde_json::from_str(&built.world).map_err(bad)?;
        let used: BTreeSet<_> = job.place.iter().map(|p| p.id.as_str()).collect();
        let mut parts = vec![];
        for data in job.prototypes {
            let head: Head = serde_json::from_str(data.get()).map_err(bad)?;
            if used.contains(head.id.as_str()) {
                parts.push((head, data.get()));
            }
        }
        let models = theo_geom::try_parts(
            parts.iter(),
            parts.len() * 2000,
            |(_, data)| data.len(),
            |_, (head, data)| {
                crate::game::prototype::solid(data, 0)
                    .and_then(|scene| Shape::new(&scene, head, data))
                    .map(|shape| (head.id.clone(), shape))
                    .map_err(|e| {
                        let e = e.detail("prototype", head.id.clone());
                        built.locations.explain(e, false)
                    })
            },
        )?;
        let models = models.into_iter().collect();
        let world = Self {
            place: job.place,
            models,
        };
        Ok((world, built.templates))
    }
    /// Whether a thing may reach into the plan of a floor.
    fn reaches(&self, floor: &Floor, p: &Placed, shape: &Shape) -> bool {
        let edge = if floor.shut { 0. } else { EDGE };
        let [w, d] = [floor.size[0], floor.size[1]].map(|v| 0.5 * v + edge);
        let far = libm::hypot(p.at[0] - floor.at.x, p.at[1] - floor.at.y);
        far <= libm::hypot(w, d) + shape.reach * p.scale
    }
    /// Triangles within a distance of a place, in the world.
    pub fn nearby(&self, at: Vec3, reach: f64, each: &mut dyn FnMut([Vec3; 3])) {
        for p in self.place.iter().filter(|p| !p.snap) {
            let Some(shape) = self.models.get(&p.id) else {
                continue;
            };
            let away = [at.x - p.at[0], at.y - p.at[1]];
            if libm::hypot(away[0], away[1]) > shape.reach * p.scale + reach {
                continue;
            }
            let (s, c) = libm::sincos(p.yaw.to_radians());
            let world = |v: Vec3| {
                let v = v * p.scale;
                Vec3::new(
                    p.at[0] + v.x * c - v.y * s,
                    p.at[1] + v.x * s + v.y * c,
                    p.at[2] + v.z,
                )
            };
            for (few, (mid, r)) in shape.mesh.chunks(FEW).zip(&shape.balls) {
                let mid = world(*mid);
                if libm::hypot(mid.x - at.x, mid.y - at.y) <= reach + r * p.scale {
                    few.iter().for_each(|t| each(t.map(world)));
                }
            }
        }
    }
    /// Collision boxes near a place, with their lower edges.
    pub fn solids(&self, at: Vec3, reach: f64) -> Vec<(Quad, f64)> {
        let mut list = vec![];
        for p in self.place.iter().filter(|p| !p.snap) {
            let Some(shape) = self.models.get(&p.id) else {
                continue;
            };
            let away = libm::hypot(at.x - p.at[0], at.y - p.at[1]);
            if away > shape.reach * p.scale + reach {
                continue;
            }
            let (s, c) = libm::sincos(p.yaw.to_radians());
            for [lo, hi] in &shape.boxes {
                let mid = (*lo + *hi) * (0.5 * p.scale);
                let half = (*hi - *lo) * (0.5 * p.scale);
                let q = Quad::new(
                    [
                        p.at[0] + mid.x * c - mid.y * s,
                        p.at[1] + mid.x * s + mid.y * c,
                    ],
                    [half.x, half.y],
                    p.yaw,
                    p.at[2] + mid.z + half.z,
                );
                if q.distance([at.x, at.y]) <= reach {
                    list.push((q, p.at[2] + mid.z - half.z));
                }
            }
        }
        list
    }
    /// Describe everything that the plan of a floor depends on.
    pub fn around(&self, floor: &Floor, key: &mut String) {
        for p in &self.place {
            let Some(shape) = self.models.get(&p.id) else {
                continue;
            };
            if !self.reaches(floor, p, shape) {
                continue;
            }
            if shape.reach > WIDE && shape.boxes.is_empty() {
                // Of the land around a village only the part below the room.
                *key += &format!(
                    "\n{} {:?} {} {} {} {} {:?}",
                    p.id, p.at, p.yaw, p.scale, p.snap, shape.reach, shape.z
                );
                let (s, c) = libm::sincos(p.yaw.to_radians());
                let more = libm::hypot(floor.size[0], floor.size[1]) * 0.5 + 2. * (EDGE + BEHIND);
                for (few, (mid, r)) in shape.mesh.chunks(FEW).zip(&shape.balls) {
                    let x = p.at[0] + (c * mid.x - s * mid.y) * p.scale - floor.at.x;
                    let y = p.at[1] + (s * mid.x + c * mid.y) * p.scale - floor.at.y;
                    if libm::hypot(x, y) > more + r * p.scale {
                        continue;
                    }
                    for v in few.iter().flatten() {
                        *key += &format!(" {} {} {}", v.x, v.y, v.z);
                    }
                }
            } else {
                let n = shape.recipe;
                *key += &format!("\n{} {n} {:?} {} {} {}", p.id, p.at, p.yaw, p.scale, p.snap);
            }
        }
    }
    /// The same for all of its models.
    pub fn all(&self, key: &mut String) {
        for (id, shape) in &self.models {
            *key += &format!("\n{id} {}", shape.recipe);
        }
    }
    /// The highest surface of a model at a point of its plan.
    pub fn top(&self, model: &str, x: f64, y: f64) -> Option<f64> {
        self.models.get(model)?.top(x, y)
    }
    /// Its highest point, for what lies on the rim.
    pub fn peak(&self, model: &str) -> Option<f64> {
        Some(self.models.get(model)?.z[1])
    }
}

/// A rectangle on the floor: middle, half its size, turn and height.
#[derive(Clone, Copy, Debug)]
pub(super) struct Quad {
    pub at: [f64; 2],
    pub half: [f64; 2],
    pub turn: (f64, f64),
    pub top: f64,
}
impl Quad {
    pub fn new(at: [f64; 2], half: [f64; 2], yaw: f64, top: f64) -> Self {
        Self {
            at,
            half,
            turn: libm::sincos(yaw.to_radians()),
            top,
        }
    }
    pub fn point(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        let (s, c) = self.turn;
        [self.at[0] + x * c - y * s, self.at[1] + x * s + y * c]
    }
    fn corners(&self) -> [[f64; 2]; 4] {
        let [a, b] = self.half;
        [[-a, -b], [a, -b], [a, b], [-a, b]].map(|p| self.point(p))
    }
    /// Bounds: x0, x1, y0, y1.
    fn bounds(&self) -> [f64; 4] {
        let c = self.corners();
        let ends = |i: usize| {
            let v = c.map(|p| p[i]);
            [
                v.into_iter().fold(f64::INFINITY, f64::min),
                v.into_iter().fold(f64::NEG_INFINITY, f64::max),
            ]
        };
        let ([a, b], [c, d]) = (ends(0), ends(1));
        [a, b, c, d]
    }
    pub fn distance(&self, [x, y]: [f64; 2]) -> f64 {
        let (s, c) = self.turn;
        let [x, y] = [x - self.at[0], y - self.at[1]];
        let [u, v] = [x * c + y * s, y * c - x * s];
        let [a, b] = [u.abs() - self.half[0], v.abs() - self.half[1]];
        libm::hypot(a.max(0.), b.max(0.))
    }
    /// Whether both overlap by more than a hair.
    pub fn hits(&self, o: &Self) -> bool {
        [self, o].into_iter().all(|q| {
            let (s, c) = q.turn;
            [[c, s], [-s, c]].into_iter().all(|[x, y]| {
                let range = |q: &Self| {
                    let v = q.corners().map(|p| p[0] * x + p[1] * y);
                    [
                        v.into_iter().fold(f64::INFINITY, f64::min),
                        v.into_iter().fold(f64::NEG_INFINITY, f64::max),
                    ]
                };
                let ([a, b], [c, d]) = (range(self), range(o));
                b.min(d) - a.max(c) > 1e-4
            })
        })
    }
}

/// The plan of one floor.
#[derive(Clone)]
pub(super) struct Map {
    size: [f64; 2],
    /// A natural floor, whose height counts as well.
    rough: bool,
    /// Ground around the floor that belongs to the plan.
    edge: f64,
    fine: [usize; 2],
    solid: Vec<bool>,
    wide: [usize; 2],
    /// Distance to the next obstacle.
    clear: Vec<f32>,
    level: Vec<f32>,
    /// Narrow places of the building on the only way to a gate.
    lane: Vec<bool>,
    /// Places that have to stay connected. The first one is the start.
    gates: Vec<usize>,
    /// The largest part of the empty floor that nobody reaches, in cells, on
    /// ways of one metre and on slim ones.
    lost: [usize; 2],
    /// The second part of the empty floor on the raster of the check.
    apart: usize,
    /// Whether furniture has to leave the floor in one piece.
    pub whole: bool,
    /// How far each wall lies behind the edge of the floor, from below up.
    faces: [Vec<f32>; 4],
    /// Places in use with the distance from which people reach them.
    marks: Vec<([f64; 2], f64)>,
}
impl Map {
    pub fn new(world: &World, floor: &Floor) -> Self {
        let edge = if floor.shut { 0. } else { EDGE };
        let [w, d] = [floor.size[0], floor.size[1]];
        let fine = [w, d].map(|v| ((v + 2. * edge) / FINE).round().max(1.) as usize);
        let wide = [w, d].map(|v| ((v + 2. * edge) / STEP).round().max(1.) as usize);
        let mut map = Self {
            size: [w, d],
            rough: floor.rough,
            edge,
            fine,
            solid: vec![false; fine[0] * fine[1]],
            wide,
            clear: vec![FAR; wide[0] * wide[1]],
            level: vec![f32::NEG_INFINITY; wide[0] * wide[1]],
            lane: vec![],
            gates: vec![],
            lost: [0; 2],
            apart: 0,
            whole: false,
            marks: vec![],
            faces: [w, d, w, d].map(|v| vec![f32::INFINITY; (v / STEP).ceil() as usize * TALL]),
        };
        // Stones of a natural floor count from the height of a step.
        let band = [
            if floor.rough { 0.28 } else { 0.045 },
            1.95_f64.min(floor.size[2] - 0.05),
        ];
        let (s, c) = libm::sincos((-floor.yaw).to_radians());
        for p in &world.place {
            let Some(shape) = world.models.get(&p.id) else {
                continue;
            };
            if !world.reaches(floor, p, shape) {
                continue;
            }
            let [x, y] = [p.at[0] - floor.at.x, p.at[1] - floor.at.y];
            // On terrain everything starts at the ground below it.
            let z = p.at[2] - if p.snap && floor.snap { 0. } else { floor.at.z };
            if z + shape.z[1] * p.scale < band[0] - 0.5 || z + shape.z[0] * p.scale > band[1] {
                continue;
            }
            // Mouldings on the sides of stairs take no room from the furniture.
            let name =
                p.id.trim_end_matches(|c: char| c == '_' || c.is_ascii_digit());
            let side = !floor.house.is_empty()
                && name.starts_with(&*floor.house)
                && name.ends_with("Side");
            let at = [x * c - y * s, x * s + y * c];
            let (sn, cs) = libm::sincos((p.yaw - floor.yaw).to_radians());
            let near = |v: Vec3| {
                let v = v * p.scale;
                Vec3::new(
                    at[0] + v.x * cs - v.y * sn,
                    at[1] + v.x * sn + v.y * cs,
                    z + v.z,
                )
            };
            // Rounding keeps cells the same on every platform.
            let round = |v: Vec3| Vec3::new(snapped(v.x), snapped(v.y), snapped(v.z));
            let place = |v: Vec3| round(near(v));
            for (few, (mid, r)) in shape.mesh.chunks(FEW).zip(&shape.balls) {
                // What is pushed flat below may leave its ball.
                if !side && map.apart_from(near(*mid), r * p.scale) {
                    continue;
                }
                for t in few {
                    let flat = |v: Vec3| Vec3::new(v.x, if side { v.y.max(0.) } else { v.y }, v.z);
                    let t = t.map(|v| near(flat(v)));
                    if map.beyond(&t) {
                        continue;
                    }
                    let t = t.map(round);
                    map.draw(&t, band);
                    if floor.shut {
                        map.face(&t);
                    }
                    if floor.rough {
                        map.rise(&t);
                    }
                }
            }
            for [a, b] in &shape.boxes {
                if z + b.z * p.scale < band[0] || z + a.z * p.scale > band[1] {
                    continue;
                }
                let v = [[a.x, a.y], [b.x, a.y], [b.x, b.y], [a.x, b.y]]
                    .map(|[x, y]| place(Vec3::new(x, y, 0.)));
                map.fill(&v);
            }
        }
        for lane in &floor.holes {
            let [a, b, c, d] = *lane;
            map.fill(&[[a, c], [b, c], [b, d], [a, d]].map(|[x, y]| Vec3::new(x, y, 0.)));
        }
        map.measure(floor.shut);
        map
    }
    fn cell(&self, [x, y]: [f64; 2], size: f64, n: [usize; 2]) -> Option<usize> {
        let i = ((x + 0.5 * self.size[0] + self.edge) / size).floor();
        let j = ((y + 0.5 * self.size[1] + self.edge) / size).floor();
        (i >= 0. && j >= 0. && i < n[0] as f64 && j < n[1] as f64)
            .then(|| j as usize * n[0] + i as usize)
    }
    fn middle(&self, i: usize) -> [f64; 2] {
        let [x, y] = [i % self.wide[0], i / self.wide[0]];
        [
            (x as f64 + 0.5) * STEP - 0.5 * self.size[0] - self.edge,
            (y as f64 + 0.5) * STEP - 0.5 * self.size[1] - self.edge,
        ]
    }
    /// The same as `beyond` for all triangles in a ball.
    fn apart_from(&self, mid: Vec3, r: f64) -> bool {
        let more = self.edge.max(BEHIND) + 0.02 + r;
        let z = mid.z > TALL as f64 * STEP + 0.02 + r || !self.rough && mid.z < -0.02 - r;
        z || (0..2).any(|i| mid[i].abs() > 0.5 * self.size[i] + more)
    }
    /// Whether a triangle lies clear of the floor and its walls, so that
    /// nothing below would find a part of it, rounded or not.
    fn beyond(&self, t: &[Vec3; 3]) -> bool {
        let more = self.edge.max(BEHIND) + 0.01;
        let [x, y] = [0, 1].map(|i| 0.5 * self.size[i] + more);
        t.iter().all(|p| p.z > TALL as f64 * STEP + 0.01)
            || !self.rough && t.iter().all(|p| p.z < -0.01)
            || t.iter().all(|p| p.x > x)
            || t.iter().all(|p| p.x < -x)
            || t.iter().all(|p| p.y > y)
            || t.iter().all(|p| p.y < -y)
    }
    /// The part of a triangle within the height of a person.
    fn draw(&mut self, t: &[Vec3; 3], [lo, hi]: [f64; 2]) {
        let z = t.map(|p| p.z);
        if z.iter().all(|z| *z < lo) || z.iter().all(|z| *z > hi) {
            return;
        }
        self.fill(&clip(t, lo, hi, |p| p.z));
    }
    /// The part of a triangle in the inner face of a wall.
    fn face(&mut self, t: &[Vec3; 3]) {
        for side in 0..4 {
            let half = 0.5 * self.size[1 - side % 2];
            let out = move |p: Vec3| match side {
                0 => -p.y - half,
                1 => p.x - half,
                2 => p.y - half,
                _ => -p.x - half,
            };
            let deep = t.map(out);
            if deep.iter().all(|v| *v < -0.2) || deep.iter().all(|v| *v > BEHIND) {
                continue;
            }
            let along = self.size[side % 2];
            let n = self.faces[side].len() / TALL;
            let poly = clip(t, -0.2, BEHIND, out);
            let [low, high] = poly
                .iter()
                .fold([f64::INFINITY, f64::NEG_INFINITY], |e, p| {
                    [e[0].min(p.z), e[1].max(p.z)]
                });
            for row in 0..TALL {
                let z = row as f64 * STEP;
                if high < z || low > z + STEP {
                    continue;
                }
                let part = clip(&poly, z + 0.02, z + STEP - 0.02, |p| p.z);
                let s = part.iter().map(|p| if side % 2 == 0 { p.x } else { p.y });
                let ends = s.fold([f64::INFINITY, f64::NEG_INFINITY], |e, v| {
                    [e[0].min(v), e[1].max(v)]
                });
                let i0 = ((ends[0] + 0.5 * along) / STEP).floor().max(0.);
                let i1 = ((ends[1] + 0.5 * along) / STEP).floor().min(n as f64 - 1.);
                if i1 >= i0 {
                    let near = part.iter().map(|p| out(*p)).fold(BEHIND, f64::min) as f32;
                    let row = row * n;
                    for v in &mut self.faces[side][row + i0 as usize..=row + i1 as usize] {
                        *v = v.min(near);
                    }
                }
            }
        }
    }
    /// Windows and niches of the walls, whatever draws them.
    pub fn panes(&self) -> Vec<Pane> {
        let mut list = vec![];
        for side in 0..4 {
            let n = self.faces[side].len() / TALL;
            // Half of the wall lies nearer than this.
            let mut all = self.faces[side][3 * n..].to_vec();
            all.sort_by(f32::total_cmp);
            let wall = all[all.len() / 2].clamp(0., 0.8) + 0.12;
            let shut = |i: usize, row: usize| self.faces[side][row * n + i] <= wall;
            // The lower edge of an opening half a metre high.
            let sill = |i: usize| (3..TALL - 5).find(|row| (*row..row + 5).all(|r| !shut(i, r)));
            let mut found: Vec<Pane> = vec![];
            let mut open = 0;
            let mut last = None;
            for i in 0..n {
                let Some(row) = sill(i) else { continue };
                open += 1;
                let from = i as f64 * STEP - 0.5 * self.size[side % 2];
                let low = row as f64 * STEP;
                match found.last_mut().filter(|_| last == Some(i.wrapping_sub(1))) {
                    Some(p) => {
                        p.range[1] = from + STEP;
                        p.sill = p.sill.min(low);
                    }
                    None => found.push(Pane {
                        side,
                        range: [from, from + STEP],
                        sill: low,
                    }),
                }
                last = Some(i);
            }
            // A wall that stands back as a whole has no windows to spare.
            if open * 4 < n * 3 {
                list.extend(found.into_iter().filter(|p| p.range[1] - p.range[0] > 0.25));
            }
        }
        list
    }
    /// Mark every cell that a convex outline touches.
    fn fill(&mut self, poly: &[Vec3]) {
        if poly.is_empty() {
            return;
        }
        let off = [0, 1].map(|i| 0.5 * self.size[i] + self.edge);
        let ends = poly
            .iter()
            .fold([f64::INFINITY, f64::NEG_INFINITY], |e, p| {
                [e[0].min(p.y), e[1].max(p.y)]
            });
        let row = |y: f64| ((y + off[1]) / FINE).floor();
        let (j0, j1) = (
            row(ends[0]).max(0.),
            row(ends[1]).min(self.fine[1] as f64 - 1.),
        );
        if j1 < j0 {
            return;
        }
        for j in j0 as usize..=j1 as usize {
            let (lo, hi) = (j as f64 * FINE - off[1], (j + 1) as f64 * FINE - off[1]);
            let mut x = [f64::INFINITY, f64::NEG_INFINITY];
            let mut take = |v: f64| x = [x[0].min(v), x[1].max(v)];
            for (i, a) in poly.iter().enumerate() {
                let b = poly[(i + 1) % poly.len()];
                if (lo..=hi).contains(&a.y) {
                    take(a.x);
                }
                for y in [lo, hi] {
                    if (a.y < y) != (b.y < y) {
                        take(a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y));
                    }
                }
            }
            let i0 = ((x[0] + off[0]) / FINE).floor().max(0.);
            let i1 = ((x[1] + off[0]) / FINE)
                .floor()
                .min(self.fine[0] as f64 - 1.);
            if i1 >= i0 {
                let row = j * self.fine[0];
                self.solid[row + i0 as usize..=row + i1 as usize].fill(true);
            }
        }
    }
    /// The height of a natural floor, for things that stand on it.
    fn rise(&mut self, t: &[Vec3; 3]) {
        let up = (t[1] - t[0]).cross(t[2] - t[0]).z;
        if up <= 0. || t.iter().any(|p| p.z > 0.4) {
            return;
        }
        let ends = |f: fn(&Vec3) -> f64| {
            let v = t.each_ref().map(f);
            [v[0].min(v[1]).min(v[2]), v[0].max(v[1]).max(v[2])]
        };
        let ([x0, x1], [y0, y1]) = (ends(|p| p.x), ends(|p| p.y));
        let index = |v: f64, i: usize| {
            let v = (v + 0.5 * self.size[i] + self.edge) / STEP;
            v.clamp(0., self.wide[i] as f64) as usize
        };
        for j in index(y0, 1)..=index(y1, 1).min(self.wide[1] - 1) {
            for i in index(x0, 0)..=index(x1, 0).min(self.wide[0] - 1) {
                let k = j * self.wide[0] + i;
                let [x, y] = self.middle(k);
                let [a, b, c] = t;
                let u = ((b.x - x) * (c.y - y) - (b.y - y) * (c.x - x)) / up;
                let v = ((c.x - x) * (a.y - y) - (c.y - y) * (a.x - x)) / up;
                let w = 1. - u - v;
                if u.min(v).min(w) >= -1e-9 {
                    let z = (u * a.z + v * b.z + w * c.z) as f32;
                    self.level[k] = self.level[k].max(z);
                }
            }
        }
    }
    /// The lowest floor below a rectangle, so that no foot hangs in the air.
    pub fn level(&self, q: &Quad) -> f64 {
        let at = [[0., 0.], [-0.8, -0.8], [0.8, -0.8], [0.8, 0.8], [-0.8, 0.8]];
        let z = at.iter().filter_map(|[u, v]| {
            let p = q.point([u * q.half[0], v * q.half[1]]);
            self.cell(p, STEP, self.wide).map(|i| self.level[i])
        });
        let z = z.filter(|z| z.is_finite());
        let z = z.fold(f32::INFINITY, f32::min);
        if z.is_finite() { f64::from(z) } else { 0. }
    }
    /// Distances from every cell to the next obstacle.
    fn measure(&mut self, shut: bool) {
        let [nx, ny] = self.wide;
        let mut hard = vec![false; nx * ny];
        for (i, _) in self.solid.iter().enumerate().filter(|(_, s)| **s) {
            let [x, y] = [i % self.fine[0], i / self.fine[0]];
            let [a, b] = [(x / 2).min(nx - 1), (y / 2).min(ny - 1)];
            hard[b * nx + a] = true;
        }
        let far = (FAR as f64 / STEP).ceil() as i64;
        for (i, _) in hard.iter().enumerate().filter(|(_, s)| **s) {
            let (x, y) = ((i % nx) as i64, (i / nx) as i64);
            // Cells inside an obstacle add nothing new.
            let edge = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(a, b)| {
                let (x, y) = (x + a, y + b);
                x >= 0
                    && y >= 0
                    && x < nx as i64
                    && y < ny as i64
                    && !hard[y as usize * nx + x as usize]
            });
            if !edge {
                self.clear[i] = 0.;
                continue;
            }
            for b in (y - far).max(0)..=(y + far).min(ny as i64 - 1) {
                for a in (x - far).max(0)..=(x + far).min(nx as i64 - 1) {
                    let gap = |v: i64| ((v.abs() as f64 - 0.5) * STEP).max(0.);
                    let d = libm::hypot(gap(a - x), gap(b - y)) as f32;
                    let k = b as usize * nx + a as usize;
                    self.clear[k] = self.clear[k].min(d);
                }
            }
        }
        if shut {
            for i in 0..self.clear.len() {
                let [x, y] = self.middle(i);
                let d = (0.5 * self.size[0] - x.abs()).min(0.5 * self.size[1] - y.abs());
                self.clear[i] = self.clear[i].min(d as f32);
            }
        }
    }
    /// Free pieces of the edge of a floor whose walls are not known: side,
    /// from, to.
    pub fn openings(&self) -> Vec<(usize, [f64; 2])> {
        let mut list = vec![];
        for side in 0..4 {
            let along = self.size[side % 2];
            let deep = 0.5 * self.size[1 - side % 2] + if self.edge > 0. { 0.1 } else { -0.15 };
            let n = (along / STEP) as usize;
            let mut from = None;
            for i in 0..=n {
                let s = (i as f64 + 0.5) * STEP - 0.5 * along;
                let p = match side {
                    0 => [s, -deep],
                    1 => [deep, s],
                    2 => [s, deep],
                    _ => [-deep, s],
                };
                let free = i < n
                    && self
                        .cell(p, FINE, self.fine)
                        .is_some_and(|c| !self.solid[c]);
                match (free, from) {
                    (true, None) => from = Some(s - 0.5 * STEP),
                    (false, Some(a)) => {
                        let b = s - 0.5 * STEP;
                        if b - a >= 0.8 {
                            list.push((side, [a, b]));
                        }
                        from = None;
                    }
                    _ => {}
                }
            }
        }
        list
    }
    /// The cell nearest to a point where a person can stand.
    fn stand(&self, p: [f64; 2], far: f64, way: f32) -> Option<usize> {
        let mut best: Option<(f64, usize)> = None;
        for (i, clear) in self.clear.iter().enumerate() {
            if *clear < way {
                continue;
            }
            let [x, y] = self.middle(i);
            let d = libm::hypot(x - p[0], y - p[1]);
            if d <= far && best.is_none_or(|b| d < b.0) {
                best = Some((d, i));
            }
        }
        best.map(|b| b.1)
    }
    /// The places people come from. Returns whether they are connected.
    pub fn enter(&mut self, points: &[[f64; 2]]) -> bool {
        self.lane = vec![false; self.clear.len()];
        let gate = |p: &[f64; 2], way: f32| {
            let near = self.stand(*p, 0.4, way);
            near.or_else(|| self.stand(*p, 1., way))
        };
        let wide: Vec<_> = points.iter().map(|p| gate(p, WAY)).collect();
        let mut best = vec![];
        for start in wide.iter().flatten() {
            let seen = self.flood(*start, WAY, &[]);
            let mut mine = vec![*start];
            mine.extend(wide.iter().flatten().filter(|g| *g != start && seen[**g]));
            if mine.len() > best.len() {
                best = mine;
            }
        }
        if best.is_empty() {
            let any = |way| points.iter().find_map(|p| self.stand(*p, 1., way));
            best.extend(NARROW.into_iter().find_map(any));
        }
        let Some(&start) = best.first() else {
            return false;
        };
        self.lane[start] = self.clear[start] < WAY;
        // The others through places that are narrow already.
        for p in points {
            let near = |g: &usize| {
                let [x, y] = self.middle(*g);
                libm::hypot(x - p[0], y - p[1]) < 0.4
            };
            if best.iter().any(near) {
                continue;
            }
            let way = NARROW.into_iter().find_map(|way| {
                let goal = [0.4, 1.].into_iter().find_map(|d| self.stand(*p, d, way))?;
                self.path(start, goal, way)
            });
            if let Some(way) = way {
                best.push(way[0]);
                for i in way {
                    self.lane[i] |= self.clear[i] < WAY;
                }
            }
        }
        self.gates = best;
        self.apart = self.strides()[0];
        self.lost = [WAY, SLIM].map(|way| self.cut_off(&self.flood(start, way, &[]), &[]).0);
        true
    }
    /// The shortest way from the goal back to the start.
    fn path(&self, start: usize, goal: usize, way: f32) -> Option<Vec<usize>> {
        let mut from = vec![usize::MAX; self.clear.len()];
        from[start] = start;
        let mut list = std::collections::VecDeque::from([start]);
        while let Some(i) = list.pop_front() {
            if i == goal {
                let mut path = vec![i];
                let mut i = i;
                while from[i] != i {
                    i = from[i];
                    path.push(i);
                }
                return Some(path);
            }
            for j in self.beside(i) {
                if from[j] == usize::MAX && (self.clear[j] >= way || self.lane[j]) {
                    from[j] = i;
                    list.push_back(j);
                }
            }
        }
        None
    }
    fn beside(&self, i: usize) -> impl Iterator<Item = usize> + use<> {
        beside(i, self.wide)
    }
    fn flood(&self, start: usize, way: f32, more: &[Quad]) -> Vec<bool> {
        let [nx, ny] = self.wide;
        let mut free: Vec<bool> = self
            .clear
            .iter()
            .zip(&self.lane)
            .map(|(d, l)| *d >= way || *l)
            .collect();
        for q in more {
            self.each(q, f64::from(way), |i, d| {
                if d < f64::from(way) {
                    free[i] = false;
                }
            });
        }
        let mut seen = vec![false; nx * ny];
        if !free[start] {
            return seen;
        }
        seen[start] = true;
        let mut list = vec![start];
        while let Some(i) = list.pop() {
            for j in self.beside(i) {
                if free[j] && !seen[j] {
                    seen[j] = true;
                    list.push(j);
                }
            }
        }
        seen
    }
    /// Visit the cells around a rectangle with their distance to it.
    fn each(&self, q: &Quad, far: f64, mut visit: impl FnMut(usize, f64)) {
        let [a, b, c, d] = q.bounds();
        let index = |v: f64, i: usize| {
            let v = (v + 0.5 * self.size[i] + self.edge) / STEP;
            v.clamp(0., self.wide[i] as f64 - 1.) as usize
        };
        for y in index(c - far, 1)..=index(d + far, 1) {
            for x in index(a - far, 0)..=index(b + far, 0) {
                let i = y * self.wide[0] + x;
                visit(i, q.distance(self.middle(i)));
            }
        }
    }
    /// Whether nothing of the script stands in a rectangle.
    pub fn free(&self, q: &Quad) -> bool {
        let [a, b] = q.half.map(|h| (h - 0.004).max(0.));
        let [n, m] = [a, b].map(|h| (2. * h / (0.8 * FINE)).ceil().max(1.) as usize);
        (0..=n).all(|i| {
            (0..=m).all(|j| {
                let p = [
                    -a + 2. * a * i as f64 / n as f64,
                    -b + 2. * b * j as f64 / m as f64,
                ];
                self.cell(q.point(p), FINE, self.fine)
                    .is_some_and(|c| !self.solid[c])
            })
        })
    }
    /// How far a wall lies behind the edge of the floor, if it is flat there.
    pub fn flat(&self, side: usize, range: [f64; 2], z: [f64; 2]) -> Option<f64> {
        let n = self.faces[side].len() / TALL;
        let cells = |v: f64| ((v + 0.5 * self.size[side % 2]) / STEP).round().max(0.) as usize;
        let [a, b] = [cells(range[0]), cells(range[1]).min(n)];
        let rows = (z[0] / STEP) as usize..((z[1] / STEP).ceil() as usize).min(TALL);
        let all = || {
            rows.clone()
                .flat_map(|row| &self.faces[side][row * n + a..row * n + b])
        };
        let near = all().copied().fold(f32::INFINITY, f32::min);
        let far = all().copied().fold(f32::NEG_INFINITY, f32::max);
        // A little into plaster or logs, so that nothing hangs in the air.
        (far - near < 0.06).then(|| f64::from(near) + 0.006)
    }
    /// Whether all ways stay open and all things in use can be reached.
    pub fn passes(&self, more: &[Quad], marks: &[([f64; 2], f64)]) -> bool {
        let Some(start) = self.gates.first() else {
            return true;
        };
        let seen = self.flood(*start, WAY, more);
        if !self.gates.iter().all(|g| seen[*g]) {
            return false;
        }
        if self.whole && self.parts(&seen, more, 0) {
            return false;
        }
        // The last steps to a seat may be a little narrower.
        let seen = self.flood(*start, SLIM, more);
        if self.whole && self.parts(&seen, more, 1) {
            return false;
        }
        self.marks
            .iter()
            .chain(marks)
            .all(|(p, far)| self.near(&seen, *p, *far))
    }
    /// Whether the finished room fell into parts that nobody can walk between.
    pub fn split(&self) -> bool {
        let slim = |g: &usize| self.parts(&self.flood(*g, SLIM, &[]), &[], 1);
        let [lost, all] = self.strides();
        lost > self.apart && lost * LOST > all || self.gates.first().is_some_and(slim)
    }
    /// Places to stand on the raster that the check of a finished scene walks
    /// on, seen from the middle of the floor: outside of the largest part that
    /// hangs together the next one, and all.
    fn strides(&self) -> [usize; 2] {
        let n = [0, 1].map(|i| (0.5 * self.size[i] / STRIDE) as usize);
        let [nx, ny] = n.map(|n| 2 * n + 1);
        let mut free: Vec<bool> = (0..nx * ny)
            .map(|k| {
                let p = [k % nx, k / nx];
                let p = [0, 1].map(|i| (p[i] as f64 - n[i] as f64) * STRIDE);
                // Some of them lie between two cells of the map.
                [[-0.01, -0.01], [0.01, -0.01], [-0.01, 0.01], [0.01, 0.01]]
                    .iter()
                    .filter_map(|d| self.cell([p[0] + d[0], p[1] + d[1]], STEP, self.wide))
                    .all(|c| self.clear[c] >= BODY)
            })
            .collect();
        let all = free.iter().filter(|f| **f).count();
        let mut parts = islands(&mut free, [nx, ny]);
        parts.sort_unstable();
        [parts.iter().rev().nth(1).copied().unwrap_or(0), all]
    }
    fn parts(&self, seen: &[bool], more: &[Quad], way: usize) -> bool {
        let (lost, all) = self.cut_off(seen, more);
        lost > self.lost[way] && lost * LOST > all
    }
    /// The largest part of the floor with room for a person that is not
    /// reached, and all of that floor.
    fn cut_off(&self, seen: &[bool], more: &[Quad]) -> (usize, usize) {
        let mut free: Vec<bool> = self.clear.iter().map(|d| *d >= BODY).collect();
        for q in more {
            self.each(q, f64::from(BODY), |i, d| free[i] &= d >= f64::from(BODY));
        }
        let all = free.iter().filter(|f| **f).count();
        // The edge of a way belongs to it.
        let mut edge: Vec<_> = (0..seen.len()).filter(|i| seen[*i]).collect();
        for _ in 0..2 {
            let mut next = vec![];
            for i in edge {
                free[i] = false;
                next.extend(self.beside(i).filter(|j| free[*j]));
            }
            edge = next;
        }
        for i in edge {
            free[i] = false;
        }
        let most = islands(&mut free, self.wide).into_iter().max();
        (most.unwrap_or(0), all)
    }
    fn near(&self, seen: &[bool], [x, y]: [f64; 2], far: f64) -> bool {
        let q = Quad::new([x, y], [0., 0.], 0., 0.);
        let mut found = false;
        self.each(&q, far, |i, d| found |= seen[i] && d <= far);
        found
    }
    pub fn add(&mut self, quads: &[Quad], marks: &[([f64; 2], f64)]) {
        for q in quads {
            let mut near = vec![];
            self.each(q, f64::from(FAR), |i, d| near.push((i, d as f32)));
            for (i, d) in near {
                self.clear[i] = self.clear[i].min(d);
                // Without gates there are no lanes yet.
                if let Some(lane) = self.lane.get_mut(i) {
                    *lane &= d >= WAY;
                }
            }
        }
        self.marks.extend_from_slice(marks);
    }
}
/// The cells next to one of a grid.
fn beside(i: usize, [nx, ny]: [usize; 2]) -> impl Iterator<Item = usize> {
    let (x, y) = (i % nx, i / nx);
    [
        (x > 0, i.wrapping_sub(1)),
        (x + 1 < nx, i + 1),
        (y > 0, i.wrapping_sub(nx)),
        (y + 1 < ny, i + nx),
    ]
    .into_iter()
    .filter_map(|(ok, j)| ok.then_some(j))
}
/// Sizes of the parts of a grid that hang together. Clears it.
fn islands(free: &mut [bool], wide: [usize; 2]) -> Vec<usize> {
    let mut sizes = vec![];
    for i in 0..free.len() {
        if !std::mem::take(&mut free[i]) {
            continue;
        }
        let (mut list, mut n) = (vec![i], 0);
        while let Some(i) = list.pop() {
            n += 1;
            list.extend(beside(i, wide).filter(|j| std::mem::take(&mut free[*j])));
        }
        sizes.push(n);
    }
    sizes
}
/// The part of a convex outline between two values.
fn clip(poly: &[Vec3], lo: f64, hi: f64, key: impl Fn(Vec3) -> f64) -> Vec<Vec3> {
    let mut poly = poly.to_vec();
    if poly.iter().all(|p| (lo..=hi).contains(&key(*p))) {
        return poly;
    }
    for (level, up) in [(lo, 1.), (hi, -1.)] {
        let old = std::mem::take(&mut poly);
        for (i, a) in old.iter().enumerate() {
            let b = old[(i + 1) % old.len()];
            let (p, q) = (up * (key(*a) - level), up * (key(b) - level));
            if p >= 0. {
                poly.push(*a);
            }
            if (p < 0.) != (q < 0.) {
                poly.push(a.lerp(b, p / (p - q)));
            }
        }
    }
    poly
}
fn snapped(v: f64) -> f64 {
    (v * 1e5).round() / 1e5
}
impl World {
    pub fn none() -> Self {
        Self {
            place: vec![],
            models: BTreeMap::new(),
        }
    }
}
