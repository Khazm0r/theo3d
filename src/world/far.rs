//! One simple model per building for the distance. A furnished house has more
//! than a hundred batches, from far away it is a single thing. Things in
//! closed rooms are left out and details below a pixel are drawn together.
use super::{Batch, Bounds, Instance, Job, Model, Zone};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;
use theo_geom::Vec3;
use theo_render::{Face, JoinedMesh, Library, Swatches};

/// Metres between the camera and the hull of a building from which on its
/// simple model is drawn.
pub(super) const REACH: f32 = 90.;
/// Corners within this distance fall together, less than a pixel at `REACH`.
const CELL: f64 = 0.06;
/// Metres around the rooms that belong to a building: walls, eaves, steps.
const AROUND: f64 = 3.;
/// Things smaller than this are not drawn at `REACH`, see `small` in world.gd.
const SMALL: f64 = REACH as f64 / 300.;
/// Metres between two rays that look for the visible faces, and the rays that
/// must hit one from some side.
const PIXEL: f64 = 0.06;
const LEAST: u32 = 1;
/// Steps between two sample points for the roof above a room.
const ROOF: usize = 7;

struct Building<'a> {
    rooms: Vec<&'a Zone>,
    middle: Vec3,
    reach: f64,
}
/// The buildings of a scene, which its rooms are named after.
pub(super) struct Buildings<'a>(Vec<Building<'a>>);

fn local(z: &Zone, p: Vec3) -> Vec3 {
    let d = p - z.at;
    let (s, c) = libm::sincos(z.yaw.to_radians());
    Vec3::new(c * d.x + s * d.y, c * d.y - s * d.x, d.z)
}

impl<'a> Buildings<'a> {
    pub fn new(zones: &'a [Zone]) -> Self {
        let mut all = BTreeMap::<&str, Vec<&Zone>>::new();
        // Doors have markers without a size.
        for z in zones.iter().filter(|z| z.size.min_element() > 1.) {
            all.entry(&z.group).or_default().push(z);
        }
        let list = all.into_values().map(|rooms| {
            let middle = rooms.iter().map(|z| z.at).sum::<Vec3>() / rooms.len() as f64;
            let reach = rooms
                .iter()
                .map(|z| (z.at - middle).length() + z.size.length() + AROUND)
                .fold(0., f64::max);
            Building {
                rooms,
                middle,
                reach,
            }
        });
        Self(list.collect())
    }
    /// Number of the building around the middle of a placement.
    pub fn around(&self, p: Vec3) -> Option<usize> {
        let mut best = None;
        for (i, b) in self.0.iter().enumerate() {
            if (p - b.middle).truncate().length() > b.reach {
                continue;
            }
            for z in &b.rooms {
                let q = local(z, p);
                let out = (q.x.abs() - 0.5 * z.size.x)
                    .max(q.y.abs() - 0.5 * z.size.y)
                    .max(0.);
                if out < AROUND
                    && (-6. ..z.size.z + 15.).contains(&q.z)
                    && best.is_none_or(|(d, _)| out < d)
                {
                    best = Some((out, i));
                }
            }
        }
        best.map(|(_, i)| i)
    }
}

#[derive(Clone)]
pub(super) struct Home {
    pub at: Vec3,
    pub yaw: f64,
    pub middle: Vec3,
    pub radius: f64,
    pub model: usize,
    pub rooms: Vec<Room>,
}
/// A closed room, whose contents are missing in the simple model. The game
/// pretends a room behind its windows, see `windows.rs`.
#[derive(Clone)]
pub(super) struct Room {
    /// Middle of the floor, seen from the first room of the building.
    pub at: Vec3,
    pub turn: f64,
    pub size: Vec3,
    /// Linear colours of walls, floor and ceiling.
    pub colors: [[f32; 3]; 3],
}
/// Colours of a room where nothing of it is found.
const PLAIN: [[f32; 3]; 3] = [[0.3, 0.24, 0.17], [0.16, 0.11, 0.07], [0.12, 0.08, 0.05]];

#[derive(Default)]
pub(super) struct Far {
    pub homes: Vec<Home>,
    /// Number in `homes` for every batch.
    pub of: Vec<Option<usize>>,
    pub meshes: Vec<Arc<JoinedMesh>>,
    /// For the next revision of an open scene.
    pub kept: Option<Kept>,
}

/// Whether other pictures or moving water forbid a second model.
fn plain(job: &Job, models: &[Model], i: usize) -> bool {
    use theo_render::FinishPattern::Current;
    let p = &job.prototypes[i];
    models[i].terrain.is_none()
        && !p.id.starts_with('@')
        && !p.look.iter().flat_map(|l| &l.materials).any(|m| {
            m.detail.as_ref().is_some_and(|d| {
                std::mem::discriminant(&d.pattern) == std::mem::discriminant(&Current)
            })
        })
}

type Key = Vec<[i64; 6]>;

/// The faces of a model at this distance and the box around them.
struct Part {
    faces: Vec<Face>,
    ends: [Vec3; 2],
}
type Parts = HashMap<usize, Option<Part>>;

/// Far models of the last revision with the recipes of all things in houses.
/// Other recipes could change their colours or the order of these.
pub(super) struct Kept {
    recipes: Vec<(usize, String)>,
    drawn: HashMap<Key, (Arc<JoinedMesh>, Key)>,
}

impl Far {
    pub fn new(
        job: &Job,
        scene: &super::Built,
        batches: &[Batch],
        zones: &[Zone],
        bounds: Bounds,
        last: Option<&Kept>,
    ) -> Self {
        let (models, library) = (&scene.models, &scene.catalog.library);
        let size = (bounds.max - bounds.min).truncate().length();
        // Nobody gets far enough away.
        if zones.is_empty() || size < 2. * REACH as f64 || job.far <= REACH {
            return Self::default();
        }
        let buildings = Buildings::new(zones);
        let mut palette = Swatches::default();
        // In the order of the models, whatever comes first on the map.
        let used: BTreeSet<_> = (batches.iter())
            .filter(|b| b.home.is_some() && plain(job, models, b.model))
            .map(|b| b.model)
            .collect();
        let recipes = scene.recipes(&used);
        let last = last.filter(|k| recipes.as_ref() == Some(&k.recipes));
        let mut parts = Parts::new();
        for i in used {
            let level = models[i].levels.iter().rfind(|l| l.distance <= REACH);
            let faces = level.and_then(|l| library.mesh(l.mesh).faces(&mut palette));
            let part = faces.map(|faces| {
                let ends = [Vec3::INFINITY, Vec3::NEG_INFINITY];
                let points = faces.iter().flat_map(|f| f.corners).map(super::point);
                let ends = points.fold(ends, |[a, b], p| [a.min(p), b.max(p)]);
                Part { faces, ends }
            });
            parts.insert(i, part);
        }
        let mut of = vec![None; batches.len()];
        let mut things: Vec<Vec<&Instance>> = vec![vec![]; buildings.0.len()];
        for (i, b) in batches.iter().enumerate() {
            let Some(home) = b.home else { continue };
            if matches!(parts.get(&b.model), Some(Some(_))) {
                of[i] = Some(home);
                things[home].extend(b.items.iter());
            }
        }
        let mut homes = vec![];
        let mut numbers = vec![None; things.len()];
        for (i, (b, items)) in buildings.0.iter().zip(&mut things).enumerate() {
            let first = b.rooms[0];
            items.retain(|p| {
                let size = models[p.model].bounds.max - models[p.model].bounds.min;
                size.length() * p.scale as f64 >= SMALL
            });
            // Their chunks depend on where the building stands.
            items.sort_by_cached_key(|p| {
                let (at, turn) = seen(first, super::point(p.at), p.yaw as f64);
                let place = [at.x, at.y, at.z, turn].map(|v| (v * 1000.).round() as i64);
                (p.model, place, p.scale.to_bits())
            });
            let hull = items
                .iter()
                .filter_map(|p| p.bounds(models[p.model].bounds).ok())
                .reduce(Bounds::union);
            let Some(hull) = hull else { continue };
            let middle = (hull.min + hull.max) * 0.5;
            numbers[i] = Some(homes.len());
            homes.push(Home {
                at: first.at,
                yaw: first.yaw,
                middle,
                radius: (hull.max - middle).length(),
                model: i,
                rooms: vec![],
            });
        }
        let palette = &palette;
        // Most houses of a street are equal from outside, whatever stands in
        // their closed rooms. Each kind is drawn once.
        let each = |h: &Home| (&buildings.0[h.model], &things[h.model]);
        let shells = theo_geom::try_parts(
            homes.iter(),
            usize::MAX,
            |h| things[h.model].len(),
            |_, h| {
                let (b, items) = each(h);
                let (faces, rooms) = outer(b, items, &parts, palette);
                Ok::<_, std::convert::Infallible>((shell(b.rooms[0], items, &faces), rooms))
            },
        );
        let Ok(shells) = shells;
        let (shells, rooms): (Vec<_>, Vec<_>) = shells.into_iter().unzip();
        let mut numbers_of = HashMap::<&Key, usize>::new();
        let mut firsts = vec![];
        let kinds: Vec<_> = (shells.iter().enumerate())
            .map(|(i, shell)| {
                *numbers_of.entry(shell).or_insert_with(|| {
                    firsts.push(i);
                    firsts.len() - 1
                })
            })
            .collect();
        let drawn = theo_geom::try_parts(
            firsts.iter(),
            usize::MAX,
            |i| things[homes[**i].model].len(),
            |_, i| {
                let old = last.and_then(|k| k.drawn.get(&shells[*i]));
                Ok::<_, std::convert::Infallible>(old.cloned().unwrap_or_else(|| {
                    let (b, items) = each(&homes[*i]);
                    let (faces, seen) = simple(b, items, &parts, palette);
                    (Arc::new(JoinedMesh::from_faces(palette, &faces)), seen)
                }))
            },
        );
        let Ok(drawn) = drawn;
        // Houses that look the same from outside share a model.
        let mut known = HashMap::<Key, usize>::new();
        let mut meshes = vec![];
        for ((home, kind), rooms) in homes.iter_mut().zip(kinds).zip(rooms) {
            home.rooms = rooms;
            let (mesh, seen) = &drawn[kind];
            let next = meshes.len();
            home.model = *known.entry(seen.clone()).or_insert(next);
            if home.model == next {
                meshes.push(mesh.clone());
            }
        }
        let kept = recipes.map(|recipes| Kept {
            recipes,
            drawn: (firsts.iter().zip(drawn))
                .map(|(i, d)| (shells[*i].clone(), d))
                .collect(),
        });
        Self {
            homes,
            of: of
                .into_iter()
                .map(|h| h.and_then(|h: usize| numbers[h]))
                .collect(),
            meshes,
            kept,
        }
    }
    /// The library of a scene with these models behind its own first ones.
    pub fn join(&mut self, library: &Library, first: usize) -> (Library, usize) {
        let mut all = Library::default();
        for i in 0..first {
            all.share_level(library, i);
        }
        let n = first + self.meshes.len();
        for (i, m) in std::mem::take(&mut self.meshes).into_iter().enumerate() {
            all.share(format!("F{i:03}"), m);
        }
        (all, n)
    }
}

/// A face of the placement with this number, its corners and normals.
type Outer = (usize, Face, [Vec3; 3], [Vec3; 3]);

/// Place and turn of something in a building, seen from its first room. Whole
/// millimetres, or the same house would differ a little from place to place.
fn seen(first: &Zone, at: Vec3, yaw: f64) -> (Vec3, f64) {
    let round = |v: f64| (v * 1000.).round() / 1000.;
    let q = local(first, at);
    let turn = round((yaw - first.yaw).rem_euclid(360.)) % 360.;
    (Vec3::new(round(q.x), round(q.y), round(q.z)), turn)
}

/// What remains of a building without its closed rooms.
fn shell(first: &Zone, items: &[&Instance], all: &[Outer]) -> Key {
    let mut faces = vec![0i64; items.len()];
    for f in all {
        faces[f.0] += 1;
    }
    let mut key: Key = (items.iter().zip(faces))
        .filter(|(_, n)| *n > 0)
        .map(|(p, n)| {
            let (at, turn) = seen(first, super::point(p.at), p.yaw as f64);
            let [x, y, z, turn] = [at.x, at.y, at.z, turn].map(|v| (v * 1000.).round() as i64);
            // Models have far less than a billion faces.
            let model = p.model as i64 * 1_000_000_000 + n;
            [model, x, y, z, turn, i64::from(p.scale.to_bits())]
        })
        .collect();
    key.sort_unstable();
    key
}

/// All faces of a building outside of its closed rooms, seen from the first,
/// and these rooms.
fn outer(
    b: &Building,
    items: &[&Instance],
    parts: &Parts,
    palette: &Swatches,
) -> (Vec<Outer>, Vec<Room>) {
    let first = b.rooms[0];
    // Rooms below a roof hide all that is inside of them.
    let rooms: Vec<_> = b
        .rooms
        .iter()
        .map(|z| {
            let (at, turn) = seen(first, z.at, z.yaw);
            (at, libm::sincos(turn.to_radians()), z.size, turn)
        })
        .collect();
    type Place = (Vec3, (f64, f64), Vec3, f64);
    let inside = |r: &Place, p: Vec3| {
        let (s, c) = r.1;
        let d = p - r.0;
        Vec3::new(c * d.x + s * d.y, c * d.y - s * d.x, d.z)
    };
    let within = |r: &Place, p: Vec3, less: f64| {
        let d = inside(r, p);
        d.x.abs() < 0.5 * r.2.x + 0.03 - less
            && d.y.abs() < 0.5 * r.2.y + 0.03 - less
            && d.z > -0.05 + less
            && d.z < r.2.z + 0.03 - less
    };
    let places: Vec<_> = (items.iter())
        .map(|p| {
            let (at, turn) = seen(first, super::point(p.at), p.yaw as f64);
            (at, libm::sincos(turn.to_radians()), p.scale as f64)
        })
        .collect();
    let turned = |i: usize, v: Vec3| {
        let (s, c) = places[i].1;
        Vec3::new(c * v.x - s * v.y, s * v.x + c * v.y, v.z)
    };
    let put = |i: usize, v: Vec3| places[i].0 + turned(i, v) * places[i].2;
    let corners = |i: usize| {
        let ends = parts[&items[i].model].as_ref().map(|p| p.ends);
        let [a, b] = ends.unwrap_or_default();
        (0..8).map(move |k| {
            let pick = |n: usize, a: f64, b: f64| if k >> n & 1 == 0 { a } else { b };
            Vec3::new(pick(0, a.x, b.x), pick(1, a.y, b.y), pick(2, a.z, b.z))
        })
    };
    let faces = |i: usize| (parts[&items[i].model].iter()).flat_map(|p| &p.faces);
    let closed: Vec<_> = rooms
        .iter()
        .filter(|r| {
            let high = r.2.z - 0.3;
            let mut open = [true; ROOF * ROOF];
            for i in 0..items.len() {
                let top = corners(i).map(|v| put(i, v).z).fold(f64::MIN, f64::max);
                if top - r.0.z < high - 1e-6 {
                    continue;
                }
                for f in faces(i) {
                    let q = f.corners.map(|v| put(i, super::point(v)));
                    if q.iter().any(|p| p.z - r.0.z < high) {
                        continue;
                    }
                    let q = q.map(|p| inside(r, p));
                    for (k, free) in open.iter_mut().enumerate().filter(|(_, o)| **o) {
                        let at =
                            |i: usize, size: f64| ((i as f64 + 0.5) / ROOF as f64 - 0.5) * size;
                        let (x, y) = (at(k % ROOF, r.2.x), at(k / ROOF, r.2.y));
                        let side =
                            |a: Vec3, b: Vec3| (b.x - a.x) * (y - a.y) - (b.y - a.y) * (x - a.x);
                        let n = [side(q[0], q[1]), side(q[1], q[2]), side(q[2], q[0])];
                        *free = !(n.iter().all(|v| *v >= 0.) || n.iter().all(|v| *v <= 0.));
                    }
                }
            }
            open.iter().filter(|o| **o).count() * 10 <= ROOF * ROOF
        })
        .collect();
    let mut all = vec![];
    let mut paints = vec![[[0f64; 4]; 3]; closed.len()];
    for i in 0..items.len() {
        // Most furniture lies in a room as a whole.
        let hidden = |r: &&Place| corners(i).all(|v| within(r, put(i, v), 1e-6));
        if closed.iter().any(hidden) {
            continue;
        }
        for f in faces(i) {
            let q = f.corners.map(|v| put(i, super::point(v)));
            let room = (closed.iter()).position(|r| q.iter().all(|p| within(r, *p, 0.)));
            let Some(k) = room else {
                all.push((i, *f, q, f.normals.map(|v| turned(i, super::point(v)))));
                continue;
            };
            let q = q.map(|p| inside(closed[k], p));
            if let Some((side, area)) = lining(closed[k].2, q) {
                let sum = &mut paints[k][side];
                for (s, c) in sum.iter_mut().zip(palette.color(f.material)) {
                    *s += area * f64::from(c);
                }
                sum[3] += area;
            }
        }
    }
    let rooms = (closed.iter().zip(paints)).map(|(r, paints)| {
        let mut colors = PLAIN;
        for (c, sum) in colors.iter_mut().zip(paints).filter(|(_, s)| s[3] > 0.5) {
            *c = [0, 1, 2].map(|k| ((sum[k] / sum[3] * 1000.).round() / 1000.) as f32);
        }
        Room {
            at: r.0,
            turn: r.3,
            size: r.2,
            colors,
        }
    });
    let rooms = rooms.collect();
    (all, rooms)
}

/// Whether a face in a room of this size belongs to its walls, floor or
/// ceiling (0, 1, 2), and its area.
fn lining(size: Vec3, q: [Vec3; 3]) -> Option<(usize, f64)> {
    let normal = (q[1] - q[0]).cross(q[2] - q[0]);
    let area = normal.length();
    let middle = (q[0] + q[1] + q[2]) / 3.;
    let near = 0.35;
    let side = if normal.z > 0.7 * area {
        (middle.z < near).then_some(1)
    } else if normal.z < -0.7 * area {
        (middle.z > size.z - near).then_some(2)
    } else {
        let [x, y] = [
            (0.5 * size.x - middle.x.abs(), middle.x * normal.x),
            (0.5 * size.y - middle.y.abs(), middle.y * normal.y),
        ];
        let (gap, out) = if x.0 < y.0 { x } else { y };
        (gap < near && out < 0.).then_some(0)
    };
    side.map(|s| (s, 0.5 * area))
}

/// The visible faces of a building on a coarse grid.
fn simple(
    b: &Building,
    items: &[&Instance],
    parts: &Parts,
    palette: &Swatches,
) -> (Vec<Face>, Key) {
    let first = b.rooms[0];
    let (all, _) = outer(b, items, parts, palette);
    // The corners of a cell meet in their middle. Each material on its own, or
    // tiles would sink into the boards below them.
    let cell = |m: usize, p: Vec3| {
        let [x, y, z] = [p.x, p.y, p.z].map(|v| (v / CELL).round() as i32);
        (m, x, y, z)
    };
    let mut cells = HashMap::<_, (Vec3, f64)>::new();
    for (_, f, q, _) in &all {
        for p in q {
            let e = cells
                .entry(cell(f.material, *p))
                .or_insert((Vec3::ZERO, 0.));
            e.0 += *p;
            e.1 += 1.;
        }
    }
    let mut seen = HashSet::new();
    let mut result = vec![];
    for (number, mut f, q, normals) in all {
        let keys = q.map(|p| cell(f.material, p));
        if keys[0] == keys[1] || keys[1] == keys[2] || keys[2] == keys[0] {
            continue;
        }
        // The same three corners in the same turn are the same face.
        let start = (0..3).min_by_key(|i| keys[*i]).unwrap();
        if !seen.insert([0, 1, 2].map(|i| keys[(start + i) % 3])) {
            continue;
        }
        let q = keys.map(|k| cells[&k].0 / cells[&k].1);
        let normal = (q[1] - q[0]).cross(q[2] - q[0]);
        if normal.length() < 1e-6 {
            continue;
        }
        let normal = normal.normalize();
        f.corners = q.map(|p| [p.x as f32, p.y as f32, p.z as f32]);
        f.normals = normals.map(|n| {
            let n = if n.dot(normal) > 0.6 { n } else { normal };
            // Rounded, so that neighbours can share a corner.
            [n.x, n.y, n.z].map(|v| ((v * 64.).round() / 64.) as f32)
        });
        result.push((number, f, q));
    }
    let shown = visible(&result);
    let mut key = Key::new();
    let mut last = None;
    let mut faces = vec![];
    for ((number, f, _), _) in result.into_iter().zip(shown).filter(|(_, s)| *s) {
        faces.push(f);
        if last.replace(number) == Some(number) {
            continue;
        }
        let p = items[number];
        let q = local(first, super::point(p.at)) * 20.;
        let turn = (p.yaw as f64 - first.yaw).rem_euclid(360.).round() as i64 % 360;
        let [x, y, z] = [q.x, q.y, q.z].map(|v| v.round() as i64);
        let scale = (p.scale as f64 * 100.).round() as i64;
        key.push([p.model as i64, x, y, z, turn, scale]);
    }
    key.sort_unstable();
    (faces, key)
}

/// Which faces can be seen from outside: draw all of them from many sides
/// without perspective and count their pixels.
fn visible(faces: &[(usize, Face, [Vec3; 3])]) -> Vec<bool> {
    let mut most = vec![0u32; faces.len()];
    let mut buffer = vec![];
    for (rise, turns) in [(4f64, 12), (30., 12), (60., 6), (90., 1)] {
        for k in 0..turns {
            let (s, c) = libm::sincos((k as f64 + 0.5) * std::f64::consts::TAU / turns as f64);
            let (up, flat) = libm::sincos(rise.to_radians());
            // Towards the eye, to the right and up in the picture.
            let eye = Vec3::new(c * flat, s * flat, up);
            let right = Vec3::new(-s, c, 0.);
            let top = eye.cross(right);
            let flat = |p: Vec3| Vec3::new(p.dot(right), p.dot(top), p.dot(eye)) / PIXEL;
            let all = || faces.iter().map(|f| f.2.map(flat));
            let start = [Vec3::splat(f64::INFINITY), Vec3::splat(f64::NEG_INFINITY)];
            let [lo, hi] = all()
                .flatten()
                .fold(start, |[a, b], p| [a.min(p), b.max(p)]);
            let [w, h] = [hi.x - lo.x, hi.y - lo.y].map(|v| (v.max(0.) as usize + 2).min(2048));
            buffer.clear();
            buffer.resize(w * h, (f64::NEG_INFINITY, usize::MAX));
            for (i, q) in all().enumerate() {
                let q = q.map(|p| p - lo);
                let area = (q[1] - q[0]).truncate().perp_dot((q[2] - q[0]).truncate());
                // Seen from behind or from the side.
                if area <= 1e-9 {
                    continue;
                }
                let span = |v: [f64; 3], end: usize| {
                    let low = v[0].min(v[1]).min(v[2]).ceil().max(0.) as usize;
                    let high = v[0].max(v[1]).max(v[2]).floor().max(-1.) + 1.;
                    low..(high as usize).min(end)
                };
                for y in span(q.map(|p| p.y), h) {
                    for x in span(q.map(|p| p.x), w) {
                        let side = |a: Vec3, b: Vec3| {
                            (b.x - a.x) * (y as f64 - a.y) - (b.y - a.y) * (x as f64 - a.x)
                        };
                        let n = [side(q[1], q[2]), side(q[2], q[0]), side(q[0], q[1])];
                        if n.iter().any(|v| *v < 0.) {
                            continue;
                        }
                        let z = (n[0] * q[0].z + n[1] * q[1].z + n[2] * q[2].z) / area;
                        let old = &mut buffer[y * w + x];
                        if z > old.0 {
                            *old = (z, i);
                        }
                    }
                }
            }
            let mut count = HashMap::<usize, u32>::new();
            for (_, i) in buffer.iter().filter(|b| b.1 != usize::MAX) {
                *count.entry(*i).or_default() += 1;
            }
            for (i, n) in count {
                most[i] = most[i].max(n);
            }
        }
    }
    most.iter().map(|n| *n >= LEAST).collect()
}
