//! A scene is a library plus placements. Do not copy tessellated models
//! into the per-object array, even for static snapshot exports.
mod afar;
pub(crate) mod brief;
pub(crate) mod check;
mod far;
mod godot;
pub(crate) mod ground;
mod hints;
pub(crate) mod join;
pub(crate) mod lamps;
mod layout;
pub(crate) mod marks;
pub(crate) mod plan;
mod quick;
mod reuse;
mod review;
mod rooms;
pub(crate) mod usable;
use crate::{
    Diagnostic, Result,
    game::prototype::{Catalog, Model, Prototype},
    stage::Stage,
};
pub(crate) use layout::{Heights, MAX_INSTANCES, MAX_PROTOTYPES, height, heights};
use layout::{Instance, Job};
pub(crate) use reuse::{Built, Past};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};

use std::path::{Path, PathBuf};
use std::time::Instant;
use theo_geom::{Bounds, Vec3};
use theo_render::{LayoutGroup, LayoutNode, Library};

const MAX_CHUNKS: usize = 4096;
const MAX_BATCHES: usize = 65_536;

pub(crate) fn limits() -> Value {
    use crate::game::prototype::{EXPANDED, PAYLOAD, STORED};
    json!({"instances":layout::MAX_INSTANCES,"prototypes":layout::MAX_PROTOTYPES,"colliders":layout::MAX_COLLIDERS,
        "chunks":MAX_CHUNKS,"batches":MAX_BATCHES,"stored_triangles":STORED,
        "expanded_triangles":EXPANDED,"mesh_payload_bytes":PAYLOAD})
}

#[derive(Debug, clap::Args)]
pub(crate) struct Args {
    /// Version 1 world job. Pass - to read stdin.
    pub(crate) job: PathBuf,
    /// New directory. Parent must already exist.
    #[arg(short, long)]
    pub(crate) out: PathBuf,
    /// Lossless GLB geometry compression. Requires EXT_meshopt_compression support.
    #[arg(long, conflicts_with = "godot")]
    pub(crate) meshopt: bool,
    /// Add a portable Godot 4 MultiMesh scene and static collision resources.
    #[arg(long)]
    pub(crate) godot: bool,
    /// Leave all lamps out of the Godot scene.
    #[arg(long, requires = "godot")]
    pub(crate) no_lights: bool,
    /// Split the Godot scene into tiles of this many metres that load around the camera.
    #[arg(long, requires = "godot", value_name = "METRES", value_parser = tile_side)]
    pub(crate) tiles: Option<f64>,
    /// Trace both full-detail and distance-selected layouts.
    #[arg(long)]
    pub(crate) preview: bool,
    /// Render device. By default short pictures use the cpu, long ones auto.
    #[arg(long, requires = "preview", value_parser = ["cpu", "gpu", "auto"])]
    pub(crate) device: Option<String>,
    /// Optional studio look. Camera position is specified by the job's view.
    #[arg(long, requires = "preview")]
    pub(crate) look: Option<PathBuf>,
    /// Include wall times on stdout only.
    #[arg(short, long)]
    pub(crate) stats: bool,
}

/// Side of a tile.
pub(crate) fn tile_side(text: &str) -> std::result::Result<f64, String> {
    let side: f64 = text.parse().map_err(|_| "expected metres")?;
    if !(50.0..=2000.).contains(&side) {
        return Err("use 50 to 2000 metres".into());
    }
    Ok(side)
}

/// A named place in a scene, such as a room. Its position is the middle of
/// the floor.
#[derive(Clone, Debug)]
pub(crate) struct Zone {
    pub group: String,
    pub name: String,
    pub at: Vec3,
    pub size: Vec3,
    pub yaw: f64,
    /// Walls of a round room, one of them on each side of the size.
    pub sides: Option<usize>,
    pub line: usize,
}

fn fail(field: &str, why: &str) -> Diagnostic {
    Diagnostic::new("world", json!({"field":field}), why)
}
fn point(a: [f32; 3]) -> Vec3 {
    Vec3::from_array(a.map(f64::from))
}
impl Instance {
    fn transform(&self, p: Vec3) -> Vec3 {
        let (s, c) = libm::sincos((self.yaw as f64).to_radians());
        point(self.at) + Vec3::new(c * p.x - s * p.y, s * p.x + c * p.y, p.z) * self.scale as f64
    }
    fn bounds(&self, b: Bounds) -> Result<Bounds> {
        let center = self.transform((b.min + b.max) * 0.5);
        let half = (b.max - b.min) * (self.scale as f64 * 0.5);
        let (s, c) = libm::sincos((self.yaw as f64).to_radians());
        let delta = Vec3::new(
            c.abs() * half.x + s.abs() * half.y,
            s.abs() * half.x + c.abs() * half.y,
            half.z,
        );
        let min = center - delta;
        let max = center + delta;
        if max.abs().max(min.abs()).max_element() > 2_000_000.
            || !min.as_vec3().cmplt(max.as_vec3()).all()
        {
            return Err(fail(
                "precision",
                "transformed bounds collapse in float32 or exceed +/- 2000000 metres",
            ));
        }
        Ok(Bounds { min, max })
    }
}
#[derive(Clone)]
struct Batch {
    /// Number of the building it belongs to.
    home: Option<usize>,
    cell: [i32; 2],
    model: usize,
    first: usize,
    items: Vec<Instance>,
    bounds: Bounds,
    center: [f32; 3],
    radius: f32,
    choice: Option<usize>,
}
impl Batch {
    fn layout(&self, models: &[Model], job: &Job, level: usize) -> Vec<LayoutNode> {
        let id = job.prototypes[self.model]
            .id
            .replace('@', "Ground")
            .replace(':', "_");
        self.items
            .iter()
            .enumerate()
            .map(|(i, p)| LayoutNode {
                name: format!("{id}_{:05}", self.first + i),
                object_id: (self.first + i + 1) as u32,
                mesh: models[self.model].levels[level].mesh,
                position: p.at,
                degrees: p.yaw,
                scale: p.scale,
            })
            .collect()
    }
    fn report(&self) -> Value {
        json!({"chunk":self.cell,"prototype":self.model,"first":self.first,"count":self.items.len(),
            "bounds":[self.bounds.min.to_array(),self.bounds.max.to_array()],"center":self.center,"radius":self.radius,"level":self.choice})
    }
}

/// One batch per model in each chunk. The things of a room stay together.
fn partition(
    job: &Job,
    models: &[Model],
    instances: Vec<Instance>,
    zones: &[Zone],
) -> Result<Vec<Batch>> {
    type Key = ([i32; 2], Option<usize>, Option<usize>, usize, [i32; 2]);
    let buildings = far::Buildings::new(zones);
    // The nearest copy decides for its whole batch. Small plants with forms
    // of their own for the distance therefore stand in smaller groups.
    let parts: Vec<_> = job
        .prototypes
        .iter()
        .map(|p| match p.recipe.as_ref().and_then(|r| r.near()) {
            Some(near) if near <= 24. => {
                let size = if near <= 10. { 8. } else { 16. };
                Some(job.chunk / (job.chunk / size).round().max(1.))
            }
            _ => None,
        })
        .collect();
    let bounds = |p: &Instance| {
        p.bounds(models[p.model].bounds)
            .map_err(|e| e.detail("prototype", p.model))
    };
    // Fences, small things in the yard and what also stands far from every
    // building are no part of a house. Equal houses share one simple model.
    let fence = |p: &Prototype| p.id.starts_with("ThBarrier");
    let mut loose: Vec<_> = job.prototypes.iter().map(fence).collect();
    // Bounds, room and next building of each copy.
    let look = |_, list: &[Instance]| {
        let one = |p: &Instance| {
            let bounds = bounds(p)?;
            let center = (bounds.min + bounds.max) * 0.5;
            Ok((bounds, rooms::room(zones, center), buildings.around(center)))
        };
        list.iter().map(one).collect::<Result<Vec<_>>>()
    };
    let work = 4 * instances.len();
    let seen = theo_geom::try_parts(instances.chunks(512), work, |l| l.len(), look)?.concat();
    for (p, (_, _, around)) in instances.iter().zip(&seen) {
        loose[p.model] |= around.is_none();
    }
    let mut groups = BTreeMap::<Key, (Bounds, Vec<Instance>)>::new();
    let mut cells = BTreeSet::new();
    for (p, (bounds, room, around)) in instances.into_iter().zip(seen) {
        let center = (bounds.min + bounds.max) * 0.5;
        let home = around
            .filter(|(out, _)| {
                let small = (bounds.max - bounds.min).length() < 3.;
                *out == 0. || !loose[p.model] && !(small && *out > 0.5)
            })
            .map(|(_, home)| home);
        let center = room.map_or(center, |i| zones[i].at);
        let cell = [center.x, center.y].map(|v| (v / job.chunk).floor() as i32);
        cells.insert(cell);
        let part = parts[p.model].map_or([0; 2], |size| {
            [center.x, center.y].map(|v| (v / size).floor() as i32)
        });
        let pair = groups
            .entry((cell, room, home, p.model, part))
            .or_insert_with(|| (bounds, vec![]));
        pair.0 = pair.0.union(bounds);
        pair.1.push(p);
        if cells.len() > MAX_CHUNKS {
            return Err(Diagnostic::limit("chunks", MAX_CHUNKS));
        }
        if groups.len() > MAX_BATCHES {
            return Err(Diagnostic::limit("batches", MAX_BATCHES));
        }
    }
    let mut first = 0;
    let mut result = vec![];
    for ((cell, _, home, model, _), (bounds, items)) in groups {
        let center = ((bounds.min + bounds.max) * 0.5).as_vec3();
        let delta = (bounds.max - center.as_dvec3()).max(center.as_dvec3() - bounds.min);
        let radius = (delta.length() * (1. + 2. * f32::EPSILON as f64)) as f32;
        let distance = (point(job.view).as_vec3().distance(center) - radius).max(0.);
        let end = job.prototypes[model].until.unwrap_or(job.far);
        let choice = (distance < job.far.min(end)).then(|| {
            models[model]
                .levels
                .partition_point(|l| l.distance <= distance)
                - 1
        });
        let count = items.len();
        result.push(Batch {
            home,
            cell,
            model,
            first,
            items,
            bounds,
            center: center.to_array(),
            radius,
            choice,
        });
        first += count;
    }
    Ok(result)
}

/// Models as the engine reads them, with those for the distance.
#[derive(Default)]
struct Packed<'a> {
    far: far::Far,
    distant: Option<afar::Afar>,
    files: Option<Files<'a>>,
    /// Models that belong to the ground and have a file of their own.
    land: BTreeSet<usize>,
}
struct Files<'a> {
    dir: &'a Path,
    meshopt: bool,
    turf: Option<&'a ground::Turf>,
    far: Option<(Library, usize)>,
}
impl Files<'_> {
    fn prototypes(&self, catalog: &Catalog, models: &[Model]) -> Result<Value> {
        self.those("library.glb", catalog, models, |_| true)
    }
    /// The meshes that `keep` chooses by their place in the library.
    fn those(
        &self,
        name: &str,
        catalog: &Catalog,
        models: &[Model],
        keep: impl Fn(usize) -> bool,
    ) -> Result<Value> {
        let file = File::create(self.dir.join(name))?;
        crate::meshopt::write(file, self.meshopt, |out| {
            if let Some((library, n)) = &self.far {
                return Ok(library.write_those(*n, keep, out)?);
            }
            let n = models.iter().map(|m| m.levels.len()).sum();
            Ok(catalog.library.write_those(n, keep, out)?)
        })
    }
}
fn snapshot(
    files: &Files<'_>,
    job: &Job,
    models: &[Model],
    batches: &[Batch],
    catalog: &Catalog,
    view: bool,
    preview: Option<(&theo_render::Look, Bounds)>,
) -> Result<(Value, std::time::Duration)> {
    let dir = files.dir;
    let mut groups: Vec<LayoutGroup> = vec![];
    let mut previous = None;
    let mut count = 0usize;
    let mut triangles = 0u64;
    let mut distribution = [0usize; 8];
    let mut surfaces = 0;
    let mut active = 0;
    let mut expanded_bytes = 0u64;
    for batch in batches {
        let Some(level) = (if view { batch.choice } else { Some(0) }) else {
            continue;
        };
        let chosen = &models[batch.model].levels[level];
        let n = batch.items.len();
        let [x, y] = batch.cell;
        if previous != Some(batch.cell) {
            groups.push(LayoutGroup {
                name: format!("Chunk_{x}_{y}"),
                nodes: vec![],
            });
            previous = Some(batch.cell);
        }
        groups
            .last_mut()
            .unwrap()
            .nodes
            .extend(batch.layout(models, job, level));
        count += n;
        distribution[level] += n;
        active += 1;
        triangles += n as u64 * chosen.triangles as u64;
        surfaces += chosen.report["surfaces"].as_array().unwrap().len();
        expanded_bytes += n as u64
            * (chosen.report["vertex_bytes"].as_u64().unwrap()
                + chosen.report["index_bytes"].as_u64().unwrap());
    }
    let mut report = json!({"chunks":groups.len(),"batches":active,"batch_surfaces":surfaces,
        "instances":count,"triangles":triangles,"instances_by_level":distribution,
        "expanded_geometry_bytes":expanded_bytes,"file":null,"file_bytes":0});
    let mut time = std::time::Duration::ZERO;
    if !groups.is_empty() {
        let name = if view { "view.glb" } else { "world.glb" };
        let path = dir.join(name);
        report["resources"] = crate::meshopt::write(File::create(&path)?, files.meshopt, |out| {
            Ok(catalog.library.write(&groups, out)?)
        })?;
        report["file"] = json!(name);
        report["file_bytes"] = json!(fs::metadata(path)?.len());
        if let Some((look, bounds)) = preview {
            let begin = Instant::now();
            let file = if view { "view.png" } else { "world.png" };
            groups.extend(files.turf.and_then(|t| t.group(turf_id(job, batches))));
            let image = catalog.library.render(&groups, bounds, look)?;
            image.write_png(File::create(dir.join(file))?)?;
            report["preview"] = json!({"file":file,"size":image.size(),"samples":image.samples(),"pass":image.pass().name()});
            if look.device != theo_render::Device::Cpu {
                report["preview"]["renderer"] = image.renderer().clone();
            }
            time = begin.elapsed();
        }
    }
    Ok((report, time))
}

/// Grass belongs to the first ground tile in the ID pass.
fn turf_id(job: &Job, batches: &[Batch]) -> u32 {
    let tile = |b: &&Batch| job.prototypes[b.model].id.starts_with('@');
    batches.iter().find(tile).map_or(1, |b| b.first as u32 + 1)
}

fn describe(m: &Model, id: &str, count: usize) -> Value {
    let levels: Vec<_> = m.levels.iter().map(|l| &l.report).collect();
    let boxes: Vec<_> = m
        .boxes
        .iter()
        .map(|b| {
            let (c, s) = b.shape();
            let mut v = json!({"center":c.to_array(),"size":s.to_array()});
            if b.slope != 0. {
                v["slope"] = json!(b.slope);
            }
            v
        })
        .collect();
    let terrain=m.terrain.as_ref().map(|h|json!({"width":h.side,"center":h.center.to_array(),"step":h.step,"heights":h.heights,"rows":"Godot +Z, columns +X"}));
    json!({"id":id,"count":count,"parts":m.parts,"bounds":[m.bounds.min.to_array(),m.bounds.max.to_array()],"levels":levels,"boxes":boxes,"heightmap":terrain})
}

// Sample the same placements for preflight, review and full compilation.
// GLB uses (X,Z,-Y). Keep collision heights independent of the displayed LOD.
fn navigation(duel: &Value, job: &Job, models: &[Model], batches: &[Batch]) -> Result<Value> {
    let avoid = duel["avoid"].as_array();
    let mut matched = BTreeSet::new();
    let mut obstacles = Vec::new();
    let mut surfaces = Vec::new();
    let mut cells = 0;
    for batch in batches {
        let m = &models[batch.model];
        let id = &job.prototypes[batch.model].id;
        if m.terrain.is_none() && avoid.is_some_and(|ids| !ids.iter().any(|v| v == id.as_str())) {
            continue;
        }
        matched.insert(id.as_str());
        for item in &batch.items {
            if let Some(h) = &m.terrain {
                if duel["terrain"] == true {
                    cells += h.heights.len();
                    if cells > 400_000 {
                        return Err(Diagnostic::limit("navigation_samples", 400_000));
                    }
                    let c = item.transform(h.center);
                    surfaces.push(
                        json!({"center":[c.x,c.z,-c.y],"yaw":item.yaw,"scale":item.scale,
                        "step":h.step,"side":h.side,"heights":h.heights}),
                    );
                }
                continue;
            }
            let b = item.bounds(m.bounds)?;
            obstacles.push(
                json!({"id":id,"min":[b.min.x,b.min.z,-b.max.y],"max":[b.max.x,b.max.z,-b.min.y]}),
            );
        }
    }
    if avoid.is_some_and(|ids| ids.iter().any(|id| !matched.contains(id.as_str().unwrap()))) {
        return Err(fail("avoid", "unknown or unplaced obstacle model")
            .detail("line", duel["line"].clone()));
    }
    if duel["terrain"] == true && surfaces.is_empty() {
        return Err(fail("terrain", "terrain=1 needs a placed heightfield")
            .detail("line", duel["line"].clone()));
    }
    Ok(json!({"obstacles":obstacles,"surfaces":surfaces}))
}

pub(crate) fn run(args: &Args) -> Result<(Value, u8)> {
    let (value, _) = execute(args, None, None)?;
    Ok((value, 0))
}

pub(crate) struct Prepared<'a> {
    pub animation: Option<&'a crate::script::anima::Binding>,
    pub source: &'a str,
    pub world: &'a str,
    pub studio: Option<&'a str>,
    pub tags: &'a lamps::Tags,
    pub keys: Vec<String>,
    /// Whether another revision may follow, and what came before.
    pub cache: bool,
    pub past: &'a Past,
    pub only: bool,
    pub review: bool,
    pub brief: bool,
    pub plan: Option<&'a plan::Plan>,
    pub zones: &'a [Zone],
    pub concept: Option<&'a theo_render::Picture>,
    pub focus: Option<&'a str>,
    pub staged: bool,
    pub quality: &'static str,
    pub draft: bool,
    pub delta: bool,
    pub check: bool,
    pub origins: &'a [crate::script::compile::Located],
    pub facts: &'a check::Facts,
}

pub(crate) fn execute(
    args: &Args,
    mut prepared: Option<Prepared<'_>>,
    last: Option<&Built>,
) -> Result<(Value, Built)> {
    let start = Instant::now();
    let check = prepared.as_ref().is_some_and(|p| p.check);
    let stage = (!check).then(|| Stage::new(&args.out)).transpose()?;
    let input;
    let text = match &prepared {
        Some(s) => s.world,
        None => {
            input = crate::read_world(&args.job)?;
            &input
        }
    };
    let mut job: Job = crate::generate::parse_job(text)?;

    let mut plan = job.plan()?;
    let embedded = prepared.as_ref().and_then(|p| p.studio);
    let supplied = args
        .look
        .as_ref()
        .map(|p| crate::read_limited(File::open(p)?))
        .transpose()?;
    let studio_text = supplied.as_deref().or(embedded);
    let mut studio = if args.preview
        || studio_text.is_some()
        || prepared
            .as_ref()
            .is_some_and(|p| p.review || p.staged || p.plan.is_some())
    {
        let mut look = if let Some(s) = studio_text {
            theo_render::Look::parse(s)?
        } else {
            theo_render::Look {
                size: [768, 432],
                samples: 4,
                ..Default::default()
            }
        };
        // Batch workers divide THEO_JOBS across processes. Apply the same
        // budget during script previews and ID passes as during baking.
        // Leave invalid explicit values for normal studio validation.
        if prepared.is_some()
            && std::env::var_os("THEO_JOBS").is_some()
            && look
                .threads
                .is_none_or(|n| (1..=theo_render::MAX_WORKERS).contains(&n))
        {
            let cap = theo_geom::worker_budget();
            look.threads = Some(look.threads.unwrap_or(cap).min(cap));
        }
        if look.camera.from.is_some()
            || look
                .camera
                .eye
                .is_some_and(|p| p.map(|x| x as f32) != job.view)
        {
            return Err(fail("look.camera", "camera position comes from view"));
        }
        crate::device(&mut look, args.device.as_deref(), studio_text)?;
        look.camera.eye = Some(job.view.map(f64::from));
        if look.camera.height.is_none() && look.camera.fov.is_none() {
            look.camera.fov = Some(42.);
        }
        Some(look)
    } else {
        None
    };
    // The look keeps the lights of its author for the stage. The pictures
    // also see the glow of placed models.
    let mut lamps = lamps::Lamps::new(&job, &plan.instances)?;
    let plain = studio.clone();
    let mut seen = 0;
    if let Some(look) = &mut studio {
        seen = lamps.show(look, point(job.view));
    }
    let glows = lamps.glows();
    let flames: Vec<_> = lamps.places().collect();
    if args.no_lights {
        lamps = lamps::Lamps::default();
    } else if let Some(s) = prepared.as_ref().filter(|s| args.godot && !s.staged) {
        // --look replaces the picture, not the lamps of the script.
        if let Some(text) = s.studio {
            lamps.local(&theo_render::Look::parse(text)?, s.tags);
        }
    }
    let planned = start.elapsed();
    let mut keys = prepared
        .as_mut()
        .map(|s| std::mem::take(&mut s.keys))
        .unwrap_or_default();
    // Terrain tiles are appended after the input prototypes by Job::plan.
    // Include their seed, tile index, sampling, LOD and collision settings.
    if prepared.as_ref().is_some_and(|p| p.cache) {
        for tile in job.prototypes.iter().skip(keys.len()) {
            keys.push(
                json!([
                    "terrain",
                    tile.id,
                    tile.recipe,
                    tile.lod,
                    tile.distances,
                    tile.colliders
                ])
                .to_string(),
            );
        }
    }
    let pictures = args.preview
        || prepared
            .as_ref()
            .is_some_and(|p| p.review || p.plan.is_some());
    let (scene, ground, turf) = if job.dressed().is_some() {
        let side = if prepared.as_ref().is_some_and(|p| p.only) {
            64
        } else {
            1024
        };
        // Pictures read the map of the whole ground in each tile.
        let keep = !pictures && prepared.as_ref().is_some_and(|p| p.cache && p.only);
        let (mut scene, ground) = ground::build(&mut job, &mut plan, keys, last, (side, keep))?;
        let turf = pictures
            .then(|| ground::Turf::new(&ground, job.view, &mut scene))
            .transpose()?;
        (scene, Some(ground), turf)
    } else {
        (Built::build(&job, &plan.counts, keys, last)?, None, None)
    };
    let (catalog, models) = (&scene.catalog, &scene.models);
    let built = start.elapsed();
    let lines = prepared
        .as_ref()
        .map(|p| p.facts.lines(&plan.instances))
        .unwrap_or_default();
    let zones = prepared.as_ref().map_or(&[][..], |p| p.zones);
    let batches = partition(&job, models, plan.instances, zones)?;
    let bounds = batches
        .iter()
        .map(|b| b.bounds)
        .reduce(Bounds::union)
        .unwrap();
    let chunked = start.elapsed();
    if let Some(look) = studio.as_ref().filter(|_| !args.preview) {
        theo_render::Library::check_studio(bounds, look)?;
    }
    let mut summary = json!({"ok":true,"models":models.len(),"reused":scene.reused,
        "instances":plan.counts.iter().sum::<usize>(),"triangles":catalog.expanded});
    if glows > 0 || !lamps.is_empty() {
        summary["lamps"] = json!({"glow":glows});
        if lamps.lights() > 0 {
            summary["lamps"]["light"] = json!(lamps.lights());
        }
        if studio.is_some() && seen < glows {
            summary["lamps"]["seen"] = json!(seen);
        }
    }
    if args.stats {
        summary["stored_triangles"] = json!(catalog.triangles);
        summary["colliders"] = json!(
            models
                .iter()
                .zip(&plan.counts)
                .map(|(m, n)| n * (m.boxes.len() + m.terrain.as_ref().map_or(0, |h| h.count())))
                .sum::<usize>()
        );
        summary["mesh_bytes"] = json!(catalog.bytes);
        summary["time_us"] = json!({"plan":planned.as_micros(),"models":(built-planned).as_micros(),
            "partition":(chunked-built).as_micros()});
    }
    let godot = args.godot || prepared.as_ref().is_some_and(|s| s.only && !s.staged);
    // Edits of an open scene replace its places, not its library.
    let written = stage.is_some();
    let simple = || {
        if !written || !godot || prepared.as_ref().is_some_and(|s| s.delta || s.review) {
            return far::Far::default();
        }
        let past = prepared.as_ref().and_then(|s| s.past.far.as_ref());
        let old = last.map_or(past, |l| l.far.get());
        let tiled = args.tiles.is_some() && job.far > afar::AFAR;
        far::Far::new(&job, &scene, &batches, zones, bounds, tiled, old)
    };
    // An engine that keeps the other models of an open scene.
    let kept = prepared
        .as_ref()
        .is_some_and(|s| s.delta && last.is_some_and(|l| l.models.len() == models.len()))
        && scene.reused == models.len();
    // Meshes for the engine wait for no check. Whatever fails later leaves the
    // stage unfinished and the last export as it was.
    let dir = stage.as_ref().map(|s| s.dir().to_owned());
    let pack = || -> Result<Packed<'_>> {
        let mut far = simple();
        if let Some(kept) = far.kept.take() {
            let _ = scene.far.set(kept);
        }
        let Some(dir) = dir.as_deref() else {
            return Ok(Packed {
                far,
                ..Packed::default()
            });
        };
        let levels = models.iter().map(|m| m.levels.len()).sum();
        let distant = (godot && args.tiles.is_some() && job.far > afar::AFAR)
            .then(|| afar::Afar::new(&job, models, &batches, &catalog.library, &far));
        if let Some((library, n)) = distant.as_ref().and_then(|d| d.library(&far)) {
            let file = File::create(dir.join("far.glb"))?;
            crate::meshopt::write(file, args.meshopt, |out| {
                Ok(library.write_those(n, |_| true, out)?)
            })?;
        }
        let joined = (!far.homes.is_empty()).then(|| far.join(&catalog.library, levels));
        let files = Files {
            far: joined,
            dir,
            meshopt: args.meshopt,
            turf: turf.as_ref(),
        };
        let mut land = BTreeSet::new();
        if let Some(s) = prepared.as_ref().filter(|s| s.only && !s.review) {
            if args.tiles.is_some() && !s.staged && !s.delta {
                land = godot::land(&job, models, &batches);
            }
            if !land.is_empty() {
                // The ground changes with every house that moves. Apart from
                // the other models an engine reads only that again.
                let meshes = land.iter().flat_map(|i| &models[*i].levels);
                let meshes: BTreeSet<_> = meshes.map(|l| l.mesh).collect();
                files.those("land.glb", catalog, models, |i| meshes.contains(&i))?;
                files.those("library.glb", catalog, models, |i| !meshes.contains(&i))?;
            } else if !kept {
                files.prototypes(catalog, models)?;
            }
        }
        Ok(Packed {
            far,
            distant,
            files: Some(files),
            land,
        })
    };
    let mut packed = None;
    let (mut marks, mut fallen) = (None, vec![]);
    if let Some(s) = &prepared {
        let begin = Instant::now();
        let mut report = hints::inspect(s.origins, &job, models, &batches);
        let input = check::Input {
            job: &job,
            scene: &scene,
            models,
            batches: &batches,
            bounds,
            origins: s.origins,
            lines,
            zones: s.zones,
            plan: s.plan,
            facts: s.facts,
            lights: studio.as_ref().map_or(&[], |l| &l.lights),
            flames: &flames,
            known: last.map_or(s.past.known.as_ref(), |l| l.known.get()),
            keep: s.cache,
        };
        // The files take as long as the check, and none needs the other.
        let checked = std::thread::scope(|t| {
            let files = t.spawn(pack);
            let checked = check::inspect(&input);
            packed = Some(files.join().expect("writing models panicked"));
            checked
        });
        let (faults, closed, route, found, known) = checked?;
        if let Some(known) = known {
            let _ = scene.known.set(known);
        }
        marks = found;
        report.entries.splice(0..0, faults);
        report.add(&mut summary);
        if let Some(v) = check::closed(&closed, s.facts.unit) {
            summary["closed"] = v;
        }
        fallen = closed;
        if let Some(r) = route {
            summary["route"] = r;
        }
        if let Some(m) = &marks {
            summary["marks"] = m.report(s.facts.unit);
        }
        if args.stats {
            summary["time_us"]["hints"] = json!(begin.elapsed().as_micros());
        }
    }
    let survey = prepared
        .as_ref()
        .and_then(|p| p.plan)
        .map(|plan| {
            let begin = Instant::now();
            let look = studio.as_ref().expect("plan studio");
            let survey = plan::Survey::new(plan, &job, &scene, &batches, bounds, look)?;
            summary["plan"] = survey.report.clone();
            if args.stats {
                summary["time_us"]["plan_check"] = json!(begin.elapsed().as_micros());
            }
            Ok::<_, Diagnostic>(survey)
        })
        .transpose()?;
    let animation = prepared.as_ref().and_then(|p| p.animation);
    let nav = animation
        .and_then(|a| a.duel())
        .map(|d| navigation(d, &job, models, &batches))
        .transpose()?
        .unwrap_or_default();
    if let Some(binding) =
        animation.filter(|_| check || prepared.as_ref().is_some_and(|p| p.review))
    {
        summary["anima"] = binding.run(None, &nav, true, false)?;
    }
    let Packed {
        far,
        distant,
        files,
        land,
    } = packed.unwrap_or_else(pack)?;
    let (Some(stage), Some(files)) = (stage, files) else {
        return Ok((summary, scene));
    };
    let dir = files.dir;
    if files.meshopt {
        summary["compression"] = json!("EXT_meshopt_compression");
    }
    if let Some(s) = &prepared {
        if s.review {
            let inspection = review::Inspection {
                job: &job,
                scene: &scene,
                batches: &batches,
                bounds,
                look: studio.as_ref().expect("review studio"),
                studio_text: studio_text.unwrap_or(""),
                script: s,
                hints: summary.get("hints"),
                survey: survey.as_ref(),
                turf: turf.as_ref(),
                marks: marks.as_ref(),
            };
            let report = inspection.write(dir)?;
            summary["review"] = json!({"file":"review.json","status":report["status"],"issues":report["issues"],
                "views":["world.png","angle.png"],"renderer":report["views"][0]["renderer"]["device"]});
            if s.brief {
                let mut short = brief::summarize(&report)?;
                fs::write(
                    dir.join("review.short.json"),
                    serde_json::to_vec(&short).unwrap(),
                )?;
                short["file"] = json!("review.short.json");
                // The receipt lists them already.
                short.as_object_mut().unwrap().remove("hints");
                short.as_object_mut().unwrap().remove("plan");
                short.as_object_mut().unwrap().remove("concept");
                summary["review"] = short;
            }
            if survey.is_some() {
                summary["plan"] = report["plan"].clone();
            }
            if let Some(marks) = report.get("marks") {
                summary["marks"] = marks.clone();
            }
            if s.concept.is_some() {
                summary["concept"] = report["concept"].clone();
            }
            stage.finish()?;
            if args.stats {
                summary["time_us"]["review"] = json!((start.elapsed() - chunked).as_micros());
            }
            return Ok((summary, scene));
        }
        if s.only {
            let delta = s.delta && last.is_some();
            let side = args.tiles.filter(|_| !s.staged && !s.delta);
            let staging = plain
                .as_ref()
                .filter(|_| s.staged)
                .map(|look| (look, bounds));
            let report = animation
                .map(|a| a.run(Some(dir), &nav, false, true))
                .transpose()?;
            let actors = report.as_ref().and_then(godot::Actors::from_report);
            let grounds = godot::save(
                dir,
                &job,
                models,
                &batches,
                !delta,
                staging,
                (
                    actors.as_ref(),
                    ground.as_ref(),
                    (s.zones, &fallen),
                    &lamps,
                    &far,
                    side.map(|s| (s, distant.as_ref())),
                    marks.as_ref(),
                ),
            )?;
            if let Some((look, _)) = staging {
                summary["stage"] = json!({"camera":"TheoCamera","lights":look.lights.len(),"size":look.size,"full_detail":true,"lighting":"approximate"});
            }
            let mut names = vec!["world.tscn"];
            if !delta {
                names.push("world.gd");
            }
            if !kept {
                names.push("library.glb");
            }
            if !land.is_empty() {
                names.push("land.glb");
            }
            if actors.is_some() {
                names.extend(["actors.glb", "actors.gd"]);
            }
            names.extend(grounds.iter().map(String::as_str));
            summary["files"] = json!(names);
            if let Some(report) = report {
                summary["anima"] = report;
            }
            stage.finish()?;
            if args.stats {
                summary["time_us"]["write"] = json!((start.elapsed() - chunked).as_micros());
                summary["time_us"]["total"] = json!(start.elapsed().as_micros());
            }
            return Ok((summary, scene));
        }
        fs::write(dir.join("source.ths"), s.source)?;
    }
    if let Some(s) = studio_text {
        fs::write(dir.join("studio.json"), s)?;
    }
    let mut records = vec![];
    for p in batches.iter().flat_map(|b| &b.items) {
        for x in p.at.into_iter().chain([p.yaw, p.scale]) {
            records.extend(x.to_le_bytes());
        }
    }
    fs::write(dir.join("placements.bin"), &records)?;
    fs::write(dir.join("source.json"), text)?;
    let preview = studio
        .as_ref()
        .filter(|_| args.preview)
        .map(|l| (l, bounds));
    let (full, full_time) = snapshot(&files, &job, models, &batches, catalog, false, preview)?;
    // Identical layouts share all work, but the output files remain
    // independently editable. Counts alone cannot prove level equality.
    let (view, view_time) = if batches.iter().all(|b| b.choice == Some(0)) {
        let mut view = full.clone();
        fs::copy(dir.join("world.glb"), dir.join("view.glb"))?;
        view["file"] = json!("view.glb");
        if preview.is_some() {
            fs::copy(dir.join("world.png"), dir.join("view.png"))?;
            view["preview"]["file"] = json!("view.png");
            view["preview"]["reused_from"] = json!("world.png");
        }
        (view, std::time::Duration::ZERO)
    } else {
        snapshot(&files, &job, models, &batches, catalog, true, preview)?
    };
    let lib = dir.join("library.glb");
    let mut resources = files.prototypes(catalog, models)?;
    resources["file"] = json!("library.glb");
    resources["file_bytes"] = json!(fs::metadata(lib)?.len());
    let report = animation
        .map(|a| a.run(Some(dir), &nav, true, args.godot))
        .transpose()?;
    let godot = if args.godot {
        let actors = report.as_ref().and_then(godot::Actors::from_report);
        let zones = prepared.as_ref().map_or(&[][..], |p| p.zones);
        godot::save(
            dir,
            &job,
            models,
            &batches,
            true,
            None,
            (
                actors.as_ref(),
                ground.as_ref(),
                (zones, &fallen),
                &lamps,
                &far,
                args.tiles.map(|s| (s, distant.as_ref())),
                marks.as_ref(),
            ),
        )?;
        Some("world.tscn")
    } else {
        None
    };
    let colliders: usize = models
        .iter()
        .zip(&plan.counts)
        .map(|(m, n)| n * (m.boxes.len() + m.terrain.as_ref().map_or(0, |h| h.count())))
        .sum();
    let levels = models.iter().flat_map(|m| &m.levels);
    let sum = |key: &str| {
        levels
            .clone()
            .map(|l| l.report[key].as_u64().unwrap())
            .sum::<u64>()
    };
    let stats = json!({"triangles":catalog.triangles,"vertex_bytes":sum("vertex_bytes"),"index_bytes":sum("index_bytes"),
        "lru16_before":sum("lru16_before"),"lru16_after":sum("lru16_after"),"mesh_payload_bytes":catalog.bytes,
        "placement_bytes":records.len(),"colliders":colliders,"prototypes":models.len()});
    let mut answer = json!({"v":1,"kind":"world","theo":env!("CARGO_PKG_VERSION"),"ok":true,"written":true,"source":"source.json",
        "seed":job.seed,"chunk":job.chunk,"camera":job.view,"far":job.far,
        "coordinates":"metres Z up, positive yaw around Z, GLB and Godot use X Z -Y",
        "bounds":[bounds.min.to_array(),bounds.max.to_array()],"full":full,"view":view,"library":resources,"stats":stats,
        "godot":godot,"placements":{"file":"placements.bin","stride":20,"format":"little-endian float32 x y z yaw_degrees scale"}});
    if files.meshopt {
        answer["compression"] = json!("EXT_meshopt_compression");
    }
    if let Some(report) = report {
        if report["actor"].is_object() || report["duel"].is_object() {
            answer["full"]["file_bytes"] = json!(fs::metadata(dir.join("world.glb"))?.len());
            answer["full"]["environment"] = json!("environment.glb");
            answer["full"]["statistics_scope"] =
                json!("static environment; actors reported separately in anima");
        }
        summary["anima"] = report.clone();
        answer["anima"] = report;
    }
    for key in ["marks", "closed"] {
        if let Some(v) = summary.get(key) {
            answer[key] = v.clone();
        }
    }
    let mut manifest = answer.clone();
    manifest["prototypes"] = Value::Array(
        models
            .iter()
            .enumerate()
            .map(|(i, m)| describe(m, &job.prototypes[i].id, plan.counts[i]))
            .collect(),
    );
    manifest["batches"] = Value::Array(batches.iter().map(Batch::report).collect());
    fs::write(
        dir.join("world.json"),
        serde_json::to_vec_pretty(&manifest).unwrap(),
    )?;
    stage.finish()?;
    if args.stats {
        answer["time_us"] = json!({"plan":planned.as_micros(),"models":(built-planned).as_micros(),
        "partition":(chunked-built).as_micros(),"preview_full":full_time.as_micros(),"preview_view":view_time.as_micros(),"write":(start.elapsed()-chunked-full_time-view_time).as_micros(),"total":start.elapsed().as_micros()});
    }
    if prepared.is_some() {
        if args.stats {
            summary["time_us"] = answer["time_us"].take();
            if let Some(preview) = answer["full"].get("preview") {
                summary["preview"] = preview.clone();
            }
        }
        return Ok((summary, scene));
    }
    Ok((answer, scene))
}
