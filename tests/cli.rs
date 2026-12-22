use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use tempfile::tempdir;

fn run(args: &[&str], input: &[u8], dir: &Path) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_theo"))
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}

fn reply(args: &[&str], input: &[u8], dir: &Path, code: i32) -> Value {
    let out = run(args, input, dir);
    assert_eq!(out.status.code(), Some(code), "{args:?} {out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
    assert_eq!(out.stdout.iter().filter(|&&b| b == b'\n').count(), 1);
    let response: Value = serde_json::from_slice(&out.stdout).unwrap();
    if code == 0 {
        assert_eq!(response["ok"], true);
        assert!(response.get("err").is_none());
    } else {
        assert!(response["err"].is_string());
        assert!(response.get("ok").is_none());
    }
    response
}

fn cli(args: &[&str], code: i32) -> Value {
    reply(args, &[], Path::new("."), code)
}

#[test]
fn discovery_and_minimal_output() {
    let version = run(&["--version"], &[], Path::new("."));
    assert_eq!(
        String::from_utf8(version.stdout).unwrap().trim(),
        concat!("theo ", env!("CARGO_PKG_VERSION"))
    );
    for args in [["spec"], ["--help"], ["--version"]] {
        let out = run(&args, &[], Path::new("."));
        assert!(out.status.success());
        let s = String::from_utf8(out.stdout).unwrap();
        assert!(s.contains("theo"));
    }
    assert_eq!(cli(&["b"], 0), json!({"ok":true}));
    let val = cli(&["b2 3 4@x1rz90", "-s"], 0);
    let p = &val["parts"][0];
    assert_eq!(p["volume"], 24.0);
    assert_eq!(p["bounds"], json!([[-1.5, 0.0, -2.0], [1.5, 2.0, 2.0]]));
    assert_eq!(cli(&["--wat"], 2)["err"], "cli");
    assert_eq!(cli(&["-f", "missing", "b"], 2)["err"], "cli");
}

#[test]
fn both_syntaxes_produce_the_same_bytes_for_all_primitives() {
    let root = tempdir().unwrap();
    let dir = root.path();
    let compact = "p0:b1 2 3@x2ry90*z-2; p1:c; p2:k; p3:s; p4:i; p5:a; p6:t; p7:p";
    let doc = json!({"v":1,"parts":[
        {"id":"p0","shape":{"box":[1,2,3]},"ops":[{"move":[2,0,0]},{"rotate":[0,90,0]},{"scale":[1,1,-2]}]},
        {"id":"p1","shape":{"cylinder":{"radius":1,"height":2}}},
        {"id":"p2","shape":{"cone":{"radius":1,"height":2}}},
        {"id":"p3","shape":{"sphere":{"radius":1}}},
        {"id":"p4","shape":{"icosphere":{"radius":1}}},
        {"id":"p5","shape":{"capsule":{"radius":1,"height":4}}},
        {"id":"p6","shape":{"torus":{"major":1,"minor":0.25}}},
        {"id":"p7","shape":{"pipe":{"outer":1,"inner":0.75,"height":2}}}
    ]});
    fs::write(dir.join("model.json"), doc.to_string()).unwrap();
    for ext in ["glb", "gltf", "stl", "obj"] {
        let path = format!("a.{ext}");
        let a = reply(&[compact, "-s", "-o", &path], &[], dir, 0);
        let before = fs::read(dir.join(&path)).unwrap();
        let b = reply(&["-f", "model.json", "-s", "-o", &path], &[], dir, 0);
        assert_eq!(a, b);
        assert!(!before.is_empty());
        assert_eq!(before, fs::read(dir.join(path)).unwrap());
    }
}

#[test]
fn stdin_comments_named_templates_and_world_space_steps() {
    let program = "# header\npin = c.125 1 4 # body\nbolt:$pin@x2!4; other:$pin@z1!3@y-2";
    let m = reply(&["-s"], program.as_bytes(), Path::new("."), 0);
    let list = m["parts"].as_array().unwrap();
    assert_eq!(list.len(), 7);
    assert_eq!(list[1]["id"], "bolt_1");
    assert_eq!(
        list[1]["bounds"],
        json!([[-0.125, 1.875, -0.5], [0.125, 2.125, 0.5]])
    );
    assert_eq!(list[6]["id"], "other_2");
    assert_eq!(
        list[6]["bounds"],
        json!([[-0.125, -4.125, 0.5], [0.125, -3.875, 1.5]])
    );
    let m = reply(&["-f", "-", "-s"], b"b@x2!2ry90", Path::new("."), 0);
    assert_eq!(
        m["parts"][1]["bounds"],
        json!([[-0.5, -0.5, -2.5], [0.5, 0.5, -1.5]])
    );
}

#[test]
fn budget_is_checked_before_generation_no_silent_reduction() {
    let args = ["s1 8 4!2@x4", "--max-tris", "96"];
    assert_eq!(cli(&args, 0), json!({"ok":true}));
    let report = cli(&[args[0], "--max-tris", "95"], 2);
    assert_eq!(report, json!({"err":"budget","part":1,"max":95,"need":96}));
    assert_eq!(cli(&["s1 2048 2048"], 2)["err"], "limit");
    assert_eq!(cli(&["b!256@x2;s"], 2)["err"], "limit");
    assert_eq!(cli(&[&format!("b{}", "r1".repeat(129))], 2)["err"], "limit");
}

#[test]
fn errors_are_local_and_correctable() {
    let err = cli(&["b;c.2 1 2"], 2);
    assert_eq!(err["field"], "segments");
    assert_eq!(err["part"], 1);
    assert_eq!(cli(&["b;c.2 1 3"], 0), json!({"ok":true}));
    let err = cli(&["b; \n s1 3.5"], 2);
    assert_eq!(err["at"], 5);
    assert_eq!(err["err"], "syntax");
    assert!(err.get("message").is_none());
    let full = cli(&["b; \n s1 3.5", "--stats"], 2);
    assert!(full["message"].is_string());
    let err = reply(&[], &[0xff], Path::new("."), 2);
    assert_eq!(err, json!({"err":"utf8","at":0}));
}

#[test]
fn strict_json_and_bad_raw_meshes() {
    let shape = json!({"mesh":{"vertices":[[0,0,0],[1,0,0],[0,1,0]],"triangles":[[0,1,2]]}});
    let mut doc = json!({"v":1,"parts":[{"id":"open","shape":shape}]});
    let err = cli(&[&doc.to_string()], 2);
    assert_eq!(
        err,
        json!({"err":"topology","boundary":3,"edge":[0,1],"part":0})
    );
    doc["parts"][0]["shape"]["mesh"]["triangles"][0][2] = json!(33);
    assert_eq!(
        cli(&[&doc.to_string()], 2),
        json!({"err":"index","face":0,"index":33,"part":0})
    );
    doc["parts"][0]["shape"] = json!({"sphere":{"radius":1,"segmets":4}});
    let err = cli(&[&doc.to_string()], 2);
    assert_eq!(err["path"], "parts[0].shape.sphere.segmets");
    for input in [
        r#"{"v":1,"v":1,"parts":[]}"#,
        r#"{"v":1,"parts":[],"x":1}"#,
        r#"{"v":1,"parts":[]}{}"#,
        r#"{"v":1,"parts":[{"id":"a","shape":{"box":[1,1,1]},"ops":[{"rot":[1,1,1]}]}]}"#,
        r#"{"v":1,"parts":[{"id":"a","shape":{"sphere":{"radius":1e999}}}]}"#,
    ] {
        assert_eq!(cli(&[input], 2)["err"], "json");
    }
    assert_eq!(cli(&[r#"{"v":2,"parts":[]}"#], 2)["err"], "version");
}

#[test]
fn raw_tetrahedron_and_orientation_error() {
    let mut doc = json!({"v":1,"parts":[{"id":"tetra","shape":{"mesh":{
        "vertices":[[0,0,0],[1,0,0],[0,1,0],[0,0,1]],
        "triangles":[[0,2,1],[0,1,3],[0,3,2],[1,2,3]]
    }}}]});
    let stats = cli(&[&doc.to_string(), "-s"], 0);
    assert_eq!(stats["parts"][0]["volume"], json!(1.0 / 6.0));
    doc["parts"][0]["shape"]["mesh"]["vertices"][3][2] = json!(-1);
    assert_eq!(cli(&[&doc.to_string()], 2)["err"], "orientation");
}

#[test]
fn does_not_publish_partial_or_overwrite_source_on_failure() {
    let root = tempdir().unwrap();
    let dir = root.path();
    fs::write(dir.join("target.glb"), b"b").unwrap();
    for (arg, error) in [
        ("t1 1", "param"),
        ("b@x1e10", "precision"),
        ("bfoo", "syntax"),
    ] {
        assert_eq!(reply(&[arg, "-o", "target.glb"], &[], dir, 2)["err"], error);
        assert_eq!(fs::read(dir.join("target.glb")).unwrap(), b"b");
        assert_eq!(fs::read_dir(dir).unwrap().count(), 1);
    }
    assert_eq!(
        reply(&["-f", "target.glb", "-o", "./target.glb"], &[], dir, 2)["err"],
        "same_file"
    );
    assert_eq!(
        reply(&["b", "-o", "a.unhandled"], &[], dir, 2)["err"],
        "format"
    );
    assert_eq!(
        reply(&["b", "-o", "no-dir/x.stl"], &[], dir, 3)["err"],
        "io"
    );
    assert_eq!(reply(&["-f", "missing"], &[], dir, 3)["err"], "io");
    fs::create_dir(dir.join("blocked.obj")).unwrap();
    assert_eq!(reply(&["b", "-o", "blocked.obj"], &[], dir, 3)["err"], "io");
    assert!(dir.join("blocked.obj").is_dir());
    assert_eq!(fs::read_dir(dir).unwrap().count(), 2);
}

#[test]
fn oversize_files_stop_at_the_limit() {
    let root = tempdir().unwrap();
    let dir = root.path();
    fs::File::create(dir.join("big"))
        .unwrap()
        .set_len(10_000_000)
        .unwrap();
    assert_eq!(
        reply(&["-f", "big"], &[], dir, 2),
        json!({"err":"limit","resource":"bytes","max":8388608})
    );
}

#[test]
fn stream_preserves_the_last_good_file_then_repairs_the_draft() {
    let dir = tempdir().unwrap();
    let data = b"b2\n^b2=>b2@x1e10\n?\n";
    let args = ["-i", "-o", "part.glb"];
    let result = run(&args, data, dir.path());
    assert_eq!(result.status.code(), Some(2));
    let s = String::from_utf8(result.stdout).unwrap();
    let lines: Vec<Value> = s
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(lines[0], 12);
    assert_eq!(lines[1]["err"], "precision");
    assert_eq!(lines[2]["parts"][0]["volume"], 8.);
    let part = dir.path().join("part.glb");
    let original = fs::read(&part).unwrap();
    reply(&["b2", "-o", "expected.glb"], &[], dir.path(), 0);
    assert_eq!(original, fs::read(dir.path().join("expected.glb")).unwrap());
    let result = run(&args, b"b2@x1e10\n^1e10=>1\n", dir.path());
    assert!(result.status.success());
    assert_ne!(original, fs::read(part).unwrap());
    assert_eq!(cli(&["-i", "b"], 2)["err"], "cli");
}

#[test]
fn compact_groups_work_in_templates_and_custom_patterns() {
    let m = cli(
        &["unit=deck6 2 .25 .125 .5 4 12;pair:$unit@x1!2@x8", "-s"],
        0,
    );
    assert_eq!(m["parts"].as_array().unwrap().len(), 10);
    assert_eq!(m["parts"][0]["id"], "pair_0_0");
    assert_eq!(
        m["parts"][5]["bounds"],
        json!([[6., -2., 2.], [12., 2., 2.25]])
    );
    assert_eq!(m["parts"][9]["triangles"], 48);
    assert_eq!(cli(&["wheel!28"], 2)["err"], "limit");
    assert_eq!(
        cli(&["w=wheel2; $w; $w@z2", "--max-tris", "1"], 2)["err"],
        "budget"
    );
}

#[test]
fn malformed_or_ambiguous_compact_inputs_are_not_silently_truncated() {
    for s in [
        "z",
        "b1 1",
        "b1-2",
        "c2 4 5 6",
        "s1 6.1",
        "i1 2 3",
        "b*0",
        "b@1 2",
        "b@x2 3",
        "b!2*2",
        "b!2r10@x1",
        "b!0",
        "b!2.5",
        "b1e999",
        "b\\n",
        "💥",
        "b☃",
        "b1.2.3",
        "b 2mm",
        "sNaN",
        "x=b!5",
        "v=b;v=c",
        "$missing",
        "\t#empty",
        "b;bad data",
        "b1:+",
        "wheel1 1",
        "rail0",
        "axle1 1 1",
        "deck1 2 1 .5 .5",
    ] {
        assert!(cli(&[s], 2)["err"].is_string(), "{s:?}");
    }
    assert_eq!(cli(&["b1e-2@z1e+1*2ry-90"], 0), json!({"ok":true}));
}

#[test]
fn metric_selectors_are_small_precise_and_fail_before_export() {
    let dir = tempdir().unwrap();
    let model = "body:b2;other:b@x3";
    for (key, expected) in [
        ("p", json!(2)),
        ("t", json!(24)),
        ("n", json!(16)),
        ("b", json!([[-1., -1., -1.], [3.5, 1., 1.]])),
        ("body.v", json!(8.)),
        ("body.a", json!(24.)),
        ("other.g", json!(0)),
        ("body.n", json!(8)),
        ("other.t", json!(12)),
        ("other.b", json!([[2.5, -0.5, -0.5], [3.5, 0.5, 0.5]])),
    ] {
        let out = run(&[model, "-m", key], &[], dir.path());
        assert!(out.status.success());
        assert_eq!(
            serde_json::from_slice::<Value>(&out.stdout).unwrap(),
            expected
        );
    }
    for key in ["v", "a", "g", "other.p", "wat", "x.n", ""] {
        let r = reply(&[model, "-m", key, "-o", "out.glb"], &[], dir.path(), 2);
        assert!(matches!(r["err"].as_str(), Some("metric" | "unknown_id")));
        assert!(!dir.path().join("out.glb").exists());
    }
    assert_eq!(cli(&["b", "-m", "t", "-s"], 2)["err"], "cli");
    assert_eq!(cli(&["-i", "-m", "t"], 2)["err"], "cli");
}

#[test]
fn metric_queries_do_not_commit_the_failed_draft() {
    let dir = tempdir().unwrap();
    let r = run(&["-i"], b"box:b3\n?v\n^3=>0\n?box.a\n?t\n", dir.path());
    assert_eq!(r.status.code(), Some(2));
    let lines: Vec<Value> = String::from_utf8(r.stdout)
        .unwrap()
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    assert_eq!(lines[0], 12);
    assert_eq!(lines[1], 27.);
    assert_eq!(lines[2]["err"], "param");
    assert_eq!(lines[3], 54.);
    assert_eq!(lines[4], 12);
}

#[test]
fn json_objects_are_named_and_error_text_is_bounded() {
    for s in [
        r#"[1,[{"id":"a","shape":{"box":[1,1,1]}}]]"#,
        r#"{"v":1,"parts":[["a",{"box":[1,1,1]}]]}"#,
        r#"{"v":1,"parts":[{"id":"a","shape":{"cylinder":[1,2]}}]}"#,
        r#"{"v":1,"parts":[{"id":"a","shape":{"mesh":[[],[]]}}]}"#,
        r#"{"v":1,"parts":[{"id":"a","shape":{"box":[1,"3",1]}}]}"#,
        r#"{"v":1,"parts":[{"id":"a","shape":{"box":[1,null,1]}}]}"#,
        r#"{"v":1,"parts":[{"id":"a","shape":{"sphere":{"radius":1,"radius":2}}}]}"#,
    ] {
        assert_eq!(cli(&[s], 2)["err"], "json");
    }
    let input = json!({"v":1,"parts":[],"x".repeat(4096):0});
    for args in [vec![], vec!["-s"]] {
        let v = reply(&args, input.to_string().as_bytes(), Path::new("."), 2);
        assert!(v.to_string().len() < 750);
    }
}

#[test]
fn nonzero_numbers_cannot_silently_disappear_and_counts_use_decimal_digits() {
    for s in [
        "k1 1 1e-650",
        "b@x-1e-400",
        "c1 1 4.00000000000000001",
        "s1 3e1",
        "i1 0.0",
    ] {
        assert_eq!(cli(&[s], 2)["err"], "syntax");
    }
    assert_eq!(cli(&["b@x-0.00e-650"], 0)["ok"], true);
    for s in [
        r#"{"v":1,"parts":[{"id":"a","shape":{"cone":{"radius":1,"height":2,"top":1e-650}}}]}"#,
        r#"{"v":1,"parts":[{"id":"a","shape":{"box":[1,1,1]},"ops":[{"move":[1e-650,0,0]}]}]}"#,
    ] {
        let err = cli(&[s], 2);
        assert_eq!(err["err"], "json");
        assert!(err["path"].as_str().unwrap().starts_with("parts[0]"));
    }
}

#[test]
fn targeted_reference_preserves_full_spec_order_without_repeats() {
    let get = |args: &[&str]| {
        let r = run(args, &[], Path::new("."));
        assert!(r.status.success(), "{r:?}");
        String::from_utf8(r.stdout).unwrap()
    };
    let full = get(&["spec"]);
    let mut keys = std::collections::BTreeSet::new();
    for line in full.lines() {
        let topic = line.split(' ').next().unwrap();
        if keys.insert(topic) {
            let one = get(&["spec", topic]);
            assert!(full.contains(&one));
            assert!(one.lines().all(|l| l.split(' ').next() == Some(topic)));
        }
    }
    assert_eq!(
        keys,
        std::collections::BTreeSet::from([
            "io", "b", "c", "k", "s", "i", "a", "p", "t", "deck", "rail", "wheel", "axle", "ops",
            "split", "repair", "bevel", "csg", "stats", "stream", "v3", "fn", "plan", "chamfer",
            "image", "camera", "paint", "texture", "light", "agent", "goals", "budget", "jobs",
            "game", "atlas", "generate", "world", "info", "sweep", "loft", "lathe", "sculpt",
            "brush", "bake", "script", "meshopt", "nature", "areas", "library", "review",
            "concept",
        ])
    );
    assert_eq!(
        get(&["spec", "wheel", "b", "b"]),
        get(&["spec", "b"]) + &get(&["spec", "wheel"])
    );
    assert_eq!(
        cli(&["spec", "b", "invalid"], 2),
        json!({"err":"topic","at":1,"try":"theo spec"})
    );
}

#[test]
fn units_affect_lengths_and_patterns_but_not_angles_or_counts() {
    let metric = cli(&["b1 .5 .25@x2ry90!2@z4", "-s"], 0);
    for program in [
        "mm;b1000 500 250@x2000ry90!2@z4000",
        "# comment before the unit\n cm \nb100 50 25@x200ry90!2@z400",
        "m;b1 .5 .25@x2ry90!2@z4",
    ] {
        assert_eq!(cli(&[program, "-s"], 0), metric, "{program}");
    }
    let generated = cli(&["mm;w=wheel1000;$w@z500", "-s"], 0);
    let metres = cli(&["wheel@z.5", "-s"], 0);
    for (a, b) in generated["parts"]
        .as_array()
        .unwrap()
        .iter()
        .zip(metres["parts"].as_array().unwrap())
    {
        assert_eq!(a["triangles"], b["triangles"]);
        assert!((a["volume"].as_f64().unwrap() - b["volume"].as_f64().unwrap()).abs() < 1e-14);
    }
    let exact = cli(&["mm;b@x2", "-s"], 0);
    assert_eq!(exact["parts"][0]["bounds"][0][0], 0.0015);
    for s in ["mm;cm;b", "b;mm", "x=b;cm;$x", "mm;b;mm;b"] {
        assert_eq!(cli(&[s], 2)["err"], "syntax");
    }
}

#[test]
fn nested_patterns_copy_prior_transforms_in_mixed_radix_order() {
    let r = cli(&["bolt:b@x2!4!2@z3", "-s"], 0);
    let p = &r["parts"];
    assert_eq!(p.as_array().unwrap().len(), 8);
    assert_eq!(p[1]["bounds"][0], json!([-0.5, 1.5, -0.5]));
    assert_eq!(p[4]["bounds"][0], json!([1.5, -0.5, 2.5]));
    assert_eq!(p[7]["id"], "bolt_7");
    assert_eq!(p[7]["bounds"][0], json!([-0.5, -2.5, 2.5]));
    let r = cli(&["b!2@x2!2rz90", "-s"], 0);
    assert_eq!(r["parts"][3]["bounds"][0], json!([-0.5, 1.5, -0.5]));
    let r = cli(&["b@x2~x!2@x5", "-s"], 0);
    assert_eq!(r["parts"][3]["bounds"][0], json!([2.5, -0.5, -0.5]));
}

#[test]
fn upright_circles_move_copies_without_turning_them() {
    // Exact quarter turns. The first copy sits at the offset.
    let r = cli(&["g:b1 2 3@z-1!4^ry90@z5", "-s"], 0);
    let p = r["parts"].as_array().unwrap();
    assert_eq!(p.len(), 4);
    assert_eq!(p[3]["id"], "g_3");
    for (part, [x, z]) in p.iter().zip([[0., 5.], [5., 0.], [0., -5.], [-5., 0.]]) {
        let low = json!([x - 0.5, -1.0, z - 2.5]);
        let high = json!([x + 0.5, 1.0, z + 0.5]);
        assert_eq!(part["bounds"], json!([low, high]));
        assert_eq!(part["volume"], p[0]["volume"]);
    }
    // The same places as a turned ring, but the copies face one way.
    let ring = cli(&["b1 2 3@x5!4", "-s"], 0);
    let upright = cli(&["b1 2 3!4^@x5", "-s"], 0);
    assert_eq!(ring["parts"][0]["bounds"], upright["parts"][0]["bounds"]);
    assert_eq!(ring["parts"][1]["bounds"][0], json!([-1., 4.5, -1.5]));
    assert_eq!(upright["parts"][1]["bounds"][0], json!([-0.5, 4., -1.5]));
    // Units, spaces and further patterns behave as they do elsewhere.
    let metric = cli(&["b1 2 3!4^ry90@z5!2@y4", "-s"], 0);
    assert_eq!(metric["parts"][4]["bounds"][0], json!([-0.5, 3., 3.5]));
    for s in [
        "m;b1 2 3 ! 4 ^ ry90 @z5 !2@y4",
        "g=b1 2 3;$g!4^ry90@z5!2@y4",
    ] {
        assert_eq!(cli(&[s, "-s"], 0)["parts"], metric["parts"], "{s}");
    }
    for s in [
        "b!4^",
        "b!4^ry90",
        "b!4^*2",
        "b!4^@x5r90",
        "b^ry90@z5",
        "b!4ry90@z5",
    ] {
        assert_eq!(cli(&[s], 2)["err"], "syntax", "{s}");
    }
    assert_eq!(cli(&["b!16^@x5!17"], 2)["err"], "limit");
}

#[test]
fn mirror_copies_preserve_winding_and_invert_asymmetric_geometry() {
    let r = cli(&["cap:k1 2 .5 4@2 3 4~xyz", "-s"], 0);
    assert_eq!(r["parts"].as_array().unwrap().len(), 8);
    for i in 0..8 {
        let p = &r["parts"][i];
        assert_eq!(p["volume"], r["parts"][0]["volume"]);
        let center = |axis: usize, base: f64| if i & (1 << axis) != 0 { -base } else { base };
        assert_eq!(
            p["bounds"][0],
            json!([center(0, 2.) - 1., center(1, 3.) - 1., center(2, 4.) - 1.])
        );
    }
    let r = cli(&["k1 2 .5 4@z3~z", "-s"], 0);
    assert_eq!(
        r["parts"],
        cli(&["k1 2 .5 4@z3;k1 2 .5 4@z3*z-1", "-s"], 0)["parts"]
    );
    let dir = tempdir().unwrap();
    reply(&["k1 2 .5 4@z3~z", "-o", "m.obj"], &[], dir.path(), 0);
    reply(
        &["k1 2 .5 4@z3;k1 2 .5 4@z3*z-1", "-o", "e.obj"],
        &[],
        dir.path(),
        0,
    );
    assert_eq!(
        fs::read(dir.path().join("m.obj")).unwrap(),
        fs::read(dir.path().join("e.obj")).unwrap()
    );
}

#[test]
fn chained_patterns_have_hard_expansion_limits() {
    assert_eq!(
        cli(&["b!16@x1!16@y1", "--max-tris", "3072"], 0),
        json!({"ok":true})
    );
    for s in ["b!16!17", "wheel~xy!7", "b!256~z", "b!2!2!2!2!2!2!2!2!2"] {
        assert_eq!(cli(&[s], 2)["err"], "limit", "{s}");
    }
    for s in [
        "b~",
        "b~a",
        "b~xx",
        "b~x@x2",
        "b!3~x*2",
        "x=c~z;$x",
        "b!3@x2!1",
        "b!2r10@x1",
    ] {
        assert_eq!(cli(&[s], 2)["err"], "syntax", "{s}");
    }
}

#[test]
fn split_syntax_budget_and_round_trip_for_each_export() {
    let dir = tempdir().unwrap();
    let input = r#"{"v":1,"parts":[{"id":"p0","shape":{"box":[2,2,2]},"split":[[0,1],[0,8]],"ops":[{"scale":[-1,2,1]}]}]}"#;
    let short = "b2/1 0/0 8*-1 2 1";
    for ext in ["glb", "gltf", "obj", "stl"] {
        let path = format!("f.{ext}");
        let a = reply(
            &[short, "-o", &path, "-s", "--max-tris", "16"],
            &[],
            dir.path(),
            0,
        );
        let before = fs::read(dir.path().join(&path)).unwrap();
        let b = reply(&[input, "-o", &path, "-s"], &[], dir.path(), 0);
        assert_eq!(a, b);
        assert_eq!(a["parts"][0]["volume"], 16.);
        assert_eq!(a["parts"][0]["triangles"], 16);
        assert_eq!(before, fs::read(dir.path().join(&path)).unwrap());
        for (request, err) in [("b/0 1/0 1", "edge"), ("b/0 6", "edge"), ("b/1", "syntax")] {
            let r = reply(&[request, "-o", &path], &[], dir.path(), 2);
            assert_eq!(r["err"], err);
            if request == "b/0 1/0 1" {
                assert_eq!(r["split"], 1);
            }
            assert_eq!(before, fs::read(dir.path().join(&path)).unwrap());
        }
    }
    assert_eq!(
        cli(&[short, "--max-tris", "15"], 2),
        json!({"err":"budget","part":0,"max":15,"need":16})
    );
    let r = cli(&["mm;d=b10/0 1;$d/8 1!2@x20", "-s"], 0);
    assert_eq!(r["parts"][1]["triangles"], 16);
    assert_eq!(r["parts"][1]["vertices"], 10);
}

#[test]
fn split_and_repair_are_strict_and_bounded() {
    for s in [
        "b/",
        "b/0",
        "b/2 4 5",
        "b/0 1.0",
        "b/0 -1",
        "b/0 1e1",
        "b/0 4294967296",
        "b@x2/1 0",
        "rail/0 1",
        "t=b@x2;$t/0 1",
        "b!2/0 1",
    ] {
        assert_eq!(cli(&[s], 2)["err"], "syntax", "{s}");
    }
    let many = format!("b{}", "/0 1".repeat(129));
    assert_eq!(cli(&[&many], 2)["err"], "limit");
    let mut doc: Value = serde_json::from_str(include_str!("../examples/reparatur.json")).unwrap();
    for bad in [
        json!("orient"),
        json!(["all"]),
        json!(["orient", "orient"]),
        json!(false),
        json!(null),
        json!([{"weld":null}]),
    ] {
        doc["parts"][0]["shape"]["mesh"]["repair"] = bad;
        assert_eq!(cli(&[&doc.to_string()], 2)["err"], "json");
    }
    let mut input = json!({"v":1,"parts":[{"id":"x","shape":{"box":[1,1,1]}}]});
    for bad in [
        json!([0, 1]),
        json!([[0, 1, 2]]),
        json!([[0, -1]]),
        json!([[0, 1.1]]),
    ] {
        input["parts"][0]["split"] = bad;
        assert_eq!(cli(&[&input.to_string()], 2)["err"], "json");
    }
    input["parts"][0]["split"] = json!(vec![[0, 1]; 129]);
    assert_eq!(cli(&[&input.to_string()], 2)["err"], "limit");
}

#[test]
fn raw_repair_is_explicit_scoped_logged_and_precedes_splits() {
    let mut doc: Value = serde_json::from_str(include_str!("../examples/reparatur.json")).unwrap();
    let raw = doc.to_string();
    assert_eq!(cli(&[&raw], 0), json!({"ok":true,"fix":4}));
    assert_eq!(cli(&[&raw, "--max-tris", "4"], 2)["need"], 5);
    let response = cli(&[&raw, "-s"], 0);
    assert_eq!(
        response["parts"][0]["repair"],
        json!({
            "orient":[1],"unused":[5],"weld":[[4,0]],"dedup":[[4,0]],"max_move":0,"dv":null
        })
    );
    doc["parts"][0]["split"] = json!([[1, 0]]);
    doc["parts"][0]["ops"] = json!([{"scale":[3,2,-1]}]);
    doc["parts"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"other","shape":{"box":[1,1,1]}}));
    let r = cli(&[&doc.to_string(), "-s"], 0);
    assert_eq!(r["parts"][0]["volume"], 1.);
    assert_eq!(r["parts"][0]["triangles"], 6);
    assert!(r["parts"][1].get("repair").is_none());
    for (field, expected) in [("fix", 4), ("other.fix", 0), ("test.fix", 4)] {
        let output = run(&[&doc.to_string(), "-m", field], &[], Path::new("."));
        assert_eq!(output.status.code(), Some(0));
        assert_eq!(
            serde_json::from_slice::<Value>(&output.stdout).unwrap(),
            expected
        );
    }
    doc["parts"][0]["shape"]["mesh"]
        .as_object_mut()
        .unwrap()
        .remove("repair");
    assert_eq!(cli(&[&doc.to_string()], 2)["err"], "topology");
}

#[test]
fn failed_changes_preserve_last_good_repair_report_file_and_measurements() {
    let dir = tempdir().unwrap();
    let doc: Value = serde_json::from_str(include_str!("../examples/reparatur.json")).unwrap();
    let data = format!("{doc}\n?test.fix\n^weld=>bad\n?fix\n?\n");
    let out = run(&["-i", "-o", "kept.glb"], data.as_bytes(), dir.path());
    assert_eq!(out.status.code(), Some(2));
    let replies: Vec<Value> = std::str::from_utf8(&out.stdout)
        .unwrap()
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    assert_eq!(replies.len(), 5);
    assert_eq!(replies[0], 4);
    assert_eq!(replies[1], 4);
    assert_eq!(replies[2]["err"], "json");
    assert_eq!(replies[3], 4);
    assert_eq!(replies[4]["parts"][0]["repair"]["orient"], json!([1]));
    reply(&[&doc.to_string(), "-o", "ref.glb"], &[], dir.path(), 0);
    assert_eq!(
        fs::read(dir.path().join("kept.glb")).unwrap(),
        fs::read(dir.path().join("ref.glb")).unwrap()
    );
}

#[test]
fn published_look_drives_both_picture_and_interchange() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    let guide = include_str!("../skills/theo/references/bilder.md");
    let json = guide
        .split_once("```json")
        .unwrap()
        .1
        .split_once("```")
        .unwrap()
        .0;
    fs::write(dir.join("stil.json"), json).unwrap();
    let model = "plate:b2;pin:c.2 1@z1.5";
    assert!(guide.contains(model));
    let result = reply(
        &[
            model,
            "--look",
            "stil.json",
            "-o",
            "teile.png",
            "--size",
            "48x32",
            "-s",
        ],
        &[],
        dir,
        0,
    );
    assert_eq!(result["image"]["samples"], 16);
    assert_eq!(result["image"]["bounces"], 2);
    assert_eq!(result["image"]["denoise"], true);
    assert_eq!(result["image"]["width"], 48);
    assert_eq!(result["image"]["height"], 32);
    reply(
        &[model, "--look", "stil.json", "-o", "teile.gltf"],
        &[],
        dir,
        0,
    );
    let out: Value = serde_json::from_slice(&fs::read(dir.join("teile.gltf")).unwrap()).unwrap();
    assert_eq!(out["materials"][0]["name"], "Walnuss");
    assert_eq!(out["materials"][1]["name"], "Messing");
    assert_eq!(out["cameras"][0]["type"], "perspective");
    assert_eq!(out["images"].as_array().unwrap().len(), 1);
    assert_eq!(
        out["extensions"]["KHR_lights_punctual"]["lights"][0]["type"],
        "directional"
    );
}

#[test]
fn png_looks_and_metrics_preserve_sources_and_targets() {
    let dir = tempdir().unwrap();
    let dir = dir.path();
    let look = r#"{"size":[21,32],"pass":"mask","camera":{"eye":[0,0,7],"height":4},"threads":1}"#;
    fs::write(dir.join("look.png"), look).unwrap();
    let path = dir.join("result.PNG");
    let args = [
        "b2",
        "-s",
        "--look",
        "look.png",
        "-o",
        "result.PNG",
        "--size",
        "64x31",
        "--samples",
        "1",
    ];
    let result = reply(&args, &[], dir, 0);
    assert_eq!(result["image"]["width"], 64);
    assert_eq!(result["image"]["height"], 31);
    assert_eq!(result["image"]["camera"]["eye"], json!([0., 0., 7.]));
    assert_eq!(result["image"]["pass"], "mask");
    assert_eq!(result["image"]["samples"], 1);
    let png = fs::read(&path).unwrap();
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
    assert_eq!(&png[16..24], &[0, 0, 0, 64, 0, 0, 0, 31]);
    for (extra, err) in [
        (["--size", "0"], "look"),
        (["--view", "outside"], "look"),
        (["--pass", "foo"], "look"),
        (["--size", "6000x6000"], "limit"),
        (["--threads", "0"], "look"),
        (["--samples", "513"], "look"),
        (["-m", "unknown"], "metric"),
        (["--size", "80by60"], "look"),
    ] {
        assert_eq!(
            reply(&["b", "-o", "result.PNG", extra[0], extra[1]], &[], dir, 2)["err"],
            err
        );
        assert_eq!(fs::read(&path).unwrap(), png);
    }
    assert_eq!(
        reply(&["b", "--look", "look.png", "-o", "look.png"], &[], dir, 2)["err"],
        "same_file"
    );
    assert_eq!(fs::read_to_string(dir.join("look.png")).unwrap(), look);
    assert_eq!(reply(&["b", "--size", "8"], &[], dir, 2)["err"], "output");
    assert_eq!(
        reply(&["b", "--pass", "id", "-o", "file.obj"], &[], dir, 2)["err"],
        "format"
    );
    assert_eq!(fs::read_dir(dir).unwrap().count(), 2);
}

#[test]
fn stream_preserves_png_and_published_camera_after_a_failed_build() {
    let dir = tempdir().unwrap();
    let dir = dir.path();
    let args = [
        "-o",
        "t.png",
        "--size",
        "32",
        "--pass",
        "depth",
        "--threads",
        "1",
    ];
    let expected = run(&[&args[..], &["b2", "-m", "image"]].concat(), &[], dir);
    assert!(expected.status.success());
    let stats: Value = serde_json::from_slice(&expected.stdout).unwrap();
    let bytes = fs::read(dir.join("t.png")).unwrap();
    let stream = run(
        &[&args[..], &["-i"]].concat(),
        b"b2\n?image\n^2=>0\n?\n?image\n",
        dir,
    );
    assert_eq!(stream.status.code(), Some(2));
    let out: Vec<Value> = std::str::from_utf8(&stream.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(out.len(), 5);
    assert_eq!(out[0], 12);
    assert_eq!(out[1], stats);
    assert_eq!(out[2]["err"], "param");
    assert_eq!(out[3]["image"], stats);
    assert_eq!(out[4], stats);
    assert_eq!(fs::read(dir.join("t.png")).unwrap(), bytes);
}

#[test]
fn styled_exports_require_a_matching_target_and_do_not_mutate_geometry() {
    let dir = tempdir().unwrap();
    let dir = dir.path();
    let args = ["a:b@x-1;b:b@x1", "-s", "-o", "pair.gltf"];
    let plain = reply(&args, &[], dir, 0);
    let read =
        || serde_json::from_slice::<Value>(&fs::read(dir.join("pair.gltf")).unwrap()).unwrap();
    let raw = read();
    assert!(raw.get("materials").is_none());
    let styled = reply(
        &[
            &args[..],
            &["--paint", "a=brass", "--paint", "b=copper", "--view", "top"],
        ]
        .concat(),
        &[],
        dir,
        0,
    );
    assert_eq!(styled, plain);
    let doc = read();
    assert_eq!(doc["materials"].as_array().unwrap().len(), 2);
    assert_eq!(doc["cameras"][0]["type"], "orthographic");
    assert_eq!(doc["extensionsUsed"][0], "KHR_lights_punctual");
    assert!(doc["meshes"][0]["primitives"][0]["attributes"]["NORMAL"].is_number());
    for flags in [
        &["--pass", "mask"][..],
        &["--samples", "1"],
        &["--transparent"],
        &["--threads", "2"],
        &["--bounces", "1"],
        &["--denoise"],
    ] {
        assert_eq!(
            reply(&[&args[..], flags].concat(), &[], dir, 2)["err"],
            "format"
        );
        assert_eq!(read(), doc);
    }
    let missing = reply(&[&args[..], &["--paint", "c=brass"]].concat(), &[], dir, 2);
    assert_eq!(missing["err"], "look");
    assert_eq!(missing["path"], "materials[0].parts[0]");
    assert_eq!(read(), doc);
    assert_eq!(
        reply(&["b", "-o", "t.stl", "--paint", "steel"], &[], dir, 2)["err"],
        "format"
    );
    assert_eq!(
        reply(&["b", "-o", "t.png", "--styled"], &[], dir, 2)["err"],
        "format"
    );
    assert_eq!(fs::read_dir(dir).unwrap().count(), 1);
}

#[test]
fn malformed_look_preserves_file_and_reports_line_column_and_path() {
    let dir = tempdir().unwrap();
    let dir = dir.path();
    let path = dir.join("options.json");
    let args = ["b", "--look", "options.json", "-o", "frame.png", "-s"];
    fs::write(
        &path,
        "{\n  \"materials\": [{\"texture\":{\"pattern\":\"wrong\"}}]\n}",
    )
    .unwrap();
    let result = reply(&args, &[], dir, 2);
    assert_eq!(result["err"], "look");
    assert_eq!(result["path"], "materials[0].texture.pattern");
    assert_eq!(result["line"], 2);
    assert!(result["col"].as_u64().unwrap() > 30);
    fs::write(&path, format!("{{\"{}\":1}}", "x".repeat(8192))).unwrap();
    let out = run(&args, &[], dir);
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.len() < 900);
    assert!(!dir.join("frame.png").exists());
}

#[test]
fn failed_material_binding_does_not_replace_published_png_or_session() {
    let dir = tempdir().unwrap();
    let dir = dir.path();
    let options = [
        "--size",
        "36",
        "--paint",
        "plate=copper",
        "--pass",
        "albedo",
        "-o",
        "frame.png",
    ];
    reply(&[&options[..], &["plate:b2"]].concat(), &[], dir, 0);
    let path = dir.join("frame.png");
    let first = fs::read(&path).unwrap();
    let out = run(
        &[&options[..], &["-i"]].concat(),
        b"plate:b2\n?image\n^plate=>bad\n?plate.v\n?image\n",
        dir,
    );
    let events: Vec<Value> = std::str::from_utf8(&out.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(events[0], 12);
    assert_eq!(events[1]["pass"], "albedo");
    assert_eq!(events[2]["err"], "look");
    assert_eq!(events[3], 8.);
    assert_eq!(events[4], events[1]);
    assert_eq!(fs::read(path).unwrap(), first);
}

#[test]
fn short_view_options_reuse_camera_and_protect_output_from_conflicts() {
    let dir = tempdir().unwrap();
    let dir = dir.path();
    let dest = dir.join("x.png");
    let args = ["p", "-o", "x.png", "-s"];
    let opts = [
        "--view",
        "top",
        "--pass",
        "mask",
        "--size",
        "160x96",
        "--samples",
        "1",
        "--height",
        "4",
    ];
    let long = reply(&[&args[..], &opts].concat(), &[], dir, 0);
    let bytes = fs::read(&dest).unwrap();
    assert_eq!(
        long,
        reply(
            &[&args[..], &["-v", "top:mask:160x96:1", "--height", "4"]].concat(),
            &[],
            dir,
            0
        )
    );
    assert_eq!(fs::read(&dest).unwrap(), bytes);
    for extra in [
        &["-v", "top:mask", "--pass", "id"][..],
        &["-v", "top:depth:16", "--size", "16"],
        &["-v", "top:beauty:16:2", "--samples", "1"],
        &["-v", "iso:beauty:12:8:sun"],
        &["-v", "top::16:4"],
        &["-v", "left:mask:12:"],
        &["--height", "4", "--fov", "42"],
    ] {
        let error = reply(&[&args[..], extra].concat(), &[], dir, 2);
        assert!(matches!(error["err"].as_str(), Some("look" | "cli")));
        assert_eq!(fs::read(&dest).unwrap(), bytes);
    }
    assert_eq!(
        reply(&["p", "-v", "top:mask", "-o", "a.glb"], &[], dir, 2)["err"],
        "format"
    );
    let info = reply(
        &[
            "b",
            "-v",
            "iso:albedo:32",
            "-p",
            "steel",
            "--fov",
            "24",
            "-o",
            "x.png",
            "-s",
        ],
        &[],
        dir,
        0,
    );
    assert!((info["image"]["camera"]["fov"].as_f64().unwrap() - 24.).abs() < 1e-8);
}

#[path = "cli/profiles.rs"]
mod profiles;
