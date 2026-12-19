//! Local, bounded model correction. Only this CLI boundary touches files.
//! The search takes plain data and a checkpoint hook, never a command string.
mod edit;
mod engine;
mod evidence;
mod job;
mod measurement;
mod search;

use crate::diagnostic::{Diagnostic, Result};
use crate::document::value::Object;
use crate::output::{self, Visual};
use engine::{Journal, Run};
use job::Job;
use serde_json::{Value, json};
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

pub(crate) fn limits() -> Value {
    json!({"job_bytes":job::MAX_BYTES,"goals":job::MAX_GOALS,"controls":job::MAX_KNOBS,"views":job::MAX_VIEWS,
        "steps":job::MAX_STEPS,"tokens":job::MAX_TOKENS,"ms":job::MAX_MS})
}

pub(crate) fn check_install() -> Result<bool> {
    let job = Job::parse(include_str!("../examples/agent/abstand.json"), None)?;
    let result = Run::solve(&job, None, None, |_| Ok(()))?;
    Ok(result.solved())
}

#[derive(Debug, clap::Args)]
pub struct Args {
    /// Version 1 JSON job file, or - for stdin.
    job: PathBuf,
    /// External model file instead of the model string in the job.
    #[arg(short, long)]
    file: Option<PathBuf>,
    /// Publish one solved .theo, .glb, .gltf, .obj, .stl or .png.
    #[arg(short, long)]
    out: Option<PathBuf>,
    /// Also allow publishing the best valid partial result at -o.
    #[arg(long, requires = "out")]
    best: bool,
    /// Include the best valid program in the JSON reply.
    #[arg(long)]
    source: bool,
    /// Include compact per-trial receipts and the initial measurements.
    #[arg(long)]
    trace: bool,
    /// Include measured runtime and replay statistics.
    #[arg(short, long)]
    stats: bool,
    /// Only measure the original design, without applying changes.
    #[arg(long,conflicts_with_all=["steps","resume"])]
    check: bool,
    /// Pause after at most this many new proposals.
    #[arg(long)]
    steps: Option<usize>,
    /// Create a new journal, updated atomically after each checked trial.
    #[arg(long, conflicts_with = "resume")]
    checkpoint: Option<PathBuf>,
    /// Verify a journal against this job, then continue and update it.
    #[arg(long)]
    resume: Option<PathBuf>,
    /// Create a new directory with report, models and fixed-camera PNGs.
    #[arg(long)]
    evidence: Option<PathBuf>,
    #[command(flatten)]
    visual: Visual,
}

fn parent(p: &Path) -> &Path {
    p.parent()
        .filter(|v| !v.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}
fn identity(p: &Path) -> Result<PathBuf> {
    let name = p
        .file_name()
        .ok_or_else(|| job::bad("path", "expected a file or directory name"))?;
    let full = if p.try_exists()? {
        p.canonicalize()?
    } else {
        parent(p).canonicalize()?.join(name)
    };
    #[cfg(windows)]
    let full = PathBuf::from(full.as_os_str().to_string_lossy().to_lowercase());
    Ok(full)
}
fn check_paths(a: &Args) -> Result<()> {
    let mut keys = Vec::new();
    for p in [Some(&a.job), a.file.as_ref(), a.visual.look.as_ref()]
        .into_iter()
        .flatten()
    {
        if p.as_path() != Path::new("-") {
            keys.push(identity(p)?);
        }
    }
    for p in [
        a.out.as_ref(),
        a.checkpoint.as_ref(),
        a.resume.as_ref(),
        a.evidence.as_ref(),
    ]
    .into_iter()
    .flatten()
    {
        let key = identity(p)?;
        if keys.contains(&key) {
            return Err(Diagnostic::new(
                "same_file",
                json!({}),
                "input, output, evidence and journal must differ",
            ));
        }
        keys.push(key);
        if (Some(p) == a.checkpoint.as_ref() || Some(p) == a.evidence.as_ref()) && p.try_exists()? {
            return Err(io::Error::from(io::ErrorKind::AlreadyExists).into());
        }
    }
    Ok(())
}

fn write(path: &Path, bytes: &[u8], create: bool) -> Result<()> {
    let mut tmp = tempfile::Builder::new()
        .prefix(".theo-")
        .tempfile_in(parent(path))?;
    tmp.write_all(bytes)?;
    tmp.flush()?;
    if create {
        tmp.persist_noclobber(path).map_err(|e| e.error)?;
    } else {
        tmp.persist(path).map_err(|e| e.error)?;
    }
    Ok(())
}

fn read_job(path: &Path) -> Result<String> {
    let input: Box<dyn Read> = if path == Path::new("-") {
        Box::new(io::stdin().lock())
    } else {
        Box::new(File::open(path)?)
    };
    let mut bytes = Vec::new();
    input
        .take(job::MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > job::MAX_BYTES {
        return Err(Diagnostic::limit("job bytes", job::MAX_BYTES));
    }
    crate::decode(bytes)
}

pub fn run(a: &Args) -> Result<(Value, u8)> {
    check_paths(a)?;
    let source_out = a.out.as_ref().is_some_and(|p| {
        p.extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("theo"))
    });
    let target = output::prepare_for(
        a.out.as_deref().filter(|_| !source_out),
        a.file.as_deref(),
        &a.visual,
    )?;
    let external = a
        .file
        .as_deref()
        .map(|p| {
            if p == Path::new("-") {
                return Err(job::bad("file", "only the job can be read from stdin"));
            }
            crate::read_limited(File::open(p)?)
        })
        .transpose()?;
    let job = Job::parse(&read_job(&a.job)?, external)?;
    let resume = if let Some(path) = &a.resume {
        let text = crate::read_limited(File::open(path)?)?;
        let Object(log): Object<Journal> = job::decode(&text, "resume")?;
        Some(log)
    } else {
        None
    };
    let steps = if a.check { Some(0) } else { a.steps };
    let mut first = a.checkpoint.is_some();
    let result = Run::solve(&job, resume, steps, |log| {
        if let Some(path) = a.checkpoint.as_deref().or(a.resume.as_deref()) {
            let bytes = serde_json::to_vec(log).expect("a finite, shallow journal");
            if bytes.len() > crate::MAX_BYTES {
                return Err(Diagnostic::limit("checkpoint bytes", crate::MAX_BYTES));
            }
            write(path, &bytes, first)?;
            first = false;
        }
        Ok(())
    })?;
    let mut answer = result.summary(&job, a.trace, a.stats);
    if a.source {
        answer["source"] = json!(result.text(&job));
    }
    if let Some(dir) = a.evidence.as_deref() {
        evidence::save(dir, &job, &result)?;
    }
    if let Some(out) = a.out.as_deref() {
        let publish = result.best.reading.valid() && (result.solved() || a.best);
        if publish {
            if source_out {
                write(out, result.text(&job).unwrap().as_bytes(), false)?;
            } else {
                let image = output::export(result.best.scene.as_ref(), target.as_ref())?;
                if a.stats {
                    answer = output::with_image(answer, image.as_ref());
                }
            }
        }
        answer["written"] = json!(publish);
    }
    Ok((answer, if result.solved() { 0 } else { 4 }))
}
