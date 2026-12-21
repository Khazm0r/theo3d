use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

fn run(args: &[&str], src: &str, ok: bool) -> Vec<Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_theo"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(src.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(
        output.status.success(),
        ok,
        "{:?} {}",
        args,
        String::from_utf8_lossy(&output.stdout)
    );
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}
fn one(args: &[&str], src: &str, ok: bool) -> Value {
    let mut r = run(args, src, ok);
    assert_eq!(r.len(), 1);
    r.pop().unwrap()
}
fn same(a: &Path, b: &Path, files: &[&str]) {
    for name in files {
        assert!(
            fs::read(a.join(name)).unwrap() == fs::read(b.join(name)).unwrap(),
            "{name}"
        );
    }
}
const GROVE: &str = include_str!("../examples/script/grove.ths");
const WORKSHOP: &str = include_str!("../examples/script/workshop.ths");

#[test]
fn three_line_example_and_receipt_stay_in_sync() {
    let s = include_str!("../examples/script/allee.ths");
    assert_eq!(s.lines().count(), 3);
    let v = one(&["script", "-", "--check"], s, true);
    assert_eq!(
        v,
        json!({"area":"Allee","instances":8,"models":1,"ok":true,"reused":0,"triangles":10496})
    );
    let raw = one(&["script", "-", "--expand"], s, true);
    for (i, p) in raw["place"].as_array().unwrap().iter().enumerate() {
        assert_eq!(p["at"], json!([i as f64 * 3., 0., 0.]));
    }
}

#[test]
fn same_full_godot_and_expanded_world() {
    let root = tempfile::tempdir().unwrap();
    let full = root.path().join("full");
    let lean = root.path().join("lean");
    let replay = root.path().join("replay");
    let report = one(
        &[
            "script",
            "-",
            "--godot",
            "-o",
            full.to_str().unwrap(),
            "--stats",
        ],
        GROVE,
        true,
    );
    assert_eq!(report["instances"], 56);
    assert_eq!(report["colliders"], 9);
    assert_eq!(report["models"], 7);
    assert_eq!(fs::read_to_string(full.join("source.ths")).unwrap(), GROVE);
    let g = one(
        &["script", "-", "--godot-only", "-o", lean.to_str().unwrap()],
        GROVE,
        true,
    );
    assert_eq!(g["triangles"], report["triangles"]);
    assert_eq!(lean.read_dir().unwrap().count(), 3);
    same(&lean, &full, &["world.tscn", "library.glb", "world.gd"]);
    let expanded = one(&["script", "-", "--expand"], GROVE, true);
    assert_eq!(
        expanded,
        serde_json::from_slice::<Value>(&fs::read(full.join("source.json")).unwrap()).unwrap()
    );
    one(
        &["world", "-", "-o", replay.to_str().unwrap(), "--godot"],
        &expanded.to_string(),
        true,
    );
    same(
        &full,
        &replay,
        &[
            "world.tscn",
            "library.glb",
            "world.gd",
            "world.glb",
            "placements.bin",
            "view.glb",
        ],
    );
}

#[test]
fn early_errors_have_lines_and_never_partially_publish() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("out");
    for (s, n) in [
        ("put Block 0,1,1", 1),
        ("world Area\nput Ghost 0,0,0", 2),
        ("world Area\nmodel Block", 2),
        ("world Area\nasset Fir pine height=1 height=1", 2),
        ("world Area\nmat Stone aabbcc\nmat Stone dabcaa", 3),
        (
            "world Area\nmodel A at=0,0,0\nbox Absent 0,0,0 1,1,1\nend",
            3,
        ),
        (
            "world A\nmodel B at=0,0,0\ntube Moss 0,0,0,1 0,0,0,1\nend",
            3,
        ),
        (
            "world A\nasset Fir pine\nclear -1,-1,1,1\nscatter Fir 1 0,0,1,1",
            4,
        ),
        (
            "world A\nmodel B at=0,0,0\nbox Moss 0,0,0 1,1,1 repeat=0\nend",
            3,
        ),
        ("world A\nasset Fir pine\ntrail Fir 2 0,0,0 0,0,1", 3),
        ("world A\nmodel A at=0,0,0\nunknown Gold\nend", 3),
        (
            "world A\ncamera 1,2,3 0,1,1 fov=200\nasset Fir pine at=0,0,0",
            2,
        ),
        ("world A\nasset Fir pine at=0,0,0\ncamera 0,0,0 0,0,0", 3),
        (
            "world A\nasset Fir pine at=0,0,0\nstudio {\"samples\":0}",
            3,
        ),
        (
            "world A\nasset Fir pine at=0,0,0\nlight {\"from\":[1,2,3]}\nlight {\"power\":-1,\"from\":[1,0,1]}",
            4,
        ),
        (
            "world A\nmodel A at=0,0,0\nrobe Linen 0,0,1,.4,.4 0,0,.2,.3,.2\nend",
            3,
        ),
    ] {
        let v = one(&["script", "-", "-o", path.to_str().unwrap()], s, false);
        assert_eq!(v["line"], n, "{v}");
        assert!(!path.exists());
    }
    fs::create_dir(&path).unwrap();
    fs::write(path.join("existing"), "unchanged").unwrap();
    one(&["script", "-", "-o", path.to_str().unwrap()], GROVE, false);
    assert_eq!(
        fs::read_to_string(path.join("existing")).unwrap(),
        "unchanged"
    );
    assert_eq!(path.read_dir().unwrap().count(), 1);
}

#[test]
fn successive_revisions_retain_valid_source_and_write_just_changed_files() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("grove.ths");
    fs::write(&file, GROVE).unwrap();
    let path = root.path().join("shots");
    let shift = "move Marker 1 0.1,0,0";
    let edits = [
        json!({"append":shift}),
        json!({"append":"bad"}),
        json!({"replace":["0","1"]}),
        json!({"replace":["523323","328aad"]}),
        json!({"replace":["relief=0.8","relief=0.5"]}),
    ]
    .map(|j| j.to_string())
    .join("\n");
    let v = run(
        &[
            "script",
            file.to_str().unwrap(),
            "-i",
            "--godot-only",
            "--delta",
            "-o",
            path.to_str().unwrap(),
        ],
        &edits,
        true,
    );
    assert_eq!(v.len(), 6);
    assert_eq!(v[1]["files"], json!(["world.tscn"]));
    assert_eq!(v[1]["reused"], 7);
    assert_eq!(v[2]["retained"], 1);
    assert_eq!(v[3]["retained"], 1);
    assert_eq!(v[4]["revision"], 2);
    assert_eq!(v[4]["reused"], 6);
    assert_eq!(v[5]["reused"], 3);
    assert_eq!(path.join("0001").read_dir().unwrap().count(), 1);
    assert_eq!(path.join("0003").read_dir().unwrap().count(), 2);
    let fresh = root.path().join("fresh");
    let next = format!("{GROVE}\n{shift}")
        .replace("523323", "328aad")
        .replace("relief=0.8", "relief=0.5");
    one(
        &["script", "-", "--godot-only", "-o", fresh.to_str().unwrap()],
        &next,
        true,
    );
    same(&fresh, &path.join("0003"), &["world.tscn", "library.glb"]);
    same(&fresh, &path.join("0000"), &["world.gd"]);
}
#[test]
fn reproducible_guides_clear_corridors_and_shared_spacing() {
    let mut source = GROVE.to_string();
    source.push_str("\ntrail Rock 4 0,0,0 1,0,0 1,2,0\n");
    let a = one(&["script", "-", "--expand"], &source, true);
    let b = one(&["script", "-", "--expand"], &source, true);
    assert_eq!(a, b);
    let items = a["place"].as_array().unwrap();
    let pt = |p: &Value| (p["at"][0].as_f64().unwrap(), p["at"][1].as_f64().unwrap());
    let scatter = &items[5..52];
    for (i, p) in scatter.iter().enumerate() {
        let (x, y) = pt(p);
        assert!(x.abs() > 2. && y.abs() > 1.);
        for q in &scatter[i + 1..] {
            let (a, b) = pt(q);
            assert!((x - a).hypot(y - b) >= if i < 25 { 1.99999 } else { 0.99999 });
        }
    }
    let pts = items[52..].iter().map(pt).collect::<Vec<_>>();
    assert_eq!(pts, [(0., 0.), (1., 0.), (1., 1.), (1., 2.)]);
    assert_eq!(items[55]["yaw"], 90.0);
}
#[test]
fn procedural_parts_compile_and_split_without_losing_placements() {
    let v = one(&["script", "-", "--check", "--stats"], WORKSHOP, true);
    assert!(v["triangles"].as_u64().unwrap() > 40_000);
    assert!(v["models"].as_u64().unwrap() > 2);
    let v = one(
        &["script", "-", "--check"],
        "world A\nmat Stone 88ffaa\nmodel B\nbox Stone 0,0,0 1,1,1 repeat=257 by=2,0,0\nend\nrow B 2 0,0,0 0,4,0",
        true,
    );
    assert_eq!(v["instances"], 4);
    assert_eq!(v["models"], 2);
    assert_eq!(v["triangles"], 257 * 2 * 12);
}

#[test]
fn studio_validates_offline_but_only_preview_uses_a_device() {
    let dir = tempfile::tempdir().unwrap();
    let high = r#"world View
camera 1,-4,2 0,0,0
studio {"size":[1920,1080],"samples":100,"bounces":3}
light {"from":[1,-2,3]}
light {"from":[1,2,1]}
light {"from":[-1,2,2]}
asset Rock rock at=0,0,0"#;
    let export = dir.path().join("export");
    let cpu = dir.path().join("cpu");
    one(&["script", "-", "--check"], high, true);
    one(&["script", "-", "-o", export.to_str().unwrap()], high, true);
    assert!(export.join("studio.json").is_file());
    assert!(!export.join("world.png").exists());
    let args = [
        "script",
        "-",
        "-o",
        cpu.to_str().unwrap(),
        "--preview",
        "--device",
        "cpu",
        "--stats",
    ];
    let error = one(&args, high, false);
    assert_eq!(error["resource"], "ray queries");
    assert!(!cpu.exists());
    let low = high.replace("1920,1080", "128,72").replace("100,", "2,");
    let v = one(&args, &low, true);
    assert_eq!(v["preview"]["size"], json!([128, 72]));
    assert!(
        fs::read(cpu.join("world.png"))
            .unwrap()
            .starts_with(b"\x89PNG\r\n\x1a\n")
    );
    same(
        &export,
        &cpu,
        &["world.glb", "library.glb", "placements.bin"],
    );
}

#[test]
fn edited_geometry_material_and_seed_match_fresh_output_even_after_failures() {
    let root = tempfile::tempdir().unwrap();
    let src = root.path().join("test.ths");
    let dir = root.path().join("result");
    let s = r#"world River seed=41
mat Garnet 8e270b
model Bank at=0,0,0
  stairs Stone 4 2 .3 litter=Garnet/Leaf leaves=3
  root Bark 0,0,0,.4 1,1,1,.28 0,2,1,.12 fibres=7
  brook Water 1,1,0,1.5 2,1,0,1 flecks=39
  robe Garnet 0,0,0,.3,.28 0,.01,1,.16,.13 folds=10 pleat=.14 drift=37 trim=Gold
end
model Brass at=-3,1,0 seed=13
  bell Bronze .8 1.4 sides=48 waist=.16 filigree=Gold
end"#;
    fs::write(&src, s).unwrap();
    let ops = [
        ("fibres=7", "fibres=0"),
        ("fibres=7", "fibres=8"),
        ("8e270b", "4c2b7d"),
        ("seed=41", "seed=77"),
        ("waist=.16", "waist=.12"),
    ];
    let edits = ops
        .map(|(a, b)| json!({"replace":[a,b]}).to_string())
        .join("\n");
    let replies = run(
        &[
            "script",
            src.to_str().unwrap(),
            "-i",
            "--godot-only",
            "--delta",
            "-o",
            dir.to_str().unwrap(),
        ],
        &edits,
        true,
    );
    assert_eq!(replies.len(), 6);
    assert_eq!(replies[1]["retained"], 0);
    assert_eq!(replies[1]["line"], 5);
    let mut source = s.to_owned();
    for (i, (a, b)) in ops.iter().enumerate().skip(1) {
        source = source.replace(a, b);
        let v = &replies[i + 1];
        assert_eq!(v["revision"], i);
        // The ornamented bell occupies three fragments. Its explicit seed
        // keeps all three when the river or global seed changes.
        assert_eq!(v["models"], 4);
        assert_eq!(v["reused"], if i == 4 { 1 } else { 3 });
        let copy = root.path().join(format!("new{i}"));
        one(
            &["script", "-", "--godot-only", "-o", copy.to_str().unwrap()],
            &source,
            true,
        );
        same(
            &copy,
            &dir.join(format!("{i:04}")),
            &["world.tscn", "library.glb"],
        );
    }
}

const NATURE:&str="world Flow seed=819
mat Rock 977e64 detail=stone wear=.6 wet=.12,.35 moss=36502b,.31
model Pebble variants=3 bake=auto atlas=128
 boulder Rock .42,.37,.31 sides=8 layers=2
end
row Pebble 9 -3,1,.04 .8,0,0
model Riparian at=0,0,0
 boulder Rock .29,.25,.24 at=0,0,.03
 brook Water 0,1,0,2 0,-1,-.03,1.9 rocks=auto steps=6 bank=Rock edge=left stones=2
 fall Water 0,1.4,1.1,1.4 0,1.1,.7,1 .1,.93,0,1.5 streams=4 splash=12
 root Bark/Rock 1,1,1.7,.5 1,.5,.61,.41 1.4,-1,.1,.24 2,-2,-.12,.05 floor=0 forks=4 reach=.92 flatten=.27 around=.6,-1,.1,.47 moss=Moss
end";
#[test]
fn variant_bags_repeat_without_cross_model_drift() {
    let expand = |s: &str| one(&["script", "-", "--expand"], s, true);
    let doc = expand(NATURE);
    assert_eq!(doc, expand(NATURE));
    let moved = expand(&format!("{NATURE}\nmove Pebble 2 0,.22,0"));
    assert_eq!(doc["prototypes"], moved["prototypes"]);
    let ids = |d: &Value| {
        d["place"]
            .as_array()
            .unwrap()
            .iter()
            .take(9)
            .map(|p| p["id"].as_str().unwrap().to_string())
            .collect::<Vec<_>>()
    };
    let choices = ids(&doc);
    assert_eq!(choices, ids(&moved));
    for chunk in choices.chunks(3) {
        assert_eq!(
            chunk
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            3
        );
    }
    assert!(choices.windows(2).all(|p| p[0] != p[1]));
    assert_ne!(doc["prototypes"][0]["model"], doc["prototypes"][1]["model"]);
    assert_eq!(doc["prototypes"][0]["bake_normals"]["surface"], true);
}
#[test]
fn automatic_rock_contact_needs_intersection() {
    let count = |z: &str| {
        let src = format!(
            "world Test\nmodel Stream at=0,0,0\nboulder Stone .2,.2,.3 at=0,0,{z}\nbrook Water 0,1,0,2 0,-2,0,2 rocks=auto\nend"
        );
        one(&["script", "-", "--check"], &src, true)["triangles"]
            .as_u64()
            .unwrap()
    };
    assert!(count("0") > count("1.2"));
    assert_eq!(count("1.2"), count("-1.2"));
}
#[test]
fn lossless_pbr_export_and_decode() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path();
    for (name, flag) in [("plain", "--stats"), ("packed", "--meshopt")] {
        one(
            &["script", "-", "-o", dir.join(name).to_str().unwrap(), flag],
            NATURE,
            true,
        );
    }
    for file in ["view.glb", "world.glb", "library.glb"] {
        let plain = fs::read(dir.join("plain").join(file)).unwrap();
        let compressed = fs::read(dir.join("packed").join(file)).unwrap();
        assert_eq!(theo_io::meshopt::unpack(&compressed).unwrap(), plain);
        assert_eq!(theo_io::meshopt::pack(&plain).unwrap(), compressed);
        let n = u32::from_le_bytes(plain[12..16].try_into().unwrap()) as usize;
        let doc: Value = serde_json::from_slice(&plain[20..20 + n]).unwrap();
        let pbr = doc["materials"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|m| !m["normalTexture"].is_null())
            .collect::<Vec<_>>();
        assert_eq!(pbr.len(), 3);
        for m in pbr {
            let mr = &m["pbrMetallicRoughness"];
            assert_ne!(
                mr["baseColorTexture"]["index"],
                mr["metallicRoughnessTexture"]["index"]
            );
            assert!(mr["metallicRoughnessTexture"]["index"].is_number());
            assert_eq!(mr["roughnessFactor"], 1.0);
            assert_eq!(mr["metallicFactor"], 1.0);
        }
    }
    let output = dir.join("restored.glb");
    let packed = dir.join("packed/world.glb");
    let argv = [
        "meshopt",
        packed.to_str().unwrap(),
        "--decode",
        "-o",
        output.to_str().unwrap(),
    ];
    assert_eq!(one(&argv, "", true)["verified"], true);
    one(&argv, "", false);
    assert_eq!(
        fs::read(output).unwrap(),
        fs::read(dir.join("plain/world.glb")).unwrap()
    );
}
#[test]
fn invalid_nature_parameters_never_publish() {
    for s in [
        "root Bark 0,0,0,1 0,0,2,.1 flatten=.93",
        "brook Water 0,1,0,1 0,0,0,1 rocks=auto",
        "fall Water 0,1,1,1 0,0,0,1 streams=99",
        "boulder Stone .4,.4,.4 layers=93",
        "branch Bark 0,0,2,1 1,0,3,.4 floor=0",
    ] {
        let src = format!("world Test\nmodel Form at=0,0,0\n{s}\nend");
        let err = one(&["script", "-", "--check"], &src, false);
        assert!(err.to_string().contains("\"line\":3"), "{err}");
    }
}

#[test]
fn short_light_commands_and_draft_preserve_the_geometry() {
    let source = format!(
        "{NATURE}\nbounce 2 0,-1,4,2 1,4,3,1,.43 sky=true\nshaft 1,-1,6 0,0,0 135 cone=5,18"
    );
    let a = one(&["script", "-", "--check"], &source, true);
    let b = one(&["script", "-", "--check", "--draft"], &source, true);
    assert_eq!(b["draft"], true);
    assert!(a.get("draft").is_none());
    for key in ["models", "instances", "triangles"] {
        assert_eq!(a[key], b[key]);
    }
    for cmd in [
        "bounce 1 1,2,3,4,.9",
        "bounce 0",
        "shaft 1,1,1 0,0,0 8 cone=13,5",
        "shaft 1,1,1 1,1,1 8",
    ] {
        let text = format!("world Test\n{cmd}\nasset Rock rock\nput Rock 0,0,0");
        assert_eq!(one(&["script", "-", "--check"], &text, false)["line"], 2);
    }
}
#[test]
fn root_steers_between_distant_guides_in_local_space() {
    let source = "world Flow
model Fork at=0,0,0
 boulder Stone .59,.59,.63 at=2,1,0
 root Bark -3,0,0,.24 3,0,0,.1 around=auto at=2,1,0 rot=0,0,37
end";
    let size = |s: &str| {
        one(&["script", "-", "--check"], s, true)["triangles"]
            .as_u64()
            .unwrap()
    };
    assert!(size(source) > size(&source.replace("around=auto ", "")));
}

#[test]
fn variant_capacity_remains_bounded_and_draft_rejects_bad_atlases() {
    let source = |n: usize| {
        let mut script = "world Courtyard\n".to_string();
        for j in 0..n {
            script += &format!("model P{j} at={j},1,1\nbox Stone 0,0,0 1,1,1\nend\n");
        }
        script
    };
    let args = ["script", "-", "--check"];
    assert_eq!(one(&args, &source(128), true)["models"], 128);
    assert!(
        one(&args, &source(129), false)
            .to_string()
            .contains("prototypes")
    );
    let src = "world New\nmodel Cube at=0,0,0 bake=auto atlas=768\nbox Stone 0,0,0 1,1,1\nend";
    for cli in [&args[..], &["script", "-", "--check", "--draft"][..]] {
        assert_eq!(one(cli, src, false)["line"], 2);
    }
}

#[test]
fn nature_example_retains_all_placed_triangles_during_draft() {
    let source = include_str!("../examples/script/brook.ths");
    let draft = one(&["script", "-", "--draft", "--check"], source, true);
    let final_scene = one(&["script", "-", "--check"], source, true);
    assert_eq!(final_scene["models"], 8);
    assert_eq!(final_scene["instances"], 17);
    assert_eq!(final_scene["triangles"], draft["triangles"]);
    assert!(final_scene["triangles"].as_u64().unwrap() > 60000);
}

#[test]
fn draft_and_godot_never_export_dependent_or_unfinished_files() {
    let temp = tempfile::tempdir().unwrap();
    let folder = temp.path().join("out");
    for extra in [
        &["--draft"][..],
        &["--draft", "--preview", "--godot"],
        &["--draft", "--preview", "--meshopt"],
        &["--meshopt", "--godot"],
        &["--meshopt", "--godot-only"],
    ] {
        let args = [
            &[
                "script",
                "examples/script/allee.ths",
                "-o",
                folder.to_str().unwrap(),
            ][..],
            extra,
        ]
        .concat();
        let result = Command::new(env!("CARGO_BIN_EXE_theo"))
            .args(&args)
            .output()
            .unwrap();
        assert!(!result.status.success(), "{args:?}");
        assert!(!folder.exists());
    }
}

#[test]
fn styled_and_plain_single_export_pack_all_buffers_bit_for_bit() {
    let temp = tempfile::tempdir().unwrap();
    for (name, style) in [
        ("plain", &[][..]),
        (
            "painted",
            &["--styled", "--paint", "a=brass", "--view", "top"][..],
        ),
    ] {
        let a = temp.path().join(format!("{name}.glb"));
        let b = temp.path().join(format!("{name}.small.glb"));
        let model = ["a:b@x-1;b:b@x1", "-s"];
        one(
            &[&model[..], style, &["-o", a.to_str().unwrap()]].concat(),
            "",
            true,
        );
        one(
            &[&model[..], style, &["-o", b.to_str().unwrap(), "--meshopt"]].concat(),
            "",
            true,
        );
        assert!(fs::read(a).unwrap() == theo_io::meshopt::unpack(&fs::read(b).unwrap()).unwrap());
    }
}

#[test]
fn short_offshoots_remain_valid_even_when_a_rock_crowds_their_guides() {
    let source = include_str!("../examples/script/brook.ths");
    for i in [50, 61, 99, 119] {
        let trial = source.replace("seed=91", &format!("seed={i}"));
        let answer = one(&["script", "-", "--draft", "--check"], &trial, true);
        assert!(answer["triangles"].as_u64().unwrap() > 60000);
    }
}

#[test]
fn impacts_find_a_lower_stream_in_model_space_and_skip_distant_water() {
    let count = |z: &str, gain: &str| {
        let src = format!(
            "world Channel
model River at=0,0,0
fall Water 0,0,1,1 0,-.2,0,1 streams=4 at=3,1,0 rot=0,0,90
brook Water 0,1,{z},2 0,-2,{z},2 at=3,1,0 rot=0,0,90 {gain}
end"
        );
        one(&["script", "-", "--check"], &src, true)["triangles"]
            .as_u64()
            .unwrap()
    };
    assert!(count("0", "impact=auto") > count("0", ""));
    assert_eq!(count("0", "impact=auto"), count("0", "impact=0,-.2,0,.5"));
    assert_eq!(count("1", "impact=auto"), count("1", ""));
    let bad = "world Channel\nmodel River at=0,0,0\nbrook Water 0,1,0,2 0,-2,0,2 impact=auto\nend";
    assert_eq!(one(&["script", "-", "--check"], bad, false)["line"], 3);
}

#[test]
fn nature_reference_blocks_are_runnable_programs() {
    let guide = include_str!("../docs/nature.md");
    let mut verified = 0;
    for block in guide.split("```text\n").skip(1) {
        let source = block.split("```").next().unwrap();
        let reply = one(&["script", "-", "--check"], source, true);
        assert!(reply["ok"].as_bool().unwrap());
        verified += 1;
    }
    assert_eq!(verified, 4);
}
