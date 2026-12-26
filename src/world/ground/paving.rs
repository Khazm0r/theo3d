//! Ways that are modelled stone by stone. Plain stretches share a few pieces
//! that bend and rise in small steps. Only crossings, ends and uneven places
//! get stones of their own, cut where another way begins. From far away the
//! paint of the ground takes over.
use super::{
    Dress, Extra, Finish, Ground, GroundMap, Kind, Site, Way, chance, hash, smooth, stand,
};
use crate::game::prototype::Course;
use crate::generate::paving::{
    self as craft, COBBLE, Dice, Edge, FLAG, Grade, Heap, PIECE, Palette, Stone, Style, TONES, TOP,
};
use crate::generate::relief::Bed;
use crate::world::Result;
use serde_json::Value;
use std::collections::BTreeMap;
use theo_geom::Vec3;
use theo_render::{Cover, Season, Soil, blade_colors};

type P2 = [f64; 2];

/// Metres at which stones lose their worn edges, and at which the paint of
/// the ground replaces them.
const PLAIN: f64 = 13.;
const PAINT: f32 = 70.;
/// Most pieces of one way that follow a fold of the ground in a model of
/// their own.
const FOLDS: usize = 40;
/// Steps of the bend, as the way that a rim loses, and of the rise.
const BEND: f64 = 0.12;
const RISE: f64 = 0.07;
/// Most triangles of slabs before their edges get simpler.
const SLABS: usize = 600_000;
/// Metres between a shared piece and the ground that anybody sees.
const LOOSE: f64 = 0.06;
/// The same for the cobbles that one way cuts to their place.
const CUT: usize = 300_000;

/// The middle of a way with its directions.
struct Line {
    points: Vec<P2>,
    along: Vec<f64>,
    ahead: Vec<P2>,
    bounds: [f64; 4],
}
impl Line {
    fn new(bed: &Bed) -> Self {
        let points: Vec<P2> = bed.line.iter().map(|p| [p[0], p[1]]).collect();
        let mut along = vec![0.];
        for p in points.windows(2) {
            along.push(along[along.len() - 1] + (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1]));
        }
        let n = points.len();
        let unit = |a: P2, b: P2| {
            let (x, y) = (b[0] - a[0], b[1] - a[1]);
            let l = x.hypot(y).max(1e-9);
            [x / l, y / l]
        };
        let ahead = (0..n)
            .map(|i| unit(points[i.saturating_sub(1)], points[(i + 1).min(n - 1)]))
            .collect();
        let end =
            |k: usize, f: fn(f64, f64) -> f64| points.iter().map(|p| p[k]).reduce(f).unwrap_or(0.);
        Self {
            bounds: [
                end(0, f64::min),
                end(1, f64::min),
                end(0, f64::max),
                end(1, f64::max),
            ],
            points,
            along,
            ahead,
        }
    }
    fn long(&self) -> f64 {
        self.along[self.along.len() - 1]
    }
    /// Middle and direction after `s` metres.
    fn frame(&self, s: f64) -> (P2, P2) {
        let n = self.points.len();
        let i = self.along.partition_point(|a| *a <= s).clamp(1, n - 1) - 1;
        let t = (s - self.along[i]) / (self.along[i + 1] - self.along[i]).max(1e-9);
        let mix = |a: P2, b: P2| [0, 1].map(|k| a[k] + (b[k] - a[k]) * t);
        let d = mix(self.ahead[i], self.ahead[i + 1]);
        let l = d[0].hypot(d[1]).max(1e-9);
        (mix(self.points[i], self.points[i + 1]), d.map(|v| v / l))
    }
    /// The point `y` metres to the left of the middle.
    fn place(&self, s: f64, y: f64) -> P2 {
        let (p, d) = self.frame(s);
        [p[0] - d[1] * y, p[1] + d[0] * y]
    }
    /// Radians per metre to the left around `s`.
    fn bend(&self, s: f64) -> f64 {
        let (a, b) = ((s - 0.5).max(0.), (s + 0.5).min(self.long()));
        let ((_, u), (_, v)) = (self.frame(a), self.frame(b));
        libm::atan2(u[0] * v[1] - u[1] * v[0], u[0] * v[0] + u[1] * v[1]) / (b - a).max(1e-6)
    }
    /// Metres to the edge of the way with this half width, negative on it,
    /// and the direction away from it. Both ends are cut straight.
    fn outside(&self, p: P2, half: f64) -> (f64, P2) {
        let [x0, y0, x1, y1] = self.bounds;
        let off = (x0 - p[0]).max(p[0] - x1).max(y0 - p[1]).max(p[1] - y1);
        if off > half + 3. {
            return (off - half, [1., 0.]);
        }
        let n = self.points.len();
        let mut best = (f64::INFINITY, 0, 0.);
        for i in 0..n - 1 {
            let (a, b) = (self.points[i], self.points[i + 1]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy)).clamp(0., 1.);
            let d = (p[0] - a[0] - dx * t).powi(2) + (p[1] - a[1] - dy * t).powi(2);
            if d < best.0 {
                best = (d, i, t);
            }
        }
        let (d, i, t) = best;
        let last = i + 2 == n && t == 1.;
        if last || i == 0 && t == 0. {
            let (q, u) = if last {
                (self.points[n - 1], self.ahead[n - 1])
            } else {
                (self.points[0], self.ahead[0].map(|v| -v))
            };
            let (x, y) = (p[0] - q[0], p[1] - q[1]);
            let beyond = x * u[0] + y * u[1];
            let side = x * -u[1] + y * u[0];
            if beyond > 0. && beyond > side.abs() - half {
                return (beyond, u);
            }
            let s = side.signum();
            return (side.abs() - half, [-u[1] * s, u[0] * s]);
        }
        let (a, b) = (self.points[i], self.points[i + 1]);
        let q = [0, 1].map(|k| a[k] + (b[k] - a[k]) * t);
        let l = d.sqrt().max(1e-9);
        (d.sqrt() - half, [(p[0] - q[0]) / l, (p[1] - q[1]) / l])
    }
}

/// Bring the heights of crossing ways together, so that each of them stays
/// level from side to side. Painted ways keep the heights they always had.
pub(super) fn settle(mut beds: Vec<Bed>, ways: &[Way]) -> Vec<Bed> {
    let mut meets = vec![];
    for i in 0..beds.len() {
        for j in 0..beds.len() {
            let leads = ways[i].width > ways[j].width || ways[i].width == ways[j].width && i < j;
            if i == j || !leads || !(ways[i].built() || ways[j].built()) {
                continue;
            }
            let most = 0.5 * (ways[i].width + ways[j].width);
            // Most ways of a place are far from each other.
            let near = |p: &[f64; 3]| beds[i].close(p[0], p[1], most + 0.01);
            let all = beds[j].line.iter().enumerate();
            let Some((k, d)) = all
                .filter_map(|(k, p)| Some((k, near(p)?.0)))
                .min_by(|a, b| a.1.total_cmp(&b.1))
            else {
                continue;
            };
            if d <= most {
                meets.push((i, j, k));
            }
        }
    }
    // The wider way gets a level place where another one crosses it.
    for &(i, j, k) in &meets {
        let at = beds[j].line[k];
        let turn = |b: &Bed, k: usize| {
            let (p, q) = (
                b.line[k.saturating_sub(1)],
                b.line[(k + 1).min(b.line.len() - 1)],
            );
            let l = (q[0] - p[0]).hypot(q[1] - p[1]).max(1e-9);
            [(q[0] - p[0]) / l, (q[1] - p[1]) / l]
        };
        let away = |p: &[f64; 3]| (p[0] - at[0]).hypot(p[1] - at[1]);
        let line = beds[i].line.iter().enumerate();
        let Some((m, _)) = line.min_by(|a, b| away(a.1).total_cmp(&away(b.1))) else {
            continue;
        };
        let (u, v) = (turn(&beds[i], m), turn(&beds[j], k));
        if (u[0] * v[1] - u[1] * v[0]).abs() < 0.5 {
            continue;
        }
        let z = beds[i].nearest(at[0], at[1]).1;
        let r = 0.5 * ways[j].width + 1.;
        for p in &mut beds[i].line {
            let w = 1. - smooth(r, 3. * r + 7., (p[0] - at[0]).hypot(p[1] - at[1]));
            p[2] += (z - p[2]) * w;
        }
    }
    // The other one follows its height as far as both share the ground.
    for (i, j, _) in meets {
        let lead = beds[i].clone();
        let r = 0.5 * ways[i].width + 0.5;
        for p in &mut beds[j].line {
            let (d, z) = lead.nearest(p[0], p[1]);
            p[2] += (z - p[2]) * (1. - smooth(r, r + 8., d));
        }
    }
    beds
}

/// Places of stepping stones: middle, direction and size.
fn steps(seed: u32, way: &Way, line: &Line) -> Vec<(P2, P2, usize)> {
    let count = (line.long() / 0.63).floor().max(1.);
    let pace = line.long() / count;
    let sway = (0.5 * way.width - 0.3).clamp(0., 0.16);
    let list = (0..count as i64).map(|i| {
        let r = |k| chance(seed ^ 0x57e9, i, 0, k);
        let s = (i as f64 + 0.5 + 0.16 * (r(0) - 0.5)) * pace;
        // Left and right in turn, as feet go.
        let y = sway * (if i % 2 == 0 { 0.6 } else { -0.6 } + 0.8 * (r(1) - 0.5));
        let (_, d) = line.frame(s);
        let (sin, cos) = libm::sincos(0.5 * (r(2) - 0.5));
        let d = [d[0] * cos - d[1] * sin, d[0] * sin + d[1] * cos];
        (line.place(s, y), d, (r(3) * SLAB_KINDS as f64) as usize)
    });
    list.collect()
}
const SLAB_KINDS: usize = 8;
fn slab(way: &Way) -> f64 {
    (0.6 * way.width).clamp(0.3, 0.52)
}

/// Where modelled ways keep the grass away. Empty without any.
pub(super) struct Trodden {
    /// Metres to stones, and the share of the ridge between two tracks.
    stones: Vec<f32>,
    ridge: Vec<f32>,
    /// Where people walk between single stones.
    thin: Vec<f32>,
    ragged: f64,
}
impl Trodden {
    pub fn new(dress: &Dress, beds: &[Bed], map: &GroundMap) -> Self {
        let count = map.size[0] * map.size[1];
        let mut t = Self {
            stones: vec![],
            ridge: vec![],
            thin: vec![],
            ragged: map.texel,
        };
        if !dress.paths.iter().any(Way::built) {
            return t;
        }
        t.stones = vec![9.; count];
        t.ridge = vec![0.; count];
        t.thin = vec![0.; count];
        // Every texel in a box with its middle.
        let visit = |[a, b]: [P2; 2], reach: f64, f: &mut dyn FnMut(usize, P2)| {
            let span = |k: usize| {
                let at = |v: f64| {
                    let v = (v - map.origin[k]) / map.texel;
                    v.clamp(0., map.size[k] as f64) as usize
                };
                at(a[k].min(b[k]) - reach)..at(a[k].max(b[k]) + reach + map.texel)
            };
            for y in span(1) {
                for x in span(0) {
                    let p = [x, y].map(|v| (v as f64 + 0.5) * map.texel);
                    f(y * map.size[0] + x, [0, 1].map(|k| map.origin[k] + p[k]));
                }
            }
        };
        for (i, (way, bed)) in dress.paths.iter().zip(beds).enumerate() {
            if !way.built() {
                continue;
            }
            let half = 0.5 * way.width;
            let line = Line::new(bed);
            if way.kind == Kind::Stepping {
                for (p, _, _) in steps(i as u32, way, &line) {
                    let r = 0.5 * slab(way);
                    visit([p, p], half + 0.3, &mut |at, q| {
                        let d = (q[0] - p[0]).hypot(q[1] - p[1]);
                        t.stones[at] = t.stones[at].min((d - r) as f32);
                        let worn = 1. - smooth(0.6 * half, half + 0.2, d);
                        t.thin[at] = t.thin[at].max(worn as f32);
                    });
                }
                continue;
            }
            let track = style(way, false).track();
            let soft = !way.kind.laid();
            for p in line.points.windows(2) {
                let (dx, dy) = (p[1][0] - p[0][0], p[1][1] - p[0][1]);
                visit([p[0], p[1]], half + 0.4, &mut |at, q| {
                    let (x, y) = (q[0] - p[0][0], q[1] - p[0][1]);
                    let u = ((x * dx + y * dy) / (dx * dx + dy * dy)).clamp(0., 1.);
                    let d = (x - dx * u).hypot(y - dy * u);
                    let mut stone = f64::from(t.stones[at]);
                    if !soft {
                        stone = stone.min(d - half - if way.kerb { 0.2 } else { 0. });
                    } else if way.kerb {
                        stone = stone.min((d - half - 0.07).abs() - 0.12);
                    }
                    t.stones[at] = stone as f32;
                    if soft && way.ruts > 0. && track > 0. {
                        let near = 1. - smooth(0.4 * track, 0.75 * track, d);
                        t.ridge[at] = t.ridge[at].max(near as f32);
                    }
                });
            }
        }
        t
    }
    pub fn ridge(&self, at: usize) -> f64 {
        self.ridge.get(at).map_or(0., |v| f64::from(*v))
    }
    /// Share of the grass that is left, `fine` is a noise of 0 to 1.
    pub fn grass(&self, at: usize, fine: f64) -> f64 {
        let Some(d) = self.stones.get(at) else {
            return 1.;
        };
        // Blades lean over the outer stones here and there.
        if f64::from(*d) + 0.24 * (fine - 0.62) < 0.5 * self.ragged {
            return 0.;
        }
        1. - 0.6 * f64::from(self.thin[at])
    }
}

fn style(way: &Way, green: bool) -> Style {
    Style {
        width: way.width,
        wear: way.wear,
        ruts: way.ruts,
        grade: match way.detail {
            Finish::Blockout => Grade::Blockout,
            Finish::Standard => Grade::Standard,
            Finish::Hero => Grade::Hero,
        },
        green,
    }
}

struct Road<'a> {
    way: &'a Way,
    line: Line,
    /// Ways whose stones this one gives way to.
    under: Vec<usize>,
}
impl Road<'_> {
    fn half(&self) -> f64 {
        0.5 * self.way.width
    }
}
/// All modelled ways of a ground.
pub(super) struct Paving<'a> {
    roads: Vec<Road<'a>>,
}

/// Copies of one model by the numbers that shape it.
type Shapes = BTreeMap<(i32, i32, usize), Vec<super::Instance>>;

impl<'a> Paving<'a> {
    pub fn new(site: &Site<'a>, _: &Ground) -> Self {
        let beds = &site.terrain.shape.beds;
        if !site.dress.paths.iter().any(Way::built) {
            return Self { roads: vec![] };
        }
        let mut roads: Vec<_> = site
            .dress
            .paths
            .iter()
            .zip(beds)
            .map(|(way, bed)| Road {
                way,
                line: Line::new(bed),
                under: vec![],
            })
            .collect();
        for i in 0..roads.len() {
            let under = (0..roads.len()).filter(|&j| j != i && Self::beats(&roads, j, i));
            roads[i].under = under.collect();
        }
        Self { roads }
    }
    /// Whether the stones of `j` stay whole where it meets `i`.
    fn beats(roads: &[Road<'_>], j: usize, i: usize) -> bool {
        let (a, b) = (&roads[j], &roads[i]);
        let ends = |a: &Road<'_>, b: &Road<'_>| {
            let n = a.line.points.len();
            [a.line.points[0], a.line.points[n - 1]]
                .iter()
                .any(|p| b.line.outside(*p, b.half()).0 < 0.3)
        };
        // Single stones, paint and gravel make room for everything else.
        let rank = |r: &Road<'_>| match r.way.kind {
            Kind::Stepping => 0,
            k if !k.laid() => 1,
            Kind::Pebbles => 2,
            _ => 3,
        };
        if rank(a) != rank(b) {
            return rank(a) > rank(b);
        }
        // A way that ends here does not cut the one that goes on.
        let (ea, eb) = (ends(a, b), ends(b, a));
        if ea != eb {
            return eb;
        }
        let boards = |r: &Road<'_>| r.way.kind == Kind::Boards;
        if boards(a) != boards(b) {
            return boards(a);
        }
        a.way.width > b.way.width || a.way.width == b.way.width && j < i
    }
    /// Whether a thing of this radius touches a modelled way.
    pub fn near(&self, x: f64, y: f64, r: f64) -> bool {
        self.roads
            .iter()
            .any(|w| w.way.built() && w.line.outside([x, y], w.half() + 0.15).0 < r)
    }
    /// Metres to the nearest way that cuts this one, and away from it.
    fn rival(&self, i: usize, p: P2) -> (f64, P2) {
        let all = self.roads[i].under.iter().map(|&j| {
            let r = &self.roads[j];
            r.line.outside(p, r.half())
        });
        all.min_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap_or((f64::INFINITY, [1., 0.]))
    }

    pub fn extras(&self, site: &Site<'_>, ground: &Ground) -> Result<Vec<Extra>> {
        let mut list = vec![];
        for (i, r) in self.roads.iter().enumerate().filter(|(_, r)| r.way.built()) {
            let soil = match r.way.kind {
                Kind::Flagstones | Kind::Stepping => Soil::Slabs,
                Kind::Pebbles => Soil::Gravel,
                _ => Soil::Cobbles,
            };
            let mason = Mason {
                all: self,
                site,
                ground,
                index: i,
                road: r,
                style: style(r.way, green(ground)),
                palette: palette(ground, soil),
                seed: hash(site.seed ^ hash(0x9a7e ^ i as u32)),
            };
            match r.way.kind {
                Kind::Cobble => mason.cobbles(&mut list),
                Kind::Flagstones => mason.flags(&mut list),
                Kind::Stepping => mason.steps(&mut list),
                Kind::Boards => mason.boards(&mut list),
                Kind::Pebbles => mason.pebbles(&mut list),
                _ => {}
            }
            if r.way.ruts > 0. && !matches!(r.way.kind, Kind::Cobble | Kind::Flagstones) {
                mason.tracks(&mut list);
            }
            if r.way.kerb {
                mason.kerbs(&mut list);
            }
        }
        Ok(list)
    }
}

fn winter(g: &Ground) -> bool {
    let snowy = matches!(g.spec.cover, Cover::Meadow | Cover::Forest);
    g.spec.cover == Cover::Snow || snowy && g.spec.season == Season::Winter
}
fn green(g: &Ground) -> bool {
    g.growth.grass.max(g.growth.patch_grass) > 0.03 && !winter(g)
}
fn palette(g: &Ground, soil: Soil) -> Palette {
    let stone = soil.layer(g.spec.season);
    let [a, b] = blade_colors(&g.spec.layers()[0]);
    let season = match g.spec.season {
        Season::Summer => "summer",
        Season::Autumn => "autumn",
        Season::Winter => "winter",
    };
    let bed = match g.spec.cover {
        _ if winter(g) => "snow",
        Cover::Sand => "sand",
        _ => "earth",
    };
    // Loose pebbles lie on top, where no dirt sticks to them.
    let low = if soil == Soil::Gravel {
        stone.low.lerp(stone.high, 0.4)
    } else {
        stone.low
    };
    Palette {
        low: low.to_array(),
        high: stone.high.to_array(),
        weed: a.lerp(b, 0.75).to_array(),
        bed: (bed, season),
        snow: winter(g),
    }
}

/// A way starts 0.3 m before a door and leaves room for its step. The level
/// ground of the porch reaches this far.
const STEP: f64 = 0.45;
const PORCH: f64 = 3.;

/// Builds one way.
struct Mason<'a> {
    all: &'a Paving<'a>,
    site: &'a Site<'a>,
    ground: &'a Ground,
    index: usize,
    road: &'a Road<'a>,
    style: Style,
    palette: Palette,
    seed: u32,
}
impl Mason<'_> {
    /// Dry ground outside of houses, inside of the scene.
    fn free(&self, [x, y]: P2) -> bool {
        let t = &self.site.terrain;
        self.ground.texel(x, y).is_some()
            && (!t.plots.covers(x, y, 0.02) || self.door([x, y]).is_some_and(|d| d.0 > 0.))
            && !t.water.wet(x, y, -0.15)
            && t.shape.dips.iter().all(|d| d.inside(x, y) < -0.2)
    }
    /// Metres to the step of a door where the way ends, and away from it.
    fn door(&self, p: P2) -> Option<(f64, P2)> {
        let line = &self.road.line;
        let long = line.long();
        let ends = [(0., 0.3), (long, long - 0.3)];
        ends.into_iter().find_map(|(end, on)| {
            let (a, b) = (line.place(end, 0.), line.place(on, 0.));
            let [u, v] = [(b[0] - a[0]) / 0.3, (b[1] - a[1]) / 0.3];
            let [x, y] = [p[0] - a[0], p[1] - a[1]];
            let (t, side) = (x * u + y * v, (x * v - y * u).abs());
            let near = t < PORCH && side < self.road.half() + 0.3;
            let house = || self.site.terrain.plots.covers(a[0], a[1], 0.02);
            (near && house()).then_some((t - STEP, [u, v]))
        })
    }
    fn height(&self, p: P2) -> f64 {
        // The stones run out below the step of a door.
        let sunk = self.door(p).map_or(0., |d| 1. - smooth(0.5, 1.2, d.0));
        self.ground.heights.at(p[0], p[1])[0] - 0.034 * sunk
    }
    fn number(&self, i: i64, k: u32) -> f64 {
        chance(self.seed, i, 0, k)
    }
    fn extra(&self, name: &str, full: Heap, far: Option<(f64, Heap)>) -> Extra {
        let id = format!("@way{}:{name}", self.index);
        // Exporters read the fine structure of the materials here.
        let (_, mut look) = self.palette.samples(&full.shells());
        if let Some((_, bed)) = full.solid(&self.palette) {
            let list = look["materials"].as_array_mut().expect("a list");
            list.extend(bed["materials"].as_array().into_iter().flatten().cloned());
        }
        let levels = [Some((0., full)), far].into_iter().flatten();
        Extra {
            courses: levels
                .map(|(distance, heap)| Course {
                    distance,
                    heap,
                    palette: self.palette.clone(),
                })
                .collect(),
            ..Extra::new(id, Value::Null, look)
        }
    }
    /// A copy of a sheared model: its middle, direction, and height.
    fn put(&self, p: P2, z: f64, d: P2, flip: bool) -> super::Instance {
        let yaw = libm::atan2(d[1], d[0]).to_degrees() + if flip { 180. } else { 0. };
        stand([p[0], p[1], z], yaw, 1.)
    }
    /// Rise of the ground along a direction in steps, and its mean height.
    fn rise(&self, p: P2, d: P2, reach: f64) -> (i32, f64) {
        let at = |t: f64| self.height([p[0] + d[0] * t, p[1] + d[1] * t]);
        let (a, b) = (at(-reach), at(reach));
        let steps = ((b - a) / (2. * reach) / RISE).round().clamp(-20., 20.);
        (steps as i32, 0.25 * (a + b) + 0.5 * at(0.))
    }

    /// Ways of this kind. More than four of them share what four may take.
    fn many(&self, kind: Kind) -> usize {
        let ways = self.all.roads.iter().filter(|r| r.way.kind == kind);
        ways.count()
    }
    fn cobbles(&self, list: &mut Vec<Extra>) {
        let (line, half) = (&self.road.line, self.road.half());
        let count = (line.long() / PIECE).round().max(1.);
        let pitch = line.long() / count;
        let mut shapes = Shapes::new();
        let mut own: Vec<i64> = vec![];
        // Pieces on folds of the ground. A long way keeps to shared models.
        let mut folds = 0;
        let most = FOLDS * 4 / self.many(Kind::Cobble).max(4);
        for i in 0..count as i64 {
            let s = (i as f64 + 0.5) * pitch;
            let (p, d) = line.frame(s);
            let mut clear = true;
            let mut open = false;
            for k in 0..15 {
                let x = [-0.5, 0., 0.5][k % 3] * pitch;
                let y = (k / 3) as f64 * 0.5 - 1.;
                let q = line.place(s + x, y * half);
                let (away, free) = (self.all.rival(self.index, q).0, self.free(q));
                clear &= free && away > 0.1;
                open |= free && away > -0.1;
            }
            if !open {
                continue;
            }
            let bend = line.bend(s);
            let turns = (bend * half / BEND).round();
            let flip = turns < 0.;
            let (rise, z) = self.rise(p, d, 0.5 * PIECE);
            let off = (-2..=2).map(|k| {
                let q = line.place(s, f64::from(k) * 0.48 * half);
                (self.height(q) - z).abs()
            });
            let off = off.fold(0., f64::max);
            let flat = off < 0.022;
            folds += usize::from(!flat);
            if !clear || !flat && (folds <= most || off > LOOSE) || turns.abs() > 6. {
                own.push(i);
                continue;
            }
            let kinds = if turns == 0. { 4. } else { 3. };
            let kind = (self.number(i, 1) * kinds) as usize;
            let rise = if flip { -rise } else { rise };
            shapes
                .entry((turns.abs() as i32, rise, kind))
                .or_default()
                .push(self.put(p, z, d, flip));
        }
        for ((turns, rise, kind), places) in shapes {
            let bend = f64::from(turns) * BEND / half;
            let seed = hash(self.site.seed ^ hash(kind as u32 ^ 0xc0b));
            let make = |grade| {
                let style = Style {
                    grade,
                    ..self.style
                };
                craft::piece(seed, &style, bend, f64::from(rise) * RISE)
            };
            let name = format!("{turns}_{rise}_{kind}").replace('-', "m");
            list.push(Extra {
                places,
                until: Some(PAINT),
                ..self.extra(
                    &name,
                    make(self.style.grade),
                    Some((PLAIN, make(Grade::Far))),
                )
            });
        }
        // Stones cut to their place, a few metres in one model.
        let mut style = self.style;
        let most = CUT * 4 / self.many(Kind::Cobble).max(4);
        let stones = own.len() as f64 * 2. * style.width / 0.19;
        for (grade, cost) in [(Grade::Standard, 66.), (Grade::Blockout, 44.)] {
            if style.grade > grade && stones * cost > most as f64 {
                style.grade = grade;
            }
        }
        let mason = Mason {
            style,
            palette: self.palette.clone(),
            ..*self
        };
        let mut at = 0;
        while at < own.len() {
            let mut end = at + 1;
            while end < own.len() && own[end] == own[end - 1] + 1 && end - at < 18 {
                end += 1;
            }
            let run = &own[at..end];
            at = end;
            let mut stones = vec![];
            for &i in run {
                let kind = (self.number(i, 1) * 4.) as u32;
                let seed = hash(self.site.seed ^ hash(kind ^ 0xc0b));
                let shift = i as f64 * PIECE;
                for mut s in craft::cobbles(seed, &self.style) {
                    s.outline.iter_mut().for_each(|p| p[0] += shift);
                    stones.push(s);
                }
            }
            let from = run[0] as f64 * pitch;
            let to = (run[run.len() - 1] + 1) as f64 * pitch;
            let name = format!("own{}", run[0]);
            list.extend(mason.fitted(&name, &stones, pitch / PIECE, [from, to], &COBBLE));
        }
    }

    /// Stones for one place, cut at other ways and houses. `scale` turns
    /// their X into metres along the way.
    fn fitted(
        &self,
        name: &str,
        stones: &[Stone],
        scale: f64,
        [from, to]: P2,
        edge: &Edge,
    ) -> Option<Extra> {
        let line = &self.road.line;
        let (p, _) = line.frame(0.5 * (from + to));
        let origin = [p[0], p[1], self.height(p)].map(|v| (v * 100.).round() / 100.);
        let ground = |q: P2| self.height([q[0] + origin[0], q[1] + origin[1]]) - origin[2];
        let mut set: Vec<(Stone, P2)> = vec![];
        for s in stones {
            let m = craft::middle(&s.outline);
            let mut outline: Vec<P2> = s
                .outline
                .iter()
                .map(|p| line.place(p[0] * scale, p[1]))
                .collect();
            let c = craft::middle(&outline);
            if !self.free(c) {
                continue;
            }
            let whole = craft::area(&outline);
            if let Some((d, n)) = self.door(c) {
                let side = |q: P2| (q[0] - c[0]) * n[0] + (q[1] - c[1]) * n[1] + d;
                outline = craft::cut(&outline, side);
            }
            for &j in &self.road.under {
                let r = &self.all.roads[j];
                let (d, n) = r.line.outside(c, r.half());
                if d < 0.6 {
                    let side = |q: P2| (q[0] - c[0]) * n[0] + (q[1] - c[1]) * n[1] + d - 0.02;
                    outline = craft::cut(&outline, side);
                    if outline.len() < 3 {
                        break;
                    }
                }
            }
            if outline.len() < 3 || craft::area(&outline) < 0.003f64.max(0.12 * whole) {
                continue;
            }
            for p in &mut outline {
                *p = [p[0] - origin[0], p[1] - origin[1]];
            }
            // In a bend that is tighter than the way is wide they meet inside.
            if set.iter().any(|(o, _)| craft::clash(&o.outline, &outline)) {
                continue;
            }
            let local = Stone {
                outline,
                ..s.clone()
            };
            set.push((local, m));
        }
        if set.is_empty() {
            return None;
        }
        let make = |grade: Grade| {
            let mut heap = Heap::default();
            for (s, m) in &set {
                let top = TOP + self.style.profile(m[1]);
                heap.stone(TONES[s.tone], s, top, edge, grade, &ground);
            }
            let mut across = craft::seams(&self.style);
            if grade > Grade::Far {
                let half = 0.5 * self.style.width;
                let n = (self.style.width / 0.2).ceil();
                let more = (1..n as usize).map(|i| -half + 2. * half * i as f64 / n);
                across.extend(more.filter(|y| y.abs() < half - 0.15));
                across.sort_by(f64::total_cmp);
                across.dedup_by(|a, b| (*a - *b).abs() < 0.04);
            }
            let nx = ((to - from) / 0.34).round().max(1.) as usize;
            let pace = (to - from) / nx as f64;
            heap.sheet("PathBed", [nx, across.len() - 1], 0.08, |i, j| {
                let q = line.place(from + i as f64 * pace, across[j]);
                let shut = !self.free(q) || self.all.rival(self.index, q).0 < 0.;
                let up = if shut {
                    -0.06
                } else {
                    craft::bed(&self.style, across[j])
                };
                Vec3::new(
                    q[0] - origin[0],
                    q[1] - origin[1],
                    self.height(q) - origin[2] + up,
                )
            });
            heap
        };
        let mut full = make(self.style.grade);
        if self.style.green && self.style.grade > Grade::Blockout {
            let mut dice = Dice::new(self.seed ^ hash(stones.len() as u32 ^ from.to_bits() as u32));
            // Roots hang on the stones as they lie, the rim counts across.
            let laid: Vec<_> = set.iter().map(|(s, _)| s.clone()).collect();
            for (s, (_, m)) in laid.iter().zip(&set) {
                let flat = Stone {
                    outline: s.outline.iter().map(|p| [p[0], m[1]]).collect(),
                    ..s.clone()
                };
                let c = craft::middle(&s.outline);
                for (_, blades) in craft::weeds(&mut dice, &[flat], &self.style) {
                    let p = s.outline[0];
                    let l = (p[0] - c[0]).hypot(p[1] - c[1]).max(1e-6);
                    let p = [0, 1].map(|k| p[k] + (p[k] - c[k]) / l * 0.012);
                    full.weed(&mut dice, Vec3::new(p[0], p[1], ground(p) + 0.01), blades);
                }
            }
        }
        let far = make(Grade::Far);
        Some(Extra {
            places: vec![stand(origin, 0., 1.)],
            until: Some(PAINT),
            ..self.extra(name, full, Some((PLAIN, far)))
        })
    }

    fn flags(&self, list: &mut Vec<Extra>) {
        const LONG: f64 = 7.;
        let long = self.road.line.long();
        let stones = craft::flags(self.seed, long, &self.style);
        let mut style = self.style;
        let most = SLABS * 4 / self.many(Kind::Flagstones).max(4);
        while style.grade > Grade::Blockout && stones.len() * 60 > most {
            style.grade = Grade::Blockout;
        }
        let count = (long / LONG).round().max(1.);
        let pace = long / count;
        let mut parts: Vec<Vec<Stone>> = vec![vec![]; count as usize];
        for s in stones {
            let x = craft::middle(&s.outline)[0];
            let k = ((x / pace) as usize).min(parts.len() - 1);
            parts[k].push(s);
        }
        let mason = Mason {
            style,
            palette: self.palette.clone(),
            ..*self
        };
        for (k, stones) in parts.into_iter().enumerate() {
            let span = [k as f64 * pace, (k + 1) as f64 * pace];
            list.extend(mason.fitted(&format!("slabs{k}"), &stones, 1., span, &FLAG));
        }
    }

    /// Turn copies by shape into models, `make` gets the kind and the detail.
    fn models(
        &self,
        list: &mut Vec<Extra>,
        name: &str,
        shapes: Shapes,
        (from, until): (f64, Option<f32>),
        make: &dyn Fn(usize, Grade) -> Heap,
    ) {
        for ((_, rise, kind), places) in shapes {
            let build = |grade| {
                let mut heap = make(kind, grade);
                heap.shear(f64::from(rise) * RISE);
                heap
            };
            let far = (from > 0.).then(|| (from, build(Grade::Far)));
            let name = format!("{name}{rise}_{kind}").replace('-', "m");
            list.push(Extra {
                places,
                until,
                ..self.extra(&name, build(self.style.grade), far)
            });
        }
    }

    fn steps(&self, list: &mut Vec<Extra>) {
        let mut shapes = Shapes::new();
        for (p, d, kind) in steps(self.index as u32, self.road.way, &self.road.line) {
            if !self.free(p) || self.all.rival(self.index, p).0 < 0.6 * slab(self.road.way) {
                continue;
            }
            let (rise, z) = self.rise(p, d, 0.2);
            let place = self.put(p, z, d, false);
            shapes.entry((0, rise, kind)).or_default().push(place);
        }
        let size = slab(self.road.way);
        self.models(list, "step", shapes, (PLAIN, Some(130.)), &|kind, grade| {
            let mut heap = Heap::default();
            let stone = craft::step(hash(self.site.seed ^ kind as u32 ^ 0x57e), size);
            let edge = Edge {
                corner: 0.035,
                bevel: 0.016,
                dome: 0.002,
                deep: 0.1,
            };
            heap.stone(TONES[stone.tone], &stone, 0.045, &edge, grade, &|_| 0.);
            heap
        });
    }

    fn boards(&self, list: &mut Vec<Extra>) {
        const DEEP: [f64; 6] = [0.17, 0.2, 0.185, 0.21, 0.165, 0.195];
        let (line, half) = (&self.road.line, self.road.half());
        let wear = self.style.wear;
        let mut shapes = Shapes::new();
        let (mut s, mut i) = (0.01, 0);
        loop {
            let kind = (self.number(i, 1) * DEEP.len() as f64) as usize;
            // Boards touch on the inner side of a bend.
            let tight = (1. - line.bend(s).abs() * half).max(0.3);
            let deep = DEEP[kind] / tight;
            if s + deep > line.long() + 0.05 {
                break;
            }
            let mid = s + 0.5 * deep;
            s += deep + 0.009 + 0.008 * wear;
            i += 1;
            let (p, d) = line.frame(mid);
            let across = (-2..=2).map(|k| line.place(mid, f64::from(k) * 0.49 * half));
            let across: Vec<_> = across.collect();
            let shut = |q: &P2| !self.free(*q) || self.all.rival(self.index, *q).0 < 0.09;
            if across.iter().any(shut) || self.number(i, 2) < 0.08 * (wear - 0.45) {
                continue;
            }
            let (rise, _) = self.rise(p, d, 0.3);
            let z = across.iter().map(|q| self.height(*q)).sum::<f64>() / 5.;
            // Turned around a board looks like another one.
            let flip = self.number(i, 3) < 0.5;
            let rise = if flip { -rise } else { rise };
            let place = self.put(p, z, d, flip);
            shapes.entry((0, rise, kind)).or_default().push(place);
        }
        self.models(list, "plank", shapes, (18., None), &|kind, grade| {
            let seed = hash(self.site.seed ^ kind as u32 ^ 0xb0a);
            craft::plank(seed, self.style.width, DEEP[kind], wear, grade)
        });
    }

    fn pebbles(&self, list: &mut Vec<Extra>) {
        const STEP: f64 = 0.72;
        let (line, half) = (&self.road.line, self.road.half());
        let rows = (line.long() / STEP).round().max(1.) as i64;
        let wide = (half - 0.3).max(0.);
        let lanes = (2. * wide / STEP).round() as i64 + 1;
        let mut shapes = Shapes::new();
        for i in 0..rows {
            for j in 0..lanes {
                let k = i * lanes + j;
                let r = |n| self.number(k, n);
                let y = if lanes == 1 {
                    0.
                } else {
                    2. * wide * j as f64 / (lanes - 1) as f64 - wide
                };
                // Wheels and feet push them to the rims.
                let rim = (y.abs() / half.max(0.1)).powi(2);
                if r(0) > 0.62 + 0.38 * rim {
                    continue;
                }
                let s = (i as f64 + 0.2 + 0.6 * r(1)) / rows as f64 * line.long();
                let q = line.place(s, y + 0.3 * (r(2) - 0.5));
                if !self.free(q) || self.all.rival(self.index, q).0 < 0.5 {
                    continue;
                }
                let (_, d) = line.frame(s);
                let (rise, z) = self.rise(q, d, 0.4);
                let flip = r(3) < 0.5;
                let rise = if flip { -rise } else { rise };
                let kind = (r(4) * 5.) as usize;
                let up = if self.style.ruts > 0. {
                    let reach = half.min(self.style.track() + 0.75);
                    self.track(s, y, q, reach).max(0.)
                } else {
                    0.
                };
                let place = self.put(q, z + up, d, flip);
                shapes.entry((0, rise, kind)).or_default().push(place);
            }
        }
        self.models(list, "pebble", shapes, (0., Some(34.)), &|kind, grade| {
            craft::pebbles(hash(self.site.seed ^ kind as u32 ^ 0x9eb), 34, grade)
        });
    }

    fn kerbs(&self, list: &mut Vec<Extra>) {
        const LONG: [f64; 6] = [0.62, 0.95, 0.78, 0.7, 0.88, 0.55];
        let line = &self.road.line;
        let mut shapes = Shapes::new();
        for side in [-1., 1.] {
            let y = side * (self.road.half() + 0.075);
            let (mut s, mut i) = (0.02, if side > 0. { 100_000 } else { 0 });
            loop {
                let kind = (self.number(i, 5) * LONG.len() as f64) as usize;
                let long = LONG[kind] / (1. - line.bend(s) * y).clamp(0.3, 3.);
                if s + long > line.long() + 0.1 {
                    break;
                }
                let mid = s + 0.5 * long;
                s += long + 0.004;
                i += 1;
                let ends = [mid - 0.5 * long, mid, mid + 0.5 * long].map(|s| line.place(s, y));
                // Every other way passes through an opening.
                let shut = |q: &P2| {
                    let others = self.all.roads.iter().enumerate();
                    !self.free(*q)
                        || others
                            .filter(|(j, r)| *j != self.index && r.way.kind != Kind::Stepping)
                            .any(|(_, r)| r.line.outside(*q, r.half()).0 < 0.04)
                };
                if ends.iter().any(shut) || self.number(i, 6) < 0.04 * self.style.wear {
                    continue;
                }
                let d = [ends[2][0] - ends[0][0], ends[2][1] - ends[0][1]];
                let l = d[0].hypot(d[1]).max(1e-9);
                let d = d.map(|v| v / l);
                let (rise, z) = self.rise(ends[1], d, 0.5 * LONG[kind]);
                let flip = side > 0.;
                let rise = if flip { -rise } else { rise };
                let place = self.put(ends[1], z, d, flip);
                shapes.entry((0, rise, kind)).or_default().push(place);
            }
        }
        self.models(list, "kerb", shapes, (20., Some(170.)), &|kind, grade| {
            let seed = hash(self.site.seed ^ kind as u32 ^ 0x4e7b);
            craft::kerb(seed, LONG[kind], self.style.wear, grade)
        });
    }

    /// Height of soft ground with tracks above the plain one.
    fn track(&self, s: f64, y: f64, q: P2, half: f64) -> f64 {
        let (track, ruts) = (self.style.track(), self.style.ruts);
        let long = self.road.line.long();
        let far = theo_render::broad(5. * q[0] + 7., 5. * q[1]);
        let near = theo_render::broad(0.9 * s, 40. * f64::from(self.index as u32));
        // Wheels sway, and sink deeper here and there.
        let y = y + 0.16 * (near[2] - 0.5);
        let bell = |w: f64| {
            let t = (y.abs() - track) / w;
            (-t * t).exp()
        };
        let deep = (bell(0.14) * (1.05 + 0.5 * (near[3] - 0.5))).min(1.);
        let body = 0.035 + 0.075 * bell(0.36) + 0.05 * (far[3] - 0.35).max(0.);
        let mut h = 0.008 + ruts * body * (1. - deep);
        // It runs out at the rims, at the ends and before other stones.
        let rim = ((half - y.abs()) / 0.3).min(s / 0.8).min((long - s) / 0.8);
        let rival = (self.all.rival(self.index, q).0 - 0.1) / 0.7;
        let share = smooth(0., 1., rim.min(rival));
        if !self.free(q) {
            h = -0.04;
        }
        h * share - 0.03 * (1. - share)
    }

    /// Tracks of wheels in soft ground: a thin layer with the soil of the
    /// ground itself, highest beside the tracks and below the ground at its rim.
    fn tracks(&self, list: &mut Vec<Extra>) {
        const LONG: f64 = 10.;
        let line = &self.road.line;
        let track = self.style.track();
        let half = self.road.half().min(track + 0.75);
        let long = line.long();
        let up = |s: f64, y: f64, q: P2| self.track(s, y, q, half);
        let count = (long / LONG).ceil().max(1.);
        let pace = long / count;
        for k in 0..count as usize {
            let make = |step: f64, wide: f64| {
                let nx = (pace / step).ceil() as usize;
                let ny = (2. * half / wide).ceil() as usize;
                let mut heap = Heap::default();
                heap.sheet("Ground", [nx, ny], 0.1, |i, j| {
                    let s = (k as f64 + i as f64 / nx as f64) * pace;
                    let y = 2. * half * j as f64 / ny as f64 - half;
                    let q = line.place(s, y);
                    Vec3::new(q[0], q[1], self.height(q) + up(s, y, q))
                });
                heap
            };
            let model = |heap: Heap| heap.solid(&self.palette).unwrap_or_default();
            let ((doc, look), (far, simple)) = (model(make(0.4, 0.09)), model(make(1.2, 0.2)));
            list.push(Extra {
                places: vec![stand([0.; 3], 0., 1.)],
                simple: vec![(16., far, simple)],
                until: Some(90.),
                soil: true,
                ..Extra::new(format!("@way{}:ruts{k}", self.index), doc, look)
            });
        }
    }
}
