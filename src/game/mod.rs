//! A validated, named solid in, a self-contained set of game meshes out.
pub(crate) mod collision;
mod levels;
mod quality;
use crate::{Diagnostic, Result, read_limited, stage::Stage};
use serde_json::{Value, json};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::Instant;
use theo_io::{Format, Scene};
use theo_render::Look;

#[derive(Debug, clap::Args)]
pub(crate) struct Args {
    /// Compact program or JSON (defaults to stdin).
    #[arg(conflicts_with = "file")]
    program: Option<String>,
    /// Read source instead of an inline program. Use - for stdin.
    #[arg(short, long)]
    file: Option<PathBuf>,
    /// New directory. Its parent must already exist.
    #[arg(short, long)]
    out: PathBuf,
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
    /// Include rendered PNGs using the supplied look or a quick default.
    #[arg(long)]
    preview: bool,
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
    args: &'a Args,
}
impl Export<'_> {
    fn write(&self, scene: &Scene, index: usize, cap: usize, distance: f64) -> Result<Value> {
        let name = format!("lod{index}.glb");
        let (loss, views) = self.reference.compare((index != 0).then_some(scene))?;
        let mut bytes = Vec::new();
        let stats = theo_render::write_game_glb(scene, self.look, &mut bytes)?;
        fs::write(self.dir.join(&name), &bytes)?;
        let preview = if self.args.preview {
            let file = format!("lod{index}.png");
            theo_render::render(scene, self.look)?
                .write_png(File::create(self.dir.join(&file))?)?;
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
        let b = scene.bounds();
        Ok(json!({
            "level":index,"distance":distance,"file":name,"preview":preview,"cap":cap,
            "ok":failed.is_empty(),"missed":failed,"triangles":scene.size().triangles,"vertices":scene.size().vertices,
            "bounds":[b.min.to_array(),b.max.to_array()],"parts":details,"file_bytes":bytes.len(),
            "unique_meshes":stats.meshes,"stored_vertices":stats.vertices,"vertex_bytes":stats.vertex_bytes,
            "index_bytes":stats.index_bytes,"images":stats.images,"image_bytes":stats.image_bytes,
            "materials":stats.materials,"unused_vertices_removed":self.source.size().vertices-scene.size().vertices,
            "max_volume_change":max_change,"worst_loss":loss,"views":views
        }))
    }
}

pub(crate) fn run(args: &Args) -> Result<(Value, u8)> {
    let start = Instant::now();
    let stage = Stage::new(&args.out)?;
    let dir = stage.dir();
    let input = crate::read_source(args.program.as_deref(), args.file.as_deref())?;
    let built = crate::build_with_limit(&input, None, None)?.0;
    let source = built.scene.ok_or(theo_io::ExportError::EmptyResult)?;
    let distances = args.validate(&source)?;
    source.check_output(Format::Glb)?;
    let look = read_look(args.look.as_deref())?;
    let prepared = start.elapsed();
    let reference = quality::Reference::new(&source, args.resolution)?;
    let mut schedule = levels::Schedule::new(&source, args, &reference)?;
    let planned = start.elapsed();
    let export = Export {
        dir,
        source: &source,
        look: &look,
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
    let groups = collision::groups(&source, args.colliders);
    let collision = collision::write(&source, &groups, dir)?;
    let b = source.bounds();
    let godot = if args.godot {
        collision::godot(dir, &groups, (b.min + b.max) * 0.5, &distances)?;
        Some("asset.tscn")
    } else {
        None
    };
    let ok = levels.iter().all(|l| l["ok"] == true);
    let keep = ok || args.best;
    let mut manifest = json!({
        "v":1,"kind":"asset","theo":env!("CARGO_PKG_VERSION"),"ok":ok,"written":keep,
        "parts":source.parts().len(),"coordinates":"metres Z up, GLB and Godot use X Z -Y",
        "limits":{"max_volume":args.max_volume,"max_loss":args.max_loss,"resolution":args.resolution},
        "protected":args.keep,"xy_border":args.border,"levels":levels,"collision":collision,"godot":godot
    });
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
