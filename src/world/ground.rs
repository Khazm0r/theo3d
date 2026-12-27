//! Soils, paths and plants of the generated ground. The weight map and the
//! density of the grass are drawn once from the finished models, so nothing
//! grows inside of them. The native pictures and the Godot scene share both.
mod paving;
mod stamps;
use super::{Built, Instance, Job, Model, Result, fail, layout::Plan, point};
use crate::game::prototype::{Course, Prototype};
use crate::generate::{
    Make, Recipe, hash,
    relief::{Bed, curve, smooth},
    terrain::Terrain,
    turf,
};
use serde::Deserialize;
pub(super) use stamps::Stamps;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use theo_geom::Vec3;
use theo_render::{
    Cover, GroundMap, GroundSpec, Growth, LayoutGroup, LayoutNode, Look, Season, Soil, broad,
    patch_share,
};

/// Largest side of the weight map and its finest texel in metres.
const SIDE: f64 = 1024.;
const FINE: f64 = 0.1;
/// Blades per square metre of a full meadow in native pictures.
const BLADES: f64 = 420.;
/// Loose stones of one scene.
const STONES: usize = 4000;
const BOARDS: usize = 8000;
/// Ways of one ground, enough for a town with a path to each door.
pub(crate) const MAX_PATHS: usize = 128;

fn one() -> f64 {
    1.
}
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Dress {
    cover: Cover,
    #[serde(default)]
    season: Season,
    /// Amount of grass and flowers, 1 is usual for the cover.
    #[serde(default = "one")]
    grass: f64,
    #[serde(default = "one")]
    flowers: f64,
    #[serde(
        default,
        deserialize_with = "crate::document::value::bounded::<_,_,MAX_PATHS>"
    )]
    paths: Vec<Way>,
}
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Earth,
    Gravel,
    Cobbles,
    Slabs,
    Planks,
    // Modelled stone by stone, see paving.rs.
    Cobble,
    Flagstones,
    Stepping,
    Boards,
    Pebbles,
}
impl Kind {
    fn laid(self) -> bool {
        use Kind::*;
        matches!(self, Cobble | Flagstones | Stepping | Boards | Pebbles)
    }
}
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Finish {
    Blockout,
    Standard,
    #[default]
    Hero,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Way {
    points: Vec<[f64; 2]>,
    width: f64,
    kind: Kind,
    /// A row of stones on both sides.
    #[serde(default)]
    kerb: bool,
    /// Depth of the tracks of wheels, 0 to 1.
    #[serde(default)]
    ruts: f64,
    /// Loose and missing stones, 0 to 1.
    #[serde(default = "worn")]
    wear: f64,
    #[serde(default)]
    detail: Finish,
}
fn worn() -> f64 {
    0.4
}
impl Way {
    /// Whether anything of it is modelled.
    fn built(&self) -> bool {
        self.kind.laid() || self.kerb || self.ruts > 0.
    }
    fn soil(&self) -> Soil {
        match self.kind {
            Kind::Earth | Kind::Planks | Kind::Boards | Kind::Stepping => Soil::Earth,
            Kind::Gravel | Kind::Pebbles => Soil::Gravel,
            Kind::Cobbles | Kind::Cobble => Soil::Cobbles,
            Kind::Slabs | Kind::Flagstones => Soil::Slabs,
        }
    }
    fn depth(&self) -> f64 {
        match self.kind {
            Kind::Earth => 0.09,
            Kind::Gravel => 0.06,
            Kind::Planks | Kind::Boards | Kind::Pebbles => 0.05,
            Kind::Cobbles | Kind::Cobble => 0.04,
            Kind::Slabs | Kind::Flagstones => 0.03,
            Kind::Stepping => 0.,
        }
    }
}
/// Middle of a path as the terrain, the map and scattered copies use it.
pub(crate) fn way(points: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let long: f64 = points
        .windows(2)
        .map(|p| (p[0][0] - p[1][0]).hypot(p[0][1] - p[1][1]))
        .sum();
    curve(points, (long / 1000.).max(1.))
}

impl Dress {
    pub fn check(&self) -> Result<()> {
        if ![self.grass, self.flowers]
            .iter()
            .all(|v| (0. ..=3.).contains(v))
        {
            return Err(fail("ground", "use grass and flowers of 0 to 3"));
        }
        for w in &self.paths {
            let near = w.points.iter().flatten().all(|v| v.abs() <= 1e5);
            let apart = |p: &[[f64; 2]]| (p[0][0] - p[1][0]).hypot(p[0][1] - p[1][1]) > 0.1;
            if !(2..=64).contains(&w.points.len())
                || !near
                || !w.points.windows(2).all(apart)
                || !(0.3..=20.).contains(&w.width)
                || ![w.ruts, w.wear].iter().all(|v| (0. ..=1.).contains(v))
            {
                return Err(fail(
                    "path",
                    "use 2 to 64 points at least 0.1 m apart and a width of 0.3 to 20 m",
                ));
            }
        }
        if self.soils().len() > 2 {
            return Err(fail(
                "path",
                "one ground takes paths of two kinds, use one of them again",
            ));
        }
        Ok(())
    }
    /// Soils of the paths in order of their first use.
    fn soils(&self) -> Vec<Soil> {
        let mut list = vec![];
        let paint = |w: &&Way| !w.kind.laid() || w.kind == Kind::Pebbles;
        for s in self.paths.iter().filter(paint).map(Way::soil) {
            if !list.contains(&s) {
                list.push(s);
            }
        }
        // Modelled ways take what is left, far away their stones are paint.
        for bare in [false, true] {
            let laid = self.paths.iter().filter(|w| w.kind.laid());
            let laid = laid.filter(|w| (w.kind == Kind::Boards) == bare);
            for s in laid.filter(|w| w.kind != Kind::Stepping).map(Way::soil) {
                if list.len() < 2 && !list.contains(&s) {
                    list.push(s);
                }
            }
        }
        list
    }
    pub fn beds(&self, bare: &Terrain, seed: u32) -> Vec<Bed> {
        let step = bare.size / bare.cells as f64;
        let height = |[x, y]: [f64; 2]| {
            let (x, y) = (x / step, y / step);
            let (i, j) = (x.floor(), y.floor());
            let at = |a: f64, b: f64| bare.sample(seed, (i + a) as i32, (j + b) as i32);
            let (u, v) = (x - i, y - j);
            (at(0., 0.) * (1. - u) + at(1., 0.) * u) * (1. - v)
                + (at(0., 1.) * (1. - u) + at(1., 1.) * u) * v
        };
        let lines: Vec<_> = self.paths.iter().map(|w| way(&w.points)).collect();
        // Each house of a village asks for the ground with all of its streets.
        let points = lines.iter().map(Vec::len).sum::<usize>();
        let beds = theo_geom::try_parts(
            self.paths.iter().zip(lines),
            4 * points,
            |(_, line)| line.len(),
            |_, (w, line)| {
                let z: Vec<_> = line.iter().map(|&p| height(p)).collect();
                // Feet even out small bumps along the way.
                let floor = bare.shape.land.as_ref().and_then(|l| l.floor());
                let smoothed = |i: usize| {
                    let r = 3.min(i).min(z.len() - 1 - i);
                    let z = z[i - r..=i + r].iter().sum::<f64>() / (2 * r + 1) as f64;
                    // A dam through standing water.
                    floor.map_or(z, |f| z.max(f + w.depth()))
                };
                // Every cell that a stone touches is level from side to side.
                let more = if w.built() { (1.42 * step).min(2.) } else { 0. };
                Ok::<_, std::convert::Infallible>(Bed {
                    half: 0.5 * w.width + more,
                    depth: w.depth(),
                    shoulder: 0.5 + 0.35 * w.width + 0.8 * more,
                    line: line
                        .iter()
                        .enumerate()
                        .map(|(i, p)| [p[0], p[1], smoothed(i)])
                        .collect(),
                    spans: Default::default(),
                })
            },
        );
        let Ok(beds) = beds;
        paving::settle(beds, &self.paths)
    }
    fn growth(&self) -> Growth {
        let mut g = self.cover.growth(self.season);
        g.grass *= self.grass;
        g.patch_grass *= self.grass;
        g.flowers *= self.flowers;
        g
    }
}

/// The dressed ground of a job, `terrain` stands for its first tile.
pub(super) struct Site<'a> {
    pub dress: &'a Dress,
    pub terrain: Terrain,
    pub grid: [usize; 2],
    pub seed: u32,
    /// Place in a larger world, and a number for it that changes the seeds.
    pub shift: [f64; 2],
    pub mix: u32,
}

impl Site<'_> {
    /// Height of the mesh, squares of all sizes included.
    fn height(&self, x: f64, y: f64) -> f64 {
        let t = &self.terrain;
        let step = t.size / t.cells as f64;
        let p = [x / step, y / step];
        let cell = p.map(|v| v.floor());
        t.mesh_height(
            self.seed,
            cell.map(|v| v as i32),
            [p[0] - cell[0], p[1] - cell[1]],
        )
    }
}

/// Heights at the corners of all cells of the ground.
struct Heights {
    origin: [f64; 2],
    step: f64,
    side: [usize; 2],
    z: Vec<f32>,
    split: bool,
    /// Squares along split cells and their corners, by cell.
    fine: std::collections::BTreeMap<usize, (usize, Vec<f32>)>,
}
impl Heights {
    fn new(site: &Site<'_>) -> Self {
        let t = &site.terrain;
        let first = t.tile.map(|i| i * t.cells as i32);
        let side = site.grid.map(|n| n * t.cells + 1);
        let step = t.size / t.cells as f64;
        let mut z = vec![0.; side[0] * side[1]];
        rows(&mut z, side[0], |y, row| {
            for (x, z) in row.iter_mut().enumerate() {
                *z = t.sample(site.seed, first[0] + x as i32, first[1] + y as i32) as f32;
            }
        });
        let mut fine = std::collections::BTreeMap::new();
        if !t.plain() {
            let net = crate::generate::net::Net::new(t, first, side.map(|n| n - 1), true);
            let cell = |i: usize, j: usize| {
                let n = 1usize << net.split(i, j).0;
                let at = |a: usize, i: usize, o: i32| f64::from(o) + i as f64 + a as f64 / n as f64;
                let z = (0..(n + 1) * (n + 1)).map(|m| {
                    let (x, y) = (at(m % (n + 1), i, first[0]), at(m / (n + 1), j, first[1]));
                    t.height(site.seed, x, y, true) as f32
                });
                (n > 1).then(|| (j * side[0] + i, (n, z.collect())))
            };
            let mut all = vec![vec![]; side[1] - 1];
            rows(&mut all, 1, |j, row| {
                row[0] = (0..side[0] - 1).filter_map(|i| cell(i, j)).collect();
            });
            fine.extend(all.into_iter().flatten());
        }
        Self {
            origin: first.map(|v| f64::from(v) * step),
            step,
            side,
            z,
            split: !t.plain(),
            fine,
        }
    }
    /// Height on the surface of the mesh and its slope along X and Y.
    fn at(&self, x: f64, y: f64) -> [f64; 3] {
        let place = |v: f64, k: usize| {
            let p = ((v - self.origin[k]) / self.step).clamp(0., (self.side[k] - 1) as f64);
            let i = (p as usize).min(self.side[k] - 2);
            (i, p - i as f64)
        };
        let ((i, u), (j, v)) = (place(x, 0), place(y, 1));
        let cell = j * self.side[0] + i;
        if let Some((n, z)) = self.fine.get(&cell) {
            let part = |t: f64| {
                let p = t * *n as f64;
                let i = (p as usize).min(n - 1);
                (i, p - i as f64)
            };
            let ((i, u), (j, v)) = (part(u), part(v));
            let z = |a: usize, b: usize| f64::from(z[(j + b) * (n + 1) + i + a]);
            return Self::slope(
                [z(0, 0), z(1, 0), z(0, 1), z(1, 1)],
                u,
                v,
                self.step / *n as f64,
            );
        }
        let z = |a: usize, b: usize| f64::from(self.z[cell + b * self.side[0] + a]);
        Self::slope([z(0, 0), z(1, 0), z(0, 1), z(1, 1)], u, v, self.step)
    }
    fn slope(z: [f64; 4], u: f64, v: f64, step: f64) -> [f64; 3] {
        let z = |a: usize, b: usize| z[a + 2 * b];
        let (a, c) = (z(0, 0), z(1, 1));
        // The same diagonal as the mesh.
        let (dx, dy) = if u >= v {
            (z(1, 0) - a, c - z(1, 0))
        } else {
            (c - z(0, 1), z(0, 1) - a)
        };
        [a + dx * u + dy * v, dx / step, dy / step]
    }
}

/// Fill rows of a table on all workers.
fn rows<T: Send>(data: &mut [T], width: usize, f: impl Fn(usize, &mut [T]) + Sync) {
    let count = data.len() / width;
    let part = count
        .div_ceil(theo_geom::worker_budget().clamp(1, 32))
        .max(1);
    let f = &f;
    std::thread::scope(|s| {
        for (k, chunk) in data.chunks_mut(part * width).enumerate() {
            s.spawn(move || {
                for (i, row) in chunk.chunks_mut(width).enumerate() {
                    f(k * part + i, row);
                }
            });
        }
    });
}

/// Everything about the ground that pictures and engines need.
pub(super) struct Ground {
    pub spec: GroundSpec,
    pub map: Arc<GroundMap>,
    /// Share of the grass at the texels of the map.
    pub grass: Vec<u8>,
    pub growth: Growth,
    /// Lowest and highest place.
    pub span: [f64; 2],
    pub grid: [usize; 2],
    heights: Heights,
    seed: u32,
}

/// Texels below models, and those close to large ones.
struct Prints {
    taken: Vec<bool>,
    near: Vec<f32>,
}

/// What lies on the ground, in texels of the map.
fn prints(
    map: &GroundMap,
    heights: &Heights,
    models: &[Model],
    job: &Job,
    instances: &[Instance],
    last: Option<&Stamps>,
) -> (Prints, Stamps) {
    let [w, h] = map.size;
    let mut order: Vec<_> = instances
        .iter()
        .filter(|p| p.model < models.len())
        .collect();
    let size = |p: &Instance| {
        let b = models[p.model].bounds;
        f64::from(p.scale) * (b.max - b.min).max_element()
    };
    // The largest first, in case the budget ends.
    order.sort_by(|a, b| size(b).total_cmp(&size(a)));
    let mut work = 60_000_000usize;
    let mut near = vec![];
    for p in order {
        let m = &models[p.model];
        let Ok(b) = p.bounds(m.bounds) else { continue };
        let [x, y] = [0.5 * (b.min.x + b.max.x), 0.5 * (b.min.y + b.max.y)];
        let reach = 0.5 * (b.max.x - b.min.x).max(b.max.y - b.min.y);
        if m.source.size().triangles > work {
            break;
        }
        let [ground, sx, sy] = heights.at(x, y);
        if b.min.z > ground + 0.4 + reach * (0.5 + sx.abs() + sy.abs()) && reach < 20. {
            continue;
        }
        work -= m.source.size().triangles;
        near.push((p, b.max.z - b.min.z > 0.6));
    }
    let things = near.iter().map(|&(p, big)| (p, &models[p.model], big));
    let (stamps, fresh, draw) = Stamps::new(map, things, last);
    let (marks, inside) = stamps.marks();
    let near: Vec<_> = (near.into_iter().zip(draw))
        .filter_map(|(p, draw)| draw.then_some(p))
        .collect();
    let weight = |&(p, _): &(&Instance, bool)| models[p.model].source.size().triangles;
    let print = |_, (p, big): (&Instance, bool)| {
        let m = &models[p.model];
        let look = job.prototypes[p.model].look.as_ref();
        let recipe = job.prototypes[p.model].recipe.as_ref();
        for part in m.source.parts() {
            if recipe.is_some_and(|r| r.airy(&part.id)) {
                continue;
            }
            let wet = look.is_some_and(|l| {
                l.materials.iter().any(|m| {
                    m.name
                        .as_deref()
                        .is_some_and(|n| n.contains("Water") || n.ends_with("Lava"))
                        && m.parts.iter().flatten().any(|s| *s == part.id)
                })
            });
            let mesh = part.solid.mesh();
            let at: Vec<_> = mesh.vertices.iter().map(|&v| p.transform(v)).collect();
            for t in &mesh.triangles {
                let q = t.map(|i| at[i as usize]);
                below(map, &q, |i, turn| {
                    if fresh.holds(i) {
                        inside[i].fetch_add(turn, Relaxed);
                    }
                });
                stamp(map, &q, |i, lo, hi| {
                    let z = f64::from(map.heights[i]);
                    if fresh.holds(i) && hi > z - 0.04 && (lo < z + 0.35 || wet && lo < z + 40.) {
                        marks[i].fetch_or(1 | u8::from(big && !wet) << 1, Relaxed);
                    }
                });
            }
        }
        Ok::<_, ()>(())
    };
    let _ = theo_geom::try_parts(near.into_iter(), 60_000_000 - work, weight, print);
    let marked = |k: u8| marks.iter().map(move |m| m.load(Relaxed) & k != 0);
    let (mut taken, mut large): (Vec<_>, Vec<_>) = (marked(1).collect(), marked(2).collect());
    // The ground inside of closed walls.
    for (i, _) in inside
        .iter()
        .enumerate()
        .filter(|(_, n)| n.load(Relaxed) < 0)
    {
        taken[i] = true;
        large[i] = true;
    }
    // A soft ring of trodden soil around large things.
    let r = (0.3 / map.texel).round().clamp(1., 6.) as usize;
    let mut near: Vec<f32> = large.iter().map(|&t| f32::from(u8::from(t))).collect();
    for step in [1, w] {
        let old = near.clone();
        rows(&mut near, w, |y, row| {
            for (x, v) in row.iter_mut().enumerate() {
                let (at, end) = if step == 1 { (x, w) } else { (y, h) };
                let span = at.saturating_sub(r)..=(at + r).min(end - 1);
                let sum: f32 = span
                    .map(|k| old[if step == 1 { y * w + k } else { k * w + x }])
                    .sum();
                *v = sum / (2 * r + 1) as f32;
            }
        });
    }
    (Prints { taken, near }, stamps)
}
/// Texels whose middle a triangle covers from below, -1 for a face that
/// looks down. A closed body adds up to -1 where the ground runs inside.
fn below(map: &GroundMap, q: &[Vec3; 3], mut hit: impl FnMut(usize, i32)) {
    let p = q.map(|v| [v.x - map.origin[0], v.y - map.origin[1]].map(|v| v / map.texel - 0.5));
    let cross = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| {
        (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])
    };
    let area = cross(p[0], p[1], p[2]);
    if area == 0. {
        return;
    }
    let span = |k: usize| {
        let lo = p.iter().map(|v| v[k]).fold(f64::INFINITY, f64::min);
        let hi = p.iter().map(|v| v[k]).fold(f64::NEG_INFINITY, f64::max);
        let end = map.size[k] as f64;
        lo.ceil().clamp(0., end) as usize..(hi.floor() + 1.).clamp(0., end) as usize
    };
    for y in span(1) {
        for x in span(0) {
            let c = [x as f64, y as f64];
            let w = [(1, 2), (2, 0), (0, 1)].map(|(a, b)| cross(p[a], p[b], c) / area);
            if w.iter().all(|w| *w >= 0.) {
                let z = w[0] * q[0].z + w[1] * q[1].z + w[2] * q[2].z;
                let i = y * map.size[0] + x;
                if z < f64::from(map.heights[i]) {
                    hit(i, if area > 0. { 1 } else { -1 });
                }
            }
        }
    }
}
/// Visit the texels a triangle touches with its lowest and highest point there.
fn stamp(map: &GroundMap, q: &[Vec3; 3], mut hit: impl FnMut(usize, f64, f64)) {
    let [w, h] = map.size;
    let cell = |v: f64, k: usize| (v - map.origin[k]) / map.texel;
    let p = q.map(|v| [cell(v.x, 0), cell(v.y, 1)]);
    let span = |k: usize, n: usize| {
        let lo = p.iter().map(|v| v[k]).fold(f64::INFINITY, f64::min).floor();
        let hi = p
            .iter()
            .map(|v| v[k])
            .fold(f64::NEG_INFINITY, f64::max)
            .floor();
        (hi >= 0. && lo < n as f64).then(|| lo.max(0.) as usize..=(hi as usize).min(n - 1))
    };
    let (Some(xs), Some(ys)) = (span(0, w), span(1, h)) else {
        return;
    };
    let area =
        (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
    let low = q.iter().map(|v| v.z).fold(f64::INFINITY, f64::min);
    let high = q.iter().map(|v| v.z).fold(f64::NEG_INFINITY, f64::max);
    if area.abs() < 1. {
        // Slivers and walls: their box is close enough.
        let steps = (xs.end() - xs.start()).max(ys.end() - ys.start()) + 1;
        for i in 0..=2 * steps {
            let t = i as f64 / (2 * steps) as f64;
            for (a, b) in [(0, 1), (1, 2), (2, 0)] {
                let x = p[a][0] + (p[b][0] - p[a][0]) * t;
                let y = p[a][1] + (p[b][1] - p[a][1]) * t;
                if x >= 0. && y >= 0. && x < w as f64 && y < h as f64 {
                    hit(y as usize * w + x as usize, low, high);
                }
            }
        }
        return;
    }
    // One texel of margin keeps thin walls closed.
    let edge = |a: usize, b: usize, x: f64, y: f64| {
        let (dx, dy) = (p[b][0] - p[a][0], p[b][1] - p[a][1]);
        ((x - p[a][0]) * dy - (y - p[a][1]) * dx) * area.signum() <= 0.71 * dx.hypot(dy)
    };
    for y in ys {
        for x in xs.clone() {
            let (u, v) = (x as f64 + 0.5, y as f64 + 0.5);
            if edge(0, 1, u, v) && edge(1, 2, u, v) && edge(2, 0, u, v) {
                let b = ((u - p[0][0]) * (p[2][1] - p[0][1]) - (v - p[0][1]) * (p[2][0] - p[0][0]))
                    / area;
                let c = ((p[1][0] - p[0][0]) * (v - p[0][1]) - (p[1][1] - p[0][1]) * (u - p[0][0]))
                    / area;
                let z = q[0].z + b * (q[1].z - q[0].z) + c * (q[2].z - q[0].z);
                let z = z.clamp(low, high);
                hit(y * w + x, z, z);
            }
        }
    }
}

impl Ground {
    fn new(
        site: &Site<'_>,
        job: &Job,
        models: &[Model],
        instances: &[Instance],
        last: Option<&Stamps>,
    ) -> (Self, Stamps) {
        let dress = site.dress;
        let heights = Heights::new(site);
        let extent = heights.side.map(|n| (n - 1) as f64 * heights.step);
        let texel = (extent[0].max(extent[1]) / SIDE).max(FINE);
        let size = extent.map(|e| (e / texel).ceil().max(1.) as usize);
        let mut map = GroundMap {
            origin: heights.origin,
            texel,
            size,
            weights: vec![[0; 4]; size[0] * size[1]],
            heights: vec![0.; size[0] * size[1]],
        };
        let [w, _] = size;
        let origin = map.origin;
        let middle = |i: usize, k: usize| origin[k] + (i as f64 + 0.5) * texel;
        rows(&mut map.heights, w, |y, row| {
            for (x, z) in row.iter_mut().enumerate() {
                *z = heights.at(middle(x, 0), middle(y, 1))[0] as f32;
            }
        });
        let (prints, stamps) = prints(&map, &heights, models, job, instances, last);
        let growth = dress.growth();
        let soils = dress.soils();
        // Distance to the edge of each kind of path, negative on it.
        let mut away = [vec![9f32; w * size[1]], vec![9f32; w * size[1]]];
        let mut pieces = [vec![], vec![]];
        for (way, bed) in dress.paths.iter().zip(&site.terrain.shape.beds) {
            if way.kind == Kind::Stepping {
                continue;
            }
            // Without a soil of its own a modelled way lies on another one.
            let own = soils.iter().position(|s| *s == way.soil());
            if own.is_none() && way.kind == Kind::Boards {
                continue;
            }
            let alike = || soils.iter().position(|s| s.laid());
            let slot = own.or_else(alike).unwrap_or(0);
            // The paint ends below the outer stones.
            let half = 0.5 * way.width - if way.kind.laid() { 0.24 } else { 0. };
            let last = bed.line.len() - 2;
            for (k, pair) in bed.line.windows(2).enumerate() {
                let (a, b) = (pair[0], pair[1]);
                let reach = 0.5 * way.width + 2.;
                let span = |k: usize| {
                    let lo = (a[k].min(b[k]) - reach - origin[k]) / texel;
                    let hi = (a[k].max(b[k]) + reach - origin[k]) / texel;
                    lo.clamp(0., size[k] as f64) as usize..hi.clamp(0., size[k] as f64) as usize
                };
                pieces[slot].push((way, half, (k == 0, k == last), [a, b], [span(0), span(1)]));
            }
        }
        for (away, pieces) in away.iter_mut().zip(&pieces) {
            rows(away, w, |y, row| {
                for (way, half, (begins, ends), [a, b], [across, up]) in pieces {
                    if !up.contains(&y) {
                        continue;
                    }
                    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                    for x in across.clone() {
                        let (px, py) = (middle(x, 0) - a[0], middle(y, 1) - a[1]);
                        let along = (px * dx + py * dy) / (dx * dx + dy * dy);
                        let t = along.clamp(0., 1.);
                        let mut d = (px - dx * t).hypot(py - dy * t) - half;
                        // Stones end in a straight row.
                        if way.kind.laid() && (*begins && along < 0. || *ends && along > 1.) {
                            d = d.max((along - t).abs() * dx.hypot(dy) + 0.24);
                        }
                        row[x] = row[x].min(d as f32);
                    }
                }
            });
        }
        let trodden = paving::Trodden::new(dress, &site.terrain.shape.beds, &map);
        let laid = |k: usize| soils.get(k).is_some_and(|s| s.laid());
        let bare_ring = matches!(
            dress.cover,
            Cover::Meadow | Cover::Forest | Cover::Moor | Cover::Mud
        );
        let relief = site.terrain.relief.max(0.5);
        let mut cells = vec![([0u8; 4], 0u8); w * size[1]];
        rows(&mut cells, w, |j, row| {
            for (i, cell) in row.iter_mut().enumerate() {
                let at = j * w + i;
                let (x, y) = (middle(i, 0), middle(j, 1));
                let [u, v] = [x + site.shift[0], y + site.shift[1]];
                let far = broad(u, v);
                let fine = broad(8. * u + 13., 8. * v - 5.);
                let [z, sx, sy] = heights.at(x, y);
                let slope = sx.hypot(sy);
                let mut path = [0.; 2];
                for (k, share) in path.iter_mut().enumerate() {
                    let ragged = if laid(k) { 0.18 } else { 0.34 };
                    let d = f64::from(away[k][at]) + ragged * (fine[3] - 0.5);
                    *share = 1. - smooth(-0.2, 0.26, d);
                }
                // Turf stands between the tracks of a cart.
                let ridge = trodden.ridge(at)
                    * (0.45 + 0.55 * smooth(0.2, 0.75, 0.5 * (fine[2] + fine[3])));
                path = path.map(|p| p * (1. - 0.72 * ridge * growth.grass.min(1.)));
                let edge = f64::from(away[0][at].min(away[1][at]));
                let beside = 1. - smooth(0., 1.4, edge);
                let hollow = (-z / relief).clamp(-0.5, 0.5);
                let lean = 0.1 * beside + 0.2 * hollow;
                let patch = patch_share(&far, growth.patches, lean);
                let ring = if bare_ring {
                    f64::from(prints.near[at])
                } else {
                    0.
                };
                let dips = &site.terrain.shape.dips;
                let shore = dips
                    .iter()
                    .map(|d| d.inside(x, y))
                    .fold(f64::NEG_INFINITY, f64::max);
                let wet = smooth(-1.2, -0.2, shore + 0.8 * (fine[2] - 0.5));
                let steep = smooth(0.5, 0.85, slope + 0.35 * (far[3] - 0.5))
                    .max(smooth(0.04, 0.5, ring + 0.3 * (fine[3] - 0.5)) * 0.85)
                    .max(wet);
                let on = path[0].max(path[1]);
                let (patch, steep, lush) = match &site.terrain.shape.land {
                    None => (patch, steep, 1.),
                    Some(land) => {
                        let mut p = land.place(x, y, heights.step, far[3], fine[3]);
                        let hills = &site.terrain.shape.hills;
                        if land.trodden() && !hills.is_empty() {
                            // No mud lies on a hill in a swamp.
                            let low = land.height(x, y, heights.step);
                            let high = hills.iter().fold(low, |h, i| i.shape(h, x, y));
                            let dry = smooth(0.1, 0.9, high - low + 0.5 * (fine[3] - 0.5));
                            p.soils[1] *= 1. - dry;
                            p.grass += (1. - p.grass) * dry;
                        }
                        // The foot of things sinks into the main soil here.
                        let ring = (steep * 0.7).max(wet) * f64::from(u8::from(land.trodden()));
                        // Lava ran over its banks before, with a ragged edge.
                        let ragged = 4. * (far[3] - 0.5) + 2.5 * (fine[2] - 0.5);
                        let spill = smooth(-6., -3., site.terrain.water.lava(x, y, 9.) + ragged);
                        (
                            p.soils[0].max(spill),
                            p.soils[1].max(ring) * (1. - spill),
                            p.grass,
                        )
                    }
                };
                let mut grass = growth.grass * (1. - patch) + growth.patch_grass * patch;
                grass *= lush;
                // Thin grass stands in groups, a meadow has thin places.
                grass *= if growth.grass > 0.3 {
                    0.6 + 0.6 * smooth(0.12, 0.6, 0.6 * far[3] + 0.4 * fine[2])
                } else {
                    2.6 * smooth(0.46, 0.8, 0.5 * far[3] + 0.5 * fine[2])
                };
                // It is left standing beside a path.
                if growth.grass.max(growth.patch_grass) > 0.03 {
                    grass += 0.3 * dress.grass * beside * smooth(0.2, 0.6, fine[3]);
                }
                grass *= (1. - steep * 1.15).max(0.) * (1. - 1.9 * on).max(0.);
                let house = site.terrain.plots.covers(x, y, 0.1);
                grass *= trodden.grass(at, fine[3]);
                if prints.taken[at] || house || shore > -0.25 || site.terrain.water.wet(x, y, -0.15)
                {
                    grass = 0.;
                }
                let byte = |v: f64| (v.clamp(0., 1.) * 255. + 0.5) as u8;
                *cell = ([patch, steep, path[0], path[1]].map(byte), byte(grass));
            }
        });
        let grass = cells.iter().map(|c| c.1).collect();
        map.weights = cells.into_iter().map(|c| c.0).collect();
        let ends = |f: fn(f32, f32) -> f32| heights.z.iter().copied().reduce(f).unwrap_or(0.);
        let span = [ends(f32::min).into(), ends(f32::max).into()];
        let map = Arc::new(map);
        let land = site.terrain.shape.land.as_ref();
        let new = Self {
            spec: GroundSpec {
                cover: dress.cover,
                season: dress.season,
                rocky: land.is_some_and(|l| l.shore[2] > 0.),
                paths: soils,
                map: Some(map.clone()),
                shift: site.shift,
                ..Default::default()
            },
            map,
            grass,
            growth,
            span,
            grid: site.grid,
            heights,
            seed: site.seed ^ site.mix,
        };
        (new, stamps)
    }
    /// Mark of the height maps for grass and metres between their heights.
    pub fn turf(&self) -> (&'static str, f64) {
        let step = self.heights.step;
        if self.heights.split {
            ("T", step / crate::generate::net::turf(step) as f64)
        } else {
            ("", step)
        }
    }
    fn texel(&self, x: f64, y: f64) -> Option<usize> {
        let at = |v: f64, k: usize| {
            let i = (v - self.map.origin[k]) / self.map.texel;
            (i >= 0. && i < self.map.size[k] as f64).then_some(i as usize)
        };
        Some(at(y, 1)? * self.map.size[0] + at(x, 0)?)
    }
    /// Density of the grass, none outside.
    fn dense(&self, x: f64, y: f64) -> f64 {
        self.texel(x, y)
            .map_or(0., |i| f64::from(self.grass[i]) / 255.)
    }
}

/// One of the materials of a generated model.
fn dressed(look: &serde_json::Value, name: &str, ground: GroundSpec) -> Result<Look> {
    let mut look = Look::parse(&look.to_string())?;
    for m in &mut look.materials {
        if m.name.as_deref() == Some(name) {
            m.ground = Some(ground.clone());
        }
    }
    Ok(look)
}

/// A number of 0..1 for a cell of a pattern.
fn chance(seed: u32, a: i64, b: i64, k: u32) -> f64 {
    f64::from(hash(
        seed ^ hash(a as u32 ^ hash(b as u32 ^ k.wrapping_mul(0x9e37_79b9))),
    )) / 4_294_967_296.
}

/// Loose stones or boards with the places of all copies.
struct Extra {
    id: String,
    doc: serde_json::Value,
    look: serde_json::Value,
    places: Vec<Instance>,
    /// Stones by distance in place of the model.
    courses: Vec<Course>,
    /// Simple models by distance, and where the drawing ends.
    simple: Vec<(f64, serde_json::Value, serde_json::Value)>,
    until: Option<f32>,
    /// Takes the soils of the ground itself.
    soil: bool,
}
impl Extra {
    fn new(id: String, doc: serde_json::Value, look: serde_json::Value) -> Self {
        Self {
            id,
            doc,
            look,
            places: vec![],
            courses: vec![],
            simple: vec![],
            until: None,
            soil: false,
        }
    }
}
fn stand(at: [f64; 3], yaw: f64, scale: f64) -> Instance {
    Instance {
        model: 0,
        at: at.map(|v| v as f32),
        yaw: (yaw as f32).rem_euclid(360.),
        scale: scale as f32,
    }
}
impl Ground {
    /// All that a tile shows, `rest` is what it holds besides its recipe.
    /// Tiles far away from a change stay.
    fn tile(&self, p: &Prototype, rest: &str, spec: &GroundSpec) -> Option<u128> {
        let Some(Recipe {
            v: _,
            seed,
            make: Make::Terrain(t),
        }) = &p.recipe
        else {
            return None;
        };
        let mut print = theo_geom::Print::default();
        print.text(rest);
        print.both(t.print(*seed));
        let plain = GroundSpec {
            map: None,
            ..spec.clone()
        };
        print.text(&format!("{plain:?}"));
        // The part of the map below the tile and a little around it.
        let GroundMap {
            origin,
            texel,
            size,
            weights,
            // For blades only.
            heights: _,
        } = &*self.map;
        print.numbers(&[origin[0], origin[1], *texel]);
        let [xs, ys] = [0, 1].map(|k| {
            let at = f64::from(t.tile[k]) * t.size - origin[k];
            let end = |v: f64| (v / texel).clamp(0., size[k] as f64) as usize;
            end(at - 4. * texel)..end(at + t.size + 4. * texel)
        });
        for y in ys {
            let row = &weights[y * size[0]..][..size[0]];
            print.bytes(row[xs.clone()].as_flattened());
        }
        Some(print.finish())
    }
    /// Boards across the ways of planks.
    fn boards(&self, site: &Site<'_>) -> Result<Vec<Extra>> {
        const STEP: f64 = 0.24;
        let mut list = vec![];
        let ways = site.dress.paths.iter().zip(&site.terrain.shape.beds);
        for (k, (way, bed)) in ways.filter(|(w, _)| w.kind == Kind::Planks).enumerate() {
            let mut places = [vec![], vec![], vec![]];
            let (mut rest, mut count) = (0.5 * STEP, 0u32);
            for pair in bed.line.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let long = dx.hypot(dy);
                while rest < long {
                    let [x, y] = [a[0] + dx * rest / long, a[1] + dy * rest / long];
                    rest += STEP;
                    count += 1;
                    if self.texel(x, y).is_none() {
                        continue;
                    }
                    let z = self.heights.at(x, y)[0];
                    let pick = hash(site.seed ^ count) as usize % 3;
                    places[pick].push(stand([x, y, z], dy.atan2(dx).to_degrees(), 1.));
                }
                rest -= long;
            }
            for (i, places) in places.into_iter().enumerate() {
                let (doc, look) = turf::board(hash(site.seed ^ i as u32), way.width, 0.21, STEP);
                list.push(Extra {
                    places,
                    ..Extra::new(format!("@board{k}:{i}"), doc, look)
                });
            }
        }
        if list.iter().map(|e| e.places.len()).sum::<usize>() > BOARDS {
            return Err(fail(
                "path",
                "ways of planks end at 1900 m, use another kind",
            ));
        }
        Ok(list)
    }
    /// Loose stones, more of them where the grass is thin.
    fn stones(&self, site: &Site<'_>, paved: &paving::Paving<'_>) -> Result<Vec<Extra>> {
        let color = match self.spec.cover {
            Cover::Sand => "a08a68",
            Cover::Forest | Cover::Moor | Cover::Mud => "6f6a5e",
            Cover::Dunes => "a47c54",
            Cover::Swamp => "4f493c",
            Cover::Coast => "9a917f",
            Cover::Ash => "3b3532",
            _ => "8b8578",
        };
        let area = self.map.size.map(|n| n as f64 * self.map.texel);
        let wanted = self.growth.stones * area[0] * area[1];
        let count = (wanted as usize).min(STONES);
        let mut list = vec![];
        for i in 0..if count == 0 { 0 } else { 4u32 } {
            let (doc, look) = turf::stones(hash(self.seed ^ 0x57 ^ i), color)?;
            list.push(Extra::new(format!("@stone{i}:0"), doc, look));
        }
        for i in 0..count as i64 {
            let r = |k| chance(self.seed ^ 0x7031, i, 0, k);
            let [x, y] = [0, 1].map(|k| self.map.origin[k] + area[k] * r(k as u32));
            let Some(at) = self.texel(x, y) else { continue };
            let [_, steep, a, b] = self.map.weights[at].map(|v| f64::from(v) / 255.);
            let few = 0.75 * f64::from(self.grass[at]) / 255. - 0.5 * steep;
            let size = 0.5 + 1.1 * r(3).powi(3);
            // No stone reaches into a way.
            let clear = (0..6).all(|k| {
                let (s, c) = libm::sincos(f64::from(k) * std::f64::consts::TAU / 6.);
                let at = self.texel(x + 0.5 * c * size, y + 0.5 * s * size);
                at.is_some_and(|i| self.map.weights[i][2].max(self.map.weights[i][3]) < 90)
            });
            if a + b > 0.1 || !clear || r(2) < few || paved.near(x, y, 0.5 * size) {
                continue;
            }
            // Squares beside finer ones have more corners than `heights` know,
            // a small stone would lie below them or hang in the air.
            let mut z = self.heights.at(x, y)[0];
            if self.heights.split {
                let real = site.height(x, y);
                if (real - z).abs() > 0.02 {
                    z = real;
                }
            }
            list[i as usize % 4]
                .places
                .push(stand([x, y, z - 0.01], 360. * r(4), size));
        }
        Ok(list)
    }
}

/// All that a loose thing shows. Stones of a way are too many to compare, and
/// what wears the ground depends on the whole map.
fn loose(p: &Prototype) -> Option<u128> {
    let looks = p.look.iter().chain(p.simple.iter().map(|s| &s.2));
    let plain = |l: &Look| l.materials.iter().all(|m| m.ground.is_none());
    if !p.courses.is_empty() || !looks.into_iter().all(plain) {
        return None;
    }
    let mut print = theo_geom::Print::default();
    print.text(&format!("{p:?}"));
    Some(print.finish())
}
/// Build all models, draw the ground below them and add loose stones and
/// boards to the scene. `picture` is the size of the plain ground texture,
/// `keep` lets the next revision use the tiles again.
pub(super) fn build(
    job: &mut Job,
    plan: &mut Plan,
    mut keys: Vec<String>,
    last: Option<&Built>,
    (picture, keep): (u32, bool),
) -> Result<(Built, Ground)> {
    let grid = job.dressed().expect("a dressed ground").grid;
    let n = job.prototypes.len() - grid[0] * grid[1];
    keys.truncate(n);
    let tiles = job.prototypes.split_off(n);
    let mut scene = Built::build(job, &plan.counts[..n], keys, last)?;
    let site = job.dressed().expect("a dressed ground");
    let old = last.and_then(|l| l.stamps.get());
    let (ground, stamps) = Ground::new(&site, job, &scene.models, &plan.instances, old);
    if keep {
        let _ = scene.stamps.set(stamps);
    }

    let mut extras = ground.boards(&site)?;
    let paved = paving::Paving::new(&site, &ground);
    extras.extend(ground.stones(&site, &paved)?);
    extras.extend(paved.extras(&site, &ground)?);
    let mut spec = ground.spec.clone();
    let side = (tiles.len() as f64).sqrt();
    spec.picture = ((f64::from(picture) / side) as u32).clamp(64, 1024);
    let look = serde_json::json!({"materials":[{"name":"Ground","color":"808080","smooth":32}]});
    // Prints of all that follows, for the next revision.
    let mut prints = vec![];
    for mut tile in tiles {
        if keep {
            let recipe = tile.recipe.take();
            let rest = format!("{tile:?}");
            tile.recipe = recipe;
            prints.push(ground.tile(&tile, &rest, &spec));
        }
        tile.look = Some(dressed(&look, "Ground", spec.clone())?);
        job.prototypes.push(tile);
    }
    for e in extras.into_iter().filter(|e| !e.places.is_empty()) {
        let model = job.prototypes.len();
        plan.counts.push(e.places.len());
        plan.instances
            .extend(e.places.into_iter().map(|p| Instance { model, ..p }));
        let raw = |doc| serde_json::value::to_raw_value(doc).expect("a model");
        let own = |look: &serde_json::Value| {
            if e.soil {
                let picture = 64;
                let spec = GroundSpec {
                    picture,
                    ..spec.clone()
                };
                return dressed(look, "Ground", spec);
            }
            Ok(Look::parse(&look.to_string())?)
        };
        let simple = e.simple.iter();
        let simple = simple.map(|(d, doc, look)| Ok((*d, raw(doc), own(look)?)));
        let (simple, look) = (simple.collect::<Result<_>>()?, own(&e.look)?);
        job.prototypes.push(Prototype {
            model: e.courses.is_empty().then(|| raw(&e.doc)),
            courses: e.courses,
            look: Some(look),
            simple,
            until: e.until,
            id: e.id,
            ..Default::default()
        });
    }
    if plan.instances.len() > super::layout::MAX_INSTANCES {
        return Err(super::Diagnostic::limit(
            "instances",
            super::layout::MAX_INSTANCES,
        ));
    }
    if keep {
        prints.extend(job.prototypes[n + prints.len()..].iter().map(loose));
    }
    scene.extend(job, &plan.counts, &prints, last)?;
    Ok((scene, ground))
}

/// Grass and flowers of native pictures, dense close to the camera.
#[derive(Default)]
pub(super) struct Turf {
    places: Vec<(usize, Instance)>,
}
/// Reach from the camera, step of the tufts, their blades and the width of
/// one blade. Far tufts stand for more grass with fewer, wider blades.
const RINGS: [(f64, f64, f64, f64); 3] = [
    (13., 0.42, 1., 0.008),
    (38., 0.95, 2., 0.014),
    (95., 1.9, 6., 0.03),
];
const VARIANTS: usize = 4;
impl Turf {
    pub fn new(ground: &Ground, eye: [f32; 3], scene: &mut Built) -> Result<Self> {
        let mut turf = Self::default();
        if ground.grass.iter().all(|&g| g == 0) {
            return Ok(turf);
        }
        let mut meshes = vec![];
        let height = ground.growth.height;
        for (r, (_, step, thin, wide)) in RINGS.into_iter().enumerate() {
            for k in 0..VARIANTS {
                let seed = hash(ground.seed ^ (r * 16 + k) as u32 ^ 0x6a5);
                let blades = (BLADES * step * step / thin) as usize;
                // One of the variants blooms.
                let bloom = if k == 0 && r < 2 { 5 + 9 * r } else { 0 };
                let mut parts = turf::tuft(seed, blades, 1.3 * step, height, wide, bloom);
                parts[0].ground = Some(GroundSpec {
                    blade: Some(height),
                    ..ground.spec.clone()
                });
                meshes.push(scene.catalog.library.insert_loose("Turf", &parts)?);
            }
        }
        let eye = point(eye);
        let mut inner = 0.;
        for (r, (reach, step, ..)) in RINGS.into_iter().enumerate() {
            let n = (reach / step) as i64;
            let [cx, cy] = [eye.x, eye.y].map(|v| (v / step).round() as i64);
            for b in cy - n..=cy + n {
                for a in cx - n..=cx + n {
                    let dice = |k| chance(ground.seed ^ (r as u32) << 9, a, b, k);
                    let x = (a as f64 + dice(0) - 0.5) * step;
                    let y = (b as f64 + dice(1) - 0.5) * step;
                    let [z, sx, sy] = ground.heights.at(x, y);
                    let d = eye.distance(Vec3::new(x, y, z));
                    if d < inner || d >= reach {
                        continue;
                    }
                    // Tufts stay clear of paths and walls with their rim.
                    let rim = 0.45 * step;
                    let dense = ground.dense(x, y);
                    let open = [(rim, 0.), (-rim, 0.), (0., rim), (0., -rim)];
                    if open
                        .iter()
                        .any(|(u, v)| ground.dense(x + u, y + v) < 0.3 * dense)
                    {
                        continue;
                    }
                    if dice(2) >= dense * 1.15 {
                        continue;
                    }
                    let field = broad(0.7 * x + 31., 0.7 * y);
                    let bloom = ground.growth.flowers * smooth(0.45, 0.75, field[3]);
                    let k = if dice(3) < bloom {
                        0
                    } else {
                        1 + (dice(4) * (VARIANTS - 1) as f64) as usize
                    };
                    let tall = (0.62 + 0.4 * dense + 0.25 * (dice(5) - 0.5)).min(1.15);
                    // Wide tufts on a slope start a little lower.
                    let sink = 0.2 * step * sx.hypot(sy) * tall;
                    let place = stand([x, y, z - sink], 360. * dice(6), tall);
                    turf.places.push((meshes[r * VARIANTS + k], place));
                }
            }
            inner = reach;
        }
        Ok(turf)
    }
    /// All tufts as one group for the renderer. They count as `object`.
    pub fn group(&self, object: u32) -> Option<LayoutGroup> {
        (!self.places.is_empty()).then(|| LayoutGroup {
            name: "Turf".into(),
            nodes: self
                .places
                .iter()
                .map(|(mesh, p)| LayoutNode {
                    name: "Turf".into(),
                    object_id: object,
                    mesh: *mesh,
                    position: p.at,
                    degrees: p.yaw,
                    scale: p.scale,
                })
                .collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Around a building the squares of the ground get smaller. Those beside
    /// them have more corners than four.
    #[test]
    fn loose_stones_lie_on_the_ground_around_a_building() {
        let (mut count, mut beside) = (0, 0);
        let sites = [[-30., -24.], [2., 3.], [33., -28.], [28., 34.], [-32., 30.]];
        let plots = sites.map(
            |at| json!({"at":at,"level":-0.07,"name":"Hut","yaw":20.,"rooms":[[-7.,7.,-6.,6.]]}),
        );
        for seed in 1..=4u32 {
            let ground = json!({
                "size":60.,"cells":20,"base":0.5,"first":[-1,-1],"grid":[2,2],"relief":24.,
                "dress":{"cover":"moor"},
                "plots":plots,
            });
            let text = json!({"v":1,"seed":seed,"ground":ground,"chunk":32.,
                "far":1000.,"view":[0,-10,5],
                "prototypes":[{"id":"Post","model":{"v":1,"parts":[
                    {"id":"Post","shape":{"box":[1,1,1]}}]}}],
                "place":[{"id":"Post","at":[2,3,0]}]});
            let mut job: Job = crate::generate::parse_job(&text.to_string()).unwrap();
            let mut plan = job.plan().unwrap();
            build(&mut job, &mut plan, vec![], None, (64, false)).unwrap();
            let site = job.dressed().unwrap();
            let rough = Heights::new(&site);
            let real = super::super::Heights::new(&ground, &Default::default(), seed).unwrap();
            for p in &plan.instances {
                if !job.prototypes[p.model].id.starts_with("@stone") {
                    continue;
                }
                let [x, y, z] = p.at.map(f64::from);
                let mesh = real.at(&[[x as f32, y as f32, 0.]]).unwrap()[0];
                assert!(
                    (z + 0.01 - mesh).abs() < 0.025,
                    "{seed}: {x},{y},{z} {mesh}"
                );
                count += 1;
                beside += usize::from((rough.at(x, y)[0] - mesh).abs() > 0.03);
            }
        }
        assert!(count > 500 && beside > 5, "{count} {beside}");
    }
}
