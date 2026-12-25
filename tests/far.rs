//! Buildings far away are one simple model each.
use std::{fs, process::Command};

fn export(script: &str) -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("a.ths");
    fs::write(&file, script).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_theo"))
        .args(["script"])
        .arg(&file)
        .arg("-o")
        .arg(dir.path().join("out"))
        .arg("--godot-only")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let scene = fs::read_to_string(dir.path().join("out/world.tscn")).unwrap();
    (dir, scene)
}
fn row(scene: &str, name: &str) -> Option<serde_json::Value> {
    let line = scene.lines().find_map(|l| l.strip_prefix(name))?;
    Some(serde_json::from_str(line).unwrap())
}
const HOUSE: &str = "style=stone yaw=0\n  room A 6,7,3 furnish=bedroom\nend\n";

#[test]
fn equal_houses_share_one_far_model_and_every_part_knows_its_house() {
    let text = format!(
        "world W seed=1\nlandscape 400,400 relief=0 edge=open cover=none density=0 ground=meadow\n\
         building H0 at=-60,0 {HOUSE}building H1 at=60,0 {HOUSE}"
    );
    let (dir, scene) = export(&text);
    let homes = row(&scene, "homes = ").unwrap();
    let homes = homes.as_array().unwrap();
    assert_eq!(homes.len(), 2);
    assert_eq!(homes[0][0], homes[1][0], "one model for both");
    let batches = row(&scene, "batches = ").unwrap();
    for house in 0..2 {
        let own = batches.as_array().unwrap().iter().filter(|b| b[7] == house);
        assert!(own.count() > 10);
    }
    let library = fs::read(dir.path().join("out/library.glb")).unwrap();
    let names = String::from_utf8_lossy(&library);
    assert!(names.contains("\"F000\"") && !names.contains("\"F001\""));
}

#[test]
fn a_small_scene_has_no_far_models() {
    let (_dir, scene) = export(&format!("world W seed=1\nbuilding H0 at=0,0 {HOUSE}"));
    assert!(row(&scene, "homes = ").is_none());
}
