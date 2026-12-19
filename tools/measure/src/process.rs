//! End-to-end wall time and per-child peak RSS. No shell, polling or
//! tokenizer initialization inside the measured process or its parent.
use crate::{Case, Result, tokens::HEADER, verify};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::Command;

const PAIRED: &[&str] = &["cube", "offset", "pipe", "wheel", "wagon"];

#[derive(Debug, Serialize)]
struct Trial {
    wall_us: u64,
    rss_bytes: u64,
    glb_bytes: usize,
    file_index: usize,
    same_as_warmup: bool,
}

fn percentile(mut values: Vec<u64>, p: usize) -> u64 {
    values.sort_unstable();
    values[(values.len() * p).div_ceil(100) - 1]
}

fn stats(samples: &[Trial]) -> Value {
    let wall: Vec<_> = samples.iter().map(|t| t.wall_us).collect();
    let rss: Vec<_> = samples.iter().map(|t| t.rss_bytes).collect();
    json!({
        "median_us":percentile(wall.clone(),50),
        "p95_us":percentile(wall,95),
        "median_peak_rss_bytes":percentile(rss,50),
        "byte_identical":samples.iter().filter(|s|s.same_as_warmup).count(),
        "distinct_including_warmup":samples.iter().map(|t|t.file_index).max().unwrap()+1,
        "trials":samples
    })
}

fn blender(cmd: &mut Command, dir: &Path, c: &Case) {
    // Match the position-only export and apply evaluated modifiers.
    let footer = "\nbpy.ops.export_scene.gltf(filepath='x.glb',export_texcoords=False,export_normals=False,export_materials='NONE',export_apply=True)";
    cmd.arg("blender")
        .env("BLENDER_USER_CONFIG", dir.join("config"))
        .env("BLENDER_USER_EXTENSIONS", dir.join("extensions"))
        .args([
            "-b",
            "--factory-startup",
            "--threads",
            "1",
            "--python-exit-code",
            "1",
            "--python-expr",
        ])
        .arg(format!("{HEADER}{}{footer}", c.blender));
}

// The fixed cases are small. Keep real bytes so equality doesn't depend
// on a hash and we can verify every differing export after timing.
fn intern(files: &mut Vec<Vec<u8>>, bytes: Vec<u8>) -> usize {
    if let Some(i) = files.iter().position(|f| f == &bytes) {
        return i;
    }
    files.push(bytes);
    files.len() - 1
}

fn trial(mut cmd: Command, dir: &Path, files: &mut Vec<Vec<u8>>) -> Result<Trial> {
    cmd.current_dir(dir)
        .env("OMP_NUM_THREADS", "1")
        .env("OPENBLAS_NUM_THREADS", "1");
    let usage = cmd.output()?;
    if !usage.status.success() {
        return Err(format!("failed: {cmd:?}, {usage:?}").into());
    }
    let line = std::str::from_utf8(&usage.stdout)?;
    let (us, rss) = line.trim().split_once(' ').ok_or("invalid sample")?;
    let path = dir.join("x.glb");
    let bytes = fs::read(&path)?;
    // Only the file just created by this trial, in a private temporary directory.
    fs::remove_file(path)?;
    if bytes.len() < 28
        || !bytes.starts_with(b"glTF")
        || u32::from_le_bytes(bytes[8..12].try_into()?) as usize != bytes.len()
    {
        return Err("invalid or truncated GLB".into());
    }
    let glb_bytes = bytes.len();
    let file_index = intern(files, bytes);
    Ok(Trial {
        wall_us: us.parse()?,
        rss_bytes: rss.parse()?,
        glb_bytes,
        file_index,
        same_as_warmup: file_index == 0,
    })
}

fn host() -> Value {
    let read = |path: &str| {
        fs::read_to_string(path)
            .unwrap_or_default()
            .trim()
            .to_owned()
    };
    let cpu = read("/proc/cpuinfo")
        .lines()
        .find(|line| line.starts_with("model name"))
        .and_then(|line| line.split_once(':'))
        .map(|(_, v)| v.trim().to_owned());
    let affinity = read("/proc/self/status")
        .lines()
        .find(|line| line.starts_with("Cpus_allowed_list:"))
        .and_then(|line| line.split_once(':'))
        .map(|(_, v)| v.trim().to_owned());
    json!({"os":std::env::consts::OS,"arch":std::env::consts::ARCH,
        "cpu":cpu,"affinity":affinity,"kernel":read("/proc/sys/kernel/osrelease"),
        "cpu_limit":read("/sys/fs/cgroup/cpu.max"),"memory_limit":read("/sys/fs/cgroup/memory.max"),
        "load":read("/proc/loadavg").split_whitespace().take(3).collect::<Vec<_>>()})
}

pub fn measure(cases: &[Case], binary: &Path, paired: bool, reps: usize) -> Result<Value> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let executable = binary.canonicalize()?;
    let sampler = std::env::current_exe()?
        .with_file_name(format!("theo-sample{}", std::env::consts::EXE_SUFFIX));
    if !sampler.is_file() {
        return Err("build both measurement binaries with --release --bins".into());
    }
    let metadata = host();
    let mut rows = vec![];
    let mut ids = vec![];
    for c in cases
        .iter()
        .filter(|c| !paired || PAIRED.contains(&c.id.as_str()))
    {
        eprintln!("{} (one warm-up + {reps})", c.id);
        let mut files = [vec![], vec![]];
        let mut pairs = BTreeSet::new();
        let mut trials = [vec![], vec![]];
        for i in 0..=reps {
            let mut indices = [0; 2];
            for j in 0..if paired { 2 } else { 1 } {
                let engine = if paired { (i + j) % 2 } else { 0 };
                let mut cmd = Command::new(&sampler);
                if engine == 0 {
                    cmd.arg(&executable).args([&c.theo, "-o", "x.glb"]);
                } else {
                    blender(&mut cmd, root, c);
                }
                let result = trial(cmd, root, &mut files[engine])?;
                indices[engine] = result.file_index;
                if i > 0 {
                    trials[engine].push(result);
                }
            }
            pairs.insert(indices);
        }
        let mut row = json!({"id":c.id,"theo":stats(&trials[0])});
        if paired {
            for indices in pairs {
                let id = if indices == [0, 0] {
                    c.id.clone()
                } else {
                    format!("{}_{}_{}", c.id, indices[0], indices[1])
                };
                for (i, key) in ["theo", "blender"].iter().enumerate() {
                    fs::write(root.join(format!("{id}-{key}.glb")), &files[i][indices[i]])?;
                }
                ids.push(id);
            }
            row["blender"] = stats(&trials[1]);
        }
        rows.push(row);
    }
    let end = host();
    let validation = if paired {
        verify::compare_exports(root, &ids)?
    } else {
        Value::Null
    };
    Ok(json!({
        "scope":"Spawn through exit, position-only GLB, serial, one discarded warm-up per case and program, alternating order for pairs. Isolated sampler with wait4 peak RSS. Reimport of every distinct pair outside timing when paired.",
        "host":metadata,"end_load":end["load"],"repetitions":reps,
        "theo_bytes":fs::metadata(&executable)?.len(),
        "reimport":validation,"cases":rows
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nearest_rank_on_unsorted_samples() {
        assert_eq!(percentile(vec![6, 4, 8, 2, 1], 50), 4);
        assert_eq!(percentile((1..=21).rev().collect(), 95), 20);
    }

    #[test]
    fn every_distinct_export_gets_a_stable_index() {
        let mut files = vec![];
        for (byte, index) in [(1, 0), (2, 1), (3, 2), (1, 0), (3, 2), (2, 1)] {
            assert_eq!(intern(&mut files, vec![1, byte]), index);
        }
        assert_eq!(files.len(), 3);
    }
}
