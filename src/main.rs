//! CLI boundary. All responses to modeling requests are one line of JSON.
mod agent;
mod canvas;
mod compact;
mod concept;
mod diagnostic;
mod document;
mod game;
mod generate;
mod hints;
mod info;
mod keep;
mod language;
mod meshopt;
mod model;
mod output;
mod report;
mod script;
mod sculpt;
mod stage;
mod stream;
mod world;

use clap::{Parser, Subcommand};
use diagnostic::{Diagnostic, Result};
use serde_json::{Value, json};
use std::fs::File;
use std::io::{self, IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const MAX_BYTES: usize = 8 * 1024 * 1024;
/// A script after its catalog lines and models are written out.
const MAX_EXPANDED: usize = 128 * 1024 * 1024;

#[derive(Debug, Parser)]
#[command(name = "theo", version, about, args_conflicts_with_subcommands = true)]
struct Cli {
    /// Compact program or JSON. Omit to read stdin.
    #[arg(conflicts_with = "file")]
    program: Option<String>,
    /// Read a program or JSON document from a file (- for stdin).
    #[arg(short, long)]
    file: Option<PathBuf>,
    /// Write all validated parts to .glb, .gltf, .obj, .stl or .png.
    #[arg(short, long)]
    out: Option<PathBuf>,
    #[command(flatten)]
    visual: output::Visual,
    /// Include measurements or a human-readable error message.
    #[arg(short, long)]
    stats: bool,
    /// Return one JSON value. See theo spec stats for fields.
    #[arg(short, long, conflicts_with_all=["stats","stream"])]
    metric: Option<String>,
    /// Process one stdin line per request, accepting literal edits between builds.
    #[arg(short='i', long, conflicts_with_all=["file","program"])]
    stream: bool,
    /// Retain up to N triangles of validated v3 nodes for the next -i request.
    #[arg(long, requires = "stream")]
    cache_tris: Option<usize>,
    /// Limit triangles before tessellation and in the finished result.
    #[arg(long)]
    max_tris: Option<usize>,
    /// Validate or migrate a primitive program to a v3 JSON graph without tessellation.
    #[arg(long,conflicts_with_all=["out","stream","stats","metric"])]
    plan: bool,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Report the versioned CLI contract, supported formats and resource limits.
    Info {
        /// Check the model, render, export, generator and agent paths in memory.
        #[arg(long)]
        check: bool,
        /// Enumerate local Vulkan adapters and check for hardware ray queries.
        #[arg(long)]
        devices: bool,
    },
    /// Print all defaults or selected topics, e.g. ops, split, repair or stats.
    Spec { topics: Vec<String> },
    /// Measure, correct and recheck a constrained model, using a local JSON job.
    Agent(Box<agent::Args>),
    /// Create an offline brush editor for a part and save editable v1 strokes.
    Sculpt(sculpt::Args),
    /// Optimize an asset, measure detail levels and export game-ready meshes.
    Game(Box<game::Args>),
    /// Generate an editable model, material look and connection data from a seeded recipe.
    Generate(Box<generate::Args>),
    /// Assemble reusable models and terrain into a chunked, instanced 3D scene.
    World(Box<world::Args>),
    /// Write one scene that streams several areas exported with --tiles.
    Join(world::join::Args),
    /// Compile or build a deterministic TheoScript area. See theo spec script.
    Script(Box<script::Args>),
    /// Save, inspect, check or combine exchangeable model libraries.
    Library(Box<script::library::Args>),
    /// Read compact diagnostics from an existing review.json or its folder.
    Review { file: PathBuf },
    /// Put a concept beside a finished picture and name the main differences.
    Concept(concept::Args),
    /// Losslessly pack or restore a Theo GLB with EXT_meshopt_compression.
    Meshopt(meshopt::Args),
}

/// Shape commands double as help topics. Keep one source for full and
/// targeted reference, including multiline topics such as transformations.
fn reference(topics: &[String]) -> Result<String> {
    let reference = format!(
        "{}\n{}",
        include_str!("spec.txt").trim_end(),
        language::FUNCTIONS
    );
    let spec = reference.trim_end();
    if topics.is_empty() {
        return Ok(spec.to_owned());
    }
    let mut keys = std::collections::BTreeSet::new();
    for (i, topic) in topics.iter().enumerate() {
        if !spec
            .lines()
            .any(|line| line.split_ascii_whitespace().next() == Some(topic))
        {
            return Err(Diagnostic::new(
                "topic",
                json!({"at":i,"try":"theo spec"}),
                "unknown reference topic",
            ));
        }
        keys.insert(topic.as_str());
    }
    Ok(spec
        .lines()
        .filter(|line| {
            line.split_ascii_whitespace()
                .next()
                .is_some_and(|key| keys.contains(key))
        })
        .collect::<Vec<_>>()
        .join("\n"))
}

/// The device for pictures: a flag wins, then the look. Without either, long
/// pictures go to a graphics card if there is one.
pub(crate) fn device(
    look: &mut theo_render::Look,
    flag: Option<&str>,
    text: Option<&str>,
) -> Result<()> {
    if let Some(device) = flag {
        look.device = device.parse()?;
        return Ok(());
    }
    let named = text
        .and_then(|t| serde_json::from_str::<serde_json::Value>(t).ok())
        .is_some_and(|v| v.get("device").is_some());
    if !named {
        look.hand_over();
    }
    Ok(())
}
fn read_limited(input: impl Read) -> Result<String> {
    read_up_to(input, MAX_BYTES)
}
fn read_up_to(input: impl Read, limit: usize) -> Result<String> {
    let mut buffer = Vec::new();
    input.take(limit as u64 + 1).read_to_end(&mut buffer)?;
    if buffer.len() > limit {
        return Err(Diagnostic::limit("bytes", limit));
    }
    utf8(buffer)
}
/// An expanded world of a file or standard input.
fn read_world(path: &Path) -> Result<String> {
    if path == Path::new("-") {
        return read_up_to(io::stdin().lock(), MAX_EXPANDED);
    }
    read_up_to(File::open(path)?, MAX_EXPANDED)
}

fn decode(buffer: Vec<u8>) -> Result<String> {
    if buffer.len() > MAX_BYTES {
        return Err(Diagnostic::limit("bytes", MAX_BYTES));
    }
    utf8(buffer)
}
fn utf8(buffer: Vec<u8>) -> Result<String> {
    String::from_utf8(buffer).map_err(|e| {
        Diagnostic::new(
            "utf8",
            json!({"at":e.utf8_error().valid_up_to()}),
            "expected UTF-8",
        )
    })
}

fn read_input(cli: &Cli) -> Result<String> {
    read_source(cli.program.as_deref(), cli.file.as_deref())
}
fn read_source(program: Option<&str>, file: Option<&Path>) -> Result<String> {
    if let Some(text) = program {
        if text.len() > MAX_BYTES {
            return Err(Diagnostic::limit("bytes", MAX_BYTES));
        }
        return Ok(text.to_owned());
    }
    if let Some(path) = file {
        if path != Path::new("-") {
            return read_limited(File::open(path)?);
        }
    } else if io::stdin().is_terminal() {
        return Err(Diagnostic::new(
            "input",
            json!({"try":"theo spec"}),
            "supply a program, -f FILE, or stdin",
        ));
    }
    read_limited(io::stdin().lock())
}

fn execute(cli: &Cli) -> Result<Value> {
    let target = output::prepare(cli)?;
    if cli.plan {
        let input = read_input(cli)?;
        return Ok(language::plan(&input, language::detect(&input)?, cli.max_tris)?.json());
    }
    let model::Build {
        scene,
        repairs,
        set,
    } = build(cli, &read_input(cli)?, None)?.0;
    // Validate the requested metric before replacing an existing file.
    let mut response = match cli.metric.as_deref() {
        Some("image") if output::wants_image(target.as_ref()) => Value::Null,
        Some(key) => report::Snapshot::of(
            scene.as_ref(),
            repairs,
            set,
            matches!(key, "edges" | "chamfers"),
        )
        .select(key)?,
        None if cli.stats => report::Snapshot::of(scene.as_ref(), repairs, set, false).full(),
        None => report::success(set, &repairs),
    };
    if let Some(scene) = scene
        .as_ref()
        .filter(|_| cli.metric.is_none() && set.is_none())
    {
        hints::object(scene).add(&mut response);
    }
    let image = output::export(scene.as_ref(), target.as_ref())?;
    if cli.stats {
        return Ok(output::with_image(response, image.as_ref()));
    }
    if cli.metric.as_deref() == Some("image") {
        if let Some(value) = image {
            return Ok(value);
        }
    }
    Ok(response)
}
fn build(
    cli: &Cli,
    input: &str,
    previous: Option<&language::Cache>,
) -> Result<(model::Build, Option<language::Cache>)> {
    build_with_limit(input, cli.max_tris, previous)
}

fn build_with_limit(
    input: &str,
    max_tris: Option<usize>,
    previous: Option<&language::Cache>,
) -> Result<(model::Build, Option<language::Cache>)> {
    let built = match language::detect(input)? {
        language::Input::Document => model::evaluate(document::parse(input)?, max_tris)?,
        language::Input::Compact(code) => model::evaluate(compact::parse(code)?, max_tris)?,
        form => {
            let graph = language::plan(input, form, max_tris)?;
            if let Some(cache) = previous {
                return graph.cached(cache);
            }
            graph.evaluate()?
        }
    };
    Ok((built, previous.map(language::Cache::cleared)))
}

fn emit(line: &str, status: u8) -> ExitCode {
    if writeln!(io::stdout().lock(), "{line}").is_err() {
        return ExitCode::from(3);
    }
    ExitCode::from(status)
}

fn main() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(e) if !e.use_stderr() => return emit(e.to_string().trim_end(), 0),
        Err(e) => {
            let why = e
                .to_string()
                .lines()
                .next()
                .unwrap_or_default()
                .chars()
                .take(128)
                .collect::<String>();
            return emit(&json!({"err":"cli","why":why}).to_string(), 2);
        }
    };
    if let Some(Command::Spec { topics }) = &cli.command {
        return match reference(topics) {
            Ok(s) => emit(&s, 0),
            Err(e) => emit(&e.render(false).to_string(), 2),
        };
    }
    let result = match &cli.command {
        Some(Command::Info { check, devices }) => Some(info::run(*check, *devices)),
        Some(Command::Agent(args)) => Some(agent::run(args)),
        Some(Command::Game(args)) => Some(game::run(args)),
        Some(Command::Sculpt(args)) => Some(sculpt::run(args)),
        Some(Command::Generate(args)) => Some(generate::run(args)),
        Some(Command::Meshopt(args)) => Some(meshopt::run(args)),
        Some(Command::World(args)) => Some(world::run(args)),
        Some(Command::Join(args)) => Some(world::join::run(args)),
        Some(Command::Library(args)) => Some(script::library::run(args)),
        Some(Command::Review { file }) => Some(world::brief::read(file)),
        Some(Command::Concept(args)) => Some(concept::run(args)),
        Some(Command::Script(args)) if args.interactive => return script::session(args),
        Some(Command::Script(args)) if args.unpack => match script::run(args) {
            Ok((serde_json::Value::String(text), status)) => return emit(&text, status),
            other => Some(other),
        },
        Some(Command::Script(args)) => Some(script::run(args)),
        _ => None,
    };
    if let Some(result) = result {
        return match result {
            Ok((answer, status)) => emit(&answer.to_string(), status),
            Err(error) => {
                let status = error.status;
                emit(&error.detail("v", 1).render(true).to_string(), status)
            }
        };
    }
    if cli.stream {
        return match stream::run(&cli, io::stdin().lock(), io::stdout().lock()) {
            Ok(status) => ExitCode::from(status),
            Err(error) => {
                let status = error.status;
                emit(&error.render(cli.stats).to_string(), status)
            }
        };
    }
    match execute(&cli) {
        Ok(response) => emit(&response.to_string(), 0),
        Err(e) => {
            let status = e.status;
            emit(&e.render(cli.stats).to_string(), status)
        }
    }
}
