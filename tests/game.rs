use serde_json::{Value, json};
use std::fs;
use std::path::Path;
use std::process::Command;

fn run(dir: &Path, args: &[&str], code: i32) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_theo"))
        .arg("game")
        .args(args)
        .arg("-o")
        .arg(dir)
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&output.stderr)));
    assert_eq!(
        output.status.code(),
        Some(code),
        "{}",
        v.to_string().chars().take(500).collect::<String>()
    );
    v
}

fn doc(file: &Path) -> Value {
    let bytes = fs::read(file).unwrap();
    assert_eq!(&bytes[..4], b"glTF");
    let get = |i: usize| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap()) as usize;
    assert_eq!(get(8), bytes.len());
    serde_json::from_slice(&bytes[20..20 + get(12)]).unwrap()
}

#[test]
fn game_asset_is_atomic_reproducible_and_has_no_rig() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("asset");
    let args = [
        "a:b;b:b@x2;c:b@x4",
        "--colliders",
        "2",
        "--godot",
        "--resolution",
        "64",
    ];
    let result = run(&dir, &args, 0);
    assert_eq!(result["kind"], "asset");
    assert_eq!(result["parts"], 3);
    assert_eq!(result["collision"]["triangles"], 24);
    assert_eq!(result["levels"][0]["unique_meshes"], 1);
    let doc = doc(&dir.join("lod0.glb"));
    assert_eq!(doc["nodes"].as_array().unwrap().len(), 3);
    assert_eq!(doc["nodes"][2]["translation"], json!([4.0, 0.0, 0.0]));
    assert_eq!(doc["meshes"].as_array().unwrap().len(), 1);
    assert!(doc.get("cameras").is_none());
    assert!(doc.get("extensions").is_none());
    assert_eq!(
        result,
        serde_json::from_slice::<Value>(&fs::read(dir.join("asset.json")).unwrap()).unwrap()
    );
    assert_eq!(run(&dir, &args, 3)["kind"], "AlreadyExists");
    let other = root.path().join("other");
    assert_eq!(run(&other, &args, 0), result);
    for f in [
        "lod0.glb",
        "collision.glb",
        "asset.tscn",
        "lod.gd",
        "asset.json",
    ] {
        assert_eq!(
            fs::read(dir.join(f)).unwrap(),
            fs::read(other.join(f)).unwrap()
        );
    }
}

#[test]
fn impossible_budget_never_drops_parts_or_overwrites_a_file() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("asset");
    let mut args = vec![
        "b!3@x2",
        "--lod",
        "15",
        "--resolution",
        "64",
        "--colliders",
        "0",
    ];
    let result = run(&dir, &args, 4);
    assert_eq!(result["ok"], false);
    assert_eq!(result["written"], false);
    assert_eq!(result["levels"][1]["missed"], json!(["triangles"]));
    assert!(!dir.exists());
    assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 0);
    args.push("--best");
    let best = run(&dir, &args, 4);
    assert_eq!(best["written"], true);
    assert_eq!(best["levels"][1]["triangles"], 36);
    assert_eq!(best["levels"][1]["parts"].as_array().unwrap().len(), 3);
    let file = dir.join("asset.json");
    let before = fs::read(&file).unwrap();
    assert_eq!(run(&file, &["b"], 3)["err"], "io");
    assert_eq!(fs::read(&file).unwrap(), before);
    assert!(!dir.join("collision.glb").exists());
}

#[test]
fn actual_cart_all_parts_bounds_thresholds_and_caps() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("cart");
    let result = run(
        &dir,
        &[
            "-f",
            "examples/handwagen.theo",
            "--lod",
            "5000,2000",
            "--resolution",
            "128",
            "--distances",
            "8,25",
            "--stats",
        ],
        0,
    );
    assert_eq!(result["collision"]["triangles"], 48);
    assert!(result["time_us"]["total"].as_u64().unwrap() > 0);
    let levels = result["levels"].as_array().unwrap();
    for (i, (r, triangles)) in levels.iter().zip([7524, 5000, 2000]).enumerate() {
        assert_eq!(r["triangles"], triangles);
        assert!(r["worst_loss"].as_f64().unwrap() <= 0.08);
        assert!(r["max_volume_change"].as_f64().unwrap() <= 0.06);
        assert_eq!(r["bounds"], levels[0]["bounds"]);
        assert_eq!(r["parts"].as_array().unwrap().len(), 106);
        assert_eq!(r["views"].as_object().unwrap().len(), 4);
        assert_eq!(r["distance"], [0., 8., 25.][i]);
        assert_eq!(r["unused_vertices_removed"], (7524 - triangles) / 2);
        let glb = doc(&dir.join(format!("lod{i}.glb")));
        let mut t = 0;
        for (j, p) in r["parts"].as_array().unwrap().iter().enumerate() {
            let node = &glb["nodes"][j];
            assert_eq!(node["name"], p["id"]);
            assert_eq!(node["mesh"], p["mesh"]);
            assert_eq!(p["id"], levels[0]["parts"][j]["id"]);
            let primitive = &glb["meshes"][p["mesh"].as_u64().unwrap() as usize]["primitives"][0];
            assert_eq!(p["material"], primitive["material"]);
            let n = glb["accessors"][primitive["indices"].as_u64().unwrap() as usize]["count"]
                .as_u64()
                .unwrap();
            assert_eq!(p["triangles"], n / 3);
            t += n / 3;
        }
        assert_eq!(t, triangles as u64);
    }
}

#[test]
fn compound_shell_retains_the_void_and_the_hole_survives() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("shell");
    let v = run(
        &dir,
        &["s2 16 8;s1 16 8;-", "--lod", "360", "--resolution", "128"],
        0,
    );
    let glb = doc(&dir.join("lod1.glb"));
    assert_eq!(v["levels"][1]["parts"][1]["cavity"], true);
    assert_eq!(glb["nodes"][1]["extras"]["cavity"], true);
    let v = run(
        &root.path().join("ring"),
        &[
            "p1 .9 .2 64",
            "--lod",
            "320",
            "--resolution",
            "128",
            "--max-loss",
            "0.2",
        ],
        0,
    );
    assert_eq!(v["levels"][1]["parts"][0]["genus"], 1);
}

#[test]
fn lock_miss_and_material_isolation() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("locked");
    let result = run(
        &dir,
        &[
            "a:s1 16 8;b:s1 16 8@x4",
            "--keep",
            "a",
            "--lod",
            "320",
            "--resolution",
            "128",
        ],
        0,
    );
    assert_eq!(result["levels"][1]["parts"][0]["triangles"], 224);
    assert_eq!(result["levels"][1]["parts"][1]["triangles"], 96);
    let dir = temp.path().join("miss");
    let result = run(
        &dir,
        &[
            "s1 32 16",
            "--lod",
            "106",
            "--max-loss",
            "0",
            "--resolution",
            "128",
        ],
        4,
    );
    assert!(!dir.exists());
    assert!(
        result["levels"][1]["missed"]
            .as_array()
            .unwrap()
            .contains(&json!("silhouette"))
    );
    let look = temp.path().join("look.json");
    fs::write(
        &look,
        r#"{"materials":[{"parts":["a"],"color":"ff0000"},{"color":"00ff00"}]}"#,
    )
    .unwrap();
    let result = run(
        &dir,
        &[
            "a:b;b:b@x2",
            "--look",
            look.to_str().unwrap(),
            "--resolution",
            "64",
        ],
        0,
    );
    assert_eq!(result["levels"][0]["unique_meshes"], 2);
    assert_ne!(
        result["levels"][0]["parts"][0]["material"],
        result["levels"][0]["parts"][1]["material"]
    );
}

#[test]
fn reject_bad_jobs_and_leave_nothing_behind() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("asset");
    for args in [
        vec!["b", "--lod", "12"],
        vec!["s", "--lod", "60,80"],
        vec!["s", "--lod", "16", "--distances", "4,5"],
        vec!["s", "--lod", "60,40", "--distances", "2,1"],
        vec!["s", "--lod", "60,40", "--distances", "1,NaN"],
        vec!["s", "--max-loss", "NaN"],
        vec!["s", "--max-volume", "2"],
        vec!["b", "--keep", "missing"],
        vec!["b", "--colliders", "257"],
        vec!["b", "--resolution", "4096"],
        vec!["unknown_xyz"],
    ] {
        let error = run(&dir, &args, 2);
        assert!(error["err"].is_string());
        assert_eq!(error["v"], 1);
        assert!(!dir.exists());
        assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 0);
    }
}

#[test]
fn meshopt_covers_every_lod_and_collision_and_keeps_godot_compatible() {
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("plain");
    let b = dir.path().join("packed");
    let args = [
        "-f",
        "examples/handwagen.theo",
        "--lod",
        "5000",
        "--resolution",
        "64",
    ];
    run(&a, &args, 0);
    let doc = run(&b, &[&args[..], &["--meshopt"]].concat(), 0);
    for (name, info) in [
        ("lod0.glb", &doc["levels"][0]),
        ("lod1.glb", &doc["levels"][1]),
        ("collision.glb", &doc["collision"]),
    ] {
        let plain = fs::read(a.join(name)).unwrap();
        let packed = fs::read(b.join(name)).unwrap();
        assert_eq!(info["meshopt"]["uncompressed_bytes"], plain.len());
        assert_eq!(info["file_bytes"], packed.len());
        assert!(
            theo_io::meshopt::unpack(&packed).unwrap() == plain,
            "{name}"
        );
    }
    let c = dir.path().join("game");
    run(&c, &["b", "--meshopt", "--godot"], 2);
    assert!(!c.exists());
}
