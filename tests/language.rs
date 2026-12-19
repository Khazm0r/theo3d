//! End-to-end public entry points. JSON is fed back over stdin rather
//! than through a platform-specific command-line escaping convention.
use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};
use tempfile::tempdir;

fn run(args: &[&str], input: &str, expected: i32) -> Vec<Value> {
    run_jobs(args, input, expected, None)
}
fn run_jobs(args: &[&str], input: &str, expected: i32, jobs: Option<&str>) -> Vec<Value> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_theo"));
    if let Some(n) = jobs {
        command.env("THEO_JOBS", n);
    }
    let mut child = command
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let out = std::thread::scope(|s| {
        s.spawn(move || stdin.write_all(input.as_bytes()).unwrap());
        child.wait_with_output().unwrap()
    });
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(
        out.stderr.is_empty(),
        "{args:?} {:?}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(out.status.code(), Some(expected), "{args:?} {input} {text}");
    text.lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}
fn one(args: &[&str], input: &str, expected: i32) -> Value {
    let mut v = run(args, input, expected);
    assert_eq!(v.len(), 1);
    v.pop().unwrap()
}
fn normal(program: &str) -> String {
    let graph = one(&["--plan"], program, 0);
    assert_eq!(graph["v"], 3);
    graph.to_string()
}

#[test]
fn same_graph_reports_and_four_serializations() {
    let text = include_str!("../examples/lochplatte.theo");
    let graph = normal(text);
    assert_eq!(
        graph,
        include_str!("../examples/lochplatte.json").trim_end()
    );
    let short = "v3;w=120mm;h=w/20;d=w/4;b(w,60mm,h)-row(c(5mm,2*h,32)@x(-1.5*d),4,x(d))";
    assert_eq!(normal(short), graph);
    let temp = tempdir().unwrap();
    for fmt in ["obj", "stl", "glb", "gltf"] {
        let file = temp.path().join(format!("model.{fmt}"));
        let args = ["-o", file.to_str().unwrap(), "-s"];
        let expected = one(&args, text, 0);
        let bytes = fs::read(&file).unwrap();
        assert_eq!(expected["parts"][0]["genus"], 4);
        assert_eq!(expected["parts"][0]["triangles"], 540);
        for p in [short, &graph] {
            assert_eq!(one(&args, p, 0), expected);
            assert_eq!(fs::read(&file).unwrap(), bytes);
        }
    }
}

#[test]
fn all_primitive_graphs_and_edit_order_roundtrip() {
    let programs = [
        "v3;box()",
        "v3;cylinder(2,height=5)",
        "v3;k(2,5,1,16)",
        "v3;s(2,12,6)",
        "v3;i(1,1)",
        "v3;capsule(1,4,10,3)",
        "v3;p(1,.3,4,9)",
        "v3;t(.75,.2,16,6)",
        "v3;scale(rotate(move(b(),z(2)),[15deg,0,45deg]),[-1,2,1])",
        "v3;split(split(b(),0,1),0,8)",
        "v3;f(c(1,2,6),1,7,.25,.5)",
        "v3;cut(b(6)-b(4),c(1,10,8))",
        "v3;g=b(2);u([g@x(-2),g@x(2),g])",
        "v3;intersect([b(10),b(4),b(2)])",
        "v3;pick(row(b(),4,x(3)),2)",
        "v3;pin=b();[row(pin,2,y(2)),parts(cap=pin@z(2))]",
        "v3;let h=1cm; parts(base=box(h),top=instance(b(h),[0,0,2*h]))",
    ];
    let mut requests = String::new();
    for p in programs {
        let graph = normal(p);
        assert_eq!(normal(&graph), graph);
        requests.push_str(&format!("{p}\n{graph}\n"));
    }
    let out = run(&["-i", "-s"], &requests, 0);
    assert_eq!(out.len(), programs.len() * 2);
    for (p, pair) in programs.into_iter().zip(out.chunks_exact(2)) {
        assert_eq!(pair[0]["ok"], true, "{p}: {pair:?}");
        assert_eq!(pair[0], pair[1], "{p}");
    }
}

#[test]
fn rollback_preserves_measurements_and_file_for_all_stages() {
    let tmp = tempdir().unwrap();
    let path = tmp.path().join("model.glb");
    let p = path.to_str().unwrap();
    let ok = "v3;w=2mm;b(w)";
    one(&["-o", p], ok, 0);
    let good = fs::read(&path).unwrap();
    for (bad, code) in [
        ("v3;b(1mm+1deg)", "type"),
        ("v3;b(unknown)", "undefined"),
        ("v3;pin=b();pin-pin", "empty_result"),
        ("v3;b()+b()@[1,1,0]", "touching"),
        ("v3;f(b(),0,1,.2,2)", "bevel_width"),
        ("v3;b(1,1,1e-8)@z(1)", "precision"),
        ("v3;[b()-b()]", "single"),
        ("v3;v=b();f(v,0,99,.1)", "edge"),
        ("v3;b(2)-c(.5,3,8)", "budget"),
    ] {
        let r = run(
            &["-i", "-o", p, "--max-tris", "44"],
            &format!("{ok}\n{bad}\n?t\n?b\n"),
            2,
        );
        assert_eq!(r[0], 12);
        assert_eq!(r[1]["err"], code, "{bad} {r:?}");
        assert_eq!(r[2], 12);
        assert_eq!(
            r[3],
            json!([[-0.001, -0.001, -0.001], [0.001, 0.001, 0.001]])
        );
        assert_eq!(fs::read(&path).unwrap(), good, "{bad}");
    }
    let r = run(
        &["-i", "-o", p],
        "v3;w=2mm;b(w)\n^2mm=>2deg\n?t\n^2deg=>4mm\n?b",
        0,
    );
    assert_eq!(r[1]["err"], "type");
    assert_eq!(r[3], 12);
    assert_eq!(r[4][1][0], 0.002);
    assert_ne!(fs::read(path).unwrap(), good);
}

#[test]
fn static_plan_and_runtime_enforce_distinct_costs() {
    let p = "v3;b(2)-c(.5,3,8)";
    let r = one(&["--plan", "--max-tris", "43"], p, 2);
    assert_eq!(r["need"], 44);
    assert_eq!(r["stage"], "input");
    let g = one(&["--plan", "--max-tris", "44"], p, 0);
    let r = one(&["--max-tris", "44"], &g.to_string(), 2);
    assert_eq!(r["path"], "nodes[2]");
    assert_eq!(r["stage"], "node");
    assert_eq!(r["need"], 48);
    assert_eq!(one(&["--max-tris", "48", "-m", "t"], p, 0), 48);
    let tmp = tempdir().unwrap();
    let file = tmp.path().join("blocked.obj");
    assert_eq!(
        one(&["--plan", "-o", file.to_str().unwrap()], "", 2)["err"],
        "cli"
    );
    assert!(!file.exists());
}

#[test]
fn chained_material_statistics_and_transformations() {
    let island = include_str!("../examples/insel.theo");
    let report = one(&["-s"], island, 0);
    assert_eq!(report["volume"], 640.);
    assert_eq!(report["components"], 2);
    assert_eq!(report["shells"], 4);
    assert_eq!(report["cavities"], 2);
    assert_eq!(report["parts"][3]["role"], "cavity");
    let lines = run(
        &["-i"],
        "v3;g=b(10)-b(8);sc(r(g,90deg),[-2,1,1])\n?v\n?kind\n?cavities\nv3;(b()-b())+b(2)\n?v\nv3;b()-b()\n?b\n?v\n",
        0,
    );
    assert_eq!(
        lines,
        vec![
            json!(24),
            json!(976.),
            json!("cavity"),
            json!(1),
            json!(12),
            json!(8.),
            json!(0),
            Value::Null,
            json!(0.)
        ]
    );
}

#[test]
fn width_limits_and_edge_discovery_survive_session_queries() {
    let lines = run(&["-i"], "v3;p=c(1,2,6);p\n?chamfers\n^;p=>;p\n", 2);
    assert_eq!(lines[0], 24);
    let edges = lines[1].as_array().unwrap();
    assert_eq!(edges.len(), 6);
    assert_eq!(edges[0]["edge"], json!([1, 7]));
    assert!((edges[0]["degrees"].as_f64().unwrap() - 120.).abs() < 1e-10);
    assert_eq!(lines[2]["err"], "ambiguous");
    let diag = one(&[], "v3;f(b(2),0,1,.1,2)", 2);
    assert_eq!(diag["why"], "second");
    assert_eq!(diag["max_exclusive"], 2.);
    assert_eq!(diag["node"], 1);
    assert_eq!(one(&["-m", "v"], "v3;f(b(2),0,1,.25,.5)", 0), 7.875);
}

#[test]
fn versioned_legacy_programs_and_lowered_json_are_compatible() {
    for p in [
        "b",
        "b2/0 1/0 8",
        "b2%0 1 .25",
        "mm;b20;b20@x10;-%0 1 1",
        "gear=p1 .5 2 12;w:$gear@x3ry30!4",
        "wheel",
        "cm;b2~xz",
        "b2;b1 1 4;-",
    ] {
        let before = one(&["-s"], p, 0);
        let marked = format!("v1;{p}");
        assert_eq!(one(&["-s"], &marked, 0), before);
        let graph = normal(&marked);
        assert_eq!(normal(p), graph);
        assert_eq!(one(&["-s"], &graph, 0), before);
    }
    let raw = include_str!("../examples/reparatur.json");
    assert_eq!(one(&["--plan"], raw, 2)["err"], "raw_plan");
    assert_eq!(one(&["-m", "fix"], raw, 0), 4);
}

#[test]
fn session_cache_traces_dependencies_and_reuses_json_only_after_a_real_success() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("test.glb");
    let base = "v3;w=1;pin=b();[pin@x(w),pin@y(2)]";
    let moved = "v3;w=4;pin=b();[pin@x(w),pin@y(2)]";
    let graph = normal(moved);
    let stream = format!(
        "{base}\n?cache\n^w=1=>w=4\n?cache\n?b\nv3;b(1,1,1e-8)@z(1)\n?cache\n{graph}\n?cache\n{moved}\n^pin=b()=>pin=b(2)\n?cache\n?b\n"
    );
    let result = run(
        &["-i", "-o", file.to_str().unwrap(), "--cache-tris", "1000"],
        &stream,
        0,
    );
    assert_eq!(
        result[1],
        json!({"built":3,"hits":0,"max":1000,"stored":3,"triangles":36})
    );
    assert_eq!(result[3]["hits"], 2);
    assert_eq!(result[3]["built"], 1);
    assert_eq!(result[4][1][0], 4.5);
    assert_eq!(result[5]["err"], "precision");
    assert_eq!(result[6], result[3]);
    assert_eq!(result[8]["hits"], 3);
    assert_eq!(result[8]["built"], 0);
    assert_eq!(result[11]["hits"], 0);
    assert_eq!(result[12][1][0], 5.);
    let reference = dir.path().join("independent.glb");
    one(
        &["-o", reference.to_str().unwrap()],
        &moved.replace("pin=b()", "pin=b(2)"),
        0,
    );
    assert_eq!(fs::read(file).unwrap(), fs::read(reference).unwrap());
}

#[test]
fn bounded_cache_never_shares_changes_or_loses_a_last_good_snapshot() {
    let p = "v3;q=b(2);q-q@x(1)";
    let requests = format!(
        "{p}\n?cache\n{p}\n?cache\n^x(1)=>x(0.5)\n?cache\n?v\n^0.5=>oops\n?cache\n?v\n^oops=>1\n?cache\n?v\nb\n?cache\n"
    );
    let r = run(&["-i", "--cache-tris", "12"], &requests, 0);
    assert_eq!(
        r[1],
        json!({"max":12,"built":3,"hits":0,"stored":1,"triangles":12})
    );
    assert_eq!(r[3]["hits"], 1);
    assert_eq!(r[5]["hits"], 1);
    assert_eq!(r[6], 2.);
    assert_eq!(r[7]["err"], "undefined");
    assert_eq!(r[8], r[5]);
    assert_eq!(r[9], r[6]);
    assert_eq!(r[11]["hits"], 1);
    assert_eq!(r[12], 4.);
    assert_eq!(r[14]["stored"], 0);
    assert_eq!(r[14]["triangles"], 0);
    let state = run(&["-i", "--cache-tris", "1000"], &requests, 0);
    assert_eq!(state[3]["hits"], 3);
    assert_eq!(state[5]["hits"], 1);
    assert_eq!(state[6], 2.);
    assert_eq!(state[12], 4.);
    for n in ["0", "1000001"] {
        assert_eq!(one(&["-i", "--cache-tris", n], "", 2)["err"], "cache");
    }
    assert_eq!(one(&["--cache-tris", "20"], "", 2)["err"], "cli");
}

#[test]
fn cached_and_direct_sessions_match_including_empty_and_failed_intermediates() {
    let programs = [
        "v3;q=b(4);q-b(2)",
        "v3;q=b(4);q-b(3)",
        "v3;q=b(4);q-b(3)",
        "?v",
        "?cavities",
        "v3;q=b(4);q-q",
        "?kind",
        "?t",
        "v3;q=b(4);(q-q)+q",
        "?v",
        "v3;q=b(4);q+q@[4,4,0]",
        "?kind",
        "v3;q=b(4);(q+q@[4,4,0])-q",
        "?kind",
        "v3;q=b(4);q+q@x(4)",
        "?v",
        "v3;split(b(),0,1)",
        "v3;f(b(),0,1,.1)",
        "?v",
        "v3;q=b(4);[q,q]",
        "?p",
        "v3;q=b(4);parts(primary=q,copy=q)",
        "?primary.v",
        "v3;q=b(4);parts(copy=q,primary=q)",
        "?copy.v",
        "v3;b(2)-c(.5,3,8)",
        "?copy.v",
        "v3;w=b(4);sc(w,[-1,1,1])",
        "?b",
        "?chamfers",
    ]
    .join("\n");
    let direct = run(&["-i", "--max-tris", "44", "-s"], &programs, 0);
    for bound in ["1", "20", "1000000"] {
        let cached = run(
            &["-i", "--max-tris", "44", "-s", "--cache-tris", bound],
            &programs,
            0,
        );
        assert_eq!(cached, direct);
    }
}

#[test]
fn parallel_placements_preserve_bytes_error_order_and_partial_cache() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("batches.glb");
    let base =
        "v3;pin=c(.4,1,80);[pin@x(0),pin@x(2),pin@x(4),pin@x(6),pin@x(8),pin@x(10),pin@x(12)]";
    let moved = base.replace("x(6)", "x(7)");
    let degenerate = base.replace("x(2)", "x(1e20)").replace("x(8)", "x(1e25)");
    let precision = base.replace("x(2)", "x(1e7)").replace("x(8)", "x(2e7)");
    let stream =
        format!("{base}\n?cache\n{moved}\n?cache\n{degenerate}\n?cache\n{precision}\n?cache\n?t\n");
    let mut previous = None;
    for capacity in ["640", "10000"] {
        let run = |n| {
            let r = run_jobs(
                &["-i", "--cache-tris", capacity, "-o", file.to_str().unwrap()],
                &stream,
                2,
                Some(n),
            );
            assert_eq!(r[3]["hits"], if capacity == "640" { 2 } else { 7 });
            assert_eq!(r[4]["node"], 2);
            assert_eq!(r[4]["err"], "degenerate");
            assert_eq!(r[6]["part"], 1);
            assert_eq!(r[6]["err"], "precision");
            assert_eq!(r[5], r[3]);
            assert_eq!(r[7], r[3]);
            assert_eq!(r[8], 2240);
            (r, fs::read(&file).unwrap())
        };
        let serial = run("1");
        for n in ["2", "16", "32", "0", "invalid"] {
            let parallel = run(n);
            assert_eq!(serial.0, parallel.0);
            assert!(serial.1 == parallel.1);
        }
        if let Some(bytes) = previous {
            assert!(serial.1 == bytes);
        }
        previous = Some(serial.1);
    }
}
