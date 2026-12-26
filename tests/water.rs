//! Lakes, sea, canals and rivers with a bed, from one line to the engine.
use serde_json::Value;
use std::{
    collections::hash_map::DefaultHasher,
    fs,
    hash::{Hash, Hasher},
    io::Write,
    path::PathBuf,
    process::{Command, Stdio},
};

fn raw(args: &[&str], text: &str, ok: bool) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_theo"))
        .args(args)
        .env("THEO_JOBS", "3")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(text.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.success(), ok, "{args:?} {text}");
    text
}
fn json(args: &[&str], text: &str, ok: bool) -> Value {
    serde_json::from_str(&raw(args, text, ok)).unwrap()
}
/// A new folder in the temporary directory, removed at the end.
struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Self {
        let mut h = DefaultHasher::new();
        (name, std::process::id(), std::time::SystemTime::now()).hash(&mut h);
        Self(std::env::temp_dir().join(format!("theo_water_{name}_{:x}", h.finish())))
    }
    fn read(&self, file: &str) -> String {
        fs::read_to_string(self.0.join(file)).unwrap()
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn godot(name: &str, text: &str) -> (String, String) {
    let dir = Folder::new(name);
    let out = dir.0.to_str().unwrap();
    json(&["script", "-", "-o", out, "--godot-only"], text, true);
    (dir.read("world.tscn"), dir.read("world.gd"))
}
fn scene(line: &str) -> String {
    format!("world W seed=3\nquality blockout\n{line}\nlighting overcast size=96,54 samples=2")
}

#[test]
fn one_line_is_a_scene() {
    for line in [
        "lake 20,14",
        "pond 7,5",
        "sea 60,80",
        "canal 3,16",
        "basin 6,4",
        "river stream course=0,12|2,0|-1,-12 width=2",
        "river mountain depth=.6 waterfalls=3",
    ] {
        let v = json(&["script", "-", "--check"], &scene(line), true);
        assert!(v["triangles"].as_u64().unwrap() < 200_000, "{line} {v}");
    }
}

#[test]
fn the_ground_makes_room() {
    let text = scene("ground size=40 cells=40\nlake 16,12 depth=2 rough=0");
    let v = json(&["script", "-", "--expand"], &text, true);
    assert_eq!(v["water"][0]["kind"], "lake");
    // Nothing scattered stands in the water.
    let text = format!(
        "{text}\nmat Stone 888888\nmodel Post\n  box Stone 0,0,0 .1,.1,1\nend\nscatter Post 200 -12,-12,12,12 seed=4"
    );
    let v = json(&["script", "-", "--expand"], &text, true);
    let posts: Vec<_> = v["place"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["id"] == "Post")
        .collect();
    assert!(posts.len() > 40);
    for p in posts {
        let at = |k: usize| p["at"][k].as_f64().unwrap();
        let r = (at(0) / 8.).powi(2) + (at(1) / 6.).powi(2);
        assert!(r > 0.9, "{p}");
    }
}

#[test]
fn a_game_finds_the_water() {
    let (scene, script) = godot(
        "game",
        &scene("river stream course=0,12|2,0|-1,-12 width=2"),
    );
    assert!(scene.contains("type=\"Area3D\" parent=\".\" groups=[\"water\"]"));
    assert!(scene.contains("\"kind\": \"river\""));
    assert!(scene.contains("ConvexPolygonShape3D"));
    assert!(scene.contains("type=\"Shader\" id=\"WaterShader\""));
    let steps = scene.lines().next().unwrap();
    let count = scene.matches("[sub_resource").count() + scene.matches("[ext_resource").count();
    assert!(
        steps.contains(&format!("load_steps={}", count + 1)),
        "{steps} {count}"
    );
    for name in [
        "water := true",
        "water_material: Material",
        "func water_at(",
    ] {
        assert!(script.contains(name), "{name}");
    }
}

#[test]
fn falls_spray_and_calm_water_does_not() {
    let (falls, _) = godot("falls", &scene("river mountain depth=.6 waterfalls=2"));
    let line = falls.lines().find(|l| l.starts_with("sprays = ")).unwrap();
    assert_eq!(line.matches(',').count(), 13);
    let (calm, _) = godot("calm", &scene("pond 7,5"));
    assert!(!calm.contains("sprays = "));
}

#[test]
fn old_rivers_stay_as_they_were() {
    let (old, _) = godot("old", &scene("biome heath summer\nriver mountain width=4"));
    assert!(!old.contains("WaterShader") && !old.contains("Area3D"));
    let v = json(
        &["script", "-", "--expand"],
        &scene("biome heath summer\nriver mountain width=4"),
        true,
    );
    assert!(v.get("water").is_none());
}

#[test]
fn a_hall_raises_its_basin() {
    let text = scene("hall 12,18,6\nbasin 4,6");
    let v = json(&["script", "-", "--expand"], &text, true);
    assert!(v["water"][0]["raised"].as_f64().unwrap() > 0.3);
    let v = json(
        &["script", "-", "--check"],
        &scene("hall 12,18,6\nsea"),
        false,
    );
    assert_eq!(v["line"], 4);
    assert!(
        v["message"]
            .as_str()
            .unwrap()
            .contains("pond, basin or canal")
    );
}

#[test]
fn mistakes_name_the_way_out() {
    for (line, term) in [
        ("lake 1,1", "2 to 600"),
        ("lake 9,9 shore=glass", "gravel, sand, mud or rock"),
        ("pond 6,6 water=pink", "clear, green"),
        ("river stream course=0,1", "2 to 64 points"),
        ("river fast course=0,1|0,9", "mountain or stream"),
        ("canal 3,16 colour=red", "colour"),
    ] {
        let v = json(&["script", "-", "--check"], &scene(line), false);
        assert_eq!(v["line"], 3, "{v}");
        assert!(v.to_string().contains(term), "{line} {v}");
    }
}

#[test]
fn the_same_line_gives_the_same_water() {
    let text = scene("lake 14,10\npond 5,4 at=14,0");
    assert_eq!(
        raw(&["script", "-", "--expand"], &text, true),
        raw(&["script", "-", "--expand"], &text, true)
    );
}

#[test]
fn a_shore_refines_coarse_ground() {
    let dig = |size: u32| {
        let text = scene(&format!(
            "landscape {size},{size} cover=none\nriver stream course=0,40|3,0|0,-40 width=6"
        ));
        let text = raw(&["script", "-", "--unpack"], &text, true);
        let line = text.lines().find(|l| l.starts_with("dig ")).unwrap();
        let value = |k: &str| {
            let v = line.split_once(&format!(" {k}="))?.1;
            v.split(' ').next()?.parse::<f64>().ok()
        };
        (value("bank").unwrap(), value("fine"))
    };
    // The same bank on a ground of any size, only the squares get smaller.
    let (bank, fine) = dig(400);
    assert!(bank < 2.3 && fine.unwrap() < 0.9, "{bank} {fine:?}");
    let v = json(
        &["script", "-", "--check"],
        &scene("ground size=30 cells=120\nlake 12,9"),
        true,
    );
    assert_eq!(v["ok"], true);
    let text = scene("ground size=30 cells=120\nlake 12,9");
    assert!(!raw(&["script", "-", "--unpack"], &text, true).contains(" fine="));
}

#[test]
fn wide_falls_never_cut_themselves() {
    // Torn sheets and their froth used to cross in about one of four rivers.
    for (seed, width) in [(6, 4), (8, 7), (2, 12), (6, 20)] {
        let line = format!(
            "landscape 300,300 cover=none\nriver mountain course=0,90|8,0|0,-90 width={width} waterfalls=4 seed={seed}"
        );
        let text = scene(&line).replace("blockout", "hero");
        json(&["script", "-", "--check"], &text, true);
    }
}
/// The sheet of a swamp has no `lake` line, a game asks for it all the same.
#[test]
fn a_swamp_tells_a_game_where_its_water_is() {
    let swamp = "world W seed=3\nquality blockout\nlandscape 80,80 kind=swamp density=0\n";
    let (scene, _) = godot("swamp", swamp);
    let area = scene.split("[node name=\"Marsh\"").nth(1).unwrap();
    assert!(area.contains("groups=[\"water\"]"));
    assert!(area.contains("\"kind\": \"swamp\", \"level\": -0.42"));
    // Dry ground and water in one map.
    let map = scene.split("id=\"MarshMap\"]").nth(1).unwrap();
    let list = map.split("PackedByteArray(").nth(1).unwrap();
    let list: Vec<u8> = list[..list.find(')').unwrap()]
        .split(',')
        .map(|v| v.trim().parse().unwrap())
        .collect();
    let wet = list.chunks(4).filter(|p| p[0] > 100).count();
    let dry = list.chunks(4).filter(|p| p[0] == 0).count();
    assert!(wet > 100 && dry > 100, "{wet} {dry}");
    let (desert, _) = godot("dry", &swamp.replace("swamp", "desert"));
    assert!(!desert.contains("Marsh"));
}
