use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

fn run(args: &[&str], input: Value, expect: i32) -> Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_theo"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if !input.is_null() {
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.to_string().as_bytes())
            .unwrap();
    }
    let out = child.wait_with_output().unwrap();
    assert_eq!(
        out.status.code(),
        Some(expect),
        "{args:?} {}",
        String::from_utf8_lossy(&out.stdout)
            .chars()
            .take(360)
            .collect::<String>()
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

fn basic() -> Value {
    json!({"v":1,"seed":919,"chunk":3.0,"view":[0,-6,2],"far":20,
         "prototypes":[{"id":"crate","program":"left:b.5;right:b.5@x0.6","colliders":1,
            "look":{"materials":[{"parts":["left"],"name":"Red","color":"e84929"},{"parts":["right"],"name":"Blue","color":"1122dd"}]}}],
         "place":[{"id":"crate","at":[0,0,0]}]})
}
fn export(path: &Path, job: Value, expect: i32) -> Value {
    run(
        &["world", "-", "-o", path.to_str().unwrap(), "--godot"],
        job,
        expect,
    )
}
fn load(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}
fn doc(path: &Path) -> Value {
    let b = fs::read(path).unwrap();
    assert_eq!(&b[..4], b"glTF");
    let n = u32::from_le_bytes(b[12..16].try_into().unwrap()) as usize;
    serde_json::from_slice(&b[20..20 + n]).unwrap()
}

#[test]
fn placements_reuse_geometry_but_keep_their_own_transforms() {
    let root = tempfile::tempdir().unwrap();
    let mut job = basic();
    job["place"] = json!([{"id":"crate","at":[-4,2,1],"yaw":90,"scale":2},{"id":"crate","at":[0,0,0]},
        {"id":"crate","at":[32,0,1]}]);
    let path = root.path().join("pack");
    let report = export(&path, job.clone(), 0);
    assert_eq!(report["full"]["triangles"], 72);
    assert_eq!(report["full"]["resources"]["stored_triangles"], 24);
    assert_eq!(report["stats"]["placement_bytes"], 60);
    assert_eq!(report["stats"]["colliders"], 3);
    assert_eq!(report["view"]["instances"], 2);
    assert_eq!(load(&path.join("source.json")), job);
    let g = doc(&path.join("world.glb"));
    let meshes = g["meshes"].as_array().unwrap();
    assert_eq!(meshes.len(), 1);
    let parts = meshes[0]["primitives"].as_array().unwrap();
    assert_eq!(parts.len(), 2);
    assert_ne!(parts[0]["material"], parts[1]["material"]);
    let nodes = g["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|n| !n["mesh"].is_null())
        .collect::<Vec<_>>();
    assert_eq!(nodes.len(), 3);
    assert!(nodes.iter().all(|n| n["mesh"] == 0));
    assert_eq!(nodes[0]["translation"], json!([-4., 1., -2.]));
    assert_eq!(nodes[0]["scale"], json!([2., 2., 2.]));
    assert!(
        (nodes[0]["rotation"][1].as_f64().unwrap() - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-6
    );
    assert_eq!(
        load(&path.join("world.json"))["batches"][0]["chunk"],
        json!([-2, 0])
    );
    assert_eq!(export(&path, basic(), 3)["err"], "io");
    assert_eq!(load(&path.join("source.json")), job);
}
#[test]
fn fixed_seed_spacing_exclusions_and_deterministic_files() {
    let root = tempfile::tempdir().unwrap();
    let mut job = basic();
    job["place"] = json!([]);
    job["scatter"] = json!([{"id":"crate","rect":[-19,-19,19,19],"count":350,"spacing":1.1,"exclude":[[-3,-4,4,5]],"scale":[0.6,1.3]}]);
    let a = root.path().join("a");
    let b = root.path().join("b");
    let r = export(&a, job.clone(), 0);
    assert_eq!(r["full"]["instances"], 350);
    assert_eq!(r, export(&b, job.clone(), 0));
    for f in [
        "placements.bin",
        "world.glb",
        "view.glb",
        "world.json",
        "library.glb",
        "world.tscn",
        "world.gd",
    ] {
        assert_eq!(
            fs::read(a.join(f)).unwrap(),
            fs::read(b.join(f)).unwrap(),
            "{f}"
        );
    }
    let bytes = fs::read(a.join("placements.bin")).unwrap();
    let mut previous: Vec<(f32, f32)> = vec![];
    for row in bytes.chunks_exact(20) {
        let coord = |i: usize| f32::from_le_bytes(row[i..i + 4].try_into().unwrap());
        let (x, y) = (coord(0), coord(4));
        assert!(!((-3.0..=4.0).contains(&x) && (-4.0..=5.0).contains(&y)));
        assert!((0.6..=1.3).contains(&coord(16)));
        assert!(
            previous
                .iter()
                .all(|&(u, v)| (x - u).hypot(y - v) >= 1.09999)
        );
        previous.push((x, y));
    }
    job["seed"] = json!(37);
    let c = root.path().join("c");
    export(&c, job, 0);
    assert_ne!(bytes, fs::read(c.join("placements.bin")).unwrap());
}

#[test]
fn reject_bad_jobs_and_budget_misses_without_partial_exports() {
    let root = tempfile::tempdir().unwrap();
    let dest = root.path().join("world");
    let mut bad = vec![];
    for (key, value) in [
        ("v", json!(99)),
        ("view", json!([0, 0, 1e12])),
        ("chunk", json!(0)),
        ("far", json!(-1)),
        ("something", json!(7)),
        ("place", json!([])),
        ("place", json!([{"id":"missing","at":[0,0,0]}])),
        ("place", json!([{"id":"crate","at":[0,0,0],"scale":-1}])),
        ("place", json!([{"id":"crate","at":[0,0,0],"snap":true}])),
        (
            "scatter",
            json!([{"id":"crate","rect":[0,0,1,1],"spacing":2,"count":3}]),
        ),
        (
            "prototypes",
            json!([{"id":"crate","program":"b"},{"id":"crate","program":"c"}]),
        ),
        ("prototypes", json!([{"id":"crate","file":"../other"}])),
        (
            "prototypes",
            json!([{"id":"crate","model":{"v":1},"program":"b"}]),
        ),
        (
            "prototypes",
            json!([{"id":"crate","program":"b","atlas":32,"texture_size":16}]),
        ),
        (
            "prototypes",
            json!([{"id":"crate","program":"b","lod":[9,10]}]),
        ),
        (
            "ground",
            json!({"first":[i32::MAX,0],"grid":[1,1],"size":2,"cells":2,"base":1,"relief":2}),
        ),
        (
            "ground",
            json!({"first":[0,0],"grid":[1,1],"size":2,"cells":0,"base":1,"relief":2}),
        ),
    ] {
        let mut j = basic();
        j[key] = value;
        bad.push(j);
    }
    for job in bad {
        let r = export(&dest, job, 2);
        assert!(r["err"].is_string());
        assert!(!dest.exists());
    }
    let mut job = basic();
    job["prototypes"][0]["lod"] = json!([1]);
    let r = export(&dest, job, 4);
    assert_eq!(r["err"], "quality");
    assert_eq!(r["written"], false);
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
}

#[test]
fn ridiculous_counts_precede_geometry_and_do_not_overflow() {
    let root = tempfile::tempdir().unwrap();
    for (count, resource) in [
        (usize::MAX, "instances"),
        (50_000, "instances"),
        (8192, "colliders"),
    ] {
        let mut job = basic();
        job["prototypes"][0]["program"] = json!("this should never be parsed");
        job["scatter"] = json!([{"id":"crate","count":count,"rect":[-4,-4,4,4]}]);
        let r = export(&root.path().join("x"), job, 2);
        assert_eq!(r["err"], "limit");
        assert_eq!(r["resource"], resource);
    }
}

#[test]
fn empty_view_keeps_the_complete_model_and_library() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("empty");
    let mut job = basic();
    job["view"] = json!([0, -300, 4]);
    job["prototypes"][0] =
        json!({"id":"crate","model":{"v":1,"parts":[{"id":"ball","shape":{"box":[1,1,1]}}]}});
    let r = export(&dir, job, 0);
    assert_eq!(r["view"]["instances"], 0);
    assert!(r["view"]["file"].is_null());
    assert!(!dir.join("view.glb").exists());
    assert!(dir.join("world.glb").is_file());
    assert_eq!(r["library"]["stored_triangles"], 12);
}

#[test]
fn native_render_reads_packed_atlas_and_uses_stable_ids() {
    let root = tempfile::tempdir().unwrap();
    let mut job = basic();
    job["prototypes"][0]["atlas"] = json!(128);
    job["place"] =
        json!([{"id":"crate","at":[-1,0,0],"yaw":52,"scale":1.25},{"id":"crate","at":[1,0,0]}]);
    let mut files = BTreeSet::new();
    for pass in ["beauty", "normal", "depth", "mask", "id", "albedo"] {
        let mut prior = None;
        for threads in [1, 4] {
            let target = root.path().join(format!("{pass}{threads}"));
            let look = root.path().join("camera.json");
            fs::write(&look,json!({"threads":threads,"samples":2,"size":[100,64],"pass":pass,"denoise":true,"bounces":1}).to_string()).unwrap();
            let r = run(
                &[
                    "world",
                    "-",
                    "-o",
                    target.to_str().unwrap(),
                    "--preview",
                    "--look",
                    look.to_str().unwrap(),
                ],
                job.clone(),
                0,
            );
            assert_eq!(r["library"]["images"], 1);
            let png = fs::read(target.join("world.png")).unwrap();
            assert!(png.starts_with(b"\x89PNG"));
            assert_eq!(png, fs::read(target.join("view.png")).unwrap());
            if let Some(other) = prior {
                assert_eq!(png, other);
            }
            prior = Some(png);
        }
        files.insert(prior.unwrap());
    }
    assert_eq!(files.len(), 6);
}

#[test]
fn snapped_placements_match_top_triangles_on_negative_and_outer_edges() {
    let root = tempfile::tempdir().unwrap();
    let mut j = basic();
    j["ground"] = json!({"first":[-1,-1],"grid":[2,1],"cells":4,"size":4.0,"relief":3.0,"base":0.4,"collision":true});
    j["place"] = json!([{"id":"crate","at":[-3.75,-1.25,0],"snap":true},{"id":"crate","at":[-3.25,-1.75,0],"snap":true},
                         {"id":"crate","at":[4,0,0],"snap":true}]);
    let d = root.path().join("land");
    export(&d, j.clone(), 0);
    let data = load(&d.join("world.json"));
    let a = &data["prototypes"][1]["heightmap"]["heights"];
    let h = |i: usize| a[i].as_f64().unwrap();
    let positions = fs::read(d.join("placements.bin")).unwrap();
    let mut seen = 0;
    for row in positions.chunks_exact(20) {
        let coord = |i: usize| f32::from_le_bytes(row[i..i + 4].try_into().unwrap()) as f64;
        let x = coord(0);
        let y = coord(4);
        let goal = if x == -3.75 {
            0.25 * h(10) + 0.25 * h(6) + 0.5 * h(5)
        } else if x == -3.25 {
            0.25 * h(10) + 0.5 * h(11) + 0.25 * h(6)
        } else if x == 4. && y == 0. {
            data["prototypes"][2]["heightmap"]["heights"][4]
                .as_f64()
                .unwrap()
        } else {
            continue;
        };
        assert!((coord(8) - goal).abs() < 1e-5);
        seen += 1;
    }
    assert_eq!(seen, 3);
    j["place"][2]["at"] = json!([4.01, 0, 0]);
    assert_eq!(export(&root.path().join("bad"), j, 2)["field"], "snap");
}
