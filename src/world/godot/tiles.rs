//! A large scene in tiles that the game loads around the camera. The scene is
//! built and checked as a whole first, so nothing changes at their edges. The
//! ground, water, lamps and rooms stay in `world.tscn`.
use super::super::{far::Far, lamps::Lamps};
use super::{Batch, Job, Model, Path, Result, Value, Zone, fs, json, surface};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use theo_render::FinishPattern;

/// Metres from the camera at which walls and things become solid.
const SOLID: f64 = 150.;

type Cell = [i32; 2];

/// What belongs together, with its own order of placements.
#[derive(Default)]
pub(super) struct Part {
    pub batches: Vec<Batch>,
    pub far: Far,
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

/// Ground and water have one material for the whole scene.
fn stays(job: &Job, models: &[Model], i: usize) -> bool {
    let p = &job.prototypes[i];
    models[i].terrain.is_some()
        || p.id.starts_with('@')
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
    side: f64,
) -> (Part, BTreeMap<Cell, Part>) {
    let cell = |x: f64, y: f64| [x, -y].map(|v| (v / side).floor() as i32);
    let mut rest = Part::default();
    let mut tiles = BTreeMap::<Cell, Part>::new();
    let mut moved = BTreeMap::new();
    for (i, b) in batches.iter().enumerate() {
        if stays(job, models, b.model) {
            rest.add(b, None);
            continue;
        }
        let home = far.of.get(i).copied().flatten();
        let at = home.map_or([b.center[0], b.center[1]].map(f64::from), |h| {
            let m = far.homes[h].middle;
            [m.x, m.y]
        });
        let tile = tiles.entry(cell(at[0], at[1])).or_default();
        let home = home.map(|h| {
            *moved.entry(h).or_insert_with(|| {
                tile.far.homes.push(far.homes[h].clone());
                tile.far.homes.len() - 1
            })
        });
        tile.add(b, home);
    }
    (rest, tiles)
}

fn list(numbers: &[usize]) -> String {
    let text: Vec<_> = numbers.iter().map(usize::to_string).collect();
    text.join(", ")
}

/// Write the scenes of all tiles. `lamps` shine in them, `shared`
/// is the library of the tiles in the main scene. Returns the names of the files
/// and the lines of the node that loads them.
pub(super) fn save(
    dir: &Path,
    job: &Job,
    models: &[Model],
    zones: &[Zone],
    tiles: &BTreeMap<Cell, Part>,
    side: f64,
    (lamps, shared): (&Lamps, &str),
) -> Result<(Vec<String>, String)> {
    let details = surface::details(job, models);
    let glow: Vec<_> = super::super::lamps::bearers(job, models).collect();
    let write = |_, (cell, part): (&Cell, &Part)| {
        let mut names = vec![];
        let mut rows = vec![];
        let [x, z] = cell.map(|v| f64::from(v) * side);
        let name = format!("tile_{}_{}", cell[0], cell[1]).replace('-', "m");
        let mut scene = String::from(
            "[gd_scene load_steps=4 format=3]\n\n\
             [ext_resource type=\"Script\" path=\"world.gd\" id=\"1_script\"]\n\
             [ext_resource type=\"PackedScene\" path=\"library.glb\" id=\"2_mesh\"]\n",
        );
        if let Some(v) = &details {
            surface::resource(&mut scene, v);
        }
        if super::windows::any(&part.far) {
            super::windows::resource(&mut scene);
        }
        super::placed(&mut scene, job, models, &part.batches, &part.far, lamps);
        super::looks(&mut scene, job, models, &part.batches, zones);
        if let Some(v) = &details {
            writeln!(scene, "details = {v}\nsurface = SubResource(\"Surface\")").unwrap();
        }
        if !lamps.is_empty() {
            writeln!(scene, "bearers = PackedInt32Array({})", list(&glow)).unwrap();
        }
        fs::write(dir.join(format!("{name}.tscn")), scene)?;
        // As far as anything of it is drawn.
        rows.push(json!([format!("{name}.tscn"), x, z, side, job.far]));
        names.push(format!("{name}.tscn"));

        let used: BTreeSet<_> = part.batches.iter().map(|b| b.model).collect();
        if used.iter().all(|&i| models[i].boxes.is_empty()) {
            return Ok((names, rows));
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
        Ok::<_, crate::Diagnostic>((names, rows))
    };
    let weight = |(_, part): &(&Cell, &Part)| part.batches.len();
    let made = theo_geom::try_parts(tiles.iter(), usize::MAX, weight, write)?;
    let (names, rows): (Vec<_>, Vec<_>) = made.into_iter().unzip();
    let mut names = names.concat();
    let rows = rows.concat();
    fs::write(dir.join("stream.gd"), include_str!("../stream.gd"))?;
    names.push("stream.gd".to_owned());
    let node = format!(
        "\n[node name=\"Tiles\" type=\"Node3D\" parent=\".\"]\nscript = ExtResource(\"6_stream\")\nlibrary = ExtResource(\"{shared}\")\ntiles = {}\n",
        Value::Array(rows)
    );
    Ok((names, node))
}
