//! The recipes in docs/techniques.md are complete, saved as examples and free of hints.
use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

/// Text of a file of the project with plain line ends.
fn read(path: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
    fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        .replace("\r\n", "\n")
}

/// Title and complete scenes of every section.
fn sections(guide: &str) -> Vec<(&str, Vec<&str>)> {
    guide
        .split("\n## ")
        .skip(1)
        .map(|section| {
            let scenes = section
                .split("```text\n")
                .skip(1)
                .map(|block| block.split_once("```").expect("open block").0)
                .filter(|block| block.starts_with("world "))
                .collect();
            (section.lines().next().unwrap(), scenes)
        })
        .collect()
}

fn check(scene: &str) -> Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_theo"))
        .args(["script", "-", "--check", "--draft"])
        .env("THEO_JOBS", "3")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut pipe = child.stdin.take().unwrap();
    pipe.write_all(scene.as_bytes()).unwrap();
    drop(pipe);
    let result = child.wait_with_output().unwrap();
    let answer = String::from_utf8(result.stdout).unwrap();
    assert!(result.status.success(), "{answer}");
    serde_json::from_str(answer.lines().next().unwrap()).unwrap()
}

const RECIPES: [(&str, &str); 7] = [
    ("Sails and awnings", "sails"),
    ("Cloth", "cloth"),
    ("Ropes, chains and nets", "ropes"),
    ("Snow", "snow"),
    ("Fur and thatch", "fur"),
    ("Mountains and far background", "mountains"),
    ("Reading a concept picture", "reading"),
];

#[test]
fn every_recipe_equals_its_example_and_builds_without_hints() {
    let guide = read("docs/techniques.md");
    let sections = sections(&guide);
    let titles: Vec<_> = sections.iter().map(|s| s.0).collect();
    assert_eq!(titles, RECIPES.map(|r| r.0));
    for ((title, scenes), (_, name)) in sections.iter().zip(RECIPES) {
        assert_eq!(scenes.len(), 1, "{title}");
        let file = format!("examples/script/techniques/{name}.ths");
        assert_eq!(scenes[0], read(&file), "{title} differs from {file}");
        let answer = check(scenes[0]);
        assert_eq!(answer["ok"], true, "{title}: {answer}");
        assert_eq!(answer["hints"], Value::Null, "{title}: {answer}");
    }
}

#[test]
fn every_example_and_picture_belongs_to_a_section() {
    let guide = read("docs/techniques.md");
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let files: BTreeSet<String> = fs::read_dir(root.join("examples/script/techniques"))
        .unwrap()
        .map(|f| f.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(
        files,
        RECIPES.iter().map(|r| format!("{}.ths", r.1)).collect()
    );
    for (_, name) in RECIPES {
        let picture = format!("atelier/technique-{name}.png");
        assert!(guide.contains(&format!("]({picture})")), "{picture}");
        let size = fs::metadata(root.join("docs").join(&picture))
            .unwrap()
            .len();
        assert!(size <= 400_000, "{picture} has {size} bytes");
    }
}
