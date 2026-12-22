//! A validated, named solid in, a self-contained set of game meshes out.
pub(crate) mod collision;
mod levels;
pub(crate) mod prototype;
mod quality;
use crate::{Diagnostic, Result, read_limited, stage::Stage};
use serde_json::{Value, json};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::Instant;
use theo_io::{Format, Scene};
use theo_render::Look;

#[derive(Debug, Clone, Default, clap::Args)]
pub(crate) struct Args {
    /// Compact program or JSON (defaults to stdin).
    #[arg(conflicts_with = "file")]
    program: Option<String>,
    /// Read source instead of an inline program. Use - for stdin.
    #[arg(short, long)]
    file: Option<PathBuf>,
    /// Generate the source and materials from a versioned recipe in one step.
    #[arg(long,conflicts_with_all=["file","program"])]
    recipe: Option<PathBuf>,
    /// New directory. Its parent must already exist.
    #[arg(short, long)]
    out: PathBuf,
    /// Lossless GLB geometry compression. Requires EXT_meshopt_compression support.
    #[arg(long, conflicts_with = "godot")]
    pub(crate) meshopt: bool,
    /// Up to seven decreasing triangle caps after the complete level.
    #[arg(long, value_delimiter = ',')]
    lod: Vec<usize>,
    /// Increasing switch distances in metres. Defaults to 4,8,... times the diagonal.
    #[arg(long, value_delimiter = ',')]
    distances: Vec<f64>,
    /// Conservative collision boxes. Use 0 for none.
    #[arg(long, default_value_t = 4)]
    colliders: usize,
    /// Preserve these part ids without simplification.
    #[arg(long, value_delimiter = ',')]
    keep: Vec<String>,
    /// Protect all boundary points on the four XY sides of these parts.
    #[arg(long, value_delimiter = ',')]
    border: Vec<String>,
    /// Maximum relative change in volume per part.
    #[arg(long, default_value_t = 0.06)]
    max_volume: f64,
    /// Maximum silhouette loss (symmetric difference divided by union).
    #[arg(long, default_value_t = 0.08)]
    max_loss: f64,
    /// Pixels per side for four fixed orthographic checks (64..512).
    #[arg(long, default_value_t = 192)]
    resolution: u32,
    /// Material and render settings from a look file.
    #[arg(long)]
    look: Option<PathBuf>,
    /// Unwrap surfaces and bake a shared square RGB atlas (power of two, 32..2048).
    #[arg(long, conflicts_with = "texture_size")]
    atlas: Option<u32>,
    /// Project source normals and procedural bump onto each level's tangent space.
    #[arg(long, requires = "atlas")]
    bake_normals: bool,
    /// Optional high-resolution program or JSON model. Part ids must match the target.
    #[arg(long, requires = "bake_normals")]
    high: Option<PathBuf>,
    /// Maximum distance in each direction, metres. Default 10% of each high part's diagonal.
    #[arg(long, requires = "bake_normals")]
    cage: Option<f64>,
    /// Limit the fraction of unprojected texels (0..1, default 0.02).
    #[arg(long, requires = "bake_normals")]
    max_miss: Option<f64>,
    /// Protected pixels around each UV island (1..8, default 2).
    #[arg(long, requires = "atlas")]
    padding: Option<u32>,
    /// Limit individual tiled textures (power of two, 16..1024).
    #[arg(long)]
    texture_size: Option<u32>,
    /// Reject any UV triangle below this area in texels squared.
    #[arg(long, requires = "atlas")]
    min_uv_area: Option<f64>,
    /// Limit sampled RMS colour error in sRGB (0..1).
    #[arg(long, default_value_t = 0.1)]
    max_color_error: f64,
    /// Include rendered PNGs using the supplied look or a quick default.
    #[arg(long)]
    preview: bool,
    /// Render device. The default is cpu. GPU requires Vulkan ray queries.
    #[arg(long, requires = "preview", value_parser = ["cpu", "gpu", "auto"])]
    device: Option<String>,
    /// Include a Godot 4 scene, distance selector and static collision shapes.
    #[arg(long)]
    godot: bool,
    /// Keep a geometrically valid result that missed a requested cap or silhouette threshold.
    #[arg(long)]
    best: bool,
    /// Add wall times to stdout. Never stored in the deterministic manifest.
    #[arg(short, long)]
    stats: bool,
}

const MAX_MISS: f64 = 0.02;

fn with_bake(
    materials: theo_render::GameMaterials,
    source: &Scene,
    high: Option<&str>,
    cage: Option<f64>,
    max_miss: Option<f64>,
) -> Result<theo_render::GameMaterials> {
    if max_miss.is_some_and(|x| !(0.0..=1.0).contains(&x)) {
        return Err(invalid("max_miss", "expected a fraction from 0 to 1"));
    }
    let separate = high
        .map(|text| {
            crate::build_with_limit(text, None, None)?
                .0
                .scene
                .ok_or_else(|| Diagnostic::from(theo_io::ExportError::EmptyResult))
        })
        .transpose()?;
    Ok(materials.with_normal_bake(separate.as_ref().unwrap_or(source), cage)?)
}

fn invalid(field: &str, why: &str) -> Diagnostic {
    Diagnostic::new("game", json!({"field":field}), why)
}
impl Args {
    fn validate(&self, scene: &Scene) -> Result<Vec<f64>> {
        let mut last = scene.size().triangles;
        if self.lod.len() > 7 {
            return Err(Diagnostic::limit("levels", 8));
        }
        for &cap in &self.lod {
            if cap == 0 || cap >= last {
                return Err(invalid(
                    "lod",
                    "expected positive decreasing caps below the source triangle count",
                )
                .detail("below", last));
            }
            last = cap;
        }
        let b = scene.bounds();
        let distances = if self.distances.is_empty() {
            let unit = (b.max - b.min).length();
            (0..self.lod.len())
                .map(|i| unit * ((4 << i) as f64))
                .collect()
        } else {
            self.distances.clone()
        };
        if distances.len() != self.lod.len()
            || distances
                .iter()
                .any(|d| !(*d as f32).is_finite() || *d as f32 <= 0.)
            || distances.windows(2).any(|p| p[0] as f32 >= p[1] as f32)
        {
            return Err(invalid(
                "distances",
                "expected one increasing, positive distance per cap",
            ));
        }
        if self.min_uv_area.is_some_and(|x| !x.is_finite() || x < 0.) {
            return Err(invalid("min_uv_area", "expected a nonnegative pixel area"));
        }
        if !(0.0..=1.0).contains(&self.max_color_error) {
            return Err(invalid(
                "max_color_error",
                "expected a fraction from 0 to 1",
            ));
        }
        if self.colliders > 256 {
            return Err(Diagnostic::limit("colliders", 256));
        }
        if !(64..=512).contains(&self.resolution) {
            return Err(invalid("resolution", "expected 64..512"));
        }
        for (field, v) in [("max_loss", self.max_loss), ("max_volume", self.max_volume)] {
            if !(0.0..=1.0).contains(&v) {
                return Err(invalid(field, "expected a fraction from 0 to 1"));
            }
        }
        for (field, ids) in [("keep", &self.keep), ("border", &self.border)] {
            for id in ids {
                if !scene.parts().iter().any(|p| p.id == *id) {
                    return Err(invalid(field, "unknown part").detail("id", id.clone()));
                }
            }
        }
        Ok(distances)
    }
}

pub(crate) fn read_look(path: Option<&Path>) -> Result<Look> {
    Ok(if let Some(p) = path {
        Look::parse(&read_limited(File::open(p)?)?)?
    } else {
        Look {
            size: [640, 480],
            samples: 8,
            ..Default::default()
        }
    })
}

struct Export<'a> {
    dir: &'a Path,
    source: &'a Scene,
    reference: &'a quality::Reference,
    look: &'a Look,
    materials: theo_render::GameMaterials,
    args: &'a Args,
}
impl Export<'_> {
    fn write(&self, scene: &Scene, index: usize, cap: usize, distance: f64) -> Result<Value> {
        let name = format!("lod{index}.glb");
        let (loss, views) = self.reference.compare((index != 0).then_some(scene))?;
        let mut bytes = Vec::new();
        let (mut stats, rendered) = self.materials.write_with_preview(
            scene,
            &mut bytes,
            self.args.preview.then_some(self.look),
        )?;
        if let Some(png) = stats.atlas_png.take() {
            let file = format!("lod{index}-atlas.png");
            fs::write(self.dir.join(&file), png)?;
            stats.atlas["file"] = json!(file);
        }
        if let (Some(png), Some(map)) = (stats.normal_png.take(), stats.normal_map.as_mut()) {
            let file = format!("lod{index}-normal.png");
            fs::write(self.dir.join(&file), png)?;
            map["file"] = json!(file);
        }
        let plain = bytes.len();
        if self.args.meshopt {
            bytes = theo_io::meshopt::pack(&bytes)?;
        }
        fs::write(self.dir.join(&name), &bytes)?;
        let mut renderer = None;
        let preview = if let Some(image) = rendered {
            let file = format!("lod{index}.png");
            image.write_png(File::create(self.dir.join(&file))?)?;
            if self.look.device != theo_render::Device::Cpu {
                renderer = Some(image.renderer().clone());
            }
            Some(file)
        } else {
            None
        };
        let mut max_change = 0f64;
        let mut details = vec![];
        for (i, p) in scene.parts().iter().enumerate() {
            let m = p.solid.metrics();
            let original = self.source.parts()[i].solid.metrics();
            let change = m.volume / original.volume - 1.;
            max_change = max_change.max(change.abs());
            details.push(json!({"id":p.id,"mesh":stats.mesh_indices[i],"material":stats.bindings[i],"triangles":m.size.triangles,
                "volume_delta":change,"genus":m.genus,"cavity":scene.role(i).is_some_and(|r|r.cavity)}));
        }
        let mut failed = vec![];
        if scene.size().triangles > cap {
            failed.push("triangles");
        }
        if loss > self.args.max_loss {
            failed.push("silhouette");
        }
        if max_change > self.args.max_volume {
            failed.push("volume");
        }
        if self
            .args
            .min_uv_area
            .is_some_and(|limit| stats.atlas["min_triangle_pixels"].as_f64().unwrap_or(0.) < limit)
        {
            failed.push("uv_area");
        }
        if stats.normal_map.as_ref().is_some_and(|b| {
            b["miss_rate"].as_f64().unwrap() > self.args.max_miss.unwrap_or(MAX_MISS)
        }) {
            failed.push("normal_miss");
        }
        if stats.color_rmse > self.args.max_color_error {
            failed.push("color");
        }
        let b = scene.bounds();
        let mut report = json!({
            "atlas":stats.atlas,"textures":stats.textures,"color_rmse":stats.color_rmse,
            "level":index,"distance":distance,"file":name,"preview":preview,"cap":cap,
            "ok":failed.is_empty(),"missed":failed,"triangles":scene.size().triangles,"vertices":scene.size().vertices,
            "bounds":[b.min.to_array(),b.max.to_array()],"parts":details,"file_bytes":bytes.len(),
            "unique_meshes":stats.meshes,"stored_vertices":stats.vertices,"vertex_bytes":stats.vertex_bytes,
            "index_bytes":stats.index_bytes,"images":stats.images,"image_bytes":stats.image_bytes,
            "materials":stats.materials,"unused_vertices_removed":self.source.size().vertices-scene.size().vertices,
            "max_volume_change":max_change,"worst_loss":loss,"views":views
        });
        if self.args.meshopt {
            report["meshopt"] = json!({"uncompressed_bytes":plain});
        }
        if let Some(map) = stats.normal_map {
            report["normal_map"] = map;
        }
        if let Some(renderer) = renderer {
            report["renderer"] = renderer;
        }
        Ok(report)
    }
}

pub(crate) fn run(args: &Args) -> Result<(Value, u8)> {
    let start = Instant::now();
    let stage = Stage::new(&args.out)?;
    let dir = stage.dir();
    let generated = args
        .recipe
        .as_deref()
        .map(crate::generate::Recipe::from_path)
        .transpose()?;
    let mut args = args.clone();
    let source = if let Some(g) = &generated {
        for id in &g.border {
            if !args.border.contains(id) {
                args.border.push(id.clone());
            }
        }
        g.scene()?
    } else {
        let input = crate::read_source(args.program.as_deref(), args.file.as_deref())?;
        crate::build_with_limit(&input, None, None)?
            .0
            .scene
            .ok_or(theo_io::ExportError::EmptyResult)?
    };
    let args = &args;
    let distances = args.validate(&source)?;
    source.check_output(Format::Glb)?;
    let look_text = args
        .look
        .as_deref()
        .map(|p| read_limited(File::open(p)?))
        .transpose()?;
    let mut look = match (look_text.as_deref(), &generated) {
        (Some(text), _) => Look::parse(text)?,
        (None, Some(g)) => Look::parse(&g.look)?,
        _ => read_look(None)?,
    };
    if let Some(device) = &args.device {
        look.device = device.parse()?;
    }
    let atlas = args.atlas.map(|size| theo_render::AtlasOptions {
        size,
        padding: args.padding.unwrap_or(2),
    });
    let materials = theo_render::GameMaterials::new(&source, &look, atlas, args.texture_size)?;
    let materials = if args.bake_normals {
        let high = args
            .high
            .as_deref()
            .map(|p| crate::read_source(None, Some(p)))
            .transpose()?;
        with_bake(
            materials,
            &source,
            high.as_deref(),
            args.cage,
            args.max_miss,
        )?
    } else {
        materials
    };
    let prepared = start.elapsed();
    let reference = quality::Reference::new(&source, args.resolution)?;
    let mut schedule = levels::Schedule::new(&source, args, &reference)?;
    let planned = start.elapsed();
    let export = Export {
        dir,
        source: &source,
        look: &look,
        materials,
        reference: &reference,
        args,
    };
    let mut levels = vec![export.write(&source, 0, source.size().triangles, 0.)?];
    let mut current = source.clone();
    let mut reduce_time = std::time::Duration::ZERO;
    for (i, (&cap, &distance)) in args.lod.iter().zip(&distances).enumerate() {
        let clock = Instant::now();
        current = schedule.level(cap, &current)?;
        reduce_time += clock.elapsed();
        let mut level = export.write(&current, i + 1, cap, distance)?;
        level["constrained"] = json!(schedule.blocked());
        levels.push(level);
    }
    let terrain = generated
        .as_ref()
        .and_then(|g| g.terrain_cells)
        .filter(|_| args.colliders > 0)
        .map(|cells| {
            collision::HeightField::from_terrain(&source, cells)
                .on(generated.as_ref().and_then(|g| g.floor.as_ref()))
        });
    let groups = collision::groups(
        &source,
        if terrain.is_some() { 0 } else { args.colliders },
        generated.as_ref().and_then(|g| g.opening()),
    )?;
    let collision = if let Some(h) = &terrain {
        h.save(dir)?
    } else {
        collision::write(&source, &groups, dir, args.meshopt)?
    };
    let b = source.bounds();
    let godot = if args.godot {
        collision::godot(
            dir,
            &groups,
            terrain.as_ref(),
            (b.min + b.max) * 0.5,
            &distances,
        )?;
        Some("asset.tscn")
    } else {
        None
    };
    let ok = levels.iter().all(|l| l["ok"] == true);
    let keep = ok || args.best;
    let mut manifest = json!({
        "v":1,"kind":"asset","theo":env!("CARGO_PKG_VERSION"),"ok":ok,"written":keep,
        "parts":source.parts().len(),"coordinates":"metres Z up, GLB and Godot use X Z -Y",
        "limits":{"min_uv_area":args.min_uv_area,"max_color_error":args.max_color_error,"max_volume":args.max_volume,"max_loss":args.max_loss,"resolution":args.resolution},
        "protected":args.keep,"xy_border":args.border,"levels":levels,"collision":collision,"godot":godot
    });
    if args.bake_normals {
        manifest["limits"]["max_miss"] = json!(args.max_miss.unwrap_or(MAX_MISS));
    }
    if let Some(g) = generated {
        manifest["generated"] = g.meta.clone();
        if keep {
            g.save(dir, &source)?;
            if let Some(text) = look_text {
                fs::write(dir.join("look.json"), text)?;
            }
        }
    }
    if keep {
        fs::write(
            dir.join("asset.json"),
            serde_json::to_vec_pretty(&manifest).unwrap(),
        )?;
        stage.finish()?;
    }
    if args.stats {
        manifest["time_us"] = json!({"prepare":prepared.as_micros(),"reference_and_plan":(planned-prepared).as_micros(),
            "reduce":reduce_time.as_micros(),"total":start.elapsed().as_micros()});
    }
    Ok((manifest, if ok { 0 } else { 4 }))
}
