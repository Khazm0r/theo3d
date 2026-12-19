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

fn recipe(key: &str) -> Value {
    serde_json::from_slice(&fs::read(format!("examples/generate/{key}.json")).unwrap()).unwrap()
}
fn load(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

#[test]
fn editable_sources_round_trip_for_every_generator() {
    let root = tempfile::tempdir().unwrap();
    for key in [
        "pine", "snow", "oak", "maple", "rock", "grass", "terrain", "gate", "house", "tower",
        "wall", "window", "corner", "roof",
    ] {
        let dir = root.path().join(key);
        let info = run(
            &["generate", "-", "-o", dir.to_str().unwrap()],
            recipe(key),
            0,
        );
        let model = load(&dir.join("model.json"));
        assert_eq!(model["v"], 1);
        assert_eq!(
            model["parts"].as_array().unwrap().len(),
            info["parts"].as_u64().unwrap() as usize
        );
        assert_eq!(
            model,
            run(&["generate", "-"], load(&dir.join("recipe.json")), 0)
        );
        assert_eq!(info, load(&dir.join("generated.json")));
        let count = run(
            &[
                "-f",
                dir.join("model.json").to_str().unwrap(),
                "--look",
                dir.join("look.json").to_str().unwrap(),
                "-o",
                dir.join("model.glb").to_str().unwrap(),
                "-m",
                "t",
            ],
            Value::Null,
            0,
        );
        assert_eq!(count, info["triangles"]);
    }
}

#[test]
fn variation_is_repeatable_and_keeps_reference_height() {
    let root = tempfile::tempdir().unwrap();
    for (key, kind) in [
        ("pine", "pine"),
        ("snow", "pine"),
        ("maple", "oak"),
        ("grass", "grass"),
        ("rock", "rock"),
    ] {
        let mut job = recipe(key);
        let before = run(&["generate", "-"], job.clone(), 0);
        job["seed"] = json!(u32::MAX);
        let dir = root.path().join(key);
        let info = run(
            &["generate", "-", "-o", dir.to_str().unwrap()],
            job.clone(),
            0,
        );
        let after = load(&dir.join("model.json"));
        assert_ne!(before, after);
        assert_eq!(run(&["generate", "-"], job.clone(), 0), after);
        assert!(info["bounds"][0][2].as_f64().unwrap().abs() < 1e-10);
        if key != "rock" {
            let height = job["make"][kind]["height"].as_f64().unwrap();
            assert!((info["bounds"][1][2].as_f64().unwrap() - height).abs() < 1e-10);
        }
    }
}

#[test]
fn module_socket_sections_and_gate_clearance() {
    let root = tempfile::tempdir().unwrap();
    let mut sections = vec![];
    for key in ["gate", "window", "wall", "corner", "tower"] {
        let mut sockets = Value::Null;
        for seed in [42, 65] {
            let dir = root.path().join(format!("{key}{seed}"));
            let mut r = recipe(key);
            r["seed"] = json!(seed);
            let info = run(
                &["generate", "-", "-o", dir.to_str().unwrap()],
                r.clone(),
                0,
            );
            let s = &info["features"]["sockets"];
            assert_eq!(s[0]["id"], "west");
            assert_eq!(s[0]["position"][0], -2.);
            if !sockets.is_null() {
                assert_eq!(sockets, *s);
            }
            sockets = s.clone();
            for socket in s.as_array().unwrap() {
                sections.push(socket["section"].clone());
                for k in 0..3 {
                    assert_eq!(
                        socket["normal"][k].as_f64().unwrap() * 2.,
                        socket["position"][k].as_f64().unwrap()
                    );
                }
            }
            if key == "gate" {
                let target = dir.join("export");
                let out = run(
                    &[
                        "game",
                        "--recipe",
                        "-",
                        "--resolution",
                        "64",
                        "-o",
                        target.to_str().unwrap(),
                    ],
                    r,
                    0,
                );
                let opening = &info["features"]["opening"];
                for b in out["collision"]["boxes"].as_array().unwrap() {
                    let x = b["center"][0].as_f64().unwrap().abs()
                        - 0.5 * b["size"][0].as_f64().unwrap();
                    let z = b["center"][2].as_f64().unwrap() - 0.5 * b["size"][2].as_f64().unwrap();
                    assert!(
                        x + 1e-5 >= opening["width"].as_f64().unwrap() * 0.5
                            || z + 1e-5 >= opening["height"].as_f64().unwrap()
                    );
                }
            }
        }
    }
    assert!(sections.iter().all(|s| s == &json!([0.38, 3.2])));
}

// Read exported binary positions without depending on the UV or normal indices.
fn edge(file: &Path, axis: usize, coord: f32) -> BTreeSet<[u32; 3]> {
    let bytes = fs::read(file).unwrap();
    let n = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let doc: Value = serde_json::from_slice(&bytes[20..20 + n]).unwrap();
    let view = &doc["bufferViews"][0];
    let start = n + 28 + view["byteOffset"].as_u64().unwrap() as usize;
    let stride = view["byteStride"].as_u64().unwrap() as usize;
    let count = doc["accessors"][0]["count"].as_u64().unwrap() as usize;
    (0..count)
        .filter_map(|i| {
            let p: [f32; 3] = std::array::from_fn(|k| {
                let pos = start + stride * i + 4 * k;
                f32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap())
            });
            (p[axis] == coord).then(|| p.map(|x| if x == 0. { 0 } else { x.to_bits() }))
        })
        .collect()
}

#[test]
fn neighbouring_terrain_borders_agree_before_and_after_collapse() {
    let root = tempfile::tempdir().unwrap();
    let mut results = vec![];
    for (id, tile) in [[-2, -1], [-1, -1], [-2, 0]].into_iter().enumerate() {
        let mut r = recipe("terrain");
        r["make"]["terrain"]["tile"] = json!(tile);
        let dir = root.path().join(id.to_string());
        let asset = run(
            &[
                "game",
                "--recipe",
                "-",
                "--lod",
                "1000,600",
                "--resolution",
                "64",
                "--godot",
                "-o",
                dir.to_str().unwrap(),
            ],
            r,
            0,
        );
        assert_eq!(asset["collision"]["type"], "heightmap");
        assert_eq!(asset["xy_border"], json!(["ground"]));
        assert_eq!(asset["levels"][2]["triangles"], 600);
        let field = load(&dir.join("heightmap.json"));
        assert_eq!(field["heights"].as_array().unwrap().len(), 625);
        results.push(asset["generated"]["features"]["height_edges"].clone());
    }
    for (id, axis, coord, a, b) in [
        ("1", 0, -8., "east", "west"),
        ("2", 2, 0., "north", "south"),
    ] {
        assert_eq!(results[0][a], results[id.parse::<usize>().unwrap()][b]);
        let original = edge(&root.path().join("0/lod0.glb"), axis, coord);
        assert_eq!(original.len(), 50);
        for lod in 0..3 {
            for tile in ["0", id] {
                assert_eq!(
                    original,
                    edge(
                        &root.path().join(format!("{tile}/lod{lod}.glb")),
                        axis,
                        coord
                    )
                );
            }
        }
    }
}

#[test]
fn seed_and_size_guards_leave_no_partial_models() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("invalid");
    for job in [
        json!({"v":2,"seed":17,"make":{"rock":{"size":1}}}),
        json!({"v":1,"seed":-1,"make":{"rock":{"size":1}}}),
        json!({"v":1,"seed":3,"make":{"oak":{"height":10,"branches":999999}}}),
        json!({"v":1,"seed":3,"make":{"pine":{"height":10,"tiers":2}}}),
        json!({"v":1,"seed":3,"make":{"grass":{"height":2,"blades":97}}}),
        json!({"v":1,"seed":3,"make":{"terrain":{"tile":[1,2],"size":8,"relief":2,"cells":1000000000,"base":1}}}),
        json!({"v":1,"seed":3,"make":{"building":{"module":"gate","span":1,"height":3,"thickness":0.2}}}),
        json!({"v":1,"seed":3,"make":{"rock":{"size":10,"script":"x"}}}),
        json!({"v":1,"seed":3,"make":{"rock":{"size":10},"oak":{"height":2,"branches":5}}}),
    ] {
        let err = run(&["generate", "-", "-o", dir.to_str().unwrap()], job, 2);
        assert!(err["err"].is_string());
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
    }
}
#[test]
fn gate_requires_three_groups_or_explicitly_disabled_collision() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("gate");
    let r = run(
        &[
            "game",
            "--recipe",
            "-",
            "--resolution",
            "64",
            "--colliders",
            "2",
            "-o",
            dir.to_str().unwrap(),
        ],
        recipe("gate"),
        2,
    );
    assert_eq!(r["err"], "collision");
    assert_eq!(r["need"], 3);
    assert!(!dir.exists());
    let r = run(
        &[
            "game",
            "--recipe",
            "-",
            "--resolution",
            "64",
            "--colliders",
            "3",
            "-o",
            dir.to_str().unwrap(),
        ],
        recipe("gate"),
        0,
    );
    assert_eq!(r["collision"]["triangles"], 36);
}
