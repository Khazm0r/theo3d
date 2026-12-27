//! Static scenes lower to world v1. Actors use CLI-bound files. Only an
//! explicit --anima-jobs also enables agent file and live studio operations.
pub(crate) mod anima;
pub(crate) mod build;
mod catalog;
pub(crate) mod compile;
mod finish;
pub(crate) mod library;
mod plan;
mod words;

use crate::keep::{Keep, Shelf};
use crate::{Diagnostic, Result, world};
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{self, BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Instant;

#[derive(Debug, Default, clap::Args)]
pub(crate) struct Args {
    /// UTF-8 area script or - for stdin.
    file: PathBuf,
    /// Bind an external GLB (ID=FILE). Repeat for the second fighter.
    #[arg(long)]
    actor: Vec<String>,
    /// Enable trusted Anima agent jobs, including file creation and live editing.
    #[arg(long)]
    anima_jobs: bool,
    /// Use a specific Anima 0.16 runtime instead of the bundled anima.mjs.
    #[arg(long)]
    anima_runtime: Option<PathBuf>,
    /// Load a portable model collection, optionally namespaced as NAME=FILE.thlib. Repeatable.
    #[arg(long, value_name = "FILE")]
    library: Vec<String>,
    /// Include compact model and view diagnostics in the receipt and review.short.json.
    #[arg(long, requires = "review")]
    brief: bool,
    /// New output directory. With -i each revision gets a new numbered child.
    #[arg(short,long, required_unless_present_any=["check","expand","unpack"], conflicts_with_all=["check","expand","unpack"])]
    out: Option<PathBuf>,
    /// Lossless GLB geometry compression. Requires EXT_meshopt_compression support.
    #[arg(long, requires = "out", conflicts_with_all=["godot_only","godot"])]
    pub(crate) meshopt: bool,
    /// Skip automatic PBR baking for a check or preview. Validate again without --draft before delivery.
    #[arg(long,conflicts_with_all=["expand","godot","godot_only","meshopt"])]
    draft: bool,
    /// Build and validate in memory.
    #[arg(long, conflicts_with = "expand")]
    check: bool,
    /// Write the validated world v1 document to stdout instead of a receipt.
    #[arg(long)]
    expand: bool,
    /// Print regular editable TheoScript after validating the complete area.
    #[arg(long,conflicts_with_all=["check","expand","draft","stats"])]
    pub(crate) unpack: bool,
    /// Include the Godot files in the full bundle.
    #[arg(long, requires = "out", conflicts_with = "godot_only")]
    godot: bool,
    /// Emit just world.tscn, world.gd and library.glb.
    #[arg(long, requires = "out", conflicts_with = "preview")]
    godot_only: bool,
    /// Leave the lamps out of the Godot scene, as before version 1.4.
    #[arg(long, requires = "out")]
    no_lights: bool,
    /// Split a large Godot scene into tiles of this many metres that load around the camera.
    #[arg(long, requires = "out", conflicts_with = "delta", value_name = "METRES", value_parser = world::tile_side)]
    tiles: Option<f64>,
    /// Three-file Godot inspection scene with camera, lights and full detail.
    #[arg(long, requires="out", conflicts_with_all=["preview","review","godot","godot_only","draft","meshopt"])]
    godot_stage: bool,
    #[arg(long, requires = "out", group = "images")]
    preview: bool,
    /// Two bounded full-geometry views and an image + model review, without GLBs.
    #[arg(long,requires="out",group="images",conflicts_with_all=["godot","godot_only","meshopt"])]
    review: bool,
    /// Reframe the second review around a named model and check its visibility.
    #[arg(long, requires = "review")]
    focus: Option<String>,
    /// Compare the main view with a PNG, JPEG or WebP concept in concept.png.
    #[arg(long, requires = "review", value_name = "PICTURE")]
    concept: Option<PathBuf>,
    /// Override the studio embedded in the script.
    #[arg(long, requires = "images")]
    look: Option<PathBuf>,
    #[arg(long,requires="images",value_parser=["cpu","gpu","auto"])]
    device: Option<String>,
    /// Keep a revision open and read one JSON edit per line.
    #[arg(short = 'i', long, requires = "out")]
    pub interactive: bool,
    /// After revision 0 omit the fixed Godot script and unchanged library.
    #[arg(long,requires_all=["interactive","godot_only"])]
    delta: bool,
    /// Add the way through all rooms, paths and shores for a walk in an engine.
    #[arg(long, conflicts_with_all = ["expand", "unpack", "review"])]
    route: bool,
    #[arg(short, long, conflicts_with = "expand")]
    stats: bool,
}

impl Args {
    /// One preview picture on a device.
    fn picture(device: &str) -> Self {
        Self {
            preview: true,
            device: Some(device.to_owned()),
            ..Self::default()
        }
    }
}

pub(crate) const OLD_RUNTIME: &str =
    "this Anima runtime cannot write figures for Godot, use a newer anima.mjs";
pub(crate) fn error(why: impl Into<String>) -> Diagnostic {
    Diagnostic::new("script", json!({}), why)
}

/// What the last start of the program has left for this script.
#[derive(Default)]
struct Past {
    memory: Arc<catalog::Memory>,
    world: world::Past,
}
impl Past {
    /// Fewer things than this are checked as fast as a file is read.
    const LEAST: usize = 500;

    fn open(file: &Path) -> Option<(Shelf, Self)> {
        let mut shelf = Shelf::new(file)?;
        let read = |body: Vec<u8>| {
            let from = &mut &body[..];
            let past = Self {
                memory: Arc::new(Keep::read(from)?),
                world: Keep::read(from)?,
            };
            from.is_empty().then_some(past)
        };
        let past = shelf.load().and_then(read);
        Some((shelf, past.unwrap_or_default()))
    }
    fn close(self, mut shelf: Shelf, last: Revision) {
        let world = last.built.past(self.world);
        if last.memory.len() < 8 && world.things() < Self::LEAST {
            return;
        }
        let mut body = vec![];
        last.memory.write(&mut body);
        world.write(&mut body);
        shelf.save(&body);
    }
}

struct Revision {
    /// Furnished rooms, for as long as the script stays open.
    memory: Arc<catalog::Memory>,
    templates: compile::Templates,
    built: world::Built,
}

fn execute(
    args: &Args,
    libs: &library::Library,
    script: &str,
    dest: &Path,
    prev: Option<&Revision>,
    past: Option<&Past>,
) -> Result<(Value, Revision)> {
    let t = Instant::now();
    if args.draft && !args.preview && !args.review && !args.check {
        return Err(error("--draft requires --check, --review or --preview"));
    }
    let old = prev.map(|p| &p.memory).or(past.map(|p| &p.memory));
    let memory =
        (args.interactive || past.is_some()).then(|| old.map_or_else(Arc::default, Arc::clone));
    let kept = memory.as_deref();
    let short = catalog::expand_with(script, &libs.styles, &|s| libs.expand(s), kept)?;
    let expanded = libs.expand(short)?;

    let (value, mut made) = execute_expanded(args, script, &expanded, dest, (prev, past), t)?;
    made.memory = memory.unwrap_or_default();
    Ok((value, made))
}

fn execute_expanded(
    args: &Args,
    script: &str,
    expanded: &catalog::Source<'_>,
    dest: &Path,
    (prev, past): (Option<&Revision>, Option<&Past>),
    t: Instant,
) -> Result<(Value, Revision)> {
    // A wrong path should not cost a full build.
    let concept = (args.concept.as_deref())
        .map(crate::concept::open)
        .transpose()?;
    let mut scene = compile::compile(
        expanded,
        args.interactive || past.is_some(),
        prev.map(|v| &v.templates),
        args.draft,
    )?;
    scene.check.route = args.route;
    if args.expand && scene.animation.is_some() {
        return Err(error(
            "world v1 cannot store animation instructions; use --unpack",
        ));
    }
    let binding = anima::Binding::bind(args, scene.animation)?;
    let dt = t.elapsed();
    let params = world::Args {
        job: args.file.clone(),
        out: dest.to_owned(),
        godot: args.godot || args.godot_only || args.godot_stage,
        no_lights: args.no_lights,
        tiles: args.tiles,
        meshopt: args.meshopt,
        preview: args.preview,
        device: args.device.clone(),
        look: args.look.clone(),
        stats: args.stats,
    };
    let none = world::Past::default();
    let data = world::Prepared {
        animation: binding.as_ref(),
        // Full exports should be editable without the original library paths.
        source: if expanded.linked {
            &expanded.text
        } else {
            script
        },
        world: &scene.world,
        studio: scene.studio.as_deref(),
        tags: &scene.tags,
        keys: scene.keys,
        cache: args.interactive || past.is_some(),
        past: past.map_or(&none, |p| &p.world),
        only: args.godot_only || args.godot_stage,
        staged: args.godot_stage,
        review: args.review,
        brief: args.brief,
        plan: scene.plan.as_ref(),
        zones: &scene.zones,
        concept: concept.as_ref(),
        focus: args.focus.as_deref().map(words::ident).transpose()?,
        quality: expanded.quality,
        draft: args.draft,
        delta: args.delta,
        check: args.check || args.expand || args.unpack,
        origins: &scene.locations.models,
        facts: &scene.check,
    };
    let (mut value, built) = world::execute(&params, Some(data), prev.map(|v| &v.built))
        .map_err(|e| scene.locations.explain(e, args.look.is_none()))?;
    if args.unpack {
        // A village shows its houses and streets, not the bricks of them.
        let text = (expanded.stage.as_ref()).map_or(&*expanded.text, |s| s.0.as_str());
        value = Value::String(text.trim_end().to_owned());
    } else if args.expand {
        value = serde_json::from_str(&scene.world).map_err(|_| error("invalid compiled source"))?;
    } else {
        if args.stats {
            value["time_us"]["compile"] = json!(dt.as_micros());
            value["time_us"]["total"] = json!(t.elapsed().as_micros());
            value["source_id"] = json!(env!("THEO_SOURCE_ID"));
            value["quality"] = json!(expanded.quality);
            value["unpacked_bytes"] = json!(expanded.text.len());
            value["script_bytes"] = json!(script.len());
            value["world_bytes"] = json!(scene.world.len());
        }
        if args.draft {
            value["draft"] = json!(true);
        }
        let stage = expanded.stage.as_ref().map(|s| s.1.clone());
        let mut places = stage.unwrap_or(json!([]));
        if let Some(list) = places.as_array_mut() {
            list.extend(scene.fewer);
            if expanded.stage.is_some() || !list.is_empty() {
                value["places"] = places;
            }
        }
        value["area"] = json!(scene.name);
    }
    Ok((
        value,
        Revision {
            memory: Arc::default(),
            templates: scene.templates,
            built,
        },
    ))
}

pub(crate) fn run(args: &Args) -> Result<(Value, u8)> {
    let text = crate::read_source(None, Some(&args.file))?;
    let past = Past::open(&args.file);
    let (v, made) = execute(
        args,
        &library::Library::load(&args.library)?,
        &text,
        args.out.as_deref().unwrap_or(Path::new("")),
        None,
        past.as_ref().map(|p| &p.1),
    )?;
    if let Some((shelf, past)) = past {
        past.close(shelf, made);
    }
    Ok((v, 0))
}
pub(crate) fn self_check() -> Result<()> {
    let program = "world Probe
bounce 2 0,1,4,1 sky=true
shaft 1,0,3 0,0,0 50
mat Rock 807060 detail=stone wear=.4 wet=0,.2 moss=.12
model Block at=0,0,0 bake=auto atlas=128
 boulder Rock .33,.36,.25 layers=2
end
model Bank at=0,0,0
 boulder Rock .24,.19,.16 at=.32,.13,0
 brook Water 0,1,0,1 0,-1,0,1 rocks=auto
 root Bark 1,1,1,.26 1,0,.4,.15 1,-1,.1,.05 around=auto forks=2 reach=.51
end";
    let args = Args {
        check: true,
        ..Default::default()
    };
    let libs = library::Library::default();
    let _ = execute(&args, &libs, program, Path::new(""), None, None)?;
    let _ = execute(
        &args,
        &libs,
        "world Study seed=6\nquality blockout\nprefab Beacon lamp at=0,0,0\nlighting overcast",
        Path::new(""),
        None,
        None,
    )?;
    let room = "world Room
plan room 4,6,3 eye=1.6
model Shell at=0,0
 box Stone 0,0,-.1 5,7,.2
 box Stone -2.1,0,1.5 .2,6,3
 box Stone 2.1,0,1.5 .2,6,3
 box Stone 0,3.1,1.5 4.4,.2,3
 box Stone 0,0,3.1 5,7,.2
end
camera 0,-2.8,1.6 0,3,1.5";
    let (receipt, _) = execute(&args, &libs, room, Path::new(""), None, None)?;
    if receipt["plan"]["built"][0] != 4. || receipt["plan"]["issues"] != json!([]) {
        return Err(error("room measurement failed"));
    }
    library::probe()
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Edit {
    Source(String),
    Append(String),
    Replace([String; 2]),
}

fn edit(src: &str, line: &[u8]) -> Result<String> {
    let cmd: Edit = serde_json::from_slice(line).map_err(|_| {
        error(r#"use {"source":"..."}, {"append":"..."} or {"replace":["unique text","new text"]}"#)
    })?;
    let s = match cmd {
        Edit::Source(value) => value,
        Edit::Append(value) => format!("{src}\n{value}"),
        Edit::Replace([old, new]) => {
            let Some(i) = src.find(&old) else {
                return Err(error("edit target missing"));
            };
            if old.is_empty()
                || src[i..]
                    .chars()
                    .next()
                    .is_some_and(|c| src[i + c.len_utf8()..].contains(&old))
            {
                return Err(error("edit target must be unique"));
            }
            src.replacen(&old, &new, 1)
        }
    };
    if s.len() > crate::MAX_BYTES {
        return Err(Diagnostic::limit("bytes", crate::MAX_BYTES));
    }
    Ok(s)
}

fn interact(args: &Args) -> Result<()> {
    if args.file == Path::new("-") {
        return Err(error("-i needs an initial script file"));
    }
    let root = args
        .out
        .as_ref()
        .ok_or_else(|| error("-i needs an output directory"))?;
    let mut source = crate::read_source(None, Some(&args.file))?;
    let libs = library::Library::load(&args.library)?;
    let stage = crate::stage::Stage::new(root)?;
    let past = Past::open(&args.file);
    let (mut receipt, mut last) = execute(
        args,
        &libs,
        &source,
        &stage.dir().join("0000"),
        None,
        past.as_ref().map(|p| &p.1),
    )?;
    receipt["revision"] = json!(0);
    stage.finish()?;
    let mut out = io::stdout().lock();
    writeln!(out, "{receipt}")?;
    out.flush()?;
    let mut input = io::stdin().lock();
    let mut revision = 1usize;
    loop {
        let mut bytes = Vec::new();
        if (&mut input)
            .take(crate::MAX_BYTES as u64 + 1)
            .read_until(b'\n', &mut bytes)?
            == 0
        {
            break;
        }
        if bytes.len() > crate::MAX_BYTES {
            return Err(Diagnostic::limit("bytes", crate::MAX_BYTES));
        }
        let result = edit(&source, &bytes).and_then(|next| {
            let (mut receipt, built) = execute(
                args,
                &libs,
                &next,
                &root.join(format!("{revision:04}")),
                Some(&last),
                None,
            )?;
            receipt["revision"] = json!(revision);
            revision += 1;
            source = next;
            last = built;
            Ok(receipt)
        });
        let value = result.unwrap_or_else(|e| e.detail("retained", revision - 1).render(true));
        writeln!(out, "{value}")?;
        out.flush()?;
    }
    if let Some((shelf, past)) = past {
        past.close(shelf, last);
    }
    Ok(())
}
pub(crate) fn session(args: &Args) -> ExitCode {
    match interact(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            let code = e.status;
            crate::emit(&e.render(true).to_string(), code)
        }
    }
}
