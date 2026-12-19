//! Public CLI, strict JSON, file and session behavior for 0.2b.
use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};
use tempfile::tempdir;

fn run(args: &[&str], input: &str, code: i32) -> Vec<Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_theo"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // Batch output may exceed the Windows pipe buffer.
    let mut stdin = child.stdin.take().unwrap();
    let output = std::thread::scope(|s| {
        s.spawn(move || stdin.write_all(input.as_bytes()).unwrap());
        child.wait_with_output().unwrap()
    });
    assert!(output.stderr.is_empty(), "{output:?}");
    assert_eq!(
        output.status.code(),
        Some(code),
        "{args:?} {}",
        String::from_utf8_lossy(&output.stdout)
    );
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}
fn query(args: &[&str], code: i32) -> Value {
    let rows = run(args, "", code);
    assert_eq!(rows.len(), 1);
    rows.into_iter().next().unwrap()
}

#[test]
fn all_frozen_pairs_agree_via_json_and_compact_cli() {
    let rows: Vec<Value> = serde_json::from_str(include_str!("fixtures/v02.json")).unwrap();
    let mut commands = String::new();
    let mut expected = vec![];
    for row in &rows {
        for (i, (symbol, op)) in [("+", "union"), ("&", "intersection"), ("-", "difference")]
            .iter()
            .enumerate()
        {
            let size = &row["size"];
            let c = &row["center"];
            let doc = json!({"v":1,"boolean":op,"parts":[
                {"id":"left","shape":{"box":[2,2,2]}},
                {"id":"right","shape":{"box":size},"ops":[{"move":c}]}
            ]});
            commands.push_str(&format!(
                "{doc}\nb2;b{} {} {}@{} {} {};{symbol}\n",
                size[0], size[1], size[2], c[0], c[1], c[2]
            ));
            expected.push((row, op, i));
        }
    }
    let results = run(&["-i", "-s"], &commands, 0);
    assert_eq!(results.len(), 72);
    for (r, (row, op, i)) in results.chunks_exact(2).zip(expected) {
        assert_eq!(r[0], r[1]);
        assert_eq!(r[0]["boolean"], **op);
        assert_eq!(r[0]["contact"], row["contact"]);
        let volume = row["volumes"][i].as_f64().unwrap();
        assert_eq!(r[0]["volume"].as_f64(), Some(volume));
        if volume == 0. {
            assert_eq!(r[0]["kind"], "empty");
            assert_eq!(r[0]["bounds"], Value::Null);
            assert!(r[0]["volume"].as_f64().unwrap().is_sign_positive());
        }
    }
}

#[test]
fn explicit_set_metrics_do_not_change_ordinary_scenes() {
    assert_eq!(query(&["b2;b", "-m", "v"], 2)["err"], "metric");
    for (key, value) in [
        ("kind", json!("cavity")),
        ("contact", json!("inside")),
        ("components", json!(1)),
        ("shells", json!(2)),
        ("cavities", json!(1)),
        ("a", json!(30.)),
        ("exterior", json!(24.)),
        ("v", json!(7.)),
        ("p0.v", json!(8.)),
        ("p0_h0.v", json!(1.)),
        ("p", json!(2)),
    ] {
        assert_eq!(query(&["b2;b;-", "-m", key], 0), value);
    }
    assert_eq!(query(&["b2;b1 1 4;-", "-m", "g"], 0), 1);
    assert_eq!(query(&["b2;b1 4 4;-", "-m", "components"], 0), 2);
    assert_eq!(query(&["b2;b2@2 2 0;+", "-m", "kind"], 0), "touching");
    assert_eq!(query(&["b2;b2@x2;&", "-m", "b"], 0), Value::Null);
    assert_eq!(query(&["b;b;-", "-m", "t"], 0), 0);
    assert_eq!(query(&["b%0 1 .25", "-m", "t"], 0), 16);
    assert_eq!(
        query(&["b2", "-m", "edges"], 0).as_array().unwrap().len(),
        12
    );
    assert_eq!(query(&["i1 4", "-m", "edges"], 2)["err"], "limit");
}

#[test]
fn bevel_units_templates_json_and_output_budget() {
    let single = json!({"v":1,"parts":[{"id":"p0","shape":{"box":[2,2,2]},"bevel":[0,1,0.25]}]});
    let result = query(&["b2%0 1 .25", "-s"], 0);
    assert_eq!(query(&[&single.to_string(), "-s"], 0), result);
    for program in ["mm;b2000%0 1 250", "cm;b200%0 1 25", "w=b2%0 1 .25;$w"] {
        assert_eq!(query(&[program, "-m", "v"], 0), 7.9375);
    }
    let hollow = json!({"v":1,"parts":[{"id":"a","shape":{"box":[2,2,2]}},{"id":"b","shape":{"box":[1,1,4]}}],"boolean":"difference","bevel":[0,1,0.125]});
    let answer = query(&["b2;b1 1 4;-%0 1 .125", "-s"], 0);
    assert_eq!(query(&[&hollow.to_string(), "-s"], 0), answer);
    assert_eq!(
        query(&["mm;b2000;b1000 1000 4000;-%0 1 125", "-s"], 0),
        answer
    );
    assert_eq!(
        query(&["b2;b1 1 4;-", "--max-tris", "24"], 2)["stage"],
        "result"
    );
    assert_eq!(query(&["b%0 1 .1", "--max-tris", "15"], 2)["need"], 16);
    let e = query(&["b2;b2@x9.313225746154785e-10;-%0 1 1e-8"], 2);
    assert_eq!(e["stage"], "result");
    assert_eq!(e["err"], "bevel_width");
    assert_eq!(e["max_exclusive"], 1. / (1u64 << 30) as f64);
    assert_eq!(query(&["b2%0 2 .1"], 2)["why"], "coplanar");
}

#[test]
fn result_bevel_keeps_component_role_and_reports_width_in_input_units() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("result.gltf");
    let file = path.to_str().unwrap();
    query(&["mm;b60 40 30;b10 10 60;-%0 1 4", "-o", file], 0);
    let original = fs::read(&path).unwrap();
    let gltf: Value = serde_json::from_slice(&original).unwrap();
    assert_eq!(
        gltf["nodes"][0]["extras"],
        json!({"component":0,"cavity":false})
    );
    for (request, width, unit) in [
        ("mm;b60 40 30%4 5 31", 30., "mm"),
        ("mm;b60 40 30;b10 10 60;-%0 1 50", 15., "mm"),
        ("cm;b6 4 3;b1 1 6;-%0 1 5", 1.5, "cm"),
        ("b.06 .04 .03;b.01 .01 .06;-%0 1 .05", 0.015, "m"),
    ] {
        let error = query(&[request, "-s", "-o", file], 2);
        assert_eq!(error["err"], "bevel_width");
        assert_eq!(error["max_exclusive"], width);
        assert_eq!(error["unit"].as_str().unwrap_or("m"), unit);
        assert!(
            error["message"]
                .as_str()
                .unwrap()
                .ends_with(&format!("{width} {unit}"))
        );
        assert_eq!(fs::read(&path).unwrap(), original);
    }
}

#[test]
fn malformed_or_ambiguous_edits_do_not_overwrite_outputs() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("existing.glb");
    fs::write(&path, b"previous").unwrap();
    for (request, why) in [
        ("b;b;-", "empty_result"),
        ("b2;b2@2 2 0;+", "touching"),
        ("b2;b2@2 2 2;+", "touching"),
        ("b2;b2@x2.0000000009313226;+", "precision"),
        ("b2;b2@x9.313225746154785e-10;-", "precision"),
        ("b2;b;-%0 1 .1", "bevel_result"),
        ("b%0 1 1", "bevel_width"),
        ("b%0 2 .1", "bevel_edge"),
        ("b%0 2", "syntax"),
        ("b;b;+;b", "syntax"),
        ("b;+", "operands"),
        ("b!3@x1;-", "operands"),
        ("b@x2%0 1 .1", "syntax"),
        ("b%0 1 .1/0 1", "syntax"),
        ("wheel%0 1 .1", "syntax"),
        (r#"{"v":1,"parts":[],"boolean":null}"#, "json"),
        (r#"{"v":1,"parts":[],"boolean":"subtract"}"#, "json"),
        (r#"{"v":1,"parts":[],"bevel":[0,1,1]}"#, "json"),
        (
            r#"{"v":1,"parts":[],"boolean":"union","boolean":"intersection"}"#,
            "json",
        ),
        (
            r#"{"v":1,"parts":[{"id":"p","shape":{"box":[1,1,1]},"bevel":[0,1,1e-999]}]}"#,
            "json",
        ),
    ] {
        let error = query(&[request, "-o", path.to_str().unwrap()], 2);
        assert_eq!(error["err"], why, "{request}: {error}");
        assert_eq!(fs::read(&path).unwrap(), b"previous");
    }
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn session_rollback_after_invalid_export_and_invalid_bevel() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("session.glb");
    let file = path.to_str().unwrap();
    query(&["b2;b1 1 4;-", "-o", file], 0);
    let good = fs::read(&path).unwrap();
    let response = run(
        &["-i", "-o", file],
        "b2;b1 1 4;-\n?v\n?g\n?kind\n?contact\nb;b;-\n?v\nb%0 1 2\n?g\nb2;b2@2 2 0;+\n?kind\n",
        2,
    );
    assert_eq!(response[1], 6.);
    assert_eq!(response[2], 1);
    assert_eq!(response[3], "single");
    assert_eq!(response[4], "overlap");
    assert_eq!(response[5]["err"], "empty_result");
    assert_eq!(response[6], 6.);
    assert_eq!(response[7]["err"], "bevel_width");
    assert_eq!(response[8], 1);
    assert_eq!(response[9]["err"], "touching");
    assert_eq!(response[10], "single");
    assert_eq!(fs::read(&path).unwrap(), good);
    let r = run(&["-i"], "b2%0 1 3\n^3=>.25\n?v\nb;b;-\n?kind\n?v\n", 0);
    assert_eq!(r[0]["err"], "bevel_width");
    assert_eq!(r[1], 16);
    assert_eq!(r[2], 7.9375);
    assert_eq!(r[3], 0);
    assert_eq!(r[4], "empty");
    assert_eq!(r[5], 0.);
}
