//! Long pictures go to a graphics card on their own, short ones do not.
use std::process::Command;

fn renderer(size: &str, samples: &str, more: &[&str]) -> serde_json::Value {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("a.png");
    let out = Command::new(env!("CARGO_BIN_EXE_theo"))
        .args([
            "box:b1",
            "--size",
            size,
            "--samples",
            samples,
            "--stats",
            "-o",
        ])
        .arg(&file)
        .args(more)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    let all: serde_json::Value = serde_json::from_str(&text).expect(&text);
    all["image"]["renderer"].clone()
}
#[test]
fn only_long_pictures_leave_the_processor() {
    let short = renderer("64x64", "4", &[]);
    assert!(short.get("requested").is_none(), "{short}");
    let long = ["--bounces", "4"];
    assert_eq!(renderer("1024x1024", "32", &long)["requested"], "auto");
    let fixed = renderer("1024x1024", "32", &["--bounces", "4", "--device", "cpu"]);
    assert!(fixed.get("requested").is_none(), "{fixed}");
}
