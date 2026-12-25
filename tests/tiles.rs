//! A large scene in tiles holds the same things as the whole one.
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

const VILLAGE: &str = "world Village seed=3
landscape 400,400 relief=4 edge=open cover=none density=0 ground=meadow
mat Wall c8bca4
model Post
 box Wall 0,0,.6 .3,.3,1.2
end
repeat 24 by=15,0
 put Post -180,60,-.1
end
building A style=stone at=-100,-90 yaw=0
  room Hut 7,8,3 furnish=kitchen
end
building B style=timber at=96,-4 yaw=90
  room Hut 7,8,3 furnish=bedroom
end
";

fn theo(script: &str, dir: &Path, more: &[&str]) -> serde_json::Value {
    let file = dir.with_extension("ths");
    std::fs::write(&file, script).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_theo"))
        .arg("script")
        .arg(&file)
        .arg("-o")
        .arg(dir)
        .arg("--godot-only")
        .args(more)
        .output()
        .unwrap();
    serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&out.stderr)))
}
fn read(dir: &Path, name: &str) -> String {
    std::fs::read_to_string(dir.join(name)).unwrap()
}
fn list(scene: &str, key: &str) -> serde_json::Value {
    let start = format!("\n{key} = ");
    let line = scene.split(&start).nth(1).unwrap().lines().next().unwrap();
    serde_json::from_str(
        line.trim_start_matches("PackedFloat32Array(")
            .trim_end_matches(')'),
    )
    .or_else(|_| serde_json::from_str(&format!("[{}]", line.split(['(', ')']).nth(1).unwrap())))
    .unwrap()
}
/// Model and numbers of every placement.
fn places(scene: &str, all: &mut BTreeMap<String, usize>) {
    let numbers = list(scene, "placements");
    let numbers = numbers.as_array().unwrap();
    let mut count = 0;
    for b in list(scene, "batches").as_array().unwrap() {
        let (first, n) = (b[1].as_u64().unwrap(), b[2].as_u64().unwrap());
        for i in first..first + n {
            let row = &numbers[5 * i as usize..5 * i as usize + 5];
            *all.entry(format!("{} {row:?}", b[0])).or_default() += 1;
            count += 1;
        }
    }
    assert_eq!(numbers.len(), 5 * count);
}
fn shapes(scene: &str) -> Vec<String> {
    let nodes = scene
        .split("\n[node name=\"Shape")
        .skip(1)
        .filter(|s| s.contains("type=\"CollisionShape3D\"") && s.contains("scale = "));
    nodes
        .map(|s| {
            let body = s.split('\n').skip(1).take(4);
            body.collect::<Vec<_>>().join("|")
        })
        .collect()
}

/// Names of the models in a file.
fn meshes(dir: &Path, name: &str) -> Vec<String> {
    let glb = std::fs::read(dir.join(name)).unwrap();
    let size = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
    let doc: serde_json::Value = serde_json::from_slice(&glb[20..20 + size]).unwrap();
    let list = doc["meshes"].as_array().unwrap().iter();
    let mut names: Vec<_> = list.map(|m| m["name"].to_string()).collect();
    names.sort();
    names
}

#[test]
fn a_moved_house_changes_its_own_tile_only() {
    let dir = tempfile::tempdir().unwrap();
    let (a, b) = (dir.path().join("a"), dir.path().join("b"));
    let moved = VILLAGE.replace("at=96,-4 yaw=90", "at=92,-7 yaw=90");
    assert_ne!(VILLAGE, moved);
    let receipt = theo(VILLAGE, &a, &["--tiles", "100"]);
    assert_eq!(
        theo(&moved, &b, &["--tiles", "100"])["files"],
        receipt["files"]
    );
    let files = receipt["files"].as_array().unwrap().iter();
    let same = |f: &&str| std::fs::read(a.join(f)).unwrap() == std::fs::read(b.join(f)).unwrap();
    let changed: Vec<_> = files
        .map(|f| f.as_str().unwrap())
        .filter(|f| !same(f))
        .collect();
    assert!(changed.contains(&"land.glb"), "{changed:?}");
    assert!(!changed.contains(&"library.glb"), "{changed:?}");
    let tiles = changed.iter().filter(|f| f.starts_with("tile_"));
    // The tile and its solid parts.
    assert_eq!(tiles.count(), 2, "{changed:?}");
}
#[test]
fn tiles_hold_every_thing_once() {
    let dir = tempfile::tempdir().unwrap();
    let (a, b) = (dir.path().join("whole"), dir.path().join("tiles"));
    assert_eq!(theo(VILLAGE, &a, &[])["ok"], true);
    let receipt = theo(VILLAGE, &b, &["--tiles", "100"]);
    assert_eq!(receipt["ok"], true, "{receipt}");
    let (whole, main) = (read(&a, "world.tscn"), read(&b, "world.tscn"));
    let (mut left, mut right) = (BTreeMap::new(), BTreeMap::new());
    places(&whole, &mut left);
    places(&main, &mut right);
    let mut solid = shapes(&main);
    let node = main.split("[node name=\"Tiles\"").nth(1).unwrap();
    let tiles = list(node, "tiles");
    let tiles = tiles.as_array().unwrap();
    let mut seen = 0;
    for t in tiles {
        let name = t[0].as_str().unwrap();
        let files = receipt["files"].as_array().unwrap();
        assert!(files.iter().any(|f| f == name), "{name}");
        let scene = read(&b, name);
        if name.ends_with("_solid.tscn") {
            solid.extend(shapes(&scene));
            continue;
        }
        seen += 1;
        places(&scene, &mut right);
        // A building has all its parts in one tile.
        if scene.contains("\nhomes = ") {
            let homes = list(&scene, "homes");
            let batches = list(&scene, "batches");
            let own = |b: &&serde_json::Value| b.as_array().unwrap().len() > 7;
            for b in batches.as_array().unwrap().iter().filter(own) {
                assert!(homes.get(b[7].as_u64().unwrap() as usize).is_some());
            }
        }
    }
    assert!(seen >= 6, "{seen}");
    assert_eq!(left, right);
    let mut all = shapes(&whole);
    all.sort();
    solid.sort();
    assert_eq!(all, solid);
    let homes = |s: &str| {
        s.contains("\nhomes = ")
            .then(|| list(s, "homes").as_array().unwrap().len())
    };
    let sum: usize = tiles
        .iter()
        .filter_map(|t| homes(&read(&b, t[0].as_str().unwrap())))
        .sum();
    assert_eq!(homes(&whole), Some(sum));
    // Lamps and the marks of rooms stay together.
    assert!(main.contains("[node name=\"Lights\"") && main.contains("Rooms/A"));
    let mut both = meshes(&b, "library.glb");
    let land = meshes(&b, "land.glb");
    assert!(!land.is_empty() && land.iter().all(|m| !both.contains(m)));
    both.extend(land);
    both.sort();
    assert_eq!(meshes(&a, "library.glb"), both);
    for name in ["ground_map.png", "world.gd"] {
        assert_eq!(
            std::fs::read(a.join(name)).unwrap(),
            std::fs::read(b.join(name)).unwrap()
        );
    }
}
#[test]
fn a_tile_has_a_sensible_side() {
    let dir = tempfile::tempdir().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_theo"))
        .args(["script", "a.ths", "--godot-only", "--tiles", "5", "-o"])
        .arg(dir.path().join("a"))
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&[out.stdout, out.stderr].concat()).contains("50 to 2000"));
}
