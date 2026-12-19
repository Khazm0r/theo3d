//! Exercise the public examples and both token corpora through the real CLI.
//! The test runner never executes the reference scripts or calls Blender.
use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};
use tempfile::tempdir;

fn batch(cases: &[&str]) -> Vec<Value> {
    let dir = tempdir().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_theo"))
        .args(["-i", "-o", "test.glb"])
        .current_dir(dir.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    for s in cases {
        writeln!(input, "{s}").unwrap();
    }
    drop(input);
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "{out:?}");
    let answers: Vec<Value> = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    assert_eq!(answers.len(), cases.len());
    assert!(
        fs::read(dir.path().join("test.glb"))
            .unwrap()
            .starts_with(b"glTF")
    );
    answers
}

#[test]
fn sample_models_meet_declared_budgets_and_counts() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("example.glb");
    for (name, parts, triangles) in [
        ("rad.theo", 8, 504),
        ("handwagen.theo", 106, 7524),
        ("handwagen-kurz.theo", 106, 7524),
        ("flansch.theo", 9, 704),
        ("tetraeder.json", 1, 4),
        ("balken.json", 1, 12),
        ("teilung.theo", 1, 16),
        ("reparatur.json", 1, 4),
        ("bohrung.theo", 1, 208),
        ("fase.theo", 1, 16),
        ("kammer.json", 2, 24),
        ("schnittmenge.theo", 1, 28),
        ("tunnel.theo", 1, 68),
        ("vereinigung.theo", 1, 68),
    ] {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("examples")
            .join(name);
        let out = Command::new(env!("CARGO_BIN_EXE_theo"))
            .arg("-f")
            .arg(path)
            .arg("-o")
            .arg(&file)
            .arg("-s")
            .arg("--max-tris")
            // The input budget includes the duplicate before deduplication.
            .arg((triangles + usize::from(name == "reparatur.json")).to_string())
            .output()
            .unwrap();
        assert!(out.status.success(), "{name}: {out:?}");
        let report: Value = serde_json::from_slice(&out.stdout).unwrap();
        let meshes = report["parts"].as_array().unwrap();
        assert_eq!(meshes.len(), parts);
        assert_eq!(
            meshes
                .iter()
                .map(|p| p["triangles"].as_u64().unwrap())
                .sum::<u64>(),
            triangles as u64
        );
        let raw = fs::read(&file).unwrap();
        assert_eq!(&raw[0..4], b"glTF");
        assert_eq!(
            u32::from_le_bytes(raw[8..12].try_into().unwrap()) as usize,
            raw.len()
        );
    }
}

#[test]
fn token_fixtures_maintain_triangle_counts_including_repaired_builds() {
    for (input, measured) in [
        (
            include_str!("../tools/measure/cases.json"),
            include_str!("../benchmarks/quality.json"),
        ),
        (
            include_str!("../tools/measure/variants.json"),
            include_str!("../benchmarks/variant-quality.json"),
        ),
        (
            include_str!("../tools/measure/wagon.json"),
            include_str!("../benchmarks/wagon-quality.json"),
        ),
    ] {
        let source: Vec<Value> = serde_json::from_str(input).unwrap();
        let reference: Value = serde_json::from_str(measured).unwrap();
        let mut programs = vec![];
        let mut expected = vec![];
        for (i, c) in source.iter().enumerate() {
            let r = &reference["cases"][i];
            assert_eq!(r["id"], c["id"]);
            assert_eq!(r["ok"], true);
            let k = c["theo"].as_str().unwrap();
            programs.push(k.to_owned());
            programs.push(format!("{k}?"));
            programs.push("^?=>".to_owned());
            expected.push(r["theo_triangles"].clone());
            expected.push(json!("syntax"));
            expected.push(r["theo_triangles"].clone());
        }
        let answers = batch(&programs.iter().map(String::as_str).collect::<Vec<_>>());
        for ((request, result), target) in programs.iter().zip(&answers).zip(expected) {
            assert_eq!(result.get("err").unwrap_or(result), &target, "{request}");
        }
    }
}

#[test]
fn skill_examples_run_without_transcription() {
    // All examples with the language markers in the references are executable.
    for (doc, kind, expected) in [
        (
            include_str!("../skills/theo/references/sprache.md"),
            "theo",
            [64 * 8 + 8 * 4 * 6, 4 * (8 * 60 + 4 * 60 + 10 * 12)],
        ),
        (
            include_str!("../skills/theo/references/protokoll.md"),
            "json",
            [76, 4],
        ),
    ] {
        let marker = format!("```{kind}\n");
        let bodies: Vec<_> = doc
            .split(&marker)
            .skip(1)
            .map(|s| s.split_once("\n```").unwrap().0)
            .collect();
        assert_eq!(bodies.len(), expected.len());
        for (text, triangles) in bodies.into_iter().zip(expected) {
            let r = Command::new(env!("CARGO_BIN_EXE_theo"))
                .args([text, "-m", "t"])
                .output()
                .unwrap();
            assert!(r.status.success(), "{text}: {r:?}");
            assert_eq!(
                serde_json::from_slice::<Value>(&r.stdout).unwrap(),
                triangles,
                "{text}"
            );
        }
    }
}

#[test]
fn reference_defaults_match_the_parser() {
    let implicit = [
        "b", "c", "k", "s", "i", "a", "p", "t", "deck", "rail", "wheel", "axle",
    ];
    let explicit = [
        "b1 1 1",
        "c1 2 32",
        "k1 2 0 32",
        "s1 32 16",
        "i1 2",
        "a1 4 32 8",
        "p1 .75 2 32",
        "t1 .25 48 12",
        "deck2 1 .1 .05 .1 2 32",
        "rail4 .1 1 .1 1 1 1 32",
        "wheel1 .25 .0625 8 .25 .75 .125 32",
        "axle.5 4 1 .25 .125 32",
    ];
    let dir = tempdir().unwrap();
    let file = dir.path().join("test.glb");
    let bytes = |s: &str| {
        let out = Command::new(env!("CARGO_BIN_EXE_theo"))
            .args([s, "-o"])
            .arg(&file)
            .output()
            .unwrap();
        assert!(out.status.success(), "{s:?}: {out:?}");
        fs::read(&file).unwrap()
    };
    for (name, spec) in implicit.iter().zip(explicit) {
        assert!(bytes(name) == bytes(spec), "{name}: {spec}");
    }
}
