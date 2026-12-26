//! Grounds with a cover, paths, floors made of soils and their export.
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

fn theo(dir: &Path, text: &str, args: &[&str]) -> (bool, Value) {
    let file = dir.join("scene.ths");
    fs::write(&file, text).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_theo"))
        .arg("script")
        .arg(&file)
        .args(args)
        .env("THEO_JOBS", "3")
        .output()
        .unwrap();
    let text = if out.status.success() {
        &out.stdout
    } else {
        &out.stderr
    };
    let text = if text.is_empty() { &out.stdout } else { text };
    (out.status.success(), serde_json::from_slice(text).unwrap())
}
fn export(dir: &Path, name: &str, text: &str, more: &str) -> std::path::PathBuf {
    let out = dir.join(name);
    let (ok, v) = theo(dir, text, &["-o", out.to_str().unwrap(), more]);
    assert!(ok, "{v}");
    out
}

const MEADOW: &str = "world Field seed=5
ground size=20 grid=2,2 relief=3 cells=40 cover=meadow
asset Bush grass blades=5
scatter Bush 300 -19,-19,19,19 snap=true
model Hut at=9,9,0
 box Stone 0,0,0 5,5,6
end
path -19,-6 0,-2 19,-9 width=3 kind=gravel
path 0,-2 -4,18 width=1.4 kind=planks
";

#[test]
fn scatter_and_grass_keep_clear_of_paths_and_models() {
    let dir = tempfile::tempdir().unwrap();
    let out = export(dir.path(), "a", MEADOW, "--godot");
    let source: Value =
        serde_json::from_slice(&fs::read(out.join("source.json")).unwrap()).unwrap();
    // The first way passes X 0 at Y -2.
    for p in source["place"].as_array().unwrap() {
        if p["id"] == "Bush" {
            let [x, y] = [0, 1].map(|i| p["at"][i].as_f64().unwrap());
            assert!(x.hypot(y + 2.) > 1.5, "{p}");
        }
    }
    let file = fs::read(out.join("ground_grass.png")).unwrap();
    let picture = theo_render::Picture::read(&file).unwrap();
    let w = picture.size[0] as usize;
    let grass: Vec<u8> = picture.rgb.iter().step_by(3).copied().collect();
    let at = |x: f64, y: f64| {
        let i = |v: f64| ((v + 20.) / 40. * w as f64) as usize;
        i(y) * w + i(x)
    };
    assert_eq!(grass[at(0., -2.)], 0, "on the path");
    assert_eq!(grass[at(9., 9.)], 0, "inside the hut");
    assert_eq!(grass[at(-3.6, 12.)], 0, "between the planks");
    let mean = grass.iter().map(|&g| usize::from(g)).sum::<usize>() / grass.len();
    assert!(mean > 90, "{mean}");
    let scene = fs::read_to_string(out.join("world.tscn")).unwrap();
    for part in [
        "grounds = {\"Ground\": ",
        "[node name=\"Grass\"",
        "HeightMapShape3D",
    ] {
        assert!(scene.contains(part), "{part}");
    }
    for file in [
        "ground_tiles.png.import",
        "grass.gd",
        "grass.gdshader",
        "ground.gdshader",
    ] {
        assert!(out.join(file).is_file(), "{file}");
    }
}

#[test]
fn ways_are_level_from_side_to_side_and_collision_follows_them() {
    let dir = tempfile::tempdir().unwrap();
    let text = "world Way seed=8
ground size=24 grid=1,1 first=0,0 relief=5 cells=96 cover=earth
path 2,12 22,12 width=4
";
    let out = export(dir.path(), "a", text, "--godot");
    let world: Value = serde_json::from_slice(&fs::read(out.join("world.json")).unwrap()).unwrap();
    let field = world["prototypes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["heightmap"].is_object())
        .unwrap();
    let heights = field["heightmap"]["heights"].as_array().unwrap();
    // Rows run from +Y to -Y in steps of 0.25 m.
    let z = |x: usize, y: usize| heights[(96 - y) * 97 + x].as_f64().unwrap();
    for x in 12..84 {
        // 1.5 m to both sides rise by no more than the hollow of the way.
        for y in [42, 54] {
            let rise = z(x, y) - z(x, 48);
            assert!((-0.02..0.05).contains(&rise), "{x} {y} {rise}");
        }
        assert!((z(x + 1, 48) - z(x, 48)).abs() < 0.15);
    }
}

#[test]
fn covers_are_repeatable_and_lines_without_them_do_not_change() {
    let dir = tempfile::tempdir().unwrap();
    let a = export(dir.path(), "a", MEADOW, "--godot-stage");
    let b = export(dir.path(), "b", MEADOW, "--godot-stage");
    for item in fs::read_dir(&a).unwrap() {
        let name = item.unwrap().file_name();
        assert_eq!(
            fs::read(a.join(&name)).unwrap(),
            fs::read(b.join(&name)).unwrap()
        );
    }
    let plain = "world Plain\nground collision=true\n";
    let out = export(dir.path(), "c", plain, "--godot");
    let source: Value =
        serde_json::from_slice(&fs::read(out.join("source.json")).unwrap()).unwrap();
    assert_eq!(
        source["ground"],
        json!({"first":[-1,-1],"grid":[2,2],"size":24.0,"cells":24,"base":0.5,"plaza":0.0,
            "relief":1.0,"collision":true})
    );
    assert!(!out.join("ground_tiles.png").exists());
    assert!(
        !fs::read_to_string(out.join("world.tscn"))
            .unwrap()
            .contains("grounds")
    );
}

#[test]
fn areas_and_rooms_take_soils_by_name() {
    let dir = tempfile::tempdir().unwrap();
    for text in [
        "world A\nquality blockout\nbiome alpine winter ground=snow\npath 0,-20 0,20 width=1.5\n",
        "world A\nquality blockout\nlandscape 60,60 ground=meadow season=autumn cover=none\n",
        "world A\nquality blockout\nhall 8,10,5 floor=straw\ncave 10,10,5 floor=earth at=30,0,0\n",
        "world A\nmat Floor ground=slabs season=winter\nmodel M at=0,0,0\n box Floor 0,0,0 2,2,1\nend\n",
    ] {
        let (ok, v) = theo(dir.path(), text, &["--check"]);
        assert!(ok, "{text} {v}");
    }
}

#[test]
fn mistakes_name_the_line_and_the_way_out() {
    let dir = tempfile::tempdir().unwrap();
    for (text, line, words) in [
        ("ground cover=lawn", 2, "cover=meadow|"),
        ("ground season=winter", 2, "cover=meadow"),
        (
            "ground cover=meadow collision=false",
            2,
            "leave the option out",
        ),
        ("path 0,0 5,5", 2, "put the ground above"),
        ("ground\npath 0,0 5,5", 3, "add cover=meadow"),
        ("ground cover=meadow\npath 0,0", 3, "2 to 64 points"),
        (
            "ground cover=meadow\npath 0,0 5,5 kind=tar",
            3,
            "kind=earth|",
        ),
        (
            "ground cover=meadow\npath 0,0 9,0 kind=gravel\npath 0,0 0,9 kind=slabs\npath 0,0 5,5",
            5,
            "two kinds",
        ),
        ("biome heath summer season=winter", 2, "add ground=meadow"),
        ("hall 12,20,8 floor=lava", 2, "floor=meadow|"),
        ("hall 12,20,8 style=timber floor=straw", 2, "style=stone"),
    ] {
        let (ok, v) = theo(dir.path(), &format!("world A\n{text}\n"), &["--check"]);
        assert!(!ok, "{text}");
        assert_eq!(v["line"], line, "{text} {v}");
        assert!(v["message"].as_str().unwrap().contains(words), "{v}");
    }
}

const STREET: &str = "world Street seed=5
ground size=20 grid=2,2 relief=2 cells=27 cover=meadow
path -19,-3 0,0 19,-4 width=3 kind=cobble kerb=true ruts=.5
path 2,-19 0,0 -3,19 width=2 kind=flagstones
path -10,-2 -12,17 width=1.4 kind=boards
path 9,-19 10,-3 width=1.2 kind=stepping
path 11,-2 14,18 width=2 kind=pebbles
";

fn number(v: &Value, key: &str) -> u64 {
    v[key].as_u64().unwrap()
}

#[test]
fn modelled_ways_stay_affordable_and_repeat() {
    let dir = tempfile::tempdir().unwrap();
    let (ok, v) = theo(dir.path(), STREET, &["--check", "--stats"]);
    assert!(ok, "{v}");
    assert!(v.get("hints").is_none(), "{v}");
    assert!(number(&v, "stored_triangles") < 400_000, "{v}");
    let a = export(dir.path(), "a", STREET, "--godot-only");
    let b = export(dir.path(), "b", STREET, "--godot-only");
    for file in ["world.tscn", "library.glb"] {
        assert!(fs::read(a.join(file)).unwrap() == fs::read(b.join(file)).unwrap());
    }
    // The far end of the stones reaches the engine.
    let scene = fs::read_to_string(a.join("world.tscn")).unwrap();
    assert!(scene.contains("\nends = {"));
    // Painted ways need none of it.
    let c = export(dir.path(), "c", MEADOW, "--godot-only");
    let scene = fs::read_to_string(c.join("world.tscn")).unwrap();
    assert!(!scene.contains("\nends = "));
}

#[test]
fn quality_makes_stones_of_an_area_simpler() {
    let dir = tempfile::tempdir().unwrap();
    let count = |quality: &str| {
        let text = format!(
            "world Q seed=2
quality {quality}
landscape 60,60 relief=1 density=0 ground=meadow
path -25,-20 25,-18 width=3 kind=cobble
"
        );
        let (ok, v) = theo(dir.path(), &text, &["--check"]);
        assert!(ok, "{v}");
        number(&v, "triangles")
    };
    let [hero, standard, blockout] = ["hero", "standard", "blockout"].map(count);
    assert!(
        hero > standard && standard > blockout,
        "{hero} {standard} {blockout}"
    );
}

#[test]
fn options_of_modelled_ways_name_their_kinds() {
    let dir = tempfile::tempdir().unwrap();
    for (tail, option) in [
        ("kind=boards ruts=.5", "ruts"),
        ("kind=stepping kerb=true", "kerb"),
        ("kind=earth wear=.5", "wear"),
        ("kind=cobble wear=2", "wear"),
        ("kind=cobble ruts=2", "ruts"),
    ] {
        let text = format!("world A\nground cover=meadow\npath 0,0 5,5 {tail}\n");
        let (ok, v) = theo(dir.path(), &text, &["--check"]);
        assert!(!ok && v["option"] == option, "{tail} {v}");
    }
}
