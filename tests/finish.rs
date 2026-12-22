//! Patterns of worked materials and traces of use, from script to Godot.
use serde_json::{Value, json};
use std::{
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

fn run(args: &[&str], text: &str, ok: bool) -> Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_theo"))
        .args(args)
        .env("THEO_JOBS", "2")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    input.write_all(text.as_bytes()).unwrap();
    drop(input);
    let out = child.wait_with_output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.success(), ok, "{text}");
    serde_json::from_str(&text).unwrap()
}
fn build(dir: &Path, src: &str) {
    let args = ["script", "-", "--godot-only", "-o", dir.to_str().unwrap()];
    run(&args, src, true);
}
fn details(dir: &Path) -> Option<Value> {
    let text = std::fs::read_to_string(dir.join("world.tscn")).unwrap();
    let line = text.lines().find_map(|s| s.strip_prefix("details = "))?;
    assert!(text.contains("surface = SubResource(\"Surface\")"));
    Some(serde_json::from_str(line).unwrap())
}

const TABLE: &str = "world A
mat Oak 7a5030 detail=wood age=.5
mat Lath 7a5030 detail=wood axis=z
mat Wall d9ccb4 detail=plaster cracks=.4 tint=806040
mat Rock 807060 detail=stone frequency=2 wear=.5
mat Flat 808080
model M at=0,0,0
box Oak 0,0,1 1,1,2
box Lath 2,0,1 1,1,2
box Wall 4,0,1 1,1,2
box Rock 6,0,1 1,1,2
box Flat 8,0,1 1,1,2
end";

#[test]
fn godot_receives_patterns_and_traces() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("a");
    build(&out, TABLE);
    let v = details(&out).unwrap();
    assert_eq!(v.as_object().unwrap().len(), 4);
    // Without a direction the grain follows each piece.
    assert_eq!(v["Oak"]["look"], 10);
    assert_eq!(v["Oak"]["axis"], json!([0, 0, 0]));
    assert_eq!(v["Lath"]["axis"], json!([0., 0., 1.]));
    assert_eq!(v["Oak"]["age"], json!([0.5, 0.5, 0.35, 0.]));
    assert_eq!(v["Oak"]["age_more"], json!([0.3, 0.]));
    assert_eq!(v["Oak"]["channels"], 2);
    // Structural patterns need no marks, traces do.
    assert_eq!(v["Wall"]["age_more"], json!([0., 0.4]));
    assert!(v["Wall"]["tint"][0].as_f64().unwrap() > 0.2);
    assert_eq!(v["Rock"]["look"], 1);
    assert_eq!(v["Rock"]["weather"][3], 0.5);
    assert!(v["Rock"].get("channels").is_none());
    // Godot compiles the shader at the start, so unused patterns stay out.
    let text = std::fs::read_to_string(out.join("world.tscn")).unwrap();
    assert!(text.contains("kind == 10") && text.contains("kind == 15"));
    assert!(!text.contains("kind == 16") && !text.contains("LOOK_2\\n#define"));
}

#[test]
fn baked_and_plain_scenes_carry_no_shader() {
    let dir = tempfile::tempdir().unwrap();
    for (name, src) in [
        (
            "baked",
            TABLE.replace("at=0,0,0", "at=0,0,0 bake=auto atlas=128"),
        ),
        (
            "plain",
            "world A\nmat Flat 808080\nmodel M at=0,0,0\nbox Flat 0,0,1 1,1,2\nend".into(),
        ),
    ] {
        let out = dir.path().join(name);
        build(&out, &src);
        assert!(details(&out).is_none());
        let text = std::fs::read_to_string(out.join("world.tscn")).unwrap();
        assert!(!text.contains("Shader"));
    }
}

#[test]
fn errors_name_the_option_and_the_choices() {
    for (line, option, hint) in [
        ("mat A 808080 detail=marbel", "detail", "marble"),
        ("mat A 808080 detail=wood axis=up", "axis", "x, y or z"),
        ("mat A 808080 age=2", "age", "1"),
        ("mat A 808080 detail=metal rust=-1", "rust", "0"),
    ] {
        let src = format!("world A\n{line}\nmodel M at=0,0,0\nbox A 0,0,1 1,1,2\nend");
        let v = run(&["script", "-", "--check"], &src, false);
        let text = v.to_string();
        assert!(text.contains(&format!("\"option\":\"{option}\"")), "{text}");
        assert!(text.contains(hint) && text.contains("\"line\":2"), "{text}");
    }
}

#[test]
fn compression_keeps_the_marks() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("a");
    let brick = TABLE.replace("mat Oak 7a5030", "mat Oak 7a5030 402010 texture=brick");
    for (name, src) in [("a", TABLE), ("b", &brick)] {
        let out = out.with_file_name(name);
        run(
            &["script", "-", "--meshopt", "-o", out.to_str().unwrap()],
            src,
            true,
        );
        let glb = std::fs::read(out.join("library.glb")).unwrap();
        assert!(glb.windows(10).any(|w| w == b"TEXCOORD_1"));
        assert!(glb.windows(7).any(|w| w == b"meshopt"));
    }
}
