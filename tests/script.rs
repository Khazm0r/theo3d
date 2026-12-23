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
fn animation_is_checked_with_original_source_lines_and_explicit_capabilities() {
    let scene = "world Snow\nasset Fir pine height=5\nput Fir 0,1,0\n";
    let check = ["script", "-", "--check"];
    for (tail, line) in [
        ("actor Mage at=0,0,0\ncast Other frost", 5),
        ("actor Mage at=0,0,0\nwalk Mage to=0,0,0 seconds=3", 5),
        ("actor Mage at=0,0,0\nwalk Mage to=1,0,1 seconds=3", 5),
        (
            "actor Mage at=0,0,0\nwalk Mage to=6,0,0 seconds=1\ncast Mage frost",
            5,
        ),
        ("actor Mage at=0,0,0 material=ice", 4),
        ("actor Mage at=0,0,0\ncast Mage frost\ncast Mage frost", 6),
        ("actor Mage at=0,0,0\ncast Mage frost", 4),
        ("actor Mage at=0,0,0", 4),
        (r#"anima {"code":"mage"}"#, 4),
        (r#"anima {"scriptFile":"no.ths"}"#, 4),
    ] {
        let reason = one(&check, &format!("{scene}{tail}"), false);
        assert_eq!(reason["err"], "script", "{tail} {reason}");
        assert_eq!(reason["line"], line, "{tail} {reason}");
    }
    let plain = one(&check, scene, true);
    assert_eq!(
        plain,
        one(&check, &format!("{scene}#anima build : mage"), true)
    );
}

#[test]
fn anima_comments_leave_hashes_in_json_strings_untouched() {
    let scene = "world W\nquality hero\nasset Fir pine\nput Fir 0,1,0\n";
    let job = r##"anima {"code":"mage","output":"Mage#2.glb"}"##;
    let check = ["script", "-", "--check"];
    let result = one(&check, &format!("{scene}{job} # note"), false);
    assert_eq!(result["line"], 5);
    assert!(result["message"].as_str().unwrap().contains("--anima-jobs"));
    let extra = one(&check, &format!("{scene}{job} {{}}"), false);
    assert_eq!(extra["line"], 5);
    assert!(
        extra["message"]
            .as_str()
            .unwrap()
            .contains("unexpected text")
    );
}

#[test]
fn an_actor_may_walk_or_stand_without_a_cast_in_either_unit() {
    // Every valid scene gets as far as the missing file of its figure.
    let check = ["script", "-", "--check", "--actor", "M=missing.glb"];
    for (unit, body, line, text) in [
        (
            "m",
            "actor M at=0,4,0\nwalk M to=0,-2,0 seconds=5",
            5,
            "missing GLB",
        ),
        (
            "cm",
            "actor M at=0,400\nwalk M to=0,-200 seconds=5",
            5,
            "missing GLB",
        ),
        (
            "cm",
            "actor M at=0,400,90\nwalk M to=0,-200 seconds=5",
            5,
            "missing GLB",
        ),
        ("m", "actor M at=0,4,0", 5, "missing GLB"),
        (
            "cm",
            "actor M at=0,4\nwalk M to=0,-2 seconds=5",
            6,
            "walk speed",
        ),
        (
            "cm",
            "actor M at=0,400,90\nwalk M to=0,-200,0 seconds=5",
            6,
            "same level",
        ),
        ("m", "actor M at=0,4,0\ncast M glut", 5, "requires a duel"),
    ] {
        let r = one(
            &check,
            &format!("world W\nasset Fir pine\nput Fir 0,1,0\nunit {unit}\n{body}"),
            false,
        );
        assert_eq!(r["line"], line, "{body} {r}");
        assert!(r["message"].as_str().unwrap().contains(text), "{body} {r}");
    }
}

#[test]
fn native_duel_rejects_bad_pairing_and_options() {
    let scene = "world W\nasset Fir pine height=5\nput Fir 0,1,0\nactor A at=-8,0,0\nactor B at=8,0,0\ncast A frost\ncast B glut\n";
    for (tail, line) in [
        ("", 5),
        ("duel B B", 8),
        ("duel A C", 8),
        ("duel A B axis=1", 8),
        ("duel A B clearance=0", 8),
        ("duel A B seconds=0", 8),
        ("duel A B\ncast A frost", 9),
        ("duel A B", 4),
        ("duel B A", 5),
    ] {
        let r = one(
            &["script", "-", "--check"],
            &format!("{scene}{tail}"),
            false,
        );
        assert_eq!(r["line"], line, "{tail} {r}");
    }
    let good = format!("{scene}duel A B axis=1,0 avoid=Fir clearance=.62 range=6.6");
    let check = one(
        &[
            "script",
            "-",
            "--check",
            "--actor",
            "A=one.glb",
            "--actor",
            "A=two.glb",
        ],
        &good,
        false,
    );
    assert!(check["message"].as_str().unwrap().contains("duplicate"));
    let same = one(
        &["script", "-", "--check"],
        &good.replace("B glut", "B frost"),
        false,
    );
    assert_eq!(same["line"], 8);
}

#[test]
fn bad_animation_does_not_publish_a_world() {
    let parent = tempfile::tempdir().unwrap();
    let dest = parent.path().join("no-output");
    let args = [
        "script",
        "-",
        "-o",
        dest.to_str().unwrap(),
        "--actor",
        "M=missing.glb",
    ];
    let result = one(
        &args,
        "world W\nasset Fir pine\nput Fir 1,2,3\nactor M at=0,0,0\ncast M frost",
        false,
    );
    assert_eq!(result["line"], 4);
    assert!(!dest.exists());
}

#[test]
fn figures_join_the_godot_scene_and_old_runtimes_are_named() {
    if Command::new("node").arg("--version").output().is_err() {
        return;
    }
    // A stand-in for Anima. It answers the plan without calculating motion.
    let parent = tempfile::tempdir().unwrap();
    let runtime = |name: &str, body: &str| {
        let path = parent.path().join(name);
        let code = format!(
            "import {{readFileSync,writeFileSync}} from 'node:fs'\n\
             const {{plan,directory,world,godot}}=JSON.parse(readFileSync(0,'utf8')),a=plan.actor\n{body}"
        );
        fs::write(&path, code).unwrap();
        path.to_str().unwrap().to_owned()
    };
    let new = runtime(
        "new.mjs",
        "if(world||!godot)throw 1\nwriteFileSync(directory+'/actors.glb','figure')\n\
         console.log(JSON.stringify({version:1,ok:true,actor:{id:a.id,clip:a.clip,to:a.walk.to,repeat:false,rest:'idle'}}))",
    );
    let old = runtime("old.mjs", "readFileSync(directory+'/world.glb')");
    let model = parent.path().join("m.glb");
    fs::write(&model, "").unwrap();
    let figure = format!("M={}", model.display());
    let scene = "world W\nasset Fir pine\nput Fir 1,2,3\nunit cm\nactor M at=0,400 clip=Go\nwalk M to=100,-200 seconds=5";
    for mode in ["--godot-only", "--godot-stage"] {
        let dest = parent.path().join(mode);
        let out = dest.to_str().unwrap();
        let call = |runtime: &str, ok| {
            let args = [
                "script",
                "-",
                mode,
                "-o",
                out,
                "--actor",
                &figure,
                "--anima-runtime",
                runtime,
            ];
            one(&args, scene, ok)
        };
        let r = call(&old, false);
        assert!(
            r["message"].as_str().unwrap().contains("newer anima.mjs"),
            "{r}"
        );
        assert!(!dest.exists());
        let r = call(&new, true);
        assert_eq!(
            r["files"],
            json!([
                "world.tscn",
                "world.gd",
                "library.glb",
                "actors.glb",
                "actors.gd"
            ])
        );
        let text = fs::read_to_string(dest.join("world.tscn")).unwrap();
        for part in [
            "path=\"actors.glb\" id=\"3_actors\"",
            "[node name=\"Actors\" parent=\".\" instance=ExtResource(\"3_actors\")]",
            "clip = &\"Go\"",
            "rest = &\"idle\"",
            "arrivals = {\"M\": Vector3(1, 0, 2)}",
        ] {
            assert!(text.contains(part), "{part}\n{text}");
        }
        assert!(dest.join("actors.gd").is_file());
    }
}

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
    assert_eq!(one(&args, &source(1024), true)["models"], 1024);
    assert!(
        one(&args, &source(1025), false)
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
fn readme_examples_build_and_agree() {
    let blocks = |page: &'static str| -> Vec<&'static str> {
        page.split("```text\n")
            .skip(1)
            .map(|b| b.split("```").next().unwrap())
            .collect()
    };
    let page = blocks(include_str!("../README.md"));
    assert_eq!(page, blocks(include_str!("../README.de.md")));
    let court = include_str!("../examples/script/court.ths").replace("\r\n", "\n");
    assert_eq!(page[0].trim(), court.trim());
    let yard = page.iter().find(|b| b.starts_with("world Yard")).unwrap();
    let reply = one(&["script", "-", "--check"], yard, true);
    assert_eq!(reply["instances"], 5);
    assert!(reply["hints"].is_null(), "{reply}");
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

/// Full text exports of the same area in both notations.
fn alike(long: &str, short: &str) {
    let root = tempfile::tempdir().unwrap();
    for (name, src) in [("a", long), ("b", short)] {
        let path = root.path().join(name);
        one(&["script", "-", "-o", path.to_str().unwrap()], src, true);
    }
    let mut files = vec!["world.glb", "library.glb", "placements.bin", "source.json"];
    if long.contains("studio ") {
        files.push("studio.json");
    }
    same(&root.path().join("a"), &root.path().join("b"), &files);
}

#[test]
fn centimetres_and_metres_build_identical_files() {
    let metres = r#"world Yard seed=4 chunk=16
camera 6,-10,4.5 0,1,1.3 fov=40
studio {"size":[96,54],"samples":2}
ground size=24.5 cells=8 base=.45 relief=1.35 plaza=3.25
bounce 2 0,1.25,6,3.1,.32
shaft 1.15,3.8,5.1 -.7,-.3,.05 128 radius=.13 range=12.5 scale=2.6,.61
mat Rock 977e64 detail=stone wet=.125,.35 wear=.6
model Yard at=-2.35,.4,.07 spacing=1.25
 box Rock .1,.2,.65 .18,.143,1.3 angle=3,4,5 rot=0,0,20 at=.05,0,0 repeat=2 by=.35,0,.125 spin=12
 cone Iron 1,2.5,.55 .225 .9 top=.035
 paving Rock 3 2 .9,.75,.19 joint=.013 chip=.018 wear=.7 at=2,0,0
 stairs Stone 4 2.05 .39 rise=.16 rail=left height=.76 post=.092 base=.31 at=-3,-2,0
 arcade Stone 2 2.3 1.18 rise=1.62 depth=.35 pier=.31 rim=.15 point=.8 at=0,3,0
 banner Linen .85 1.55 wind=.35 sag=.12 flare=.2 at=0,0,3
 crown Leaf 3,3,4.05 1.65 twigs=5 leaves=4 length=.35
 ivy Leaf -1,1.2,3,.04 -1.5,1.1,2.4,.05 leaves=6 size=.155
 boulder Rock .29,.25,.24 at=0,0,.03
 fall Water 0,3,2.1,1.3 0,2.4,1.9,1.2 0,2,.05,1.5 streams=3 splash=9 depth=.04 waves=.018 foamwidth=.014
 brook Water 0,2,.02,2 0,-2,-.09,2.1 rocks=auto bank=Rock stones=3 radius=.24 minfoam=.0038 impact=0,1,.02,.5
 root Bark 1,1,1.7,.5 1,.5,.61,.41 1.4,-1,.1,.24 floor=0 forks=2 reach=.92 around=.6,-1,.1,.47
end
asset Fir pine height=4.35 lod=800@12.5,480@30
asset Turf grass height=.55
row Fir 3 9,1.5,.25 1.35,.2,.01 yaw=30 turn=12 snap=true
trail Turf 5 -9,-3,0 -4,-2.5,.1 2,-6,0 jitter=.35 yaw=0,360 scale=.8,1.2
clear -1.5,-9.25,1.5,9
scatter Turf 12 -9,-9,9,9.5 exclude=-4,-4,4,4 spacing=.45 z=.01,.06
move Fir 2 .15,-.35,0 turn=5 factor=1.1
landmark oak scale=6.5 at=-9.5,6,0
river stream width=2.35 at=16.5,2,0
prefab Post lamp at=2.25,-3.5,0 spacing=1.5"#;
    let centimetres = r#"world Yard seed=4 chunk=16
unit cm
camera 600,-1000,450 0,100,130 fov=40
studio size=96,54 samples=2
ground size=2450 cells=8 base=45 relief=135 plaza=325
bounce 2 0,125,600,310,.32
shaft 115,380,510 -70,-30,5 128 radius=13 range=1250 scale=2.6,.61
mat Rock 977e64 detail=stone wet=12.5,35 wear=.6
model Yard at=-235,40,7 spacing=125
 box Rock 10,20,65 18,14.3,130 angle=3,4,5 rot=0,0,20 at=5,0 repeat=2 by=35,0,12.5 spin=12
 cone Iron 100,250,55 22.5 90 top=3.5
 paving Rock 3 2 90,75,19 joint=1.3 chip=1.8 wear=.7 at=200,0
 stairs Stone 4 205 39 rise=16 rail=left height=76 post=9.2 base=31 at=-300,-200
 arcade Stone 2 230 118 rise=162 depth=35 pier=31 rim=15 point=.8 at=0,300
 banner Linen 85 155 wind=35 sag=12 flare=.2 at=0,0,300
 crown Leaf 300,300,405 165 twigs=5 leaves=4 length=.35
 ivy Leaf -100,120,300,4 -150,110,240,5 leaves=6 size=15.5
 boulder Rock 29,25,24 at=0,0,3
 fall Water 0,300,210,130 0,240,190,120 0,200,5,150 streams=3 splash=9 depth=4 waves=1.8 foamwidth=1.4
 brook Water 0,200,2,200 0,-200,-9,210 rocks=auto bank=Rock stones=3 radius=24 minfoam=.38 impact=0,100,2,50
 root Bark 100,100,170,50 100,50,61,41 140,-100,10,24 floor=0 forks=2 reach=92 around=60,-100,10,47
end
asset Fir pine height=435 lod=800@1250,480@3000
asset Turf grass height=55
row Fir 3 900,150,25 135,20,1 yaw=30 turn=12 snap=true
trail Turf 5 -900,-300 -400,-250,10 200,-600 jitter=35 yaw=0,360 scale=.8,1.2
clear -150,-925,150,900
scatter Turf 12 -900,-900,900,950 exclude=-400,-400,400,400 spacing=45 z=1,6
move Fir 2 15,-35 turn=5 factor=1.1
landmark oak scale=650 at=-950,600
river stream width=235 at=1650,200
prefab Post lamp at=225,-350 spacing=150"#;
    alike(metres, centimetres);
    // The expanded script changes units around the metric catalog blocks.
    let args = ["script", "-", "--unpack"];
    let plain = run_text(&args, centimetres);
    assert!(plain.contains("unit m\n") && plain.contains("unit cm\n"));
    alike(metres, &plain);
}

fn run_text(args: &[&str], src: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("in.ths");
    fs::write(&file, src).unwrap();
    let args = args
        .iter()
        .map(|s| if *s == "-" { file.to_str().unwrap() } else { s });
    let out = Command::new(env!("CARGO_BIN_EXE_theo"))
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success());
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn units_only_apply_below_their_line_and_reach_the_model_cache() {
    let mixed = "world A
asset Fir pine height=3
put Fir 1,2,0
unit cm
put Fir 150,200
unit m
put Fir 2,2";
    let plain = "world A\nasset Fir pine height=3\nput Fir 1,2,0\nput Fir 1.5,2,0\nput Fir 2,2,0";
    alike(plain, mixed);

    let root = tempfile::tempdir().unwrap();
    let src = root.path().join("a.ths");
    let dir = root.path().join("out");
    let s = "world A\nunit cm\nmodel B at=0,0\nbox Moss 0,0,50 100,100,100\nend";
    fs::write(&src, s).unwrap();
    let replies = run(
        &[
            "script",
            src.to_str().unwrap(),
            "-i",
            "--godot-only",
            "-o",
            dir.to_str().unwrap(),
        ],
        &json!({"replace":["unit cm","unit m"]}).to_string(),
        true,
    );
    assert_eq!(replies[1]["reused"], 0);
    let fresh = root.path().join("fresh");
    one(
        &["script", "-", "--godot-only", "-o", fresh.to_str().unwrap()],
        &s.replace("unit cm", "unit m"),
        true,
    );
    same(&fresh, &dir.join("0001"), &["world.tscn", "library.glb"]);
}

#[test]
fn flat_studio_and_light_lines_equal_json() {
    alike(
        r#"world A seed=3
studio {"size":[96,54],"samples":2,"bounces":1,"seed":4000000001,"denoise":true,"exposure":0.25,"background":"102030","sky":{"zenith":"93bdf0","horizon":"123456","ground":"574331"}}
light {"from":[-3,-2,5],"power":4,"color":"123456","angle":3}
light {"at":[1.5,-2,3],"power":2.5,"radius":0.05,"range":8}
asset Fir pine at=0,0,0"#,
        "world A seed=3
studio size=96,54 samples=2 bounces=1 seed=4000000001 denoise exposure=.25 background=102030 sky=93bdf0,123456,574331
light from=-3,-2,5 power=4 color=123456 angle=3
unit cm
light at=150,-200,300 power=2.5 radius=5 range=800
asset Fir pine at=0,0",
    );
}

#[test]
fn short_forms_reject_ambiguous_input_on_its_line() {
    for (line, why) in [
        ("unit inch", "use unit m or unit cm"),
        ("put Fir 1", "expected a position x,y or x,y,z"),
        ("put Fir 1,2,3,4", "expected a position x,y or x,y,z"),
        ("put Fir 1,,2", "finite number"),
        // Sizes and shape centres always need all three numbers.
        (
            "model B at=0,0\nbox Moss 0,0 1,1,1\nend",
            "expected 3 comma-separated numbers",
        ),
        (
            "model B at=0,0\nboulder Moss 1,1\nend",
            "expected 3 comma-separated numbers",
        ),
        ("camera 1,2 0,0,1", "expected 3 comma-separated numbers"),
        ("studio", "needs settings"),
        ("studio denoise denoise", "key=value or JSON"),
        ("studio sky=aabbcc,ddeeff", "sky=ZENITH,HORIZON,GROUND"),
        ("studio film=1", "unexpected argument film"),
        ("light spot=1,2,3 power=2", "unexpected argument spot"),
        ("light from=1,2", "expected 3 comma-separated numbers"),
        ("unit cm\nput Fir 1,2 spacing=9000000", "within"),
        (
            "unit cm\nmodel B at=0,0\nbrook Water 0,1,0,100 0,-100,0,100 waves=50\nend",
            "value must be in 0..40",
        ),
    ] {
        let src = format!("world A\nasset Fir pine at=0,0,0\n{line}");
        let v = one(&["script", "-", "--check"], &src, false);
        // The faulty instruction is the last one, or the shape inside a model.
        let n = 2 + line.lines().filter(|s| *s != "end").count();
        assert_eq!(v["line"], n, "{v} for {line}");
        assert!(v["message"].as_str().unwrap().contains(why), "{v}");
    }
}

#[test]
fn cut_takes_a_closed_box_out_of_the_shapes_above_it() {
    let args = ["script", "-", "--check"];
    let model = |lines: &str| format!("world W\nmodel A at=0,0,0\n{lines}\nend\n");
    let count = |lines: &str| one(&args, &model(lines), true)["triangles"].clone();
    let slab = "box Stone 0,0,0 4,4,1";
    // A frame: eight squares above and below, twelve outside, four inside.
    assert_eq!(count(&format!("{slab}\ncut 0,0,0 1,1,3")), 64);
    // Cut in two, beside it, and shapes below the line stay whole.
    assert_eq!(count(&format!("{slab}\ncut 0,0,0 1,9,3")), 24);
    assert_eq!(count(&format!("{slab}\ncut 9,0,0 1,1,3")), 12);
    assert_eq!(
        count(&format!("box Stone 0,0,9 1,1,1\ncut 0,0,0 1,1,3\n{slab}")),
        24
    );
    // The stones that a cut does not touch keep their shape.
    let wall = "paving Stone 4 4 1,1,.2 seed=3";
    let far = one(&args, &model(&format!("{wall}\ncut 40,0,0 1,1,1")), true);
    assert_eq!(far["triangles"], count(wall));
    for (lines, line) in [
        ("cut 0,0,0 1,1,1", 3),
        ("box Stone 0,0,0 1,1,1\ncut 0,0,0 3,3,3", 4),
        ("box Stone 0,0,0 4,4,4\ncut 0,0,0 1,1,1", 4),
        ("box Stone 0,0,0 1,1,1\ncut 0,0,0 0,1,1", 4),
    ] {
        let v = one(&args, &model(lines), false);
        assert_eq!(v["line"], line, "{lines} {v}");
    }
}
