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
