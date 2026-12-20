//! A scene is a library plus placements. Do not copy tessellated models
//! into the per-object array, even for static snapshot exports.
mod godot;
mod layout;
use crate::{
    Diagnostic, Result,
    game::prototype::{Catalog, Model, Prototype},
    stage::Stage,
};
use layout::{Instance, Job};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;
use theo_geom::{Bounds, Vec3};
use theo_render::{LayoutGroup, LayoutNode};

const MAX_CHUNKS: usize = 4096;
const MAX_BATCHES: usize = 8192;

pub(crate) fn limits() -> Value {
    use crate::game::prototype::{EXPANDED, PAYLOAD, STORED};
    json!({"instances":layout::MAX_INSTANCES,"prototypes":layout::MAX_PROTOTYPES,"colliders":layout::MAX_COLLIDERS,
        "chunks":MAX_CHUNKS,"batches":MAX_BATCHES,"stored_triangles":STORED,
        "expanded_triangles":EXPANDED,"mesh_payload_bytes":PAYLOAD})
}

#[derive(Debug, clap::Args)]
pub(crate) struct Args {
    /// Version 1 world job. Pass - to read stdin.
    job: PathBuf,
    /// New directory. Parent must already exist.
    #[arg(short, long)]
    out: PathBuf,
    /// Add a portable Godot 4 MultiMesh scene and static collision resources.
    #[arg(long)]
    godot: bool,
    /// Trace both full-detail and distance-selected layouts.
    #[arg(long)]
    preview: bool,
    /// Render device. The default is cpu. GPU requires Vulkan ray queries.
    #[arg(long, requires = "preview", value_parser = ["cpu", "gpu", "auto"])]
    device: Option<String>,
    /// Optional studio look. Camera position is specified by the job's view.
    #[arg(long, requires = "preview")]
    look: Option<PathBuf>,
    /// Include wall times on stdout only.
    #[arg(short, long)]
    stats: bool,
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
struct Batch {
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
                object_id: (self.first + i + 1) as u16,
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

fn partition(job: &Job, models: &[Model], instances: Vec<Instance>) -> Result<Vec<Batch>> {
    let mut groups = BTreeMap::<([i32; 2], usize), (Bounds, Vec<Instance>)>::new();
    let mut cells = BTreeSet::new();
    for p in instances {
        let bounds = p
            .bounds(models[p.model].bounds)
            .map_err(|e| e.detail("prototype", p.model))?;
        let center = (bounds.min + bounds.max) * 0.5;
        let cell = [center.x, center.y].map(|v| (v / job.chunk).floor() as i32);
        cells.insert(cell);
        let pair = groups
            .entry((cell, p.model))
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
    for ((cell, model), (bounds, items)) in groups {
        let center = ((bounds.min + bounds.max) * 0.5).as_vec3();
        let delta = (bounds.max - center.as_dvec3()).max(center.as_dvec3() - bounds.min);
        let radius = (delta.length() * (1. + 2. * f32::EPSILON as f64)) as f32;
        let distance = (point(job.view).as_vec3().distance(center) - radius).max(0.);
        let choice = (distance < job.far).then(|| {
            models[model]
                .levels
                .partition_point(|l| l.distance <= distance)
                - 1
        });
        let count = items.len();
        result.push(Batch {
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

fn snapshot(
    dir: &Path,
    job: &Job,
    models: &[Model],
    batches: &[Batch],
    catalog: &Catalog,
    view: bool,
    preview: Option<(&theo_render::Look, Bounds)>,
) -> Result<(Value, std::time::Duration)> {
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
        let mut out = BufWriter::new(File::create(&path)?);
        report["resources"] = catalog.library.write(&groups, &mut out)?;
        out.flush()?;
        report["file"] = json!(name);
        report["file_bytes"] = json!(fs::metadata(path)?.len());
        if let Some((look, bounds)) = preview {
            let begin = Instant::now();
            let file = if view { "view.png" } else { "world.png" };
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

fn describe(m: &Model, id: &str, count: usize) -> Value {
    let levels: Vec<_> = m.levels.iter().map(|l| &l.report).collect();
    let boxes: Vec<_> = m
        .boxes
        .iter()
        .map(|b| {
            let (c, s) = b.shape();
            json!({"center":c.to_array(),"size":s.to_array()})
        })
        .collect();
    let terrain=m.terrain.as_ref().map(|h|json!({"width":h.side,"center":h.center.to_array(),"step":h.step,"heights":h.heights,"rows":"Godot +Z, columns +X"}));
    json!({"id":id,"count":count,"parts":m.parts,"bounds":[m.bounds.min.to_array(),m.bounds.max.to_array()],"levels":levels,"boxes":boxes,"heightmap":terrain})
}

pub(crate) fn run(args: &Args) -> Result<(Value, u8)> {
    let start = Instant::now();
    let stage = Stage::new(&args.out)?;
    let dir = stage.dir();
    let text = crate::read_source(None, Some(&args.job))?;
    let mut job: Job = crate::generate::parse_job(&text)?;
    let plan = job.plan()?;
    let studio = if args.preview {
        let mut look = if let Some(path) = &args.look {
            let s = crate::read_limited(File::open(path)?)?;
            fs::write(dir.join("studio.json"), &s)?;
            theo_render::Look::parse(&s)?
        } else {
            theo_render::Look {
                size: [768, 432],
                samples: 4,
                ..Default::default()
            }
        };
        if let Some(device) = &args.device {
            look.device = device.parse()?;
        }
        if look.camera.from.is_some()
            || look
                .camera
                .eye
                .is_some_and(|p| p.map(|x| x as f32) != job.view)
        {
            return Err(fail("look.camera", "camera position comes from view"));
        }
        look.camera.eye = Some(job.view.map(f64::from));
        if look.camera.height.is_none() && look.camera.fov.is_none() {
            look.camera.fov = Some(42.);
        }
        Some(look)
    } else {
        None
    };
    let planned = start.elapsed();
    let (catalog, models) = Catalog::build(&job.prototypes, &plan.counts)?;
    let built = start.elapsed();
    let batches = partition(&job, &models, plan.instances)?;
    let bounds = batches
        .iter()
        .map(|b| b.bounds)
        .reduce(Bounds::union)
        .unwrap();
    let chunked = start.elapsed();
    let mut records = vec![];
    for p in batches.iter().flat_map(|b| &b.items) {
        for x in p.at.into_iter().chain([p.yaw, p.scale]) {
            records.extend(x.to_le_bytes());
        }
    }
    fs::write(dir.join("placements.bin"), &records)?;
    fs::write(dir.join("source.json"), &text)?;
    let preview = studio.as_ref().map(|l| (l, bounds));
    let (full, full_time) = snapshot(dir, &job, &models, &batches, &catalog, false, preview)?;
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
        snapshot(dir, &job, &models, &batches, &catalog, true, preview)?
    };
    let lib = dir.join("library.glb");
    let mut resources = catalog.library.write_prototypes(File::create(&lib)?)?;
    resources["file"] = json!("library.glb");
    resources["file_bytes"] = json!(fs::metadata(lib)?.len());
    let godot = if args.godot {
        godot::save(dir, &job, &models, &batches)?;
        Some("world.tscn")
    } else {
        None
    };
    let colliders: usize = models
        .iter()
        .zip(&plan.counts)
        .map(|(m, n)| n * (m.boxes.len() + usize::from(m.terrain.is_some())))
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
    Ok((answer, 0))
}
