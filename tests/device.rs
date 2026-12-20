//! Deliberately request a missing adapter in a child process. This tests
//! errors, fallback and atomic output publication even on hosts with a GPU.
use serde_json::{Value, json};
use std::fs;
use std::path::Path;
use std::process::Command;

fn run(root: &Path, args: &[&str], expected: i32) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_theo"))
        .current_dir(root)
        .env("THEO_GPU", "theo-no-such-adapter-84486")
        .args(args)
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(expected),
        "{args:?} {}",
        String::from_utf8_lossy(&output.stdout)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}
fn fallback(info: &Value) {
    assert_eq!(info["device"], "cpu");
    assert_eq!(info["requested"], "auto");
    assert!(info["fallback"].as_str().is_some_and(|s| !s.is_empty()));
}
#[test]
fn png_override_is_strict_and_auto_preserves_the_reference() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("studio.json"),r#"{"size":[91,63],"samples":4,"device":"gpu","camera":{"fov":36,"lens":{"focus":3,"radius":0.012}}}"#).unwrap();
    let out = root.join("a.png");
    fs::write(&out, b"old").unwrap();
    let failed = run(root, &["b", "-o", "a.png", "--look", "studio.json"], 2);
    assert_eq!(failed["err"], "device");
    assert_eq!(fs::read(&out).unwrap(), b"old");
    let cpu = run(
        root,
        &[
            "b",
            "-o",
            "a.png",
            "--look",
            "studio.json",
            "--device",
            "cpu",
            "--stats",
        ],
        0,
    );
    assert_eq!(cpu["image"]["renderer"]["device"], "cpu");
    assert_eq!(cpu["image"]["camera"]["lens"]["active"], true);
    let bytes = fs::read(&out).unwrap();
    let auto = run(
        root,
        &[
            "b",
            "-o",
            "a.png",
            "--look",
            "studio.json",
            "--device",
            "auto",
            "--stats",
        ],
        0,
    );
    fallback(&auto["image"]["renderer"]);
    assert_eq!(bytes, fs::read(&out).unwrap());
    assert_eq!(
        run(root, &["b", "-o", "x.glb", "--device", "gpu"], 2)["err"],
        "format"
    );
    assert!(!root.join("x.glb").exists());
    // A material file may carry a device hint. Export is always geometry-only.
    run(
        root,
        &["b", "-o", "x.glb", "--look", "studio.json", "--stats"],
        0,
    );
    assert!(fs::read(root.join("x.glb")).unwrap().starts_with(b"glTF"));
}
#[test]
fn staged_output_never_publishes_a_failed_render() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(
        root.join("pine.json"),
        include_str!("../examples/generate/pine.json"),
    )
    .unwrap();
    fs::write(
        root.join("world.json"),
        json!({"v":1,"seed":919,"chunk":3.0,"view":[0,-6,2],"far":20,
        "prototypes":[{"id":"crate","program":"b"}],"place":[{"id":"crate","at":[0,0,0]}]})
        .to_string(),
    )
    .unwrap();
    for (mode, src, report, pointer) in [
        ("game", "b", "asset.json", "/levels/0/renderer"),
        (
            "world",
            "world.json",
            "world.json",
            "/full/preview/renderer",
        ),
        ("generate", "pine.json", "generated.json", "/renderer"),
    ] {
        let failed = run(
            root,
            &[mode, src, "-o", mode, "--preview", "--device", "gpu"],
            2,
        );
        assert_eq!(failed["err"], "device", "{mode} {failed}");
        assert!(!root.join(mode).exists());
        let reply = run(
            root,
            &[mode, src, "-o", mode, "--preview", "--device", "auto"],
            0,
        );
        fallback(reply.pointer(pointer).unwrap());
        let saved: Value =
            serde_json::from_slice(&fs::read(root.join(mode).join(report)).unwrap()).unwrap();
        assert_eq!(reply.pointer(pointer), saved.pointer(pointer));
    }
}
#[test]
fn probing_is_separate_from_default_checks() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let basic = run(root, &["info", "--check"], 0);
    assert!(basic.get("devices").is_none());
    assert!(basic["check"].get("renderer").is_none());
    let details = run(root, &["info", "--devices", "--check"], 0);
    assert_eq!(details["devices"]["gpu_build"], cfg!(feature = "gpu"));
    assert_eq!(details["check"]["matched_cpu_mask"], true);
    fallback(&details["check"]["renderer"]);
    assert_eq!(fs::read_dir(root).unwrap().count(), 0);
}
