//! Opt-in, local inspection of the original and the returned model. Make
//! evidence outside the measured search. Never load a target from JSON.
use super::{Job, Run, measurement};
use crate::diagnostic::Result;
use serde_json::{Value, json};
use std::{fs, io, path::Path};
use theo_io::Scene;
use theo_render::Pass;

fn views(dir: &Path, job: &Job, tag: &str, scene: &Scene) -> Result<Value> {
    let mut frames = json!({});
    for (name, v) in &job.views {
        let mut look = measurement::look(name, v)?;
        let mut files = json!({});
        for pass in [Pass::Id, Pass::Beauty] {
            look.pass = pass;
            if pass == Pass::Beauty {
                look.samples = 8;
            }
            let image = theo_render::render(scene, &look)?;
            let filename = format!("{tag}-{name}-{}.png", pass.name());
            let mut buffer = vec![];
            image.write_png(&mut buffer)?;
            fs::write(dir.join(&filename), buffer)?;
            files[pass.name()] = json!(filename);
        }
        frames[name] = files;
    }
    Ok(json!({"views":frames,"id_from_1":scene.parts().iter().map(|p|&p.id).collect::<Vec<_>>()}))
}
pub(super) fn save(dest: &Path, job: &Job, run: &Run) -> Result<()> {
    let temp = tempfile::Builder::new()
        .prefix(".theo-inspect-")
        .tempdir_in(super::parent(dest))?;
    let dir = temp.path();
    let mut report = run.summary(job, true, false);
    report["goals"] = Value::Array(job.goals.iter().map(|g| json!(g.spec)).collect());
    report["views"] = json!(job.views);
    fs::write(dir.join("input.theo"), &job.source)?;
    if run.history.points[0].reading.valid() {
        let build = crate::build_with_limit(&job.source, Some(job.max_tris), None)?.0;
        if let Some(scene) = build.scene.as_ref() {
            report["input_images"] = views(dir, job, "input", scene)?;
        }
    }
    if let Some(scene) = run.best.scene.as_ref() {
        fs::write(
            dir.join("best.theo"),
            run.text(job).expect("measured scene"),
        )?;
        report["best_images"] = views(dir, job, "best", scene)?;
    }
    fs::write(
        dir.join("report.json"),
        serde_json::to_vec_pretty(&report).expect("finite report"),
    )?;
    if dest.try_exists()? {
        return Err(io::Error::from(io::ErrorKind::AlreadyExists).into());
    }
    fs::rename(dir, dest)?;
    let _ = temp.keep();
    Ok(())
}
