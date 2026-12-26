//! One scene for several areas side by side. Each was exported on its own with
//! `--tiles`, only their places are read here.
use super::{Path, Result, Value, fs, json};
use crate::Diagnostic;
use std::fmt::Write as _;
use std::path::PathBuf;

#[derive(Debug, clap::Args)]
pub(crate) struct Args {
    /// Folder whose subfolders are exports with --tiles. Gets world.tscn.
    folder: PathBuf,
}

/// Metres that the camera can go while an area is read.
const AHEAD: f64 = 200.;

fn wrong(at: &Path, why: &str) -> Diagnostic {
    Diagnostic::new("join", json!({"at":at.display().to_string()}), why)
}
/// The numbers behind `key` in the first node of a scene.
fn numbers(scene: &str, key: &str) -> Option<Vec<f64>> {
    let root = scene.split_once("\n[node name=\"TheoWorld\"")?.1;
    let root = root.split("\n[node ").next()?;
    let line = root.split_once(&format!("\n{key} = "))?.1.lines().next()?;
    let list = line.split_once('(').map_or(line, |l| l.1);
    let list = list.trim_end_matches(')').split(',');
    list.map(|v| v.trim().parse().ok()).collect()
}

pub(crate) fn run(args: &Args) -> Result<(Value, u8)> {
    let mut names = vec![];
    for entry in fs::read_dir(&args.folder)? {
        let entry = entry?;
        if entry.path().join("world.tscn").is_file() {
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    names.sort();
    let mut rows = vec![];
    let mut report = vec![];
    let mut places: Vec<Vec<f64>> = vec![];
    for name in names {
        let file = args.folder.join(&name).join("world.tscn");
        let scene = fs::read_to_string(&file)?;
        let (Some(extent), Some(far)) = (
            numbers(&scene, "metadata/extent").filter(|e| e.len() == 4),
            numbers(&scene, "cutoff"),
        ) else {
            return Err(wrong(&file, "export this area with --godot-only --tiles"));
        };
        let at = numbers(&scene, "origin").unwrap_or(vec![0.; 3]);
        if places.contains(&at) {
            let why = "two areas have the same place, give each its own: world NAME origin=X,Y";
            return Err(wrong(&file, why));
        }
        let [x, z] = [extent[0] + at[0], extent[1] + at[2]];
        rows.push(format!(
            "[{}, {x}, {z}, Vector2({}, {}), {}, Vector3({}, 0, {})]",
            json!(format!("{name}/world.tscn")),
            extent[2],
            extent[3],
            far[0] + AHEAD,
            at[0],
            at[2]
        ));
        report.push(json!({"folder":name,"origin":[at[0], 0. - at[2]]}));
        places.push(at);
    }
    if rows.is_empty() {
        return Err(wrong(&args.folder, "no subfolder holds a world.tscn"));
    }
    let mut scene = String::from(
        "[gd_scene load_steps=2 format=3]\n\n\
         [ext_resource type=\"Script\" path=\"stream.gd\" id=\"1_stream\"]\n\n\
         [node name=\"World\" type=\"Node3D\"]\n\n",
    );
    writeln!(
        scene,
        "[node name=\"Areas\" type=\"Node3D\" parent=\".\"]\nscript = ExtResource(\"1_stream\")\ntiles = [{}]",
        rows.join(", ")
    )
    .unwrap();
    let out = args.folder.join("world.tscn");
    if fs::read_to_string(&out).is_ok_and(|old| !old.contains("[node name=\"Areas\"")) {
        return Err(wrong(&out, "this scene is not from theo join"));
    }
    fs::write(out, scene)?;
    fs::write(args.folder.join("stream.gd"), include_str!("stream.gd"))?;
    let answer = json!({"ok":true,"areas":report,"files":["world.tscn","stream.gd"]});
    Ok((answer, 0))
}
