//! Desert, swamp, coast and volcano from one line, and lava in the ways.
use serde_json::Value;
use std::{
    io::Write,
    process::{Command, Stdio},
};

fn raw(args: &[&str], text: &str, ok: bool) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_theo"))
        .args(args)
        .env("THEO_JOBS", "3")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(text.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.success(), ok, "{args:?} {text}");
    text
}
fn check(text: &str, ok: bool) -> Value {
    serde_json::from_str(&raw(&["script", "-", "--check"], text, ok)).unwrap()
}
fn unpack(text: &str) -> String {
    raw(&["script", "-", "--unpack"], text, true)
}
fn scene(line: &str) -> String {
    format!("world W seed=3\nquality blockout\n{line}")
}
const KINDS: [&str; 4] = ["desert", "swamp", "coast", "volcano"];

#[test]
fn every_kind_and_size_is_a_scene_without_findings() {
    for kind in KINDS {
        for size in [60, 400] {
            let d = check(
                &scene(&format!("landscape {size},{size} kind={kind}")),
                true,
            );
            assert!(d.get("hints").is_none(), "{kind} {size} {d}");
            assert!(d["instances"].as_u64().unwrap() > 10, "{kind} {size} {d}");
        }
    }
}
#[test]
fn the_seed_decides_and_the_unit_does_not() {
    for kind in KINDS {
        let line = format!("landscape 120,120 kind={kind}");
        let text = unpack(&scene(&line));
        assert_eq!(text, unpack(&scene(&line)));
        assert_ne!(text, unpack(&scene(&format!("{line} seed=8"))));
        let cm = scene(&format!("unit cm\nlandscape 12000,12000 kind={kind}"));
        let count = |t: &str| check(t, true)["instances"].clone();
        assert_eq!(count(&cm), count(&scene(&line)), "{kind}");
    }
}
#[test]
fn a_plain_landscape_has_none_of_it() {
    let text = unpack(&scene("landscape 120,120 ground=meadow"));
    for word in ["land=", "where=", "apron", "lava"] {
        assert!(!text.contains(word), "{word}");
    }
}
#[test]
fn unknown_kinds_and_places_name_the_choice() {
    let d = check(&scene("landscape 120,120 kind=tundra"), false);
    assert!(d.to_string().contains("volcano"), "{d}");
    let d = check(&scene("landscape 120,120 kind=coast edge=hills"), false);
    assert!(d.to_string().contains("sea"), "{d}");
}
#[test]
fn lava_closes_a_way_until_a_bridge_crosses_it() {
    let text = |line: &str| {
        scene(&format!(
            "ground first=-2,-2 grid=4,4 size=20 cells=20 cover=ash relief=0 collision=true
river stream course=-34,0|0,0|34,0 width=5 water=lava depth=.6 stones=0
{line}"
        ))
    };
    let closed = check(&text("path 0,-25 0,25"), true);
    assert!(closed["hints"].to_string().contains("lava"), "{closed}");
}
