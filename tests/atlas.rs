use serde_json::{Value, json};
use std::fs;
use std::path::Path;
use std::process::Command;

fn run(dir: &Path, program: &str, options: &[&str], code: i32) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_theo"))
        .args([
            "game",
            program,
            "--resolution",
            "64",
            "--colliders",
            "0",
            "-o",
        ])
        .arg(dir)
        .args(options)
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&output.stderr)));
    assert_eq!(
        output.status.code(),
        Some(code),
        "{}",
        v.to_string().chars().take(360).collect::<String>()
    );
    v
}
fn read(file: &Path) -> (Value, Vec<u8>) {
    let raw = fs::read(file).unwrap();
    let n = u32::from_le_bytes(raw[12..16].try_into().unwrap()) as usize;
    (
        serde_json::from_slice(&raw[20..20 + n]).unwrap(),
        raw[28 + n..].to_vec(),
    )
}

#[test]
fn cube_is_six_islands_with_seams_unit_frames_and_one_shared_mesh() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("cube");
    let report = run(&dir, "b!3@x2", &["--atlas", "128", "--padding", "3"], 0);
    let r = &report["levels"][0];
    assert_eq!(r["unique_meshes"], 1);
    assert_eq!(r["stored_vertices"], 24);
    assert_eq!(r["atlas"]["islands"], 6);
    assert_eq!(r["atlas"]["color_samples"], 48);
    assert_eq!(r["atlas"]["subpixel_triangles"], 0);
    assert_eq!(r["color_rmse"], 0.);
    let (doc, blob) = read(&dir.join("lod0.glb"));
    let view = &doc["bufferViews"][doc["images"][0]["bufferView"].as_u64().unwrap() as usize];
    let start = view["byteOffset"].as_u64().unwrap() as usize;
    let n = view["byteLength"].as_u64().unwrap() as usize;
    assert_eq!(
        fs::read(dir.join("lod0-atlas.png")).unwrap(),
        blob[start..start + n]
    );
    let attrs = &doc["meshes"][0]["primitives"][0]["attributes"];
    let mut signs = [false; 2];
    let attr = |name: &str, i: usize, k: usize| {
        let item = &doc["accessors"][attrs[name].as_u64().unwrap() as usize];
        let view = &doc["bufferViews"][item["bufferView"].as_u64().unwrap() as usize];
        let offset = view["byteOffset"].as_u64().unwrap() as usize
            + item["byteOffset"].as_u64().unwrap() as usize
            + view["byteStride"].as_u64().unwrap() as usize * i
            + 4 * k;
        f32::from_le_bytes(blob[offset..offset + 4].try_into().unwrap())
    };
    for i in 0..24 {
        let mut length = 0.;
        let mut dot = 0.;
        for k in 0..3 {
            let t = attr("TANGENT", i, k);
            dot += attr("NORMAL", i, k) * t;
            length += t * t;
        }
        let sign = attr("TANGENT", i, 3);
        assert!(dot.abs() < 1e-5 && (length - 1.).abs() < 1e-5 && sign.abs() == 1.);
        signs[usize::from(sign > 0.)] = true;
        for k in 0..2 {
            assert!((3.5..=124.5).contains(&(128. * attr("TEXCOORD_0", i, k))));
        }
    }
    assert!(signs.iter().all(|s| *s));
}

#[test]
fn texture_dedup_keeps_the_two_finishes_and_error_gates_are_real() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("look.json");
    let tile = json!({"pattern":"grain","size":64,"scale":[2.,2.],"vary":true});
    fs::write(
        &file,
        json!({"materials":[{"parts":["a"],"color":"d6522f","texture":tile,"metal":0.5},
        {"color":"d6522f","texture":tile,"metal":0.2}]})
        .to_string(),
    )
    .unwrap();
    let source = "a:b;b:b@x2";
    let args = ["--look", file.to_str().unwrap(), "--texture-size", "32"];
    let dir = root.path().join("tiles");
    let result = run(&dir, source, &args, 0);
    let r = &result["levels"][0];
    assert_eq!(r["images"], 1);
    assert_eq!(r["materials"].as_array().unwrap().len(), 2);
    assert_eq!(r["textures"]["source_texels"], 8192);
    assert_eq!(r["textures"]["output_texels"], 1024);
    let (doc, _) = read(&dir.join("lod0.glb"));
    for (i, f) in [0.5, 0.2].iter().enumerate() {
        let m = &doc["materials"][i]["pbrMetallicRoughness"];
        assert_eq!(m["metallicFactor"], *f);
        assert_eq!(m["baseColorTexture"]["index"], 0);
    }
    let dir = root.path().join("colour");
    let mut strict = args.to_vec();
    strict.extend(["--max-color-error", "0"]);
    let missed = run(&dir, source, &strict, 4);
    assert_eq!(missed["levels"][0]["missed"], json!(["color"]));
    assert!(!dir.exists());
    let args = ["--look", file.to_str().unwrap(), "--atlas", "128"];
    let baked = run(&dir, source, &args, 0);
    assert!(baked["levels"][0]["color_rmse"].as_f64().unwrap() > 0.);
    let other = root.path().join("repeat");
    assert_eq!(baked, run(&other, source, &args, 0));
    assert_eq!(
        fs::read(dir.join("lod0.glb")).unwrap(),
        fs::read(other.join("lod0.glb")).unwrap()
    );
}

#[test]
fn mirrored_smoothed_and_reduced_surfaces_retain_valid_uvs() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("smooth.json");
    fs::write(&file,r#"{"materials":[{"smooth":75,"projection":"sphere","texture":{"pattern":"stone","size":64}}]}"#).unwrap();
    let result = run(
        &root.path().join("multi"),
        "s1 16 8@x2~x",
        &[
            "--look",
            file.to_str().unwrap(),
            "--atlas",
            "256",
            "--lod",
            "320",
            "--max-color-error",
            "0.25",
        ],
        0,
    );
    for level in result["levels"].as_array().unwrap() {
        let a = &level["atlas"];
        assert_eq!(a["overlaps"], 0);
        assert_eq!(a["degenerate"], 0);
        assert!(a["uv_area"].as_f64().unwrap() > 0.05);
        assert!(a["min_triangle_pixels"].as_f64().unwrap() > 0.);
        assert!(a["reserved_area"].as_f64().unwrap() <= 1.);
        assert_eq!(level["images"], 1);
        assert_eq!(level["parts"].as_array().unwrap().len(), 2);
    }
}

#[test]
fn insufficient_space_bad_sizes_and_too_small_faces_fail_cleanly() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("packed");
    for options in [
        vec!["--atlas", "40"],
        vec!["--atlas", "4096"],
        vec!["--atlas", "64", "--padding", "0"],
        vec!["--atlas", "32", "--padding", "8"],
        vec!["--texture-size", "100"],
        vec!["--atlas", "128", "--texture-size", "64"],
        vec!["--padding", "1"],
        vec!["--max-color-error", "NaN"],
        vec!["--min-uv-area", "1"],
    ] {
        let r = run(&dir, "b", &options, 2);
        assert!(r["err"].is_string());
        assert!(!dir.exists());
    }
    let result = run(
        &dir,
        "s1 16 8",
        &["--atlas", "64", "--min-uv-area", "12"],
        4,
    );
    assert_eq!(result["levels"][0]["missed"], json!(["uv_area"]));
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
}
