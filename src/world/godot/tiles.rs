//! A large scene in tiles that the game loads around the camera. The scene is
//! built and checked as a whole first, so nothing changes at their edges. The
//! ground, water, lamps and rooms stay in `world.tscn`.
use super::super::afar::{AFAR, Afar, seen};
use super::super::{far::Far, lamps::Lamps, usable::Thing};
use super::{Batch, Job, Model, Path, Result, Value, Zone, fs, json, surface};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use theo_geom::Vec3;
use theo_render::FinishPattern;

/// Metres from the camera at which walls and things become solid.
const SOLID: f64 = 150.;
/// Metres that the camera can go while a tile is read.
const AHEAD: f64 = 200.;

type Cell = [i32; 2];

/// What belongs together, with its own order of placements.
#[derive(Default)]
pub(super) struct Part {
    pub batches: Vec<Batch>,
    pub far: Far,
    pub things: Vec<Thing>,
}
impl Part {
    fn add(&mut self, batch: &Batch, home: Option<usize>) {
        let first = self.batches.last().map_or(0, |b| b.first + b.items.len());
        self.batches.push(Batch {
            first,
            ..batch.clone()
        });
        self.far.of.push(home);
    }
}

/// Ground and water have one material for the whole scene, and a field has to
/// fit the ground below it at every distance.
fn stays(job: &Job, models: &[Model], i: usize) -> bool {
    let p = &job.prototypes[i];
    models[i].terrain.is_some()
        || p.id.starts_with('@')
        || p.id.starts_with("ThField")
        || p.look.iter().flat_map(|l| &l.materials).any(|m| {
            m.ground.is_some()
                || (m.detail.as_ref()).is_some_and(|d| d.pattern == FinishPattern::Current)
        })
}

/// Models of the main scene, which get a library of their own. None if there
/// are no others.
pub(in crate::world) fn land(job: &Job, models: &[Model], batches: &[Batch]) -> BTreeSet<usize> {
    let used: BTreeSet<_> = batches.iter().map(|b| b.model).collect();
    let (land, others): (BTreeSet<_>, BTreeSet<_>) =
        used.into_iter().partition(|i| stays(job, models, *i));
    if others.is_empty() {
        return others;
    }
    land
}

/// The part of the main scene and one for every tile that holds something.
/// A building belongs to the tile of its middle.
pub(super) fn split(
    job: &Job,
    models: &[Model],
    batches: &[Batch],
    far: &Far,
    things: &[Thing],
    side: f64,
) -> (Part, BTreeMap<Cell, Part>) {
    let cell = |x: f64, y: f64| [x, -y].map(|v| (v / side).floor() as i32);
    let mut rest = Part::default();
    let mut tiles = BTreeMap::<Cell, Part>::new();
    let mut moved = BTreeMap::new();
    let place = |home: Option<usize>, at: [f64; 2]| {
        let [x, y] = home.map_or(at, |h| {
            let m = far.homes[h].middle;
            [m.x, m.y]
        });
        cell(x, y)
    };
    for (i, b) in batches.iter().enumerate() {
        if stays(job, models, b.model) {
            rest.add(b, None);
            continue;
        }
        let home = far.of.get(i).copied().flatten();
        let at = [b.center[0], b.center[1]].map(f64::from);
        let tile = tiles.entry(place(home, at)).or_default();
        let home = home.map(|h| {
            *moved.entry(h).or_insert_with(|| {
                tile.far.homes.push(far.homes[h].clone());
                tile.far.homes.len() - 1
            })
        });
        tile.add(b, home);
    }
    for part in tiles.values_mut().chain([&mut rest]) {
        part.far.casts = far.casts.clone();
    }
    for t in things {
        let at = t.at();
        let tile = tiles.entry(place(t.home, [at.x, at.y])).or_default();
        let mut t = t.clone();
        t.home = t.home.and_then(|h| moved.get(&h).copied());
        tile.things.push(t);
    }
    (rest, tiles)
}

fn list(numbers: &[usize]) -> String {
    let text: Vec<_> = numbers.iter().map(usize::to_string).collect();
    text.join(", ")
}

/// The corner of a tile in the engine and how far its things reach beyond it.
fn overhang(part: &Part, [x, z]: [f64; 2], side: f64) -> f64 {
    let batches = (part.batches.iter()).map(|b| ([b.center[0], -b.center[1]], b.radius));
    let homes =
        (part.far.homes.iter()).map(|h| ([h.middle.x as f32, -h.middle.y as f32], h.radius as f32));
    let out = batches.chain(homes).map(|(at, radius)| {
        let [a, b] = at.map(f64::from);
        let most = (x - a).max(a - x - side).max(z - b).max(b - z - side);
        most + f64::from(radius)
    });
    out.fold(0., f64::max)
}

/// The simple forms of a tile: for each its mesh, the first of its `places`,
/// their number, the size of the thing and the radius around all of them.
fn simple(part: &Part, models: &[Model], afar: &Afar, places: &mut Vec<[f32; 5]>) -> Value {
    let mut all = BTreeMap::<String, (f32, Vec<[f32; 5]>)>::new();
    let place = |p: Vec3, yaw: f32, scale: f32| [p.x as f32, p.z as f32, -p.y as f32, yaw, scale];
    let alone = part.batches.iter().zip(&part.far.of);
    for (b, _) in alone.filter(|(b, home)| home.is_none() && afar.models.contains(&b.model)) {
        let size = (models[b.model].bounds.max - models[b.model].bounds.min).length() as f32;
        for p in b.items.iter().filter(|p| seen(models, p.model, p.scale)) {
            let e = all.entry(format!("G{:03}", b.model)).or_default();
            e.0 = e.0.max(size * p.scale);
            e.1.push(place(super::point(p.at), p.yaw, p.scale));
        }
    }
    for h in &part.far.homes {
        let e = all.entry(format!("E{:03}", h.model)).or_default();
        e.0 = e.0.max(2. * h.radius as f32);
        e.1.push(place(h.at, h.yaw as f32, 1.));
    }
    let rows = all.into_iter().map(|(mesh, (size, list))| {
        let mut ends = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
        for p in &list {
            for k in 0..3 {
                ends[0][k] = ends[0][k].min(p[k]);
                ends[1][k] = ends[1][k].max(p[k]);
            }
        }
        let wide: f32 = (0..3).map(|k| (ends[1][k] - ends[0][k]).powi(2)).sum();
        let row = json!([
            mesh,
            places.len(),
            list.len(),
            size,
            0.5 * (wide.sqrt() + size)
        ]);
        places.extend(list);
        row
    });
    Value::Array(rows.collect())
}

/// Write the scenes of all tiles. `lamps` shine in them, `afar`
/// are the simple forms in the main scene. Returns the names of the files
/// and the lines of the node that loads them.
pub(super) fn save(
    dir: &Path,
    job: &Job,
    models: &[Model],
    zones: &[Zone],
    tiles: &BTreeMap<Cell, Part>,
    side: f64,
    (lamps, details, afar): (&Lamps, &Option<Value>, Option<&Afar>),
) -> Result<(Vec<String>, String)> {
    let glow: Vec<_> = super::super::lamps::bearers(job, models).collect();
    let afar = afar.filter(|_| dir.join("far.glb").is_file());
    let write = |_, (cell, part): (&Cell, &Part)| {
        let mut names = vec![];
        let mut rows = vec![];
        let mut away = None;
        let [x, z] = cell.map(|v| f64::from(v) * side);
        let name = format!("tile_{}_{}", cell[0], cell[1]).replace('-', "m");
        let mut scene = String::from(
            "[gd_scene load_steps=4 format=3]\n\n\
             [ext_resource type=\"Script\" path=\"world.gd\" id=\"1_script\"]\n\
             [ext_resource type=\"PackedScene\" path=\"library.glb\" id=\"2_mesh\"]\n",
        );
        if !part.things.is_empty() {
            scene.push_str(super::USE);
        }
        if afar.is_some() {
            scene.push_str("[ext_resource type=\"PackedScene\" path=\"far.glb\" id=\"8_far\"]\n");
        }
        if let Some(v) = details {
            surface::resource(&mut scene, v);
        }
        if super::windows::any(&part.far) {
            super::windows::resource(&mut scene);
        }
        // Doors move, so their bodies come with what they show.
        let moving: BTreeSet<_> = part.things.iter().flat_map(Thing::models).collect();
        super::boxes(&mut scene, models, |i| moving.contains(&i));
        super::placed(&mut scene, job, models, &part.batches, &part.far, lamps);
        super::looks(&mut scene, job, models, &part.batches, zones);
        if let Some(v) = details {
            writeln!(scene, "details = {v}\nsurface = SubResource(\"Surface\")").unwrap();
        }
        if !lamps.is_empty() {
            writeln!(scene, "bearers = PackedInt32Array({})", list(&glow)).unwrap();
        }
        if !part.things.is_empty() {
            super::super::usable::nodes(&mut scene, job, models, &part.things);
        }
        // As far as anything of it is drawn, or differs from the simple forms.
        let mut reach = job.far;
        if let Some(afar) = afar {
            writeln!(scene, "distant = ExtResource(\"8_far\")\nafar = {AFAR:.1}").unwrap();
            let need = f64::from(AFAR) + overhang(part, [x, z], side) + AHEAD;
            reach = need.ceil() as f32;
            let mut places = vec![];
            let list = simple(part, models, afar, &mut places);
            // Rooms in the same colours share a material and a draw call.
            let mut kinds = BTreeMap::<String, Vec<Value>>::new();
            for row in super::windows::list(&part.far, lamps, true) {
                let colors = row.as_array().expect("a row is a list")[17..].to_vec();
                kinds
                    .entry(json!(colors).to_string())
                    .or_default()
                    .push(row);
            }
            let kinds: Vec<_> = kinds.into_values().collect();
            away = Some((list, places, kinds));
        }
        fs::write(dir.join(format!("{name}.tscn")), scene)?;
        rows.push(json!([format!("{name}.tscn"), x, z, side, reach]));
        names.push(format!("{name}.tscn"));

        let used: BTreeSet<_> = part.batches.iter().map(|b| b.model).collect();
        if used.iter().all(|&i| models[i].boxes.is_empty()) {
            return Ok((names, rows, away));
        }
        let mut scene = String::from("[gd_scene format=3]\n");
        super::boxes(&mut scene, models, |i| used.contains(&i));
        scene.push_str("\n[node name=\"Collision\" type=\"Node3D\"]\n");
        super::bodies(
            &mut scene,
            models,
            &part.batches,
            &BTreeMap::new(),
            true,
            None,
        );
        fs::write(dir.join(format!("{name}_solid.tscn")), scene)?;
        rows.push(json!([format!("{name}_solid.tscn"), x, z, side, SOLID]));
        names.push(format!("{name}_solid.tscn"));
        Ok::<_, crate::Diagnostic>((names, rows, away))
    };
    let weight = |(_, part): &(&Cell, &Part)| part.batches.len();
    let made = theo_geom::try_parts(tiles.iter(), usize::MAX, weight, write)?;
    let (mut names, mut rows) = (vec![], vec![]);
    let mut groups = vec![];
    let mut distant = vec![];
    let mut rooms = vec![];
    for (files, tile, away) in made {
        if let Some((mut list, places, kinds)) = away {
            // Counted through all tiles.
            for row in list.as_array_mut().into_iter().flatten() {
                row[1] = json!(row[1].as_u64().unwrap_or(0) as usize + distant.len());
            }
            groups.push(format!("{}: {list}", rows.len()));
            distant.extend(places);
            if !kinds.is_empty() {
                rooms.push(format!("{}: {}", rows.len(), json!(kinds)));
            }
        }
        names.extend(files);
        rows.extend(tile);
    }
    fs::write(dir.join("stream.gd"), include_str!("../stream.gd"))?;
    names.push("stream.gd".to_owned());
    let mut node = format!(
        "\n[node name=\"Tiles\" type=\"Node3D\" parent=\".\"]\nscript = ExtResource(\"6_stream\")\ntiles = {}\n",
        Value::Array(rows)
    );
    if afar.is_some() {
        fs::write(dir.join("far.gdshader"), include_str!("../far.gdshader"))?;
        names.extend(["far.glb", "far.gdshader"].map(str::to_owned));
        let numbers: Vec<_> = distant.iter().flatten().map(f32::to_string).collect();
        writeln!(
            node,
            "distant = ExtResource(\"8_far\")\npaint = ExtResource(\"9_paint\")\ngroups = {{{}}}\nplaces = PackedFloat32Array({})",
            groups.join(", "),
            numbers.join(",")
        )
        .unwrap();
        if !rooms.is_empty() {
            writeln!(node, "pretended = {{{}}}", rooms.join(", ")).unwrap();
        }
    }
    Ok((names, node))
}
