//! One simple model per building for the distance. A furnished house has more
//! than a hundred batches, from far away it is a single thing. Things in
//! closed rooms are left out and details below a pixel are drawn together.
use super::quick::Quick;
use super::{Batch, Bounds, Instance, Job, Model, Zone};
use crate::keep::{Keep, read_large, read_small, write_large, write_small};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::{Arc, OnceLock};
use theo_geom::Vec3;
use theo_render::{Face, JoinedMesh, Library, Swatches};

/// Metres between the camera and the hull of a building from which on its
/// simple model is drawn.
pub(super) const REACH: f32 = 90.;
/// The same for a model with finer corners, which stands in for the parts of a
/// building from here on. Its doors stay things to use.
pub(super) const NEAR: f32 = 35.;
/// Corners within this distance fall together, less than a pixel at `REACH`.
const CELL: f64 = 0.06;
/// The same at `NEAR`.
const FINE: f64 = 0.025;
/// Metres between the corners of a beam that become one in the body that casts
/// the shadow, which shows no bevel.
const BEVEL: f64 = 0.03;
/// Surfaces from which on a thing in the open has a body for its shadow, and
/// triangles up to which that is less work than they are.
const SURFACES: usize = 3;
const HEAVY: usize = 20_000;
/// Metres around the rooms that belong to a building: walls, eaves, steps.
const AROUND: f64 = 3.;
/// Things smaller than this are not drawn at `REACH`, see `small` in world.gd.
const SMALL: f64 = REACH as f64 / 300.;
/// Rays, as far apart as the corners, that must hit a visible face from some
/// side.
const LEAST: u32 = 1;
/// Pixels along the sides of the pictures that count these rays.
const PICTURE: usize = 2048;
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
    /// The building around the middle of a placement: metres to its nearest
    /// room and its number.
    pub fn around(&self, p: Vec3) -> Option<(f64, usize)> {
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
        best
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
    /// Number of the finer model.
    pub near: usize,
    /// Number of the body that casts its shadow.
    pub shade: usize,
    /// Models of which that body lacks a copy: small ones and what stands in
    /// a closed room.
    pub inside: BTreeSet<usize>,
}
/// A closed room, whose contents are missing in the simple model. The game
/// pretends a room behind its windows, see `windows.rs`.
#[derive(Clone)]
pub(super) struct Room {
    /// Middle of the floor, seen from the first room of the building.
    pub at: Vec3,
    pub turn: f64,
    pub size: Vec3,
    /// Walls of a round room, which does not fill the corners of its size.
    pub sides: Option<usize>,
    /// Linear colours of walls, floor and ceiling.
    pub colors: [[f32; 3]; 3],
}
impl Room {
    fn new(first: &Zone, z: &Zone) -> Self {
        let (at, turn) = seen(first, z.at, z.yaw);
        Self {
            at,
            turn,
            size: z.size,
            sides: z.sides,
            colors: PLAIN,
        }
    }
    /// Its form, for many questions.
    pub fn space(&self) -> Space {
        let half = self.size * 0.5;
        let walls = match self.sides {
            Some(n) => (0..n)
                .map(|k| {
                    let (s, c) = libm::sincos(std::f64::consts::TAU * k as f64 / n as f64);
                    let wide = half.x * libm::tan(std::f64::consts::PI / n as f64);
                    ([c, s], half.x, wide)
                })
                .collect(),
            None => vec![
                ([1., 0.], half.x, half.y),
                ([0., 1.], half.y, half.x),
                ([-1., 0.], half.x, half.y),
                ([0., -1.], half.y, half.x),
            ],
        };
        Space {
            at: self.at,
            turn: libm::sincos(self.turn.to_radians()),
            high: self.size.z,
            walls,
        }
    }
}
/// The space of a room between its walls, seen like the room.
pub(super) struct Space {
    at: Vec3,
    turn: (f64, f64),
    high: f64,
    /// Direction of each wall, metres to it from the middle and half its width.
    walls: Vec<([f64; 2], f64, f64)>,
}
impl Space {
    /// A place in the building, seen from the middle of the floor.
    fn local(&self, p: Vec3) -> Vec3 {
        let (s, c) = self.turn;
        let d = p - self.at;
        Vec3::new(c * d.x + s * d.y, c * d.y - s * d.x, d.z)
    }
    /// The other way round.
    fn place(&self, p: Vec3) -> Vec3 {
        let (s, c) = self.turn;
        self.at + Vec3::new(c * p.x - s * p.y, s * p.x + c * p.y, p.z)
    }
    /// Whether such a place lies `more` metres outside at most.
    pub fn holds(&self, p: Vec3, more: f64) -> bool {
        (self.walls.iter()).all(|([x, y], far, _)| p.x * x + p.y * y < far + more)
    }
    /// The same for a place in the building. Beams reach a little into the
    /// walls.
    fn within(&self, p: Vec3, less: f64) -> bool {
        let p = self.local(p);
        p.z > -0.05 + less && p.z < self.high + 0.03 - less && self.holds(p, 0.03 - less)
    }
}
/// Colours of a room where nothing of it is found.
const PLAIN: [[f32; 3]; 3] = [[0.3, 0.24, 0.17], [0.16, 0.11, 0.07], [0.12, 0.08, 0.05]];

#[derive(Default)]
pub(super) struct Far {
    pub homes: Vec<Home>,
    /// Number in `homes` for every batch.
    pub of: Vec<Option<usize>>,
    pub meshes: Vec<Arc<JoinedMesh>>,
    pub nears: Vec<Arc<JoinedMesh>>,
    pub shades: Vec<Arc<JoinedMesh>>,
    /// Models and their levels of things in the open that have a body of one
    /// surface for their shadow, and these.
    pub casts: Vec<(usize, usize)>,
    pub bodies: Vec<Arc<JoinedMesh>>,
    /// The same buildings in one colour per corner, for areas in tiles.
    pub afar: Vec<Arc<JoinedMesh>>,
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
    door: bool,
}
type Parts = HashMap<usize, Option<Part>>;

/// Far models of the last revision with the recipes of all things in houses.
/// Other recipes could change their colours or the order of these.
pub(super) struct Kept {
    recipes: Vec<(usize, u128)>,
    /// Those of them that a far model may show.
    solid: Vec<bool>,
    /// What stays of a building without its closed rooms, and these, by its
    /// rooms and things.
    shells: HashMap<u128, (Key, Vec<Room>)>,
    drawn: HashMap<Key, Drawn>,
    shades: HashMap<Key, Arc<JoinedMesh>>,
    casts: Casts,
}
/// Bodies for the shadow of things in the open by recipe and level, None
/// where a level does better without.
type Casts = HashMap<(u128, usize), Option<Arc<JoinedMesh>>>;
/// The visible faces of a building and the things that they belong to.
#[derive(Clone)]
struct Drawn {
    /// None if they come from another start of the program.
    mesh: Option<Arc<JoinedMesh>>,
    faces: Arc<Vec<Face>>,
    seen: Key,
    /// The finer model, None if it comes from another start of the program.
    near: Option<Arc<JoinedMesh>>,
    /// The form for even greater distances, once tiles have asked for it.
    afar: Option<Arc<JoinedMesh>>,
}
impl Keep for Drawn {
    fn write(&self, out: &mut Vec<u8>) {
        // Neighbours share corners and normals, so each one is there once.
        let mut numbers = HashMap::new();
        let mut table = vec![];
        let mut faces = vec![];
        for f in &*self.faces {
            for p in f.corners.iter().chain(&f.normals) {
                let n = numbers.entry(p.map(f32::to_bits)).or_insert_with(|| {
                    table.push(*p);
                    table.len() as u32 - 1
                });
                write_small(*n, &mut faces);
            }
            write_small(f.material as u32, &mut faces);
            f.body.write(&mut faces);
        }
        table.write(out);
        self.faces.len().write(out);
        out.append(&mut faces);
        self.seen.write(out);
    }
    fn read(from: &mut &[u8]) -> Option<Self> {
        let table = Vec::<[f32; 3]>::read(from)?;
        let mut faces = vec![];
        for _ in 0..usize::read(from)? {
            let mut three = || -> Option<[[f32; 3]; 3]> {
                let mut one = || table.get(read_small(from)? as usize).copied();
                Some([one()?, one()?, one()?])
            };
            let (corners, normals) = (three()?, three()?);
            let material = read_small(from)?;
            let body = Keep::read(from)?;
            faces.push(Face {
                material: material as usize,
                corners,
                normals,
                body,
            });
        }
        Some(Self {
            mesh: None,
            faces: Arc::new(faces),
            seen: Keep::read(from)?,
            near: None,
            afar: None,
        })
    }
}
impl Keep for Room {
    fn write(&self, out: &mut Vec<u8>) {
        (self.at, self.turn).write(out);
        (self.size, self.colors).write(out);
        (self.sides.unwrap_or(0) as u32).write(out);
    }
    fn read(from: &mut &[u8]) -> Option<Self> {
        let (at, turn) = Keep::read(from)?;
        let (size, colors) = Keep::read(from)?;
        let sides = u32::read(from)? as usize;
        Some(Self {
            at,
            turn,
            size,
            sides: (sides > 0).then_some(sides),
            colors,
        })
    }
}
impl Keep for Kept {
    fn write(&self, out: &mut Vec<u8>) {
        self.recipes.write(out);
        self.solid.write(out);
        self.shells.write(out);
        write_large(&self.drawn, out);
    }
    fn read(from: &mut &[u8]) -> Option<Self> {
        Some(Self {
            recipes: Keep::read(from)?,
            solid: Keep::read(from)?,
            shells: Keep::read(from)?,
            drawn: read_large(from)?,
            shades: HashMap::new(),
            casts: Casts::new(),
        })
    }
}

impl Far {
    /// Whether anybody gets far enough away.
    pub fn wanted(job: &Job, size: Vec3) -> bool {
        size.truncate().length() >= 2. * REACH as f64 && job.far > REACH
    }
    pub fn new(
        job: &Job,
        scene: &super::Built,
        batches: &[Batch],
        zones: &[Zone],
        bounds: Bounds,
        tiled: bool,
        last: Option<&Kept>,
    ) -> Self {
        let (models, library) = (&scene.models, &scene.catalog.library);
        if zones.is_empty() || !Self::wanted(job, bounds.max - bounds.min) {
            return Self::default();
        }
        let buildings = Buildings::new(zones);
        // In the order of the models, whatever comes first on the map.
        let used: BTreeSet<_> = (batches.iter())
            .filter(|b| b.home.is_some())
            .map(|b| b.model)
            .collect();
        let recipes = scene.recipes(&used);
        let past = last.map(|k| &k.casts);
        let last = last.filter(|k| recipes.as_ref() == Some(&k.recipes));
        // Nothing of them is needed while no building changes.
        let loaded = OnceLock::new();
        let load = || {
            loaded.get_or_init(|| {
                let mut palette = Swatches::default();
                let mut parts = Parts::new();
                let mut solid = vec![];
                for &i in &used {
                    let level = models[i].levels.iter().rfind(|l| l.distance <= REACH);
                    let mesh = level.map(|l| library.mesh(l.mesh));
                    let faces = mesh
                        .filter(|_| plain(job, models, i))
                        .and_then(|m| m.faces(&mut palette));
                    solid.push(faces.is_some());
                    // The form of the others tells where the walls are.
                    let faces = faces.or_else(|| mesh.map(|m| m.form()));
                    let part = faces.map(|faces| {
                        let ends = [Vec3::INFINITY, Vec3::NEG_INFINITY];
                        let points = faces.iter().flat_map(|f| f.corners).map(super::point);
                        let ends = points.fold(ends, |[a, b], p| [a.min(p), b.max(p)]);
                        let door = super::usable::door(job, i);
                        Part { faces, ends, door }
                    });
                    parts.insert(i, part);
                }
                (palette, parts, solid)
            })
        };
        let solid: Vec<_> = match last {
            Some(k) => k.solid.clone(),
            None => load().2.clone(),
        };
        let shown: HashSet<_> = (used.iter().zip(&solid))
            .filter(|(_, s)| **s)
            .map(|(i, _)| *i)
            .collect();
        let mut of = vec![None; batches.len()];
        let mut things: Vec<Vec<&Instance>> = vec![vec![]; buildings.0.len()];
        let mut fixed = things.clone();
        for (i, b) in batches.iter().enumerate() {
            let Some(home) = b.home else { continue };
            if shown.contains(&b.model) {
                of[i] = Some(home);
                things[home].extend(b.items.iter());
            } else {
                fixed[home].extend(b.items.iter());
            }
        }
        let mut homes = vec![];
        let mut numbers = vec![None; things.len()];
        for (i, (b, items)) in buildings.0.iter().zip(&mut things).enumerate() {
            let first = b.rooms[0];
            let mut inside = BTreeSet::new();
            items.retain(|p| {
                let size = models[p.model].bounds.max - models[p.model].bounds.min;
                let large = size.length() * p.scale as f64 >= SMALL;
                if !large {
                    inside.insert(p.model);
                }
                large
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
                near: 0,
                shade: 0,
                inside,
            });
        }
        // Most houses of a street are equal from outside, whatever stands in
        // their closed rooms. Each kind is drawn once.
        let each = |h: &Home| (&buildings.0[h.model], &things[h.model]);
        let shells = theo_geom::try_parts(
            homes.iter(),
            usize::MAX,
            |h| things[h.model].len(),
            |_, h| {
                let (b, items) = each(h);
                let fixed = &fixed[h.model];
                let print = print(b, &[&items[..], fixed].concat());
                let old = last.and_then(|k| k.shells.get(&print)).cloned();
                let shell = old.unwrap_or_else(|| {
                    let (palette, parts, _) = load();
                    let first = b.rooms[0];
                    let mut rooms = closed(b, items, fixed, parts);
                    let (faces, colors) = outer(first, items, &rooms, parts, palette);
                    for (room, colors) in rooms.iter_mut().zip(colors) {
                        room.colors = colors;
                    }
                    (shell(first, items, &faces), rooms)
                });
                Ok::<_, std::convert::Infallible>((print, shell))
            },
        );
        let Ok(shells) = shells;
        let (prints, shells): (Vec<_>, Vec<_>) = shells.into_iter().unzip();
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
        // Things that move or carry a light cast a shadow of their own.
        let own: HashSet<_> = super::lamps::bearers(job, models)
            .chain((0..models.len()).filter(|i| super::usable::moving(job, *i)))
            .collect();
        // All forms of every new one, and each from all sides.
        let mut wanted = vec![];
        for (n, i) in firsts.iter().enumerate() {
            let old = last.and_then(|k| k.drawn.get(&shells[*i]));
            if old.is_none() {
                wanted.push((n, Form::Far));
            }
            if old.is_none_or(|d| d.near.is_none()) {
                wanted.push((n, Form::Near));
            }
            if tiled && old.is_none_or(|d| d.afar.is_none()) {
                wanted.push((n, Form::Afar));
            }
        }
        let of_kind = |n: usize| each(&homes[firsts[n]]);
        let simple = theo_geom::try_parts(
            wanted.iter(),
            usize::MAX,
            |w| of_kind(w.0).1.len(),
            |_, &(n, form)| {
                let (b, items) = of_kind(n);
                let (palette, parts, _) = load();
                let some = |keep: &dyn Fn(&Instance) -> bool| -> Vec<_> {
                    items.iter().filter(|p| keep(p)).copied().collect()
                };
                let (items, size) = match form {
                    Form::Far => (items.clone(), CELL),
                    Form::Near => (some(&|p| !super::usable::moving(job, p.model)), FINE),
                    Form::Afar => (
                        some(&|p| super::afar::seen(models, p.model, p.scale)),
                        super::afar::CELL,
                    ),
                };
                Ok::<_, std::convert::Infallible>(Simple::new(
                    b,
                    items,
                    &rooms[firsts[n]],
                    parts,
                    palette,
                    size,
                ))
            },
        );
        let Ok(simple) = simple;
        let sides: Vec<_> = (0..simple.len())
            .flat_map(|i| (0..SIDES).map(move |k| (i, k)))
            .collect();
        let shown = theo_geom::try_parts(
            sides.iter(),
            usize::MAX,
            |(i, _)| simple[*i].faces.len(),
            |_, &(i, k)| Ok::<_, std::convert::Infallible>(simple[i].visible(k)),
        );
        let Ok(shown) = shown;
        let done = theo_geom::try_parts(
            simple.into_iter().zip(shown.chunks(SIDES)),
            usize::MAX,
            |(s, _)| s.faces.len(),
            |i, (s, shown)| {
                let (faces, seen) = s.finish(shown);
                let palette = &load().0;
                let mesh = if wanted[i].1 == Form::Afar {
                    JoinedMesh::painted(palette, &faces)
                } else {
                    JoinedMesh::from_faces(palette, &faces)
                };
                Ok::<_, std::convert::Infallible>((faces, seen, Arc::new(mesh)))
            },
        );
        let Ok(done) = done;
        let mut drawn: Vec<_> = (firsts.iter())
            .map(|i| {
                let old = last.and_then(|k| k.drawn.get(&shells[*i])).cloned();
                old.unwrap_or_else(|| Drawn {
                    mesh: None,
                    faces: Arc::default(),
                    seen: Key::new(),
                    near: None,
                    afar: None,
                })
            })
            .collect();
        for ((n, form), (faces, seen, mesh)) in wanted.into_iter().zip(done) {
            let one = &mut drawn[n];
            match form {
                Form::Far => (one.faces, one.seen, one.mesh) = (Arc::new(faces), seen, Some(mesh)),
                Form::Near => one.near = Some(mesh),
                Form::Afar => one.afar = Some(mesh),
            }
        }
        for d in drawn.iter_mut().filter(|d| d.mesh.is_none()) {
            d.mesh = Some(JoinedMesh::from_faces(&load().0, &d.faces).into());
        }
        // Houses that look the same from outside share a model.
        let mut known = HashMap::<Key, usize>::new();
        let mut meshes = vec![];
        let mut afar = vec![];
        let mut nears = vec![];
        let mut fine = HashMap::<Key, usize>::new();
        let mut bodies = vec![];
        for ((home, kind), rooms) in homes.iter_mut().zip(kinds).zip(&rooms) {
            let (b, items) = each(home);
            let (body, inside) = body(b.rooms[0], items, models, rooms, &own);
            bodies.push(body);
            home.inside.extend(inside);
            // The finer model has no doors, which often are the only difference.
            let mut rest = shells[firsts[kind]].clone();
            rest.retain(|e| !super::usable::moving(job, (e[0] / FACES) as usize));
            home.near = *fine.entry(rest).or_insert_with(|| {
                nears.extend(drawn[kind].near.clone());
                nears.len() - 1
            });
            home.rooms = rooms.clone();
            let Drawn { mesh, seen, .. } = &drawn[kind];
            let next = meshes.len();
            home.model = *known.entry(seen.clone()).or_insert(next);
            if home.model == next {
                meshes.extend(mesh.clone());
                afar.extend(drawn[kind].afar.clone());
            }
        }
        // Kinds of bodies, in the order of the buildings.
        let mut numbers_of = HashMap::<&Key, usize>::new();
        let mut firsts_of = vec![];
        for (i, (home, body)) in homes.iter_mut().zip(&bodies).enumerate() {
            home.shade = *numbers_of.entry(body).or_insert_with(|| {
                firsts_of.push(i);
                firsts_of.len() - 1
            });
        }
        let made = theo_geom::try_parts(
            firsts_of.iter(),
            usize::MAX,
            |i| bodies[**i].len(),
            |_, &i| {
                let old = last.and_then(|k| k.shades.get(&bodies[i])).cloned();
                Ok::<_, std::convert::Infallible>(old.unwrap_or_else(|| {
                    let (palette, parts, _) = load();
                    Arc::new(cast(&bodies[i], parts, palette))
                }))
            },
        );
        let Ok(shades) = made;
        let (casts, open_bodies, seen) = if homes.is_empty() {
            Default::default()
        } else {
            open(job, scene, batches, past)
        };
        let kept = recipes.map(|recipes| Kept {
            casts: seen,
            shades: (firsts_of.iter().zip(&shades))
                .map(|(i, m)| (bodies[*i].clone(), m.clone()))
                .collect(),
            recipes,
            solid,
            drawn: (firsts.iter().zip(drawn))
                .map(|(i, d)| (shells[*i].clone(), d))
                .collect(),
            shells: prints
                .into_iter()
                .zip(shells.into_iter().zip(rooms))
                .collect(),
        });
        Self {
            homes,
            of: of
                .into_iter()
                .map(|h| h.and_then(|h: usize| numbers[h]))
                .collect(),
            meshes,
            nears,
            shades,
            casts,
            bodies: open_bodies,
            afar,
            kept,
        }
    }
    /// The library of a scene with these models behind its own first ones.
    pub fn join(&mut self, library: &Library, first: usize) -> (Library, usize) {
        let mut all = Library::default();
        for i in 0..first {
            all.share_level(library, i, None);
        }
        let mut n = first;
        for (letter, list) in [
            ('F', &mut self.meshes),
            ('N', &mut self.nears),
            ('S', &mut self.shades),
        ] {
            n += list.len();
            for (i, m) in std::mem::take(list).into_iter().enumerate() {
                all.share(format!("{letter}{i:03}"), m);
            }
        }
        for ((i, k), m) in self.casts.iter().zip(std::mem::take(&mut self.bodies)) {
            n += 1;
            all.share(format!("D{i:03}L{k}"), m);
        }
        (all, n)
    }
}

/// Bodies of one surface for the shadows of things with many, which are drawn
/// again for each part of the shadow of the sun.
fn open(
    job: &Job,
    scene: &super::Built,
    batches: &[Batch],
    known: Option<&Casts>,
) -> (Vec<(usize, usize)>, Vec<Arc<JoinedMesh>>, Casts) {
    let models = &scene.models;
    // `Lights` puts these on a layer of their own.
    let lamps: HashSet<_> = super::lamps::bearers(job, models).collect();
    let used: BTreeSet<_> = (batches.iter())
        .filter(|b| b.home.is_none() && plain(job, models, b.model) && !lamps.contains(&b.model))
        .map(|b| b.model)
        .collect();
    let recipes: HashMap<_, _> = scene.recipes(&used).into_iter().flatten().collect();
    let list: Vec<_> = (used.iter())
        .flat_map(|&i| (0..models[i].levels.len()).map(move |k| (i, k)))
        .collect();
    let made = theo_geom::try_parts(
        list.iter(),
        usize::MAX,
        |(i, k)| models[*i].levels[*k].triangles,
        |_, &(i, k)| {
            let old = recipes.get(&i).and_then(|r| known?.get(&(*r, k)));
            Ok::<_, std::convert::Infallible>(old.cloned().unwrap_or_else(|| {
                let mut palette = Swatches::default();
                let mesh = scene.catalog.library.mesh(models[i].levels[k].mesh);
                let faces = mesh.faces(&mut palette)?;
                let looks: HashSet<_> = faces.iter().map(|f| f.material).collect();
                let still = !looks.iter().any(|m| palette.moves(*m));
                (looks.len() >= SURFACES && faces.len() <= HEAVY && still).then(|| {
                    let dark = faces.iter().filter(|f| !palette.clear(f.material));
                    Arc::new(JoinedMesh::shade(dark.map(|f| f.corners)))
                })
            }))
        },
    );
    let Ok(made) = made;
    let seen = (list.iter().zip(&made))
        .filter_map(|((i, k), m)| Some(((*recipes.get(i)?, *k), m.clone())))
        .collect();
    let (casts, bodies) = (list.into_iter().zip(made))
        .filter_map(|(at, m)| Some((at, m?)))
        .unzip();
    (casts, bodies, seen)
}

/// Which simple model of a building.
#[derive(Clone, Copy, PartialEq)]
enum Form {
    Far,
    Near,
    Afar,
}

/// Place of a thing in whole millimetres, its turn in thousandths of a degree.
fn place(first: &Zone, p: &Instance) -> [i64; 6] {
    let (at, turn) = seen(first, super::point(p.at), p.yaw as f64);
    let [x, y, z, turn] = [at.x, at.y, at.z, turn].map(|v| (v * 1000.).round() as i64);
    let scale = i64::from(p.scale.to_bits());
    [p.model as i64, x, y, z, turn, scale]
}

/// Everything of a building that casts a shadow as a part of it, and the
/// models of which a copy does not: things in a closed `room` are hidden from
/// the sun, and nobody sees the shadow of a small thing from afar.
fn body(
    first: &Zone,
    items: &[&Instance],
    models: &[Model],
    rooms: &[Room],
    own: &HashSet<usize>,
) -> (Key, BTreeSet<usize>) {
    let spaces: Vec<_> = rooms.iter().map(Room::space).collect();
    let mut inside = BTreeSet::new();
    let mut key = Key::new();
    for p in items.iter().filter(|p| !own.contains(&p.model)) {
        let ends = models[p.model].bounds;
        let (at, turn) = seen(first, super::point(p.at), p.yaw as f64);
        let (s, c) = libm::sincos(turn.to_radians());
        let hidden = spaces.iter().any(|r| {
            (0..8).all(|k| {
                let pick = |n: usize, a: f64, b: f64| if k >> n & 1 == 0 { a } else { b };
                let v = Vec3::new(
                    pick(0, ends.min.x, ends.max.x),
                    pick(1, ends.min.y, ends.max.y),
                    pick(2, ends.min.z, ends.max.z),
                ) * p.scale as f64;
                let p = at + Vec3::new(c * v.x - s * v.y, s * v.x + c * v.y, v.z);
                r.within(p, 0.)
            })
        });
        if hidden {
            inside.insert(p.model);
        } else {
            key.push(place(first, p));
        }
    }
    key.sort_unstable();
    (key, inside)
}

/// The faces of a model that stop the light, without the bevels. Corners of
/// different pieces stay where they are, or light would find a gap.
fn blunt(part: &Part, palette: &Swatches) -> Vec<[Vec3; 3]> {
    type Cell = [i32; 3];
    let mut kept = HashMap::<(usize, u32, Cell), Vec<Vec3>>::new();
    let mut known = HashSet::new();
    let mut all = vec![];
    for f in part.faces.iter().filter(|f| !palette.clear(f.material)) {
        let corners = f.corners.map(|v| {
            let v = super::point(v);
            let [x, y, z] = [v.x, v.y, v.z].map(|v| (v / BEVEL).floor() as i32);
            let key = |a, b, c| (f.material, f.body.to_bits(), [x + a, y + b, z + c]);
            let near = (0..27).find_map(|k| {
                let list = kept.get(&key(k % 3 - 1, k / 3 % 3 - 1, k / 9 - 1))?;
                list.iter().find(|p| (**p - v).length() < BEVEL).copied()
            });
            near.unwrap_or_else(|| {
                kept.entry(key(0, 0, 0)).or_default().push(v);
                v
            })
        });
        // Both sides stop the light, so one of two equal faces is enough.
        let mut same = corners.map(|p| [p.x, p.y, p.z].map(|v| (v + 0.).to_bits()));
        same.sort_unstable();
        if same[0] != same[1] && same[1] != same[2] && known.insert(same) {
            all.push(corners);
        }
    }
    all
}

/// All these things as one body.
fn cast(things: &Key, parts: &Parts, palette: &Swatches) -> JoinedMesh {
    let mut blunts = HashMap::new();
    let mut all = vec![];
    for [model, x, y, z, turn, scale] in things {
        let at = Vec3::new(*x as f64, *y as f64, *z as f64) / 1000.;
        let (s, c) = libm::sincos((*turn as f64 / 1000.).to_radians());
        let size = f64::from(f32::from_bits(*scale as u32));
        let model = *model as usize;
        let Some(part) = &parts[&model] else {
            continue;
        };
        let faces = (blunts.entry(model)).or_insert_with(|| blunt(part, palette));
        for f in faces {
            all.push(f.map(|v| {
                let v = v * size;
                let p = at + Vec3::new(c * v.x - s * v.y, s * v.x + c * v.y, v.z);
                // Neighbours meet in the same corner.
                [p.x, p.y, p.z].map(|v| ((v * 1000.).round() / 1000.) as f32)
            }));
        }
    }
    JoinedMesh::shade(all)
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

/// Everything that `outer` reads: rooms and things, seen from the first room.
fn print(b: &Building, items: &[&Instance]) -> u128 {
    let first = b.rooms[0];
    let mut print = theo_geom::Print::default();
    let mut add = |at, yaw: f64| {
        let (at, turn) = seen(first, at, yaw);
        print.numbers(&[at.x, at.y, at.z, turn]);
    };
    b.rooms.iter().for_each(|z| add(z.at, z.yaw));
    for p in items {
        add(super::point(p.at), p.yaw as f64);
    }
    for z in &b.rooms {
        // All of it, whatever a room will have besides its size.
        let same = Zone {
            group: String::new(),
            name: String::new(),
            at: Vec3::ZERO,
            yaw: 0.,
            line: 0,
            ..(*z).clone()
        };
        print.text(&format!("{same:?}"));
    }
    for p in items {
        print.word(p.model as u64);
        print.word(u64::from(p.scale.to_bits()));
    }
    print.word(b.rooms.len() as u64);
    print.finish()
}

/// More than any model has.
const FACES: i64 = 1_000_000_000;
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
            let model = p.model as i64 * FACES + n;
            [model, x, y, z, turn, i64::from(p.scale.to_bits())]
        })
        .collect();
    key.sort_unstable();
    key
}

/// A thing where it stands in a building.
struct Stand<'a> {
    at: Vec3,
    turn: (f64, f64),
    scale: f64,
    part: Option<&'a Part>,
}
impl<'a> Stand<'a> {
    fn new(first: &Zone, p: &Instance, parts: &'a Parts) -> Self {
        let (at, turn) = seen(first, super::point(p.at), p.yaw as f64);
        Self {
            at,
            turn: libm::sincos(turn.to_radians()),
            scale: p.scale as f64,
            part: parts[&p.model].as_ref(),
        }
    }
    fn turned(&self, v: Vec3) -> Vec3 {
        let (s, c) = self.turn;
        Vec3::new(c * v.x - s * v.y, s * v.x + c * v.y, v.z)
    }
    fn put(&self, v: Vec3) -> Vec3 {
        self.at + self.turned(v) * self.scale
    }
    fn corners(&self) -> impl Iterator<Item = Vec3> + '_ {
        let [a, b] = self.part.map(|p| p.ends).unwrap_or_default();
        (0..8).map(move |k| {
            let pick = |n: usize, a: f64, b: f64| if k >> n & 1 == 0 { a } else { b };
            self.put(Vec3::new(
                pick(0, a.x, b.x),
                pick(1, a.y, b.y),
                pick(2, a.z, b.z),
            ))
        })
    }
    fn faces(&self) -> impl Iterator<Item = &'a Face> {
        self.part.into_iter().flat_map(|p| &p.faces)
    }
    /// Whether it is a door that leads out of these rooms. It hangs a little
    /// further in than the wall and is seen from outside all the same.
    fn shuts(&self, rooms: &[Space]) -> bool {
        let Some(part) = self.part.filter(|p| p.door) else {
            return false;
        };
        let middle = self.put((part.ends[0] + part.ends[1]) * 0.5);
        rooms.iter().any(|room| {
            room.walls.iter().any(|([x, y], far, _)| {
                let out = |p: Vec3| p.x * x + p.y * y - far;
                let mut corners = self.corners().map(|p| out(room.local(p)));
                let beyond = room.local(middle) + Vec3::new(*x, *y, 0.) * BEYOND;
                corners.all(|v| v > -LEAF)
                    && !rooms.iter().any(|r| r.within(room.place(beyond), 0.))
            })
        })
    }
    /// Most furniture lies in a room as a whole.
    fn hidden(&self, room: &Space) -> bool {
        self.corners().all(|p| room.within(p, 1e-6))
    }
}

/// The rooms of a building below a roof, which hide all that is inside of
/// them. `fixed` are the parts that a simple model cannot show.
fn closed(b: &Building, items: &[&Instance], fixed: &[&Instance], parts: &Parts) -> Vec<Room> {
    let first = b.rooms[0];
    let stands = |list: &[&Instance]| -> Vec<_> {
        (list.iter().map(|p| Stand::new(first, p, parts))).collect()
    };
    let (items, fixed) = (stands(items), stands(fixed));
    let below = |space: &Space, room: &Room| {
        let high = room.size.z - 0.3;
        let at = |i: usize, size: f64| ((i as f64 + 0.5) / ROOF as f64 - 0.5) * size;
        let points = (0..ROOF * ROOF)
            .map(|k| Vec3::new(at(k % ROOF, room.size.x), at(k / ROOF, room.size.y), 0.));
        let mut open: Vec<_> = points.filter(|p| space.holds(*p, 0.)).collect();
        let count = open.len();
        for thing in &items {
            let top = thing.corners().map(|p| p.z).fold(f64::MIN, f64::max);
            if top - room.at.z < high - 1e-6 {
                continue;
            }
            for f in thing.faces() {
                let q = f.corners.map(|v| thing.put(super::point(v)));
                if q.iter().any(|p| p.z - room.at.z < high) {
                    continue;
                }
                let q = q.map(|p| space.local(p));
                open.retain(|p| {
                    let side =
                        |a: Vec3, b: Vec3| (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
                    let n = [side(q[0], q[1]), side(q[1], q[2]), side(q[2], q[0])];
                    !(n.iter().all(|v| *v >= 0.) || n.iter().all(|v| *v <= 0.))
                });
            }
        }
        open.len() * 10 <= count
    };
    // A pretended room would cover the walls that it does not fit into.
    let fitting = |z: &&Zone| {
        let mut room = Room::new(first, z);
        let space = room.space();
        if !below(&space, &room) {
            return None;
        }
        let mut fit = Fit::new(&space);
        for thing in items.iter().chain(&fixed) {
            if thing.hidden(&space) || !fit.near(thing.corners().map(|p| space.local(p))) {
                continue;
            }
            // A chimney in a room is no wall of it.
            let wall = !thing.corners().all(|p| space.holds(space.local(p), 0.03));
            for f in thing.faces() {
                fit.add(
                    f.corners.map(|v| space.local(thing.put(super::point(v)))),
                    wall,
                );
            }
        }
        room.size.z = fit.high()?;
        Some(room)
    };
    b.rooms.iter().filter_map(fitting).collect()
}

/// All faces of a building outside of its closed rooms, seen from the first,
/// and the colours of these rooms.
fn outer(
    first: &Zone,
    items: &[&Instance],
    rooms: &[Room],
    parts: &Parts,
    palette: &Swatches,
) -> (Vec<Outer>, Vec<[[f32; 3]; 3]>) {
    let spaces: Vec<_> = rooms.iter().map(Room::space).collect();
    let mut all = vec![];
    let mut paints = vec![[[0f64; 4]; 3]; rooms.len()];
    for (i, p) in items.iter().enumerate() {
        let thing = Stand::new(first, p, parts);
        let hidden = spaces.iter().any(|s| thing.hidden(s));
        let shut = thing.shuts(&spaces);
        if hidden && !shut {
            continue;
        }
        for f in thing.faces() {
            let q = f.corners.map(|v| thing.put(super::point(v)));
            let room = (spaces.iter()).position(|s| q.iter().all(|p| s.within(*p, 0.)));
            if shut || room.is_none() {
                all.push((i, *f, q, f.normals.map(|v| thing.turned(super::point(v)))));
            }
            let Some(k) = room.filter(|_| !hidden) else {
                continue;
            };
            if let Some((side, area)) = lining(rooms[k].size, q.map(|p| spaces[k].local(p))) {
                let sum = &mut paints[k][side];
                for (s, c) in sum.iter_mut().zip(palette.color(f.material)) {
                    *s += area * f64::from(c);
                }
                sum[3] += area;
            }
        }
    }
    let colors = paints.into_iter().map(|paints| {
        let mut colors = PLAIN;
        for (c, sum) in colors.iter_mut().zip(paints).filter(|(_, s)| s[3] > 0.5) {
            *c = [0, 1, 2].map(|k| ((sum[k] / sum[3] * 1000.).round() / 1000.) as f32);
        }
        colors
    });
    (all, colors.collect())
}

/// Metres between the points where a pretended room must have a wall before it.
const GRAIN: f64 = 0.15;
/// Metres across the walls of a room to look for their faces.
const THICK: f64 = 1.5;

/// Points of a beam in a window that count for nothing.
const SPARE: usize = 4;
/// Metres that a pretended room needs at least to look like one.
const LOW: f64 = 1.8;
/// Metres behind the inner side of a wall up to which a closed door reaches.
const LEAF: f64 = 0.35;
/// Metres from such a door to a place in the next room, if there is one.
const BEYOND: f64 = 1.2;

/// How the sides of a pretended room lie behind the walls of a building.
struct Fit<'a> {
    space: &'a Space,
    /// Rows of points on each side: something hides it from outside, it covers
    /// a face that looks out.
    sides: Vec<(usize, Vec<[bool; 2]>)>,
    rows: usize,
}
impl<'a> Fit<'a> {
    fn new(space: &'a Space) -> Self {
        let rows = (space.high / GRAIN).ceil() as usize;
        let sides = space.walls.iter().map(|(_, _, wide)| {
            let n = (2. * wide / GRAIN).ceil() as usize;
            (n, vec![[false; 2]; n * rows])
        });
        Self {
            space,
            sides: sides.collect(),
            rows,
        }
    }
    /// Whether a box with these corners is near enough to matter.
    fn near(&self, corners: impl Iterator<Item = Vec3>) -> bool {
        let start = [Vec3::INFINITY, Vec3::NEG_INFINITY];
        let [lo, hi] = corners.fold(start, |[a, b], p| [a.min(p), b.max(p)]);
        lo.z < self.space.high
            && hi.z > 0.
            && self.space.walls.iter().any(|([x, y], far, wide)| {
                let ends = |a: f64, b: f64| {
                    let (x, y) = ([lo.x * a, hi.x * a], [lo.y * b, hi.y * b]);
                    [
                        x[0].min(x[1]) + y[0].min(y[1]),
                        x[0].max(x[1]) + y[0].max(y[1]),
                    ]
                };
                let (out, along) = (ends(*x, *y), ends(-y, *x));
                out[0] < far + THICK && out[1] > far - THICK && along[0] < *wide && along[1] > -wide
            })
    }
    fn add(&mut self, face: [Vec3; 3], wall: bool) {
        let normal = (face[1] - face[0])
            .cross(face[2] - face[0])
            .normalize_or_zero();
        let ends = |v: [f64; 3]| (v[0].min(v[1]).min(v[2]), v[0].max(v[1]).max(v[2]));
        let (low, high) = ends(face.map(|p| p.z));
        if low > self.space.high || high < 0. {
            return;
        }
        for (([x, y], far, wide), (n, points)) in self.space.walls.iter().zip(&mut self.sides) {
            // Along the wall, up and out of it.
            let q = face.map(|p| Vec3::new(p.y * x - p.x * y, p.z, p.x * x + p.y * y - far));
            let (inner, outer) = ends(q.map(|p| p.z));
            let (left, right) = ends(q.map(|p| p.x));
            if inner > THICK || outer < -THICK || left > *wide || right < -wide {
                continue;
            }
            let area = (q[1] - q[0]).truncate().perp_dot((q[2] - q[0]).truncate());
            if area.abs() < 1e-9 {
                continue;
            }
            let span = |low: f64, high: f64, step: f64, end: usize| {
                let first = (low / step - 0.5).ceil().max(0.) as usize;
                first..((high / step + 0.5).floor().max(0.) as usize).min(end)
            };
            let (across, up) = (2. * wide / *n as f64, self.space.high / self.rows as f64);
            for row in span(low, high, up, self.rows) {
                for k in span(left + wide, right + wide, across, *n) {
                    let p = Vec3::new(
                        (k as f64 + 0.5) * across - wide,
                        (row as f64 + 0.5) * up,
                        0.,
                    );
                    let side =
                        |a: Vec3, b: Vec3| (b - a).truncate().perp_dot((p - a).truncate()) / area;
                    let share = [side(q[1], q[2]), side(q[2], q[0]), side(q[0], q[1])];
                    if share.iter().any(|v| *v < 0.) {
                        continue;
                    }
                    let out = share.iter().zip(q).map(|(s, p)| s * p.z).sum::<f64>();
                    let point = &mut points[row * *n + k];
                    if (-0.05..THICK).contains(&out) {
                        point[0] = true;
                    } else if wall && out < 0. && out > -THICK && normal.x * x + normal.y * y > 0.2
                    {
                        point[1] = true;
                    }
                }
            }
        }
    }
    /// Metres up to which the room covers no wall. Vaults and roofs lean into
    /// its upper corners. None if too little is left of it.
    fn high(&self) -> Option<f64> {
        let mut covered = 0;
        let mut free = 0;
        for row in 0..self.rows {
            let points = |(n, all): &(usize, Vec<[bool; 2]>)| {
                let points = all[row * n..][..*n].iter();
                points.filter(|[behind, before]| *before && !behind).count()
            };
            covered += self.sides.iter().map(points).sum::<usize>();
            if covered > SPARE {
                break;
            }
            free = row + 1;
        }
        let high = self.space.high * free as f64 / self.rows as f64;
        (high >= LOW && high >= 0.6 * self.space.high).then_some(high)
    }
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

/// Groups of views that are drawn at the same time.
const SIDES: usize = 8;

/// The faces of a building on a coarse grid of `size` metres.
struct Simple<'a> {
    first: &'a Zone,
    items: Vec<&'a Instance>,
    size: f64,
    faces: Vec<(usize, Face, [Vec3; 3])>,
}
impl<'a> Simple<'a> {
    fn new(
        b: &Building<'a>,
        items: Vec<&'a Instance>,
        rooms: &[Room],
        parts: &Parts,
        palette: &Swatches,
        size: f64,
    ) -> Self {
        let first = b.rooms[0];
        let (all, _) = outer(first, &items, rooms, parts, palette);
        // The corners of a cell meet in their middle. Each material on its own, or
        // tiles would sink into the boards below them.
        let cell = |m: usize, p: Vec3| {
            let [x, y, z] = [p.x, p.y, p.z].map(|v| (v / size).round() as i32);
            (m, x, y, z)
        };
        let mut cells = HashMap::<_, (Vec3, f64), Quick>::default();
        for (_, f, q, _) in &all {
            for p in q {
                let e = cells
                    .entry(cell(f.material, *p))
                    .or_insert((Vec3::ZERO, 0.));
                e.0 += *p;
                e.1 += 1.;
            }
        }
        let mut seen = HashSet::<_, Quick>::default();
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
        Self {
            first,
            items,
            size,
            faces: result,
        }
    }
    /// The faces that any of the views shows, and what they come from.
    fn finish(self, shown: &[Vec<bool>]) -> (Vec<Face>, Key) {
        let (first, items) = (self.first, self.items);
        let seen = (0..self.faces.len()).map(|i| shown.iter().any(|s| s[i]));
        let mut key = Key::new();
        let mut last = None;
        let mut faces = vec![];
        for ((number, f, _), _) in self.faces.into_iter().zip(seen).filter(|(_, s)| *s) {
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
    /// without perspective and count their pixels. Every group has its share.
    fn visible(&self, group: usize) -> Vec<bool> {
        let (faces, pixel) = (&self.faces, self.size);
        let mut most = vec![0u32; faces.len()];
        let mut count = vec![0u32; faces.len()];
        let mut buffer = vec![];
        let mut all = vec![];
        let mut number = 0;
        for (rise, turns) in [(4f64, 12), (30., 12), (60., 6), (90., 1)] {
            for k in 0..turns {
                number += 1;
                if number % SIDES != group {
                    continue;
                }
                let (s, c) = libm::sincos((k as f64 + 0.5) * std::f64::consts::TAU / turns as f64);
                let (up, flat) = libm::sincos(rise.to_radians());
                // Towards the eye, to the right and up in the picture.
                let eye = Vec3::new(c * flat, s * flat, up);
                let right = Vec3::new(-s, c, 0.);
                let top = eye.cross(right);
                let flat = |p: Vec3| Vec3::new(p.dot(right), p.dot(top), p.dot(eye)) / pixel;
                all.clear();
                all.extend(faces.iter().map(|f| f.2.map(flat)));
                let start = [Vec3::splat(f64::INFINITY), Vec3::splat(f64::NEG_INFINITY)];
                let points = all.iter().flatten();
                let [lo, hi] = points.fold(start, |[a, b], p| [a.min(*p), b.max(*p)]);
                let whole = [hi.x - lo.x, hi.y - lo.y].map(|v| v.max(0.) as usize + 2);
                count.fill(0);
                // A long building needs more than one picture.
                let starts = |k: usize| (0..whole[k]).step_by(PICTURE);
                for (left, low) in starts(1).flat_map(|y| starts(0).map(move |x| (x, y))) {
                    let [w, h] = [whole[0] - left, whole[1] - low].map(|v| v.min(PICTURE));
                    let start = lo + Vec3::new(left as f64, low as f64, 0.);
                    buffer.clear();
                    buffer.resize(w * h, (f64::NEG_INFINITY, usize::MAX));
                    for (i, q) in all.iter().enumerate() {
                        let q = q.map(|p| p - start);
                        let area = (q[1] - q[0]).truncate().perp_dot((q[2] - q[0]).truncate());
                        // Seen from behind or from the side.
                        if area <= 1e-9 {
                            continue;
                        }
                        // `low` is rounded up and `high` down.
                        let span = |low: f64, high: f64, end: usize| {
                            let first = low.max(0.) as usize;
                            let first = first + usize::from((first as f64) < low);
                            let last = if high < 0. { 0 } else { high as usize + 1 };
                            first..last.min(end)
                        };
                        let ends =
                            |v: [f64; 3]| (v[0].min(v[1]).min(v[2]), v[0].max(v[1]).max(v[2]));
                        let (left, right) = ends(q.map(|p| p.x));
                        let (low, high) = ends(q.map(|p| p.y));
                        let sides = [(q[1], q[2]), (q[2], q[0]), (q[0], q[1])];
                        for y in span(low, high, h) {
                            let rows =
                                sides.map(|(a, b)| ((b.x - a.x) * (y as f64 - a.y), b.y - a.y));
                            // Where a row crosses the sides, with a pixel to spare.
                            let (mut from, mut to) = (left, right);
                            let wide = right - left > 8.;
                            for ((c, d), (a, _)) in rows.iter().zip(sides).filter(|_| wide) {
                                if d.abs() > 1e-6 {
                                    let x = a.x + c / d;
                                    if *d > 0. {
                                        to = to.min(x + 1.);
                                    } else {
                                        from = from.max(x - 1.);
                                    }
                                }
                            }
                            for x in span(from, to, w) {
                                let side =
                                    |k: usize| rows[k].0 - rows[k].1 * (x as f64 - sides[k].0.x);
                                let n = [side(0), side(1), side(2)];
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
                    for (_, i) in buffer.iter().filter(|b| b.1 != usize::MAX) {
                        count[*i] += 1;
                    }
                }
                for (m, n) in most.iter_mut().zip(&count) {
                    *m = (*m).max(*n);
                }
            }
        }
        most.iter().map(|n| *n >= LEAST).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_long_building_keeps_the_faces_at_both_ends() {
        let first = Zone {
            group: "B".into(),
            name: "R".into(),
            at: Vec3::ZERO,
            size: Vec3::new(90., 5., 3.),
            yaw: 0.,
            sides: None,
            line: 0,
        };
        // Niches between piers, which only a view from the front can see.
        let mut faces = vec![];
        let mut wall = |a: [f64; 2], b: [f64; 2]| {
            let [a, b] = [a, b].map(|p| Vec3::new(p[0], p[1], 0.));
            let up = Vec3::Z * 3.;
            for corners in [[a, b, b + up], [a, b + up, a + up]] {
                let face = Face {
                    material: 0,
                    corners: corners.map(|p| [p.x as f32, p.y as f32, p.z as f32]),
                    normals: [[0.; 3]; 3],
                    body: 0.,
                };
                faces.push((0, face, corners));
            }
        };
        for i in 0..90 {
            let x = i as f64 - 45.;
            wall([x, 0.], [x + 0.5, 0.]);
            wall([x + 0.5, 0.], [x + 0.5, 1.]);
            wall([x + 0.5, 1.], [x + 1., 1.]);
            wall([x + 1., 1.], [x + 1., 0.]);
        }
        let simple = Simple {
            first: &first,
            items: vec![],
            size: FINE,
            faces,
        };
        let shown: Vec<_> = (0..SIDES).map(|k| simple.visible(k)).collect();
        let lost = (0..simple.faces.len()).filter(|i| !shown.iter().any(|s| s[*i]));
        assert_eq!(lost.count(), 0);
    }
}
