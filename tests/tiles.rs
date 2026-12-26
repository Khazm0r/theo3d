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
        .env("THEO_CACHE", "off")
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
/// What a session keeps between edits, and one start of the program for the
/// next, must not show in the files or in the hints.
#[test]
fn an_edited_area_equals_a_fresh_one() {
    use std::io::Write;
    const LAND: &str = "edge=open cover=none density=0 ground=meadow\n";
    const B: &str = "building B style=timber at=92,-7 yaw=90
  room Hut 7,8,3 furnish=bedroom
end
";
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("a.ths");
    // Simple models are enough here, there are many exports.
    let village = VILLAGE.replacen('\n', "\nquality blockout\n", 1);
    std::fs::write(&file, &village).unwrap();
    let path = format!("{LAND}path -160,-60 -100,-70 -60,-20 width=2.4\n");
    let hill = format!("{LAND}hill 90,90 height=5 top=30,24\n");
    let slab = "model Foot at=-60,40,0
 box Wall 0,0,2 1,1,12
end
model Slab at=-60,40,8.2
 box Wall 0,0,.5 2,2,1
end
";
    let more =
        format!("{B}building C style=nordic at=20,-90 yaw=30\n  room Hut 7,8,3\nend\n{slab}");
    let edits = [
        ("at=96,-4 yaw=90", "at=92,-7 yaw=90"),
        ("Hut 7,8,3 furnish=kitchen", "Hut 7,9,3 furnish=kitchen"),
        ("mat Wall c8bca4", "mat Wall a8bca4"),
        (B, &more),
        (LAND, &path),
        // Now the slab lies on its foot.
        ("box Wall 0,0,.5 2,2,1", "box Wall 0,0,.4 2,2,1.2"),
        // Real stones in place of paint.
        ("width=2.4", "width=2.4 kind=flagstones kerb=true"),
        // A bed under the sky, first odd and then meant so in two ways.
        ("model Slab", "model Bed"),
        ("model Foot", "site Yard farm -60,40 18,12\nmodel Foot"),
        ("site Yard farm -60,40 18,12", "fits Bed anywhere"),
        (B, ""),
        ("relief=4", "relief=3"),
        // Trees with several forms of their own.
        (
            "fits Bed anywhere",
            "fits Bed anywhere\nput spruce -90,60 snap=true\nput beech 70,80 snap=true",
        ),
        // Places for a game are found anew.
        (
            "quality blockout\n",
            "quality blockout\nmarks start enemies=4 treasures=2 routes=2\n",
        ),
        ("enemies=4", "enemies=5"),
        // The gate of a dungeon, first a broken one.
        (
            "fits Bed anywhere\n",
            "fits Bed anywhere\ndungeon Crypt rooms=5 seed=2 at=120,-60 gate=arch\n",
        ),
        ("gate=arch", "gate=tomb"),
        // The ground rises under trees that already stand.
        (LAND, &hill),
        ("height=5", "height=-4"),
    ];
    let mut session = Command::new(env!("CARGO_BIN_EXE_theo"))
        .arg("script")
        .arg(&file)
        .args(["-i", "--godot-only", "--tiles", "100", "-o"])
        .arg(dir.path().join("open"))
        .env("THEO_CACHE", "off")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = session.stdin.take().unwrap();
    for (old, new) in edits {
        writeln!(input, "{}", serde_json::json!({"replace": [old, new]})).unwrap();
    }
    drop(input);
    let out = session.wait_with_output().unwrap();
    assert!(out.status.success());
    let mut lines = std::str::from_utf8(&out.stdout).unwrap().lines().skip(1);
    // One script in one place, started anew for every edit.
    let cache = dir.path().join("cache");
    let again = |name: &str| {
        let out = Command::new(env!("CARGO_BIN_EXE_theo"))
            .arg("script")
            .arg(&file)
            .args(["--godot-only", "--tiles", "100", "-o"])
            .arg(dir.path().join(name))
            .env("THEO_CACHE", &cache)
            .output()
            .unwrap();
        serde_json::from_slice::<serde_json::Value>(&out.stdout).unwrap()
    };
    again("first");
    assert_eq!(std::fs::read_dir(&cache).unwrap().count(), 1);
    let mut text = village;
    let mut texts = vec![];
    for (old, new) in edits {
        assert_eq!(text.matches(old).count(), 1);
        text = text.replace(old, new);
        texts.push(text.clone());
    }
    let fresh = &|i: usize| dir.path().join(format!("fresh{i}"));
    let receipts: Vec<_> = std::thread::scope(|s| {
        let texts = texts.iter().enumerate();
        let runs = texts.map(|(i, t)| s.spawn(move || theo(t, &fresh(i), &["--tiles", "100"])));
        let runs: Vec<_> = runs.collect();
        runs.into_iter().map(|r| r.join().unwrap()).collect()
    });
    let (mut floats, mut odd) = (0, 0);
    for (i, (text, receipt)) in texts.iter().zip(&receipts).enumerate() {
        std::fs::write(&file, text).unwrap();
        let fresh = fresh(i);
        let edited: serde_json::Value = serde_json::from_str(lines.next().unwrap()).unwrap();
        let started = again(&format!("again{i}"));
        for (kept, told) in [
            (format!("open/{:04}", i + 1), edited),
            (format!("again{i}"), started),
        ] {
            assert_eq!(told["hints"], receipt["hints"], "edit {i}: {kept}");
            for f in receipt["files"].as_array().unwrap() {
                let f = f.as_str().unwrap();
                let same = std::fs::read(fresh.join(f)).unwrap()
                    == std::fs::read(dir.path().join(&kept).join(f)).unwrap();
                assert!(same, "edit {i}: {kept}/{f}");
            }
        }
        let hints = receipt["hints"].as_array().unwrap();
        odd += hints.iter().filter(|h| h["why"] == "odd").count();
        let slab = |h: &&serde_json::Value| h.to_string().contains("Slab");
        floats += usize::from(
            hints
                .iter()
                .filter(slab)
                .any(|h| h.to_string().contains("float")),
        );
    }
    assert_eq!(odd, 1);
    // The slab in the air is told until it lies on something.
    assert_eq!(floats, 2);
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
/// While a tile is away, the main scene shows simple forms at the same places.
#[test]
fn simple_forms_stand_where_the_things_are() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("a");
    let script = VILLAGE.replace("cover=none density=0", "cover=fir density=.3");
    theo(&script, &out, &["--tiles", "100"]);
    let main = read(&out, "world.tscn");
    let node = main.split("[node name=\"Tiles\"").nth(1).unwrap();
    let known = meshes(&out, "far.glb");
    let places = list(node, "places");
    let places: Vec<_> = places.as_array().unwrap().chunks(5).collect();
    let tiles = list(node, "tiles");
    let line = node.split("\ngroups = {").nth(1).unwrap().lines().next();
    let mut trees = 0;
    let mut next = 0;
    for group in line.unwrap().trim_end_matches('}').split("]], ") {
        let (tile, rows) = group.split_once(": ").unwrap();
        let tile = &tiles[tile.parse::<usize>().unwrap()];
        let scene = read(&out, tile[0].as_str().unwrap());
        assert!(scene.contains("\nafar = 160.0"));
        // The next one is read long before anybody sees a difference.
        assert!(tile[4].as_f64().unwrap() >= 360., "{tile}");
        let numbers = list(&scene, "placements");
        let numbers: Vec<_> = numbers.as_array().unwrap().chunks(5).collect();
        let rows = format!("{}]]", rows.trim_end_matches("]]"));
        let rows: Vec<serde_json::Value> = serde_json::from_str(&rows).unwrap();
        for row in &rows {
            assert!(known.contains(&row[0].to_string()), "{row}");
            assert_eq!(row[1], next);
            let n = row[2].as_u64().unwrap() as usize;
            next += n;
            if row[0].as_str().unwrap().starts_with('G') {
                trees += n;
                let own = &places[next - n..next];
                assert!(own.iter().all(|p| numbers.contains(p)), "{row}");
            }
        }
        let homes = |row: &&serde_json::Value| row[0].as_str().unwrap().starts_with('E');
        let homes = rows.iter().filter(homes).map(|r| r[2].as_u64().unwrap());
        let real =
            (scene.contains("\nhomes = ")).then(|| list(&scene, "homes").as_array().unwrap().len());
        assert_eq!(homes.sum::<u64>() as usize, real.unwrap_or(0));
    }
    assert_eq!(next, places.len());
    assert!(trees > 100, "{trees}");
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

/// The same hills in a larger world, one area further along X.
fn part(x: i32) -> String {
    format!(
        "world Part seed=5 origin={x},0
landscape 160,160 relief=7 edge=open cover=none density=0 ground=meadow
mat Clay c8bca4
model Post
 box Clay 0,0,.6 .3,.3,1.2
end
scatter Post 12 -60,-60,60,60 snap=true
"
    )
}
/// Ground collision heights along one border, by the metres along it.
fn border(scene: &str, x: f64) -> BTreeMap<i64, f64> {
    let mut heights = BTreeMap::new();
    let mut maps = BTreeMap::new();
    for text in scene
        .split("\n[sub_resource type=\"HeightMapShape3D\" id=\"")
        .skip(1)
    {
        let id = text.split('"').next().unwrap();
        let of = |key: &str| {
            let line = text.split(&format!("\n{key} = ")).nth(1).unwrap();
            line.lines().next().unwrap().to_owned()
        };
        let width: usize = of("map_width").parse().unwrap();
        let data = of("map_data");
        let data = data.split(['(', ')']).nth(1).unwrap();
        let data: Vec<f64> = data.split(',').map(|v| v.trim().parse().unwrap()).collect();
        maps.insert(id.to_owned(), (width, data));
    }
    for node in scene.split("\n[node name=\"").skip(1) {
        let node = node.split("\n[").next().unwrap();
        let Some(id) = node.split("shape = SubResource(\"").nth(1) else {
            continue;
        };
        let Some((width, data)) = maps.get(id.split('"').next().unwrap()) else {
            continue;
        };
        let vector = |key: &str| -> Vec<f64> {
            let part = node.split(&format!("\n{key} = Vector3(")).nth(1);
            let part = part.map_or("0,0,0", |s| s.split(')').next().unwrap());
            part.split(',').map(|v| v.trim().parse().unwrap()).collect()
        };
        let (at, size) = (vector("position"), vector("scale"));
        let rows = data.len() / width;
        let half = 0.5 * (width - 1) as f64;
        for (column, side) in [(0, -half), (width - 1, half)] {
            if (at[0] + side * size[0] - x).abs() > 0.001 {
                continue;
            }
            for row in 0..rows {
                let z = at[2] + (row as f64 - 0.5 * (rows - 1) as f64) * size[2];
                let h = at[1] + data[row * width + column] * size[1];
                heights.insert((z * 1000.).round() as i64, h);
            }
        }
    }
    heights
}

#[test]
fn areas_side_by_side_share_their_border() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("world");
    std::fs::create_dir(&root).unwrap();
    for (name, x) in [("a", 0), ("b", 160)] {
        let made = theo(&part(x), &root.join(name), &["--tiles", "100"]);
        assert!(made["err"].is_null(), "{made}");
    }
    let [a, b] = ["a", "b"].map(|n| read(&root.join(n), "world.tscn"));
    let [east, west] = [border(&a, 80.), border(&b, -80.)];
    let shared: Vec<_> = east.iter().filter(|(z, _)| west.contains_key(z)).collect();
    assert!(shared.len() > 10, "{} {}", east.len(), west.len());
    for (z, h) in &shared {
        assert!((*h - west[z]).abs() < 0.02, "{z}: {h} {}", west[z]);
    }
    // The other border of the same area runs elsewhere.
    let far = border(&a, -80.);
    assert!(
        shared
            .iter()
            .any(|(z, h)| far.get(z).is_some_and(|f| (f - *h).abs() > 0.1))
    );
    // Things that chance places stand elsewhere in each area.
    let mut stand = [BTreeMap::new(), BTreeMap::new()];
    for (all, name) in stand.iter_mut().zip(["a", "b"]) {
        for file in std::fs::read_dir(root.join(name)).unwrap() {
            let file = file.unwrap().file_name().into_string().unwrap();
            if file.starts_with("tile_") && !file.contains("solid") {
                places(&read(&root.join(name), &file), all);
            }
        }
    }
    assert_ne!(stand[0], stand[1]);

    let join = || {
        let out = Command::new(env!("CARGO_BIN_EXE_theo"))
            .arg("join")
            .arg(&root)
            .output()
            .unwrap();
        let text = [out.stdout, out.stderr].concat();
        serde_json::from_slice::<serde_json::Value>(&text).unwrap()
    };
    let made = join();
    assert_eq!(made["areas"][1]["origin"], serde_json::json!([160.0, 0.0]));
    let scene = read(&root, "world.tscn");
    assert!(
        scene.contains("[\"a/world.tscn\", -80, -80, Vector2(160, 160)"),
        "{scene}"
    );
    assert!(scene.contains("[\"b/world.tscn\", 80, -80, Vector2(160, 160)"));
    assert!(scene.contains("Vector3(160, 0, 0)]"));
    assert!(root.join("stream.gd").is_file());
    // Again over its own result, but not with two areas in one place.
    assert_eq!(join(), made);
    theo(&part(160), &root.join("c"), &["--tiles", "100"]);
    assert_eq!(join()["err"], "join");
}

#[test]
fn borders_need_cells_that_meet() {
    let dir = tempfile::tempdir().unwrap();
    let odd = theo(&part(151), &dir.path().join("odd"), &[]);
    assert_eq!(odd["field"], "origin", "{odd}");
    assert!(odd["step"].is_number());
}

#[test]
fn windows_stay_lit_while_a_tile_is_away() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("tiles");
    let made = theo(VILLAGE, &out, &["--tiles", "100"]);
    assert!(made["err"].is_null(), "{made}");
    let scene = read(&out, "world.tscn");
    assert!(scene.contains("\nroom = SubResource(\"Room\")"));
    let line = scene.split("\npretended = {").nth(1).unwrap();
    let line = line.lines().next().unwrap().trim_end_matches('}');
    // Both houses, each at its place in the scene: X, height, -Y.
    let mut found = 0;
    for part in line.split("]]], ").chain([""]).filter(|p| !p.is_empty()) {
        let row = part.split("[[[").nth(1).unwrap().split(']').next().unwrap();
        let row: Vec<f64> = row.split(',').map(|v| v.trim().parse().unwrap()).collect();
        assert_eq!(row.len(), 26);
        let near = |x: f64, y: f64| (row[1] - x).hypot(-row[3] - y) < 12.;
        assert!(near(-100., -90.) || near(96., -4.), "{row:?}");
        found += 1;
    }
    assert_eq!(found, 2, "{line}");
}
