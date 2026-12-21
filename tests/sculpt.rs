//! Public commands, atomic exports, real texture bytes and editor round trips.
use serde_json::{Value, json};
use std::fs;
use std::path::Path;
use std::process::Command;

fn run(root: &Path, args: &[&str], code: i32) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_theo"))
        .current_dir(root)
        .args(args)
        .output()
        .unwrap();
    let result = String::from_utf8_lossy(&output.stdout);
    assert_eq!(
        output.status.code(),
        Some(code),
        "{args:?} {} {}",
        result.chars().take(500).collect::<String>(),
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

fn model() -> Value {
    json!({"v":1,"parts":[{"id":"Tile","shape":{"box":[1,1,1]},"sculpt":{"subdivide":2,"strokes":[
        {"brush":"draw","normal":[0,0,1],"path":[[-0.13,0,0.5],[0.13,0,0.5]],"radius":0.4,"strength":0.2}
    ]}}]})
}

fn glb(path: &Path) -> (Value, Vec<u8>) {
    let data = fs::read(path).unwrap();
    assert_eq!(&data[0..4], b"glTF");
    let n = u32::from_le_bytes(data[12..16].try_into().unwrap()) as usize;
    (
        serde_json::from_slice(&data[20..20 + n]).unwrap(),
        data[28 + n..].to_vec(),
    )
}

fn png<'a>(doc: &Value, bin: &'a [u8], index: usize) -> &'a [u8] {
    let id = doc["textures"][index]["source"].as_u64().unwrap() as usize;
    let v = &doc["bufferViews"][doc["images"][id]["bufferView"].as_u64().unwrap() as usize];
    let start = v["byteOffset"].as_u64().unwrap_or(0) as usize;
    let size = v["byteLength"].as_u64().unwrap() as usize;
    &bin[start..start + size]
}

#[test]
fn offline_editor_preserves_strokes_and_part_selection() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path();
    let mut m = model();
    m["parts"].as_array_mut().unwrap().insert(
        0,
        json!({"id":"Other","shape":{"box":[1,1,1]},"ops":[{"move":[3,0,0]}]}),
    );
    fs::write(p.join("tile.json"), m.to_string()).unwrap();
    let stats = run(p, &["-f", "tile.json", "-s"], 0);
    assert_eq!(stats["parts"][1]["triangles"], 192);
    assert!(stats["parts"][1]["bounds"][1][2].as_f64().unwrap() > 0.57);
    assert_eq!(run(p, &["-f", "tile.json", "--plan"], 2)["err"], "raw_plan");
    let args = [
        "sculpt",
        "-f",
        "tile.json",
        "--part",
        "Tile",
        "-o",
        "work.html",
    ];
    let result = run(p, &args, 0);
    assert_eq!(result["preserved_v1"], true);
    assert_eq!(result["base_triangles"], 12);
    assert_eq!(result["triangles"], 192);
    assert_eq!(result["strokes"], 1);
    let html = fs::read_to_string(p.join("work.html")).unwrap();
    assert!(html.contains("Content-Security-Policy") && !html.contains("<script src="));
    let payload: Value = serde_json::from_str(
        html.split_once("id=\"source\">")
            .unwrap()
            .1
            .split_once("</script>")
            .unwrap()
            .0,
    )
    .unwrap();
    assert_eq!(payload["part"], 1);
    assert_eq!(payload["base"]["parts"][0], m["parts"][0]);
    assert!(payload["base"]["parts"][1].get("sculpt").is_none());
    assert_eq!(payload["strokes"], m["parts"][1]["sculpt"]["strokes"]);
    assert_eq!(payload["mesh"]["triangles"].as_array().unwrap().len(), 192);
    for extra in [["--subdivide", "7"], ["--relax", "2"]] {
        run(p, &[args.as_slice(), &extra].concat(), 2);
        assert_eq!(fs::read_to_string(p.join("work.html")).unwrap(), html);
    }
    run(
        p,
        &["sculpt", "Tile:b", "--part", "Missing", "-o", "work.html"],
        2,
    );
    run(p, &["sculpt", "-o", "tile.json"], 2);
    assert_eq!(
        fs::read_to_string(p.join("tile.json")).unwrap(),
        m.to_string()
    );
    let frozen = run(
        p,
        &[
            "sculpt",
            "b2;c.5 4;-",
            "--subdivide",
            "0",
            "-o",
            "compact.html",
        ],
        0,
    );
    assert_eq!(frozen["preserved_v1"], false);
    assert_eq!(frozen["base_triangles"], frozen["triangles"]);
}

#[test]
fn bad_brush_commands_and_unreachable_points_fail_before_output() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path();
    let check = |m: Value| {
        fs::write(p.join("tile.json"), m.to_string()).unwrap();
        let reply = run(p, &["-f", "tile.json", "-o", "never.glb"], 2);
        assert!(!p.join("never.glb").exists());
        reply
    };
    for bad in [
        Value::Null,
        json!({}),
        json!([]),
        json!({"subdivide":9}),
        json!({"subdivide":1,"relax":1.1}),
        json!({"strokes":[[]]}),
        json!({"strokes":null}),
        json!({"rough":true}),
    ] {
        let mut m = model();
        m["parts"][0]["sculpt"] = bad;
        check(m);
    }
    for (field, bad) in [
        ("brush", json!("grab")),
        ("radius", json!(0)),
        ("path", json!([])),
        ("path", json!([[0, 1]])),
        ("mirror", json!("zq")),
        ("delta", json!([1, 0, 1])),
        ("normal", Value::Null),
        ("falloff", json!("step")),
        ("strength", json!(0)),
        ("typo", json!(4)),
    ] {
        let mut m = model();
        m["parts"][0]["sculpt"]["strokes"][0][field] = bad;
        check(m);
    }
    let mut m = model();
    m["parts"][0]["sculpt"]["strokes"][0]["path"] = json!([[45, 45, 45]]);
    let e = check(m);
    assert_eq!(e["err"], "sculpt_miss");
    assert_eq!(e["stroke"], 0);
    let mut huge = model();
    huge["parts"][0]["sculpt"]["subdivide"] = json!(8);
    huge["parts"][0]["sculpt"]["strokes"][0]["path"] = json!(vec![[0, 0, 0]; 256]);
    assert!(check(huge)["err"].is_string());
}

#[test]
fn embedded_normal_matches_sidecar_and_changes_the_preview_only_when_selected() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path();
    fs::write(p.join("tile.json"), model().to_string()).unwrap();
    fs::write(p.join("normal.json"),r#"{"pass":"normal","camera":{"eye":[0,0,3],"target":[0,0,0],"height":1.2},"size":[80,80],"samples":1}"#).unwrap();
    let options = [
        "game",
        "Tile:b",
        "--look",
        "normal.json",
        "--preview",
        "--resolution",
        "64",
        "--atlas",
        "128",
        "--bake-normals",
        "--max-miss",
        "0",
    ];
    let mapped = run(
        p,
        &[&options[..], &["--high", "tile.json", "-o", "mapped"]].concat(),
        0,
    );
    let neutral = run(p, &[&options[..], &["-o", "neutral"]].concat(), 0);
    let level = &mapped["levels"][0];
    assert_eq!(level["images"], 2);
    assert_eq!(level["triangles"], 12);
    assert_eq!(level["normal_map"]["source_triangles"], 192);
    assert_eq!(level["normal_map"]["missed"], 0);
    assert_eq!(level["normal_map"]["green"], "+Y");
    assert_eq!(neutral["levels"][0]["normal_map"]["source_triangles"], 12);
    let (doc, bin) = glb(&p.join("mapped/lod0.glb"));
    assert_eq!(doc["materials"][0]["normalTexture"]["index"], 1);
    assert!(doc["meshes"][0]["primitives"][0]["attributes"]["TANGENT"].is_number());
    let map = fs::read(p.join("mapped/lod0-normal.png")).unwrap();
    assert_eq!(png(&doc, &bin, 1), map);
    assert_ne!(map, fs::read(p.join("neutral/lod0-normal.png")).unwrap());
    assert_eq!(
        fs::read(p.join("mapped/lod0-atlas.png")).unwrap(),
        fs::read(p.join("neutral/lod0-atlas.png")).unwrap()
    );
    assert_ne!(
        fs::read(p.join("mapped/lod0.png")).unwrap(),
        fs::read(p.join("neutral/lod0.png")).unwrap()
    );
    let stats = run(
        p,
        &[
            "game",
            "Tile:b",
            "--resolution",
            "64",
            "--atlas",
            "128",
            "--bake-normals",
            "--high",
            "tile.json",
            "-o",
            "headless",
        ],
        0,
    );
    assert_eq!(stats["levels"][0]["normal_map"], level["normal_map"]);
    assert_eq!(
        fs::read(p.join("mapped/lod0.glb")).unwrap(),
        fs::read(p.join("headless/lod0.glb")).unwrap()
    );
}

#[test]
fn limits_and_part_names_are_enforced_and_quality_failure_is_atomic() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path();
    fs::write(p.join("tile.json"), model().to_string()).unwrap();
    fs::write(p.join("other.txt"), "Bad:b").unwrap();
    let base = ["game", "Tile:b", "--resolution", "64", "-o", "model"];
    let opts = ["--atlas", "64", "--bake-normals"];
    for invalid in [
        vec!["--bake-normals"],
        vec!["--high", "tile.json"],
        vec!["--cage", "0.1"],
        vec!["--max-miss", "0.2"],
    ] {
        run(p, &[base.as_slice(), &invalid].concat(), 2);
    }
    for extra in [
        ["--high", "other.txt"],
        ["--cage", "0"],
        ["--max-miss", "1.1"],
    ] {
        run(p, &[base.as_slice(), &opts, &extra].concat(), 2);
    }
    let args = [
        base.as_slice(),
        &opts,
        &["--high", "tile.json", "--cage", "0.0001", "--max-miss", "0"],
    ]
    .concat();
    let result = run(p, &args, 4);
    assert!(!p.join("model").exists());
    assert_eq!(result["levels"][0]["missed"], json!(["normal_miss"]));
    assert!(
        result["levels"][0]["normal_map"]["missed"]
            .as_u64()
            .unwrap()
            > 0
    );
    run(p, &[args.as_slice(), &["--best"]].concat(), 4);
    let path = p.join("model/lod0-normal.png");
    let map = fs::read(&path).unwrap();
    let error = Command::new(env!("CARGO_BIN_EXE_theo"))
        .current_dir(p)
        .args(base)
        .output()
        .unwrap();
    assert!(!error.status.success());
    assert_eq!(map, fs::read(path).unwrap());
}

#[test]
fn world_deduplicates_base_color_and_keeps_each_prototypes_normal_binding() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path();
    let mut job = json!({"v":1,"seed":919,"chunk":10,"view":[0,-6,2],"far":20,
        "prototypes":[{"id":"plain","program":"b","atlas":64},
        {"id":"carved","program":"Tile:b","atlas":64,"bake_normals":{"high":model(),"max_miss":0.0}},
        {"id":"third","program":"b","atlas":64,"bake_normals":{}}],
        "place":[{"id":"plain","at":[-2,0,0]},{"id":"carved","at":[0,0,0]},{"id":"third","at":[2,0,0]}]});
    let export = |job: &Value, code| {
        fs::write(p.join("scene.json"), job.to_string()).unwrap();
        run(p, &["world", "scene.json", "--godot", "-o", "world"], code)
    };
    for bad in [
        Value::Null,
        json!([]),
        json!({"high":"file.json"}),
        json!({"cage":0}),
        json!({"max_miss":2}),
        json!({"typo":1}),
    ] {
        job["prototypes"][2]["bake_normals"] = bad;
        export(&job, 2);
        assert!(!p.join("world").exists());
    }
    job["prototypes"][2]["bake_normals"] = json!({});
    job["prototypes"][1]["bake_normals"]["cage"] = json!(0.0001);
    export(&job, 4);
    assert!(!p.join("world").exists());
    job["prototypes"][1]["bake_normals"]["cage"] = json!(0.15);
    export(&job, 0);
    for file in ["library.glb", "world.glb", "view.glb"] {
        let (doc, bin) = glb(&p.join("world").join(file));
        assert_eq!(doc["images"].as_array().unwrap().len(), 3);
        for i in 0..3 {
            let m = &doc["materials"][i];
            assert_eq!(m["pbrMetallicRoughness"]["baseColorTexture"]["index"], 0);
            if i == 0 {
                assert!(m.get("normalTexture").is_none())
            } else {
                assert_eq!(m["normalTexture"]["index"], i)
            }
        }
        assert_ne!(png(&doc, &bin, 1), png(&doc, &bin, 2));
    }
}
