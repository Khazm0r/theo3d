//! End-to-end tests through the public command, including Windows publication.
use serde_json::{Value, json};
use std::io::Write;
use std::process::{Command, Stdio};
use std::{fs, path::Path};

fn text(dir: &Path, s: &str, args: &[&str], status: i32) -> Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_theo"))
        .current_dir(dir)
        .args(["agent", "-"])
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let _ = child.stdin.take().unwrap().write_all(s.as_bytes());
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(status), "{args:?} {out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
    let line = String::from_utf8(out.stdout).unwrap();
    assert_eq!(line.lines().count(), 1);
    let response: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(response["v"], 1);
    response
}
fn agent(j: &Value, args: &[&str], status: i32) -> Value {
    text(Path::new("."), &j.to_string(), args, status)
}
fn width() -> Value {
    json!({"v":1,"model":"v3;w=8mm;b(w,14mm,2mm)","edit":{"w":[4,48,1]},"goals":[{"metric":"size.x","target":0.026,"tol":1e-10}]})
}
fn assembly() -> Value {
    json!({"v":1,"model":"# Montage ©\r\nv3;l=-2;right=2;parts(A=b()@x(l),B=b()@x(right))",
        "edit":{"right":[1,10,1],"l":[-10,-1,1]},
        "goals":[{"metric":"gap.x","part":"A","other":"B","target":15},{"metric":"center.x","target":0}]})
}
fn visual() -> Value {
    json!({"v":1,"model":"v3;w=4mm;d=12mm;b(w,d,22mm)","edit":{"w":[1,48,1],"d":[1,48,1]},
        "views":{"top":{"height":0.064,"size":[64,64]},"front":{"height":0.064,"size":[64,64]}},
        "goals":[{"metric":"width","target":28,"view":"front","via":["w"]},
        {"metric":"height","target":16,"view":"top","via":["d"]},
        {"metric":"height","target":22,"view":"front","via":[]},
        {"metric":"coverage","target":1,"view":"front","rect":[31,31,2,2]},
        {"metric":"border","target":0,"view":"top"}]})
}
#[test]
fn literal_edits_keep_other_occurrences_and_derived_expressions() {
    let mut j = width();
    j["model"] = json!("# w=8mm\r\nv3; w=8mm;d=8mm;h=w/2;b(w,d,h)");
    j["goals"]
        .as_array_mut()
        .unwrap()
        .push(json!({"metric":"size.z","target":0.013,"tol":1e-8}));
    let r = agent(&j, &["--source", "--trace"], 0);
    assert_eq!(r["source"], "# w=8mm\r\nv3; w=26mm;d=8mm;h=w/2;b(w,d,h)");
    assert_eq!(r["used"]["changes"], 1);
    assert_eq!(r["trace"][0]["set"], json!({"w":26.}));
    assert_eq!(r["got"], json!([0.026, 0.013]));
    assert_eq!(r["edit"][0]["line"], 2);
    j["edit"] = json!({"h":[1,32,1]});
    assert_eq!(agent(&j, &[], 2)["err"], "edit");
}
#[test]
fn no_regression_even_if_sum_of_distances_improves() {
    let mut j = width();
    j["goals"]
        .as_array_mut()
        .unwrap()
        .push(json!({"metric":"size.x","min":0.007,"max":0.008,"via":[]}));
    j["budget"] = json!({"stall":4});
    let result = agent(&j, &["--trace", "--source"], 4);
    assert_eq!(result["stop"], "stalled");
    assert_eq!(result["best"], 0);
    assert_eq!(result["source"], j["model"]);
    assert_eq!(result["open"][0]["via"], json!(["w"]));
    assert_eq!(result["trace"][0]["blocked"], json!([1]));
    for step in result["trace"].as_array().unwrap() {
        assert_eq!(step["parent"], 0);
        assert_eq!(step["result"], "regression");
    }
}
#[test]
fn coupled_correction_records_every_attempt_and_actual_changed_fields() {
    let r = agent(&assembly(), &["--trace", "--source"], 0);
    assert_eq!(r["values"], json!({"l":-8.,"right":8.}));
    let trace = r["trace"].as_array().unwrap();
    assert!(trace.iter().any(|e| e["result"] == "regression"));
    let last = trace.last().unwrap();
    assert_eq!(last["method"], "coupled");
    assert_eq!(last["parent"], 0);
    assert_eq!(last["set"].as_object().unwrap().len(), 2);
    assert_eq!(
        trace.iter().map(|e| e.to_string().len() + 1).sum::<usize>() as u64,
        r["used"]["token_bound"].as_u64().unwrap()
    );
    assert_eq!(
        trace
            .iter()
            .map(|e| e["set"].as_object().unwrap().len())
            .sum::<usize>() as u64,
        r["used"]["changes"].as_u64().unwrap()
    );
    assert_eq!(agent(&assembly(), &["--trace", "--source"], 0), r);
}
#[test]
fn original_measurement_and_unknown_parts_have_open_diagnostics() {
    let r = agent(&width(), &["--check", "--source"], 4);
    assert_eq!(r["stop"], "paused");
    assert_eq!(r["used"]["trials"], 0);
    assert_eq!(r["open"][0]["got"], 0.008);
    let mut j = width();
    j["edit"] = json!({});
    j["goals"][0]["part"] = json!("Missing");
    let r = agent(&j, &["--source"], 4);
    assert_eq!(r["error"]["err"], "unknown_id");
    assert_eq!(r["error"]["goal"], 0);
    assert_eq!(r["error"]["id"], "Missing");
    assert_eq!(r["source"], Value::Null);
    assert_eq!(r["valid"], false);
}
#[test]
fn screen_goals_use_visible_pixels_and_two_fixed_views() {
    let output = agent(&visual(), &["--source", "--trace"], 0);
    assert_eq!(output["initial"]["got"], json!([4., 12., 22., 1., 0.]));
    assert_eq!(output["got"], json!([28., 16., 22., 1., 0.]));
    assert_eq!(output["values"], json!({"d":16.,"w":28.}));
    let occluded = json!({"v":1,"model":"v3;p=0mm;parts(A=b(10mm,4mm,8mm)@x(p),B=b(32mm,4mm,16mm)@y(-8mm))",
        "edit":{"p":[-31,31,1]},"views":{"front":{"height":0.064,"size":[64,64]}},
        "goals":[{"metric":"pixels","view":"front","part":"A","target":80,"rect":[48,28,10,8]}]});
    let r = agent(&occluded, &["--trace"], 0);
    assert_eq!(r["initial"]["got"], json!([0.]));
    assert_eq!(r["values"]["p"], 21.);
    assert_eq!(r["got"], json!([80.]));
}
#[test]
fn correct_invalid_radius_and_retain_diagnostic_before_recovery() {
    let j = json!({"v":1,"model":"v3;q=0mm;c(q,3mm,16)","edit":{"q":[0,20,1]},
        "goals":[{"metric":"size.x","target":0.012,"tol":1e-8}]});
    let r = agent(&j, &["--trace", "--source"], 0);
    assert_eq!(r["initial"]["error"]["field"], "radius");
    assert_eq!(r["initial"]["error"]["node"], 0);
    assert_eq!(r["initial"]["error"]["line"], 1);
    assert_eq!(r["source"], "v3;q=6mm;c(q,3mm,16)");
    assert!(
        r["trace"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["result"] == "recovered")
    );
}
#[test]
fn failed_trial_never_replaces_valid_geometry_or_the_last_file() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("last.glb"), b"gold").unwrap();
    let j = json!({"v":1,"model":"v3;w=2;b(w)","edit":{"w":[0,2,1]},
        "goals":[{"metric":"size.x","target":0}]});
    let run = |flags: &[&str]| text(d.path(), &j.to_string(), flags, 4);
    let r = run(&["-o", "last.glb", "--source", "--trace"]);
    assert_eq!(r["written"], false);
    assert_eq!(r["stop"], "exhausted");
    assert_eq!(r["source"], "v3;w=1;b(w)");
    assert_eq!(r["trace"][0]["result"], "invalid");
    assert_eq!(r["trace"][0]["error"]["err"], "param");
    assert_eq!(fs::read(d.path().join("last.glb")).unwrap(), b"gold");
    assert_eq!(run(&["-o", "last.glb", "--best"])["written"], true);
    assert!(
        fs::read(d.path().join("last.glb"))
            .unwrap()
            .starts_with(b"glTF")
    );
}
#[test]
fn all_limits_protect_the_initial_check() {
    for (limits, stop) in [
        (json!({"tokens":0}), "tokens"),
        (json!({"tokens":47}), "tokens"),
        (json!({"ms":0}), "time"),
        (json!({"changes":0}), "changes"),
    ] {
        let mut j = width();
        j["budget"] = limits;
        let r = agent(&j, &["--source"], 4);
        assert_eq!(r["stop"], stop);
        assert_eq!(r["source"], j["model"]);
        assert_eq!(r["used"]["token_bound"], 0);
        assert_eq!(r["used"]["changes"], 0);
        j["goals"][0]["target"] = json!(0.008);
        assert_eq!(agent(&j, &[], 0)["used"]["trials"], 0);
    }
    let mut j = assembly();
    j["budget"] = json!({"changes":1});
    let r = agent(&j, &[], 4);
    assert_eq!(r["stop"], "changes");
    assert_eq!(r["used"]["changes"], 1);
}
#[test]
fn blocked_assembly_and_ambiguous_measurements() {
    let mut j = json!({"v":1,"model":"b;b@x2","goals":[{"metric":"volume","target":2}]});
    let r = agent(&j, &[], 4);
    assert_eq!(r["error"]["err"], "metric");
    j["goals"][0] = json!({"metric":"parts","target":1});
    assert_eq!(agent(&j, &[], 4)["stop"], "locked");
    j["model"] = json!("b2;b2@2 2 0;+");
    assert_eq!(agent(&j, &[], 4)["error"]["err"], "touching");
    j["model"] = json!("b2;b;-");
    j["goals"] = json!([{"metric":"cavities","target":1},{"metric":"volume","target":7},
        {"metric":"parts","target":2},{"metric":"components","target":1}]);
    assert_eq!(agent(&j, &[], 0)["got"], json!([1., 7., 2., 1.]));
    j["model"] = json!("b@x100000000");
    assert_eq!(agent(&j, &[], 4)["error"]["err"], "precision");
}

#[test]
fn full_replay_reproduces_receipts_and_refuses_edited_history() {
    let d = tempfile::tempdir().unwrap();
    let job = assembly();
    let q = job.to_string();
    let full = text(d.path(), &q, &["--trace", "--source", "-o", "full.glb"], 0);
    let r = text(
        d.path(),
        &q,
        &[
            "--checkpoint",
            "s.json",
            "--steps",
            "2",
            "--trace",
            "-o",
            "later.glb",
        ],
        4,
    );
    assert_eq!(r["stop"], "paused");
    assert_eq!(r["used"]["trials"], 2);
    assert!(!d.path().join("later.glb").exists());
    let saved = d.path().join("s.json");
    let bytes = fs::read(&saved).unwrap();
    let check = |j: &str| text(d.path(), j, &["--resume", "s.json", "-o", "later.glb"], 2);
    let mut other = job.clone();
    other["goals"][0]["target"] = json!(7);
    assert_eq!(check(&other.to_string())["err"], "resume");
    assert_eq!(fs::read(&saved).unwrap(), bytes);
    let mut forged: Value = serde_json::from_slice(&bytes).unwrap();
    forged["events"][0] = json!("invented");
    fs::write(&saved, forged.to_string()).unwrap();
    assert_eq!(check(&q)["trial"], 1);
    assert_eq!(fs::read_to_string(&saved).unwrap(), forged.to_string());
    assert!(!d.path().join("later.glb").exists());
    fs::write(&saved, &bytes).unwrap();
    let resumed = text(
        d.path(),
        &q,
        &[
            "--resume",
            "s.json",
            "--source",
            "--trace",
            "-o",
            "later.glb",
        ],
        0,
    );
    assert_eq!(full, resumed);
    assert_eq!(
        fs::read(d.path().join("full.glb")).unwrap(),
        fs::read(d.path().join("later.glb")).unwrap()
    );
    assert_eq!(
        text(d.path(), &q, &["--resume", "s.json", "-s"], 0)["runtime"]["replayed"],
        full["used"]["trials"]
    );
}
#[test]
fn resume_can_raise_but_not_silently_reset_the_budget() {
    let d = tempfile::tempdir().unwrap();
    let mut job = assembly();
    job["budget"] = json!({"changes":1});
    let r = text(d.path(), &job.to_string(), &["--checkpoint", "j"], 4);
    assert_eq!(r["stop"], "changes");
    job["budget"]["changes"] = json!(0);
    assert_eq!(
        text(d.path(), &job.to_string(), &["--resume", "j"], 2)["err"],
        "resume"
    );
    job["budget"]["changes"] = json!(30);
    assert_eq!(
        text(d.path(), &job.to_string(), &["--resume", "j", "--trace"], 0),
        agent(&job, &["--trace"], 0)
    );
}
#[test]
fn exact_threshold_and_no_hidden_charge_for_a_vetoed_request() {
    let mut j = width();
    j["budget"] = json!({"tokens":1});
    let r = agent(&j, &[], 4);
    let n = r["required_bound"].as_u64().unwrap();
    j["budget"]["tokens"] = json!(n - 1);
    assert_eq!(agent(&j, &[], 4)["used"]["trials"], 0);
    j["budget"]["tokens"] = json!(n);
    assert!(agent(&j, &[], 0)["used"]["token_bound"].as_u64().unwrap() <= n);
}
#[test]
fn evidence_is_opt_in_portable_and_cannot_overwrite_a_source() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    let mut j = visual();
    let original = j.as_object_mut().unwrap().remove("model").unwrap();
    fs::write(p.join("Übung.theo"), original.as_str().unwrap()).unwrap();
    let cmd = |args: &[&str], code| text(p, &j.to_string(), args, code);
    assert_eq!(
        cmd(&["-f", "Übung.theo", "-o", "./Übung.theo"], 2)["err"],
        "same_file"
    );
    assert_eq!(
        cmd(&["-f", "Übung.theo", "--checkpoint", "x", "-o", "x"], 2)["err"],
        "same_file"
    );
    assert_eq!(fs::read_to_string(p.join("Übung.theo")).unwrap(), original);
    let r = cmd(
        &[
            "-f",
            "Übung.theo",
            "-o",
            "ok.theo",
            "--evidence",
            "Bilder",
            "--source",
        ],
        0,
    );
    assert_eq!(r["source"], fs::read_to_string(p.join("ok.theo")).unwrap());
    assert_eq!(
        r["source"],
        fs::read_to_string(p.join("Bilder/best.theo")).unwrap()
    );
    let index: Value =
        serde_json::from_slice(&fs::read(p.join("Bilder/report.json")).unwrap()).unwrap();
    assert_eq!(index["got"], r["got"]);
    for version in ["input", "best"] {
        for view in ["front", "top"] {
            for pass in ["id", "beauty"] {
                let b = fs::read(p.join(format!("Bilder/{version}-{view}-{pass}.png"))).unwrap();
                assert!(b.starts_with(b"\x89PNG\r\n\x1a\n"));
                assert_eq!(&b[16..24], &[0, 0, 0, 64, 0, 0, 0, 64]);
            }
        }
    }
    assert_eq!(
        cmd(&["-f", "Übung.theo", "--evidence", "Bilder"], 3)["err"],
        "io"
    );
    let out = cmd(
        &[
            "-f",
            "Übung.theo",
            "-o",
            "bild.png",
            "-v",
            "front:id:64",
            "--height",
            "0.064",
            "-s",
        ],
        0,
    );
    assert_eq!(out["image"]["pass"], "id");
    assert_eq!(
        fs::read(p.join("bild.png")).unwrap(),
        fs::read(p.join("Bilder/best-front-id.png")).unwrap()
    );
}
#[test]
fn no_edit_no_format_changes_and_non_v3_programs_are_measurable() {
    let d = tempfile::tempdir().unwrap();
    let j = json!({"v":1,"model":"# Gültig\r\nmm;b8 6 2\n","goals":[{"metric":"size.y","target":0.006}]});
    let r = text(d.path(), &j.to_string(), &["-o", "ok.theo", "--trace"], 0);
    assert!(r["trace"].as_array().unwrap().is_empty());
    assert_eq!(
        fs::read_to_string(d.path().join("ok.theo")).unwrap(),
        j["model"]
    );
    assert_eq!(agent(&j, &["--check"], 0)["used"]["changes"], 0);
}
#[test]
fn strict_jobs_never_interpret_paths_or_typographical_errors() {
    for raw in [
        r#"[1,"b",{},[]]"#,
        r#"{"v":1,"model":"b","goals":[]}"#,
        r#"{"v":1,"model":"b","goals":[["size.x",1]]}"#,
        r#"{"v":1,"model":"b","goals":[{"metric":"size.x","target":1,"target":2}]}"#,
        r#"{"v":1,"model":"v3;w=1;b(w)","goals":[{"metric":"size.x","target":1}],"edit":{"w":[0,3,1],"w":[0,2,1]}}"#,
        r#"{"v":1,"model":"b","goals":[{"metric":"size.x","target":1e-9999}]}"#,
    ] {
        assert_eq!(text(Path::new("."), raw, &[], 2)["err"], "job", "{raw}");
    }
    for (field, v) in [
        ("target", Value::Null),
        ("via", json!(["no"])),
        ("via", json!(["w", "w"])),
        ("rect", json!([0, 0, 1, 1])),
        ("max", json!(3)),
        ("other", json!("B")),
        ("view", json!("top")),
        ("tol", json!(-1)),
        ("metric", json!("sixe.x")),
        ("part", json!("../x")),
    ] {
        let mut j = width();
        j["goals"][0][field] = v;
        assert_eq!(agent(&j, &[], 2)["err"], "job");
    }
    for (field, v) in [
        ("budget", json!({"changes":513})),
        ("budget", json!({"stall":0})),
        ("budget", json!({"tokens":2000001})),
        ("budget", json!({"ms":3600001})),
        ("budget", json!([1])),
        ("path", json!("unexpected")),
        ("v", json!(2)),
        ("max_tris", json!(0)),
        ("views", json!({"foo":{"height":1}})),
    ] {
        let mut j = width();
        j[field] = v;
        assert_eq!(agent(&j, &[], 2)["err"], "job");
    }
    for rect in [[0, 0, 0, 5], [0, 0, 65, 64], [u32::MAX, 0, 2, 1]] {
        let mut j = visual();
        j["goals"][3]["rect"] = json!(rect);
        assert_eq!(agent(&j, &[], 2)["err"], "job");
    }
}

#[test]
fn locate_invalid_parameters_through_names_and_do_not_reset_the_rest() {
    let mut j = json!({"v":1,"model":"v3;u=3;d=2;a1=-2;k=a1*2;parts(F=b(u),Pin=c(height=d,radius=k))",
        "edit":{"u":[1,9,1],"d":[-4,10,1],"a1":[-2,8,1]},
        "goals":[{"metric":"size.x","part":"Pin","target":12,"tol":1e-8}]});
    let start = agent(&j, &["--check"], 4);
    assert_eq!(start["suspects"], json!(["a1"]));
    assert_eq!(start["repair_order"][0], "a1");
    assert_eq!(start["open"][0]["via"], json!(["d", "a1"]));
    let r = agent(&j, &["--trace"], 0);
    assert_eq!(r["trace"][0]["set"], json!({"a1":3.}));
    assert_eq!(r["used"]["changes"], 1);
    j["model"] = json!("v3;u=3;d=-1;a1=-2;k=a1*2;parts(F=b(u),Pin=c(height=d,radius=k))");
    let r = agent(&j, &["--trace"], 0);
    assert_eq!(r["values"], json!({"a1":3.,"d":3.,"u":3.}));
    assert_eq!(r["trace"][0]["result"], "invalid");
    assert_eq!(r["trace"][1]["method"], "repair");
    assert_eq!(r["trace"][1]["parent"], 0);
    assert_eq!(r["used"]["changes"], 3);
    j["goals"][0]["via"] = json!(["u"]);
    let denied = agent(&j, &["--trace"], 4);
    assert_eq!(denied["repair_order"], json!(["u"]));
    assert_eq!(denied["valid"], false);
    assert_eq!(denied["best"], 0);
}
#[test]
fn infer_geometry_dependencies_but_keep_occluders_for_images() {
    let j = json!({"v":1,"model":"v3;s1=1;d=2;h=3;unused=8;w=s1*2;items=parts(A=b(w),B=b(d)@x(3));[items,parts(C=b(h)@x(6))]",
        "edit":{"d":[1,5,1],"h":[1,5,1],"s1":[1,5,1],"unused":[1,8,1]},
        "views":{"front":{"height":16,"size":[16,16]}},
        "goals":[{"metric":"gap.x","part":"A","other":"B","target":9},
            {"metric":"width","part":"A","view":"front","target":7},
            {"metric":"size.x","part":"A","target":6}]});
    let r = agent(&j, &["--check"], 4);
    assert_eq!(r["open"][0]["via"], json!(["s1", "d"]));
    assert_eq!(r["open"][1]["via"], json!(["s1", "d", "h"]));
    assert_eq!(r["open"][2]["via"], json!(["s1"]));
}

#[test]
fn analytic_first_step_respects_grid_and_rechecks_the_scene() {
    let j = json!({"v":1,"model":"v3;off=2cm;w=4cm;b(w,2cm,3cm)@x(off)","edit":{"off":[-20,20,1],"w":[1,20,1]},
        "goals":[{"metric":"min.x","target":-0.09,"tol":1e-10},{"metric":"max.x","target":0.05,"tol":1e-10}]});
    let r = agent(&j, &["--trace", "-s"], 0);
    assert_eq!(r["values"], json!({"off":-2.,"w":14.}));
    assert_eq!(r["trace"][0]["method"], "dimensions");
    assert_eq!(r["used"]["trials"], 1);
    assert_eq!(r["used"]["changes"], 2);
    let times = r["runtime"]["measured_ms"].as_array().unwrap();
    assert_eq!(times.len(), 2);
    assert!(times[0].as_f64().unwrap() <= times[1].as_f64().unwrap());
    assert!(times[1].as_f64().unwrap() <= r["runtime"]["ms"].as_f64().unwrap());
    let mut limited = j.clone();
    limited["budget"] = json!({"changes":1});
    let stopped = agent(&limited, &["--source"], 4);
    assert_eq!(stopped["used"]["trials"], 0);
    assert_eq!(stopped["source"], j["model"]);
    let mut guard = j;
    guard["goals"]
        .as_array_mut()
        .unwrap()
        .push(json!({"metric":"size.x","max":0.04,"via":[]}));
    let r = agent(&guard, &["--trace"], 4);
    assert_eq!(r["trace"][0]["result"], "regression");
    assert_eq!(r["trace"][0]["blocked"], json!([2]));
    assert!(r["got"][2].as_f64().unwrap() <= 0.04);
}
#[test]
fn reject_too_many_entries_and_inconsistent_prior_budgets() {
    let mut j = width();
    j["goals"] = Value::Array(vec![j["goals"][0].clone(); 33]);
    assert_eq!(agent(&j, &[], 2)["err"], "job");
    j["goals"] = json!([{"metric":"size.y","target":1,"via":null}]);
    assert_eq!(agent(&j, &[], 2)["err"], "job");
    let dir = tempfile::tempdir().unwrap();
    let src = assembly().to_string();
    text(dir.path(), &src, &["--checkpoint", "x"], 0);
    let journal = dir.path().join("x");
    let log: Value = serde_json::from_slice(&fs::read(&journal).unwrap()).unwrap();
    for (field, change) in [
        ("events", Value::Array(vec![json!(""); 513])),
        ("budget", json!([20, 10000, 30000, 10])),
        ("budget", json!({"tokens":1})),
        ("budget", json!({"ms":0})),
        ("budget", json!({"stall":1})),
        (
            "budget",
            json!({"changes":log["events"].as_array().unwrap().len()}),
        ),
    ] {
        let mut bad = log.clone();
        bad[field] = change;
        fs::write(&journal, bad.to_string()).unwrap();
        assert_eq!(
            text(dir.path(), &src, &["--resume", "x"], 2)["err"],
            "resume"
        );
        assert_eq!(fs::read_to_string(&journal).unwrap(), bad.to_string());
    }
}
