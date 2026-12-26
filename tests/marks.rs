//! Places and patrols for a game, found in the finished scene.
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

const PLACE: &str = "world Hamlet seed=7
quality blockout
landscape 110,100 relief=3 edge=open cover=none density=0 ground=meadow
mat Stone 8d8478
path -50,-40 -20,-20 10,-12 50,-14 width=3 kind=gravel
building Watch style=castle at=24,16 yaw=0
  room Guardroom 8,8,3.4 furnish=guard
  room Cellar 6,6,3 under=Guardroom furnish=store
end
building Home style=timber at=-16,10 yaw=0
  room Stube 8,8,3 furnish=dining
end
site Square market 2,-2 12,10
model Rock colliders=1
 box Stone 0,0,1 2,2,2
end
put Rock -30,20 snap=true
lake 14,12 at=-36,34
";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}
fn raw(script: &str, args: &[&str]) -> (bool, String) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("scene.ths");
    std::fs::write(&file, script).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_theo"))
        .arg("script")
        .arg(&file)
        .args(args)
        .output()
        .unwrap();
    (out.status.success(), String::from_utf8(out.stdout).unwrap())
}
fn check(lines: &str) -> Value {
    let (good, text) = raw(&format!("{PLACE}{lines}"), &["--check"]);
    assert!(good, "{text}");
    serde_json::from_str(&text).unwrap()
}
fn list<'a>(v: &'a Value, kind: &str) -> Vec<&'a Value> {
    let all = v["marks"]["list"].as_array().unwrap();
    all.iter().filter(|m| m["kind"] == kind).collect()
}
fn at(m: &Value) -> [f64; 3] {
    [0, 1, 2].map(|i| m["at"][i].as_f64().unwrap())
}
fn far(a: &Value, b: &Value) -> f64 {
    let ([a, b, _], [c, d, _]) = (at(a), at(b));
    (a - c).hypot(b - d)
}
/// What the check says about marks.
fn faults(v: &Value) -> Vec<String> {
    let all = v["hints"].as_array().into_iter().flatten();
    let all = all.filter(|h| h["why"] == "mark");
    all.map(|h| h["fix"].as_str().unwrap().to_owned()).collect()
}

#[test]
fn places_follow_the_rules_of_their_kind() {
    let line = "marks start enemies=6 treasures=4 points=2 rests=1 routes=3 seed=2\n";
    let v = check(line);
    assert_eq!(faults(&v), [""; 0]);
    let start = list(&v, "start")[0];
    for (kind, n) in [("enemy", 6), ("treasure", 4), ("point", 2), ("rest", 1)] {
        assert_eq!(list(&v, kind).len(), n, "{kind}");
    }
    for m in list(&v, "enemy") {
        assert!(far(m, start) > 6., "{m}");
        let [x, y, _] = at(m);
        assert!(
            (x - 2.).abs() > 6. || (y + 2.).abs() > 5.,
            "on the market {m}"
        );
    }
    assert!(list(&v, "enemy").iter().any(|m| m["room"] == "Guardroom"));
    assert!(list(&v, "treasure").iter().any(|m| m["room"] == "Cellar"));
    let routes = v["marks"]["routes"].as_array().unwrap();
    assert_eq!(routes.len(), 3);
    for r in routes {
        let enemy = list(&v, "enemy")
            .into_iter()
            .find(|m| m["name"] == r["enemy"]);
        assert_eq!(enemy.unwrap()["route"], r["name"]);
        assert!(!r["waits"].as_array().unwrap().is_empty());
    }
    // The same again, and something else for another seed.
    assert_eq!(v["marks"], check(line)["marks"]);
    assert_ne!(
        v["marks"],
        check(&line.replace("seed=2", "seed=3"))["marks"]
    );
}

#[test]
fn a_part_of_the_area_holds_its_marks() {
    let v =
        check("marks enemies=2 treasures=1 in=Cellar\nmarks enemies=2 area=-50,-45,-5,-5 away=8\n");
    let own: Vec<_> = list(&v, "enemy");
    assert_eq!(own.iter().filter(|m| m["room"] == "Cellar").count(), 2);
    assert_eq!(list(&v, "treasure")[0]["room"], "Cellar");
    let inside = |m: &&&Value| at(m)[0] < -4.9 && at(m)[1] < -4.9;
    assert_eq!(own.iter().filter(inside).count(), 2);
    assert!(list(&v, "start").is_empty());
}

#[test]
fn marks_of_the_author_win_and_are_checked() {
    let v = check(
        "mark Hero start -40,-32\nmark Enemy1 enemy -1.2,-3 in=Guardroom yaw=90\n\
         mark Lost treasure -30,20,.5\nmark Wet enemy -36,34\nmark Nowhere rest 0,0 in=Attic\n\
         mark Beat route -10,-16 10,-10 10,4 closed=true\nmarks start enemies=3\n",
    );
    let start = list(&v, "start");
    assert_eq!((start.len(), &start[0]["name"]), (1, &Value::from("Hero")));
    let names: Vec<_> = list(&v, "enemy")
        .iter()
        .map(|m| m["name"].to_string())
        .collect();
    assert_eq!(names.len(), 3, "{names:?}");
    assert_eq!(names.iter().filter(|n| *n == "\"Enemy1\"").count(), 1);
    let first = list(&v, "enemy")
        .into_iter()
        .find(|m| m["name"] == "Enemy1");
    assert_eq!(first.unwrap()["yaw"], 90.);
    assert_eq!(v["marks"]["routes"][0]["name"], "Beat");
    let said = faults(&v).join("\n");
    for part in ["Lost stands in", "Wet stands in water", "is called Attic"] {
        assert!(said.contains(part), "{part}: {said}");
    }
    assert!(!said.contains("Hero") && !said.contains("Enemy1") && !said.contains("Beat"));
}

#[test]
fn wrong_lines_name_what_is_known() {
    for (line, part) in [
        ("marks", "marks"),
        ("marks foes=3", "enemies=8"),
        ("mark A dragon 0,0", "enemy"),
        ("mark A enemy 0,0\nmark A rest 4,4", "A"),
        ("mark A start 0,0\nmark B start 4,4", "start"),
        ("mark A route 0,0", "route"),
    ] {
        let (good, text) = raw(&format!("{PLACE}{line}\n"), &["--check"]);
        assert!(!good && text.contains(part), "{line}: {text}");
    }
    let (_, text) = raw(PLACE, &["--check"]);
    assert!(!text.contains("marks"));
}

/// A corridor by the name of its first piece, a room by its own.
fn part(m: &Value, rooms: &[&str]) -> (String, bool) {
    let name = m["room"].as_str().unwrap();
    if rooms.contains(&name) {
        return (name.to_owned(), false);
    }
    let (a, b) = name.split_once('-').unwrap();
    let end = rooms.iter().filter(|r| b.starts_with(**r));
    let end = end.max_by_key(|r| r.len()).unwrap();
    (format!("{a}-{end}"), true)
}

#[test]
fn marks_spread_over_a_dungeon() {
    for (style, count, seed) in [("stone", 10, 5), ("castle", 14, 16), ("station", 23, 26)] {
        let n = count - 3;
        let script = format!(
            "world D\nquality blockout\ndungeon Depths style={style} rooms={count} seed={seed}\n\
             marks start enemies={n} treasures=4 routes=3\n"
        );
        let (good, text) = raw(&script, &["--check"]);
        assert!(good, "{text}");
        let v: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(faults(&v), [""; 0], "{style}");
        let (_, lines) = raw(&script, &["--unpack"]);
        let rooms = lines.lines().filter_map(|l| {
            let l = l.strip_prefix("#   ")?;
            let l = l.strip_prefix("room ").or(l.strip_prefix("tower "))?;
            l.split(' ').next()
        });
        let rooms: Vec<_> = rooms.collect();
        assert_eq!(rooms.len(), count);
        let spread = |kind: &str| {
            let mut all = std::collections::BTreeMap::new();
            for m in list(&v, kind) {
                *all.entry(part(m, &rooms)).or_insert(0) += 1;
            }
            all
        };
        let enemies = spread("enemy");
        assert_eq!(enemies.values().sum::<usize>(), n);
        assert!(enemies.values().all(|k| *k < 3), "{style} {enemies:?}");
        let held = enemies.keys().filter(|p| !p.1).count();
        assert!(held * 10 >= count * 6, "{style} {enemies:?}");
        assert!(!enemies.keys().any(|p| p.0 == "Gate"));
        let treasures = spread("treasure");
        assert!(treasures.iter().all(|(p, k)| !p.1 || *k == 1));
        let goal = ["Throne", "Hoard", "Tomb", "Sanctum"];
        let first = list(&v, "treasure")[0];
        assert!(goal.contains(&first["room"].as_str().unwrap()), "{first}");
        assert_eq!(first["difficulty"], 1.);
        // The routes run in different parts.
        let routes = v["marks"]["routes"].as_array().unwrap();
        assert_eq!(routes.len(), 3);
        let mut starts: Vec<_> = routes.iter().map(|r| r["enemy"].to_string()).collect();
        starts.dedup();
        assert_eq!(starts.len(), 3);
    }
}

#[test]
fn the_houses_of_a_village_take_turns() {
    let mut script = String::from(
        "world V\nquality blockout\nlandscape 90,60 relief=1 edge=open cover=none density=0\n",
    );
    for i in 0..5 {
        script += &format!(
            "building H{i} style=timber at={},8 yaw=0\n  room Hall 7,8,3 furnish=store\n  \
             room Back 5,6,3 behind=Hall furnish=store\nend\n",
            i * 16 - 32
        );
    }
    let (good, text) = raw(&(script + "marks start treasures=5\n"), &["--check"]);
    assert!(good, "{text}");
    let v: Value = serde_json::from_str(&text).unwrap();
    let all = list(&v, "treasure");
    let houses: std::collections::BTreeSet<_> =
        all.iter().filter_map(|m| m["building"].as_str()).collect();
    assert_eq!(houses.len(), 5, "{all:?}");
}

/// The numbers in Godot's scene, and with THEO_GODOT a capsule that walks.
#[test]
fn a_game_gets_markers_and_curves() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("area");
    let line = "marks start enemies=5 camps=1 treasures=3 routes=4 seed=2\n";
    let (good, text) = raw(
        &format!("{PLACE}{line}"),
        &["--godot-only", "--tiles", "50", "-o", out.to_str().unwrap()],
    );
    assert!(good, "{text}");
    let v: Value = serde_json::from_str(&text).unwrap();
    let scene = std::fs::read_to_string(out.join("world.tscn")).unwrap();
    let count = |t: &str| scene.matches(t).count();
    assert_eq!(count("type=\"Marker3D\" parent=\"Marks\""), 1 + 5 + 1 + 3);
    assert_eq!(count("\"theo_enemy\""), 5);
    assert_eq!(
        count("type=\"Path3D\""),
        v["marks"]["routes"].as_array().unwrap().len()
    );
    let start = list(&v, "start")[0];
    let [x, y, _] = at(start);
    let node = scene.split("[node name=\"Start\"").nth(1).unwrap();
    let place = node.split("position = Vector3(").nth(1).unwrap();
    let place = place.split(')').next().unwrap().split(", ");
    let place: Vec<f64> = place.map(|n| n.parse().unwrap()).collect();
    assert!((place[0] - x).abs() < 0.01 && (place[2] + y).abs() < 0.01);
    walk(&out);
}
fn walk(out: &Path) {
    let Some(engine) = std::env::var_os("THEO_GODOT") else {
        eprintln!("no walk, THEO_GODOT names no engine");
        return;
    };
    let python = if cfg!(windows) { "python" } else { "python3" };
    let run = Command::new(python)
        .arg(root().join("tools/engine/marks.py"))
        .arg(engine)
        .arg(out)
        .output()
        .unwrap();
    let text =
        String::from_utf8_lossy(&run.stdout).into_owned() + &String::from_utf8_lossy(&run.stderr);
    assert!(run.status.success(), "{text}");
}

/// People of a village live in peace, unless the script says otherwise. The
/// start, a dungeon and the land around them are free.
#[test]
fn a_village_has_no_enemies() {
    let base = "world W seed=3\nquality blockout\nlandscape 420,420 relief=6 ground=meadow edge=open cover=none\nvillage Aubach houses=8 seed=2\n";
    let get = |text: &str| -> Value {
        let (good, out) = raw(text, &["--check"]);
        assert!(good, "{out}");
        serde_json::from_str(&out).unwrap()
    };
    let lines = |text: &str| {
        let (good, out) = raw(text, &["--unpack"]);
        assert!(good, "{out}");
        out
    };
    let marks = "marks start enemies=8 camps=1 treasures=4 routes=2 points=2\n";
    let whole = format!("{base}{marks}");
    let written = lines(&whole);
    let site = written
        .lines()
        .find(|l| l.starts_with("site Aubach village "));
    let words: Vec<_> = site.unwrap().split_whitespace().collect();
    let pair = |s: &str| -> [f64; 2] {
        let (x, y) = s.split_once(',').unwrap();
        [x.parse().unwrap(), y.parse().unwrap()]
    };
    let (mid, size) = (pair(words[3]), pair(words[4]));
    let yaw: f64 = words[5].strip_prefix("yaw=").unwrap().parse().unwrap();
    let inside = |p: [f64; 3]| {
        let (s, c) = yaw.to_radians().sin_cos();
        let [x, y] = [p[0] - mid[0], p[1] - mid[1]];
        (c * x + s * y).abs() < 0.5 * size[0] && (c * y - s * x).abs() < 0.5 * size[1]
    };
    // The same for the lines of the village.
    for text in [&whole, &written] {
        let v = get(text);
        assert!(faults(&v).is_empty(), "{:?}", faults(&v));
        for (kind, n) in [("enemy", 8), ("camp", 1), ("treasure", 4)] {
            let all = list(&v, kind);
            assert_eq!(all.len(), n, "{kind}");
            for m in all {
                assert!(!inside(at(m)), "{m}");
                for key in ["building", "site"] {
                    let name = m[key].as_str().unwrap_or("");
                    assert!(!name.starts_with("Aubach_"), "{m}");
                }
            }
        }
        for r in v["marks"]["routes"].as_array().unwrap() {
            for p in r["points"].as_array().unwrap() {
                let p = [0, 1, 2].map(|i| p[i].as_f64().unwrap());
                assert!(!inside(p), "{r}");
            }
        }
    }
    // Whoever asks for them gets them.
    let v = get(&format!(
        "{base}marks start\nmarks enemies=3 treasures=1 in=Aubach\n"
    ));
    let all = [list(&v, "enemy"), list(&v, "treasure")].concat();
    assert_eq!(all.len(), 4, "{:?}", faults(&v));
    assert!(all.iter().all(|m| inside(at(m))));
}
