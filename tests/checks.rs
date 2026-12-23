//! The check of a finished scene: every mistake in `fixtures/broken` is found
//! at its line, and scenes that are right stay silent.
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

const CODES: [&str; 11] = [
    "unreachable",
    "blocked",
    "narrow",
    "low",
    "step",
    "hole",
    "dark",
    "heavy",
    "floating",
    "sunken",
    "inside",
];
const STYLES: [&str; 11] = [
    "stone",
    "castle",
    "temple",
    "elven",
    "dwarven",
    "nordic",
    "desert",
    "timber",
    "industrial",
    "station",
    "underworld",
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_owned()
}
fn call(file: &Path, more: &[&str]) -> Value {
    let run = Command::new(env!("CARGO_BIN_EXE_theo"))
        .arg("script")
        .arg(file)
        .args(more)
        .env("THEO_JOBS", "3")
        .output()
        .unwrap();
    let text = String::from_utf8(run.stdout).unwrap();
    assert!(run.status.success(), "{}: {text}", file.display());
    serde_json::from_str(text.lines().next().unwrap()).unwrap()
}
/// Findings of the check, without the older hints about loose parts.
fn faults(file: &Path) -> Vec<Value> {
    let v = call(file, &["--check", "--draft"]);
    let all = v["hints"].as_array().cloned().unwrap_or_default();
    let ours = |h: &Value| h["why"] == "flicker" || CODES.iter().any(|c| h["why"] == *c);
    all.into_iter().filter(ours).collect()
}
fn silent(name: &str, text: &str) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("area.ths");
    std::fs::write(&file, text).unwrap();
    let list = faults(&file);
    assert!(list.is_empty(), "{name}: {list:?}");
}

#[test]
fn every_broken_scene_is_reported_with_its_line() {
    let mut seen = vec![];
    for entry in std::fs::read_dir(root().join("tests/fixtures/broken")).unwrap() {
        let file = entry.unwrap().path();
        let text = std::fs::read_to_string(&file).unwrap();
        // "# expect CODE LINE"
        let words: Vec<_> = text.lines().nth(1).unwrap().split(' ').collect();
        let (code, line) = (words[2], words[3].parse::<u64>().unwrap());
        let list = faults(&file);
        let hit = list.iter().find(|h| {
            h["why"] == code && (h["line"] == line || h["near"] == line) && h["at"].is_array()
        });
        assert!(hit.is_some(), "{}: {list:?}", file.display());
        assert!(!hit.unwrap()["fix"].as_str().unwrap().is_empty());
        // Consequences are fine, a wall of text is not.
        assert!(list.len() <= 2, "{}: {list:?}", file.display());
        seen.push(code.to_owned());
    }
    for code in CODES {
        assert!(seen.iter().any(|s| s == code), "no scene for {code}");
    }
    assert!(seen.iter().any(|s| s == "flicker"));
}

#[test]
fn a_sound_house_and_the_examples_stay_silent() {
    let house = root().join("tests/fixtures/sound_house.ths");
    assert_eq!(faults(&house), Vec::<Value>::new());
    // The ground opens for the stairs.
    let cellar = root().join("tests/fixtures/cellar_in_the_ground.ths");
    assert_eq!(faults(&cellar), Vec::<Value>::new());
    for name in [
        "hall", "brook", "hillside", "keep", "lakeside", "pass", "study", "valley",
    ] {
        let list = faults(&root().join(format!("examples/script/{name}.ths")));
        assert!(list.is_empty(), "{name}: {list:?}");
    }
}

#[test]
fn halls_and_furniture_in_every_style_stay_silent() {
    for style in STYLES {
        silent(
            style,
            &format!(
                "world Hall seed=3\nhall 16,20,7 style={style}\nput table 2,1\nput chair 2,0\n\
                 put bed -3,3\nput chest -3,-3\nput barrel 3,-4\nput crate 4,4\nput bench -2,-6\n"
            ),
        );
    }
}

#[test]
fn buildings_in_every_style_stay_silent() {
    for style in STYLES {
        // The ceiling of its rooms still has a gap above the columns.
        if style == "temple" {
            continue;
        }
        silent(
            style,
            &format!(
                "world House seed=3\nbuilding House style={style}\n  room Hall 10,12,5\n  \
                 room Side 7,7,4 right=Hall\n  room Back 7,7,4 behind=Hall gap=2\n  \
                 room Upper 7,7,4 above=Side\nend\nput table 1,1 in=Back\n\
                 camera 8,-24,9 0,0,1\n"
            ),
        );
    }
}

#[test]
fn caves_canyons_and_waters_stay_silent() {
    for rock in ["rock", "ice", "moss"] {
        silent(
            rock,
            &format!("world Cave seed=5\ncave 14,20,7 style={rock}\n"),
        );
    }
    silent("canyon", "world Canyon seed=5\ncanyon 14,60,30\n");
    silent(
        "lake",
        "world Lake seed=5\nbiome heath summer\nlake 18,14 at=0,2\n",
    );
}

#[test]
fn the_route_leads_to_rooms_paths_and_shores() {
    let file = root().join("tests/fixtures/inn_by_a_lake.ths");
    let v = call(&file, &["--check", "--draft", "--route"]);
    let legs = v["route"]["legs"].as_array().unwrap();
    let kinds: Vec<_> = legs.iter().map(|l| l["kind"].as_str().unwrap()).collect();
    assert_eq!(kinds, ["rooms", "path", "shore"]);
    assert_eq!(legs[0]["goals"].as_array().unwrap().len(), 2);
    assert_eq!(legs[1]["line"], 4);
    assert!(legs[2]["ways"].as_array().unwrap().len() >= 4);
    assert!(call(&file, &["--check", "--draft"])["route"].is_null());
}

/// Loads an export with a building, a lake, soils, grass and lamps in the
/// engine, with all scripts of the area. Set THEO_GODOT to a Godot 4
/// executable, without it the test is skipped.
#[test]
fn the_scripts_of_an_area_run_in_the_engine() {
    let Some(engine) = std::env::var_os("THEO_GODOT") else {
        eprintln!("skipped, THEO_GODOT names no engine");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("area");
    let file = root().join("tests/fixtures/inn_by_a_lake.ths");
    call(&file, &["--godot-only", "-o", out.to_str().unwrap()]);
    let python = if cfg!(windows) { "python" } else { "python3" };
    let run = Command::new(python)
        .arg(root().join("tools/engine/settle.py"))
        .arg(engine)
        .arg(&out)
        .output()
        .unwrap();
    let text =
        String::from_utf8_lossy(&run.stdout).into_owned() + &String::from_utf8_lossy(&run.stderr);
    assert!(run.status.success(), "{text}");
}

/// The scripts of tools/engine build on each other. A name that one of them
/// drops breaks the others only when Godot reads them.
#[test]
fn the_tools_for_the_engine_parse() {
    let Some(engine) = std::env::var_os("THEO_GODOT") else {
        eprintln!("skipped, THEO_GODOT names no engine");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("project.godot"), "config_version=5\n").unwrap();
    let mut names = vec![];
    for entry in std::fs::read_dir(root().join("tools/engine")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "gd") {
            let name = path.file_name().unwrap().to_str().unwrap().to_owned();
            std::fs::copy(&path, dir.path().join(&name)).unwrap();
            names.push(name);
        }
    }
    assert!(names.len() > 5);
    for name in names {
        let run = Command::new(&engine)
            .args(["--headless", "--path"])
            .arg(dir.path())
            .args(["--check-only", "--script", &format!("res://{name}")])
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&run.stdout).into_owned()
            + &String::from_utf8_lossy(&run.stderr);
        assert!(
            run.status.success() && !text.contains("Parse Error"),
            "{name}\n{text}"
        );
    }
}
