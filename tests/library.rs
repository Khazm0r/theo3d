//! Public CLI, mounted library and compact-review contracts.
use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

fn raw(dir: &Path, args: &[&str], input: &str, ok: bool) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_theo"))
        .args(args)
        .env("THEO_JOBS", "3")
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if let Err(e) = child.stdin.take().unwrap().write_all(input.as_bytes()) {
        // Theo may refuse an existing target before it reads the script.
        assert!(!ok && e.kind() == std::io::ErrorKind::BrokenPipe, "{e}");
    }
    let result = child.wait_with_output().unwrap();
    let answer = String::from_utf8(result.stdout).unwrap();
    assert!(
        result.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(result.status.success(), ok, "{args:?} {answer}");
    answer
}
fn call(d: &Path, args: &[&str], input: &str, ok: bool) -> Value {
    serde_json::from_str(&raw(d, args, input, ok)).unwrap()
}
fn read(path: impl AsRef<Path>) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

const MODEL: &str = "world Sun seed=213
# private design notes
mat Patina 226677 metal=.42 rough=.5
mat NotForExport 552211
model Post at=2,0,0 yaw=20 scale=.8 bake=auto atlas=64
  param height 2
  tube Patina 0,0,0,.2 0,0,$height,.08 sides=16
  orb Gold 0,0,$height .17,.17,.22
end
asset Fir pine tiers=4 height=7
row Fir 5 -4,3,0 2,0,0
camera 1,-9,3 0,0,1.4
studio {\"size\":[128,72],\"samples\":1}
";

const PACK: &str = "theolib 1
model Post
 param height 1.7
 mat Patina 448866
 tube Patina 0,0,0,.19 0,0,$height,.08
end
";

#[test]
fn cli_contract_and_in_memory_probe() {
    let d = Path::new(".");
    let info = call(d, &["info", "--check"], "", true);
    for topic in ["library", "brief"] {
        assert_eq!(info["contracts"][topic], 1);
        assert_eq!(info["check"][topic], true);
    }
    let spec = raw(d, &["spec", "library", "review"], "", true);
    for word in [
        "--library",
        "--only",
        "split",
        "--brief",
        "merge",
        "review.short.json",
    ] {
        assert!(spec.contains(word), "{word}");
    }
}

#[test]
fn transfer_only_selected_definitions_and_override_values_without_bleeding_colors() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    let peer = d.join("Second project ü");
    fs::create_dir(&peer).unwrap();
    let save = call(
        d,
        &["library", "save", "-", "-o", "mine.thlib", "--only", "Post"],
        MODEL,
        true,
    );
    assert_eq!(save["models"], 1);
    let lib = fs::read_to_string(d.join("mine.thlib")).unwrap();
    for word in [
        "private",
        "Sun",
        "Fir",
        "NotForExport",
        "studio",
        "camera",
        "at=2",
        "yaw=",
        "scale=",
    ] {
        assert!(!lib.contains(word), "{word} leaked: {lib}");
    }
    assert!(lib.contains("param height 2") && lib.contains("seed="));
    fs::write(
        peer.join("peer kit.thlib"),
        format!("\u{feff}{}", lib.replace('\n', "\r\n")),
    )
    .unwrap();
    let d = &peer;
    let v = call(
        d,
        &[
            "library",
            "list",
            "sky=peer kit.thlib",
            "--find",
            "pO",
            "--details",
        ],
        "",
        true,
    );
    assert_eq!(v["total"], 1);
    assert_eq!(v["models"][0]["name"], "sky:Post");
    assert_eq!(v["models"][0]["params"]["height"], "2");
    assert_eq!(v["models"][0]["colors"], json!(["Gold", "Patina"]));
    assert_eq!(
        call(d, &["library", "check", "peer kit.thlib"], "", true)["checked"],
        1
    );
    let text = "world Other seed=11\nmat Patina 010203\nuse sky:Post as=Short at=0,0,0\nuse sky:Post as=Tall p.height=3 color.Patina=ff8800 at=2,0,0\nmodel Floor at=0,0,0\n box Patina 0,0,-.2 6,4,.4\nend\n";
    let args = ["script", "-", "--library", "sky=peer kit.thlib", "--expand"];
    let result = call(d, &args, text, true);
    let colors: Vec<_> = result["prototypes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            p["look"]["materials"]
                .as_array()
                .unwrap()
                .iter()
                .find(|m| m["name"] == "Patina")
                .unwrap()["color"]
                .clone()
        })
        .collect();
    assert_eq!(colors, vec!["226677", "ff8800", "010203"]);
    assert_ne!(
        result["prototypes"][0]["model"],
        result["prototypes"][1]["model"]
    );
    let un = raw(
        d,
        &["script", "-", "--library", "sky=peer kit.thlib", "--unpack"],
        text,
        true,
    );
    assert!(!un.contains("use sky:"));
    assert_eq!(result, call(d, &["script", "-", "--expand"], &un, true));
    for bad in [
        "p.height=0,1",
        "p.height=NaN",
        "p.height=5e90",
        "p.missing=5",
        "color.Unknown=333333",
        "color.Patina=red",
        "as=Other as=Dup",
        "bogus=1",
        "p.height=1 p.height=3",
    ] {
        let v = call(
            d,
            &args,
            &format!("world Other\n# c\nuse sky:Post at=0,0,0 {bad}"),
            false,
        );
        assert_eq!(v["line"], 3, "{bad} {v}");
    }
    assert_eq!(
        call(
            d,
            &["script", "-", "--check"],
            "world Empty\nuse Post at=0,0,0",
            false
        )["line"],
        2
    );
}

#[test]
fn split_and_rebuild_match_exports_without_a_library_on_disk() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    let v = call(d, &["library", "split", "-", "-o", "pair"], MODEL, true);
    assert_eq!(v["verified"], true);
    assert_eq!(v["models"], 2);
    let short = fs::read_to_string(d.join("pair/scene.ths")).unwrap();
    assert!(short.contains("use Post at=2,0,0 yaw=20 scale=.8"));
    assert!(!short.contains("Patina"));
    assert!(short.len() < MODEL.len());
    assert_eq!(v["source_bytes"], MODEL.len());
    assert_eq!(v["scene_bytes"], short.len());
    assert_eq!(v["smaller"], true);
    call(
        d,
        &["script", "-", "-o", "original", "--godot"],
        MODEL,
        true,
    );
    let summary = call(
        d,
        &[
            "script",
            "pair/scene.ths",
            "--library",
            "pair/models.thlib",
            "-o",
            "peer",
            "--stats",
            "--godot",
        ],
        "",
        true,
    );
    assert_eq!(summary["script_bytes"], short.len());
    call(
        d,
        &["script", "peer/source.ths", "-o", "alone", "--godot"],
        "",
        true,
    );
    for file in [
        "world.glb",
        "view.glb",
        "library.glb",
        "world.tscn",
        "world.gd",
        "placements.bin",
        "source.json",
        "studio.json",
    ] {
        let original = fs::read(d.join("original").join(file)).unwrap();
        for folder in ["peer", "alone"] {
            assert!(
                fs::read(d.join(folder).join(file)).unwrap() == original,
                "{folder}/{file}"
            );
        }
    }
    call(d, &["library", "split", "-", "-o", "pair"], MODEL, false);
    assert_eq!(fs::read_to_string(d.join("pair/scene.ths")).unwrap(), short);
}

#[test]
fn choose_a_namespace_or_explicitly_update_a_new_snapshot() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    fs::write(d.join("old"), PACK).unwrap();
    fs::write(d.join("other"), PACK.replace("1.7", "2.8")).unwrap();
    let append = "world Grove\nuse Post p.height=3 at=0,0,0\nasset Tree oak at=5,1,0";
    let save = call(
        d,
        &["library", "save", "-", "--base", "old", "-o", "larger"],
        append,
        true,
    );
    assert_eq!(save["collected"], 1);
    assert_eq!(save["models"], 2);
    let list = call(
        d,
        &["library", "list", "larger", "--limit", "1", "--offset", "1"],
        "",
        true,
    );
    assert_eq!(list["models"], json!(["Tree"]));
    assert!(
        fs::read_to_string(d.join("larger"))
            .unwrap()
            .contains("height 1.7")
    );
    call(
        d,
        &["library", "save", "-", "--base", "old", "-o", "old"],
        append,
        false,
    );
    call(
        d,
        &["library", "merge", "old", "other", "-o", "conflict"],
        "",
        false,
    );
    assert!(!d.join("conflict").exists());
    let both = call(
        d,
        &["library", "merge", "left=old", "right=other", "-o", "both"],
        "",
        true,
    );
    assert_eq!(both["models"], 2);
    assert_eq!(
        call(d, &["library", "list", "both"], "", true)["models"],
        json!(["left_Post", "right_Post"])
    );
    let separated = call(
        d,
        &["library", "merge", "larger", "--only", "Tree", "-o", "one"],
        "",
        true,
    );
    assert_eq!(separated["models"], 1);
    let duplicate = call(
        d,
        &["library", "merge", "old", "old", "-o", "duplicate"],
        "",
        true,
    );
    assert_eq!(duplicate["models"], 1);
    call(
        d,
        &["library", "save", "-", "--base", "old", "-o", "conflict"],
        MODEL,
        false,
    );
    call(
        d,
        &[
            "library",
            "save",
            "-",
            "--base",
            "old",
            "--only",
            "Post",
            "--replace",
            "-o",
            "updated",
        ],
        MODEL,
        true,
    );
    assert!(
        fs::read_to_string(d.join("updated"))
            .unwrap()
            .contains("height 2")
    );
    assert_eq!(fs::read_to_string(d.join("old")).unwrap(), PACK);
}

#[test]
fn exchange_boundary_rejects_bad_data_and_never_partially_writes() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    for data in [
        "",
        "theolib 2\nasset A pine",
        "theolib 1\nuse Post",
        "theolib 1\nworld A",
        "theolib 1\nasset A pine at=1,2,3",
        "theolib 1\nasset A pine\nasset A rock",
        "theolib 1\nmodel A\ninclude other.ths\nend",
        "theolib 1\nmodel A\nparam r NaN\norb Stone 0,0,0 1,1,1\nend",
        "theolib 1\nmodel A\nparam r 1\nparam r 2\norb Stone 0,0,0 1,1,1\nend",
        "theolib 1\nmodel A\nbox Unknown 0,0,0 1,1,1\nend",
        "theolib 1\nmodel A\nbox Gold 0,0,0 $x,1,1\nend",
        "theolib 1\nmodel A\ntube Gold 0,0,1,.1 0,0,1,.1\nend",
        "theolib 1\nmodel A\nend",
        "theolib 1\nmodel A\norb Gold 0,0,0 1,1,1",
    ] {
        fs::write(d.join("bad.thlib"), data).unwrap();
        call(
            d,
            &["library", "merge", "bad.thlib", "-o", "blocked"],
            "",
            false,
        );
        assert!(!d.join("blocked").exists());
    }
    call(
        d,
        &["library", "save", "-", "-o", "blocked", "--only", "Missing"],
        MODEL,
        false,
    );
    call(
        d,
        &["library", "split", "-", "-o", "blocked"],
        "world Nope\nmodel Missing",
        false,
    );
    assert!(!d.join("blocked").exists());
    assert_eq!(fs::read_dir(d).unwrap().count(), 1);
}

#[test]
fn exchange_preserves_seeded_variants_and_all_palette_choices() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    let s = "world Road seed=97\nmat Blue 0011ff\nmat Amber ff9900\nmodel Tile variants=2\npaving Amber/Blue 1 1 1,1,.4\nend\nrow Tile 4 0,0,0 1,0,0\n";
    call(d, &["library", "split", "-", "-o", "pair"], s, true);
    let library = fs::read_to_string(d.join("pair/models.thlib")).unwrap();
    for key in ["material Blue ", "material Amber ", "variants=2"] {
        assert!(library.contains(key))
    }
    let reply = call(
        d,
        &["script", "-", "--library", "pair/models.thlib", "--check"],
        "world Different\nuse Tile seed=400\nrow Tile 6 0,0,0 2,0,0",
        true,
    );
    assert_eq!(reply["models"], 2);
    assert_eq!(reply["instances"], 6);
}

#[test]
fn short_reports_preserve_warnings_and_do_not_change_rendering() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    let s = "world W\ncamera 0,-4,1 0,0,1\nstudio {\"size\":[96,64],\"samples\":1}\nmodel Box at=0,0,1\nbox Stone 0,0,0 1,1,1\nend";
    let part = call(
        d,
        &[
            "script", "-", "--review", "--focus", "Box", "--brief", "-o", "short",
        ],
        s,
        true,
    );
    let report = read(d.join("short/review.json"));
    let brief = read(d.join("short/review.short.json"));
    assert_eq!(part["review"]["file"], "review.short.json");
    assert_eq!(brief["issues"], report["issues"]);
    assert_eq!(brief["coarse"]["Box"], 12);
    assert_eq!(brief["focus_pct"].as_array().unwrap().len(), 2);
    assert_eq!(brief["status"], "attention");
    assert!(
        brief["by_view"]["angle.png"]
            .as_array()
            .unwrap()
            .contains(&json!("coarse_focus"))
    );
    assert!(!brief.to_string().contains("rgb_grid"));
    assert_eq!(brief, call(d, &["review", "short"], "", true));
    assert_eq!(brief, call(d, &["review", "short/review.json"], "", true));
    assert_eq!(brief, call(d, &["review", "-"], &report.to_string(), true));
    call(
        d,
        &["script", "-", "--review", "--focus", "Box", "-o", "full"],
        s,
        true,
    );
    for file in ["world.png", "angle.png", "review.json"] {
        assert!(
            fs::read(d.join("short").join(file)).unwrap()
                == fs::read(d.join("full").join(file)).unwrap()
        )
    }
    assert_eq!(fs::read_dir(d.join("full")).unwrap().count(), 3);
    call(d, &["script", "-", "--brief", "-o", "no"], s, false);
    for bad in [
        "{}",
        "null",
        "not JSON",
        r#"{"v":1,"kind":"review","views":[]}"#,
    ] {
        call(d, &["review", "-"], bad, false);
    }
}

#[test]
fn interactive_library_edits_keep_last_good_revision() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    fs::write(d.join("pack"), PACK).unwrap();
    fs::write(
        d.join("world"),
        "world Test\nuse Post at=0,0,0 p.height=2\n",
    )
    .unwrap();
    let r = raw(
        d,
        &[
            "script",
            "world",
            "--library",
            "pack",
            "-i",
            "--godot-only",
            "--delta",
            "-o",
            "run",
        ],
        "{\"append\":\"move Post 1 1,0,0\"}\n{\"replace\":[\"p.height=2\",\"p.height=oops\"]}\n{\"replace\":[\"p.height=2\",\"p.height=4\"]}\n",
        true,
    );
    let rows: Vec<Value> = r
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(rows[1]["reused"], 1);
    assert_eq!(rows[2]["retained"], 1);
    assert_eq!(rows[3]["revision"], 2);
    assert_eq!(rows[3]["reused"], 0);
    assert_eq!(fs::read_dir(d.join("run/0001")).unwrap().count(), 1);
    assert!(d.join("run/0002/library.glb").is_file());
}

#[test]
fn supplied_pack_is_reproducible_and_its_tutorial_builds() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    let samples = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/library");
    let source = fs::read_to_string(samples.join("workbench.ths")).unwrap();
    call(
        d,
        &[
            "library",
            "save",
            "-",
            "--only",
            "Beacon,Meridian",
            "-o",
            "sun.thlib",
        ],
        &source,
        true,
    );
    let expected = fs::read_to_string(samples.join("sun.thlib")).unwrap();
    assert_eq!(
        fs::read_to_string(d.join("sun.thlib")).unwrap(),
        expected.replace("\r\n", "\n")
    );
    let scene = fs::read_to_string(samples.join("terrace.ths")).unwrap();
    let r = call(
        d,
        &["script", "-", "--library", "sun=sun.thlib", "--check"],
        &scene,
        true,
    );
    assert_eq!(r["models"], 4);
    assert_eq!(r["instances"], 12);
}

#[test]
fn optional_palette_entries_survive_a_seed_or_detail_change() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    let source = "world Stairs\nmat Copper d39350\nmat Secret bbccaa\nmodel Steps at=0,0,0\nstairs Stone 3 2 .3 rail=none trim=Copper\nend";
    call(
        d,
        &["library", "save", "-", "-o", "steps.thlib"],
        source,
        true,
    );
    let data = fs::read_to_string(d.join("steps.thlib")).unwrap();
    assert!(data.contains("material Copper "));
    assert!(!data.contains("Secret"));
}

const METRES: &str = "world Sun seed=213
mat Patina 226677 detail=stone wet=.02,.4
model Post at=2,0,.143 spacing=.5
  param height 2
  tube Patina 0,0,0,.2 0,0,$height,.08 sides=16
  orb Gold 0,0,$height .17,.17,.22 sides=16
end
asset Fir pine tiers=4 height=7.3
row Fir 5 -4,3,0 2,0,0
";
const CENTIMETRES: &str = "world Sun seed=213
unit cm
mat Patina 226677 detail=stone wet=2,40
model Post at=200,0,14.3 spacing=50
  param height 200
  tube Patina 0,0,0,20 0,0,$height,8 sides=16
  orb Gold 0,0,$height 17,17,22 sides=16
end
asset Fir pine tiers=4 height=730
row Fir 5 -400,300 200,0
";

#[test]
fn models_keep_their_size_between_metres_and_centimetres() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    let expand = |text: &str, lib: Option<&str>| {
        let mut args = vec!["script", "-", "--expand"];
        args.extend(lib.iter().flat_map(|p| ["--library", p]));
        call(d, &args, text, true)
    };
    let world = expand(METRES, None);
    assert_eq!(world, expand(CENTIMETRES, None));
    for (text, file) in [(METRES, "m.thlib"), (CENTIMETRES, "cm.thlib")] {
        call(d, &["library", "save", "-", "-o", file], text, true);
        assert_eq!(call(d, &["library", "check", file], "", true)["checked"], 2);
        let list = call(d, &["library", "list", file, "--details"], "", true);
        let expected = if file == "cm.thlib" {
            json!("cm")
        } else {
            Value::Null
        };
        assert_eq!(list["models"][1]["unit"], expected);
        assert_eq!(list["models"][0]["unit"], Value::Null, "options are metric");
        // Options of a use line follow the scene, whatever the model uses.
        for scene in [
            "world Sun seed=213\nuse Post at=2,0,.143 spacing=.5\nuse Fir\nrow Fir 5 -4,3,0 2,0,0\n",
            "world Sun seed=213\nunit cm\nuse Post at=200,0,14.3 spacing=50\nuse Fir\nrow Fir 5 -400,300 200,0\n",
        ] {
            assert_eq!(expand(scene, Some(file)), world, "{file} {scene}");
            let un = raw(
                d,
                &["script", "-", "--unpack", "--library", file],
                scene,
                true,
            );
            assert_eq!(expand(&un, None), world, "{file} {un}");
        }
        let folder = format!("split-{file}");
        let v = call(d, &["library", "split", "-", "-o", &folder], text, true);
        assert_eq!(v["verified"], true);
        let short = fs::read_to_string(d.join(&folder).join("scene.ths")).unwrap();
        let pack = format!("{folder}/models.thlib");
        assert_eq!(expand(&short, Some(&pack)), world);
    }
    let tall = expand(
        "world Tall\nunit cm\nuse Fir height=900 at=0,0\n",
        Some("m.thlib"),
    );
    assert_eq!(
        tall["prototypes"][0]["recipe"]["make"]["pine"]["height"],
        9.0
    );
    // Level distances are lengths, too.
    let scene = "world L\nunit cm\nmodel Ball at=0,0 lod=400@1250\n orb Gold 0,0,30 30,30,30 sides=32\nend\n";
    call(d, &["library", "save", "-", "-o", "lod.thlib"], scene, true);
    let world = expand("world L\nuse Ball at=0,0\n", Some("lod.thlib"));
    assert_eq!(world, expand(scene, None));
    assert_eq!(world["prototypes"][0]["distances"], json!([12.5]));
    // Parameters belong to the stored shapes and keep their unit.
    let a = expand("world P\nuse Post p.height=300 at=0,0\n", Some("cm.thlib"));
    let b = expand("world P\nuse Post p.height=3 at=0,0\n", Some("m.thlib"));
    assert_eq!(a, b);
    let v = call(
        d,
        &["script", "-", "--check"],
        "world B\nmodel A unit=mm at=0,0\nbox Gold 0,0,0 1,1,1\nend\n",
        false,
    );
    assert_eq!(v["line"], 2);
}

#[test]
fn library_names_win_over_the_catalog_and_figures_stay_in_the_scene() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    fs::write(d.join("kit.thlib"), PACK).unwrap();
    let scene = "world Own\nuse kit:Post as=lamp\nput lamp 2,1\nput fallen_bell 0,0\n";
    let args = ["script", "-", "--library", "kit=kit.thlib", "--unpack"];
    let un = raw(d, &args, scene, true);
    assert_eq!(un.matches("model lamp ").count(), 1, "{un}");
    assert!(un.contains("tube Patina") && un.contains("model fallen_bell"));

    let scene = "world Walk\nunit cm\nlighting overcast\nuse kit:Post\nput Post 200,100\nput lamp 0,300\nactor Mage at=0,600 clip=Journey\nwalk Mage to=0,0 seconds=4\n";
    let v = call(
        d,
        &[
            "library",
            "split",
            "-",
            "-o",
            "walk",
            "--library",
            "kit=kit.thlib",
        ],
        scene,
        true,
    );
    assert_eq!(v["verified"], true);
    let short = fs::read_to_string(d.join("walk/scene.ths")).unwrap();
    assert!(short.contains("actor Mage at=0,600") && short.contains("walk Mage to=0,0"));
    assert!(short.contains("use lamp") && !short.contains("tube "));
}
