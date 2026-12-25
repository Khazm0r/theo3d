//! Lamps of large scenes and lights without a model.
use std::fmt::Write as _;
use std::process::Command;

fn lamps(script: &str) -> serde_json::Value {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("a.ths");
    std::fs::write(&file, script).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_theo"))
        .arg("script")
        .arg(&file)
        .args(["-o"])
        .arg(dir.path().join("out"))
        .arg("--godot-only")
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    let all: serde_json::Value = serde_json::from_str(&text).expect(&text);
    assert_eq!(all["ok"], true, "{text}");
    let scene = std::fs::read_to_string(dir.path().join("out/world.tscn")).unwrap();
    let nodes = scene.matches("[node name=\"Lamp").count();
    let list = scene.split("glows = PackedFloat32Array(").nth(1);
    let glows = list.map_or(0, |s| s.split(')').next().unwrap().split(',').count() / 9);
    serde_json::json!([nodes, glows])
}
#[test]
fn every_room_of_a_large_village_has_its_lamp() {
    let mut s = "world Village seed=1\nquality blockout\n".to_owned();
    for i in 0..170 {
        let (x, y) = (12 * (i % 15), 14 * (i / 15));
        writeln!(
            s,
            "building H{i} style=stone at={x},{y}\n  room Hut 6,6,3\nend"
        )
        .unwrap();
    }
    assert_eq!(lamps(&s), serde_json::json!([160, 10]));
}
#[test]
fn a_glow_may_stand_alone() {
    let s = "world Lone\nmat Clay 886655\nmodel Block\n box Clay 0,0,.5 1,1,1\nend\nput Block 0,0,0\nglow 1,2,3 power=.5 range=4 color=ff8040\n";
    assert_eq!(lamps(s), serde_json::json!([0, 1]));
}
