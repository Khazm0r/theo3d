//! Doors, lids, lamps and seats that somebody can use.
use serde_json::Value;
use std::{fs, path::Path, process::Command};

const STYLES: [&str; 11] = [
    "stone",
    "castle",
    "temple",
    "timber",
    "elven",
    "nordic",
    "desert",
    "dwarven",
    "industrial",
    "station",
    "underworld",
];

fn run(text: &str, args: &[&str]) -> (bool, String) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("area.ths");
    fs::write(&file, text).unwrap();
    export(&file, args)
}
fn export(file: &Path, args: &[&str]) -> (bool, String) {
    let done = Command::new(env!("CARGO_BIN_EXE_theo"))
        .arg("script")
        .arg(file)
        .args(args)
        .output()
        .unwrap();
    let all = [done.stdout, done.stderr].concat();
    (done.status.success(), String::from_utf8(all).unwrap())
}
fn check(text: &str) -> Value {
    let (ok, out) = run(text, &["--check"]);
    assert!(ok, "{out}");
    serde_json::from_str(&out).unwrap()
}
fn unpack(text: &str) -> String {
    let (ok, out) = run(text, &["--unpack"]);
    assert!(ok, "{out}");
    out
}
fn hung(text: &str) -> usize {
    text.lines().filter(|l| l.starts_with("put ThDoor")).count()
}

/// Theo hangs its own doors so that they open freely.
#[test]
fn houses_of_all_styles_get_doors_that_open() {
    for style in STYLES {
        let house = |doors: &str| {
            format!(
                "world D seed=4\nquality blockout\nbuilding H style={style}{doors} furnish=auto\n\
                 room Hall 7,8,3.6\nroom Side 5,5,3 right=Hall\nend\n"
            )
        };
        let text = house(" doors=true");
        let checked = check(&text);
        assert!(checked.get("hints").is_none(), "{style}: {checked}");
        let plain = unpack(&text);
        assert!(hung(&plain) > 0, "{style} has no door");
        assert_eq!(plain, unpack(&text), "{style} differs between two runs");
        assert_eq!(hung(&unpack(&house(""))), 0);
        assert_eq!(unpack(&house("")), unpack(&house(" doors=false")));
    }
}

/// Walls of round rooms are short, and stairs wind close to the doorways.
#[test]
fn round_rooms_and_dungeons_get_doors_as_well() {
    for style in STYLES {
        let text = format!(
            "world D seed=4\nquality blockout\nbuilding H style={style} doors=true\n\
             room Hall 9,9,4 sides=8\nroom Side 8,8,4 sides=16 right=Hall\n\
             room Back 6,6,4 behind=Hall gap=3\ntower T 7,4 floors=2 left=Hall\n\
             entrance Hall front\nend\n"
        );
        let checked = check(&text);
        assert!(checked.get("hints").is_none(), "{style}: {checked}");
        assert_eq!(hung(&unpack(&text)), 5, "{style}");
    }
    let deep = "world D seed=4\nquality blockout\ndungeon Deep style=elven rooms=8 seed=3";
    let text = format!("{deep} doors=true\n");
    let checked = check(&text);
    assert!(checked.get("hints").is_none(), "{checked}");
    assert!(hung(&unpack(&text)) > 8);
    assert_eq!(hung(&unpack(&format!("{deep}\n"))), 0);
}

/// A door never hangs in a broken wall, and age takes more of them.
#[test]
fn ruins_lose_their_doors() {
    let doors = |ruin: &str| {
        let text = format!(
            "world D seed=4\nquality blockout\nbuilding H style=castle doors=true{ruin}\n\
             room Hall 9,11,5\nroom Side 6,7,3.6 right=Hall\nroom Back 7,6,4 behind=Hall\n\
             entrance Hall front\nend\nhall 8,10,5 style=timber doors=2,true{ruin} at=25,0,0\n"
        );
        let checked = check(&text);
        assert!(checked.get("hints").is_none(), "{ruin}: {checked}");
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("area.ths");
        fs::write(&file, text).unwrap();
        let out = dir.path().join("out");
        let (ok, said) = export(&file, &["--godot-only", "-o", out.to_str().unwrap()]);
        assert!(ok, "{said}");
        let scene = fs::read_to_string(out.join("world.tscn")).unwrap();
        scene.matches("kind = \"door\"").count()
    };
    assert_eq!(doors(""), 5);
    let half = doors(" ruin=.5");
    assert!((1..5).contains(&half), "{half}");
    assert_eq!(doors(" ruin=1"), 0);
    // An iron leaf is no wall that breaks and closes the way.
    for ruin in [".5", ".8"] {
        let text = format!(
            "world D seed=4\nquality blockout\nbuilding H style=dwarven doors=true ruin={ruin}\n\
             room Hall 9,11,5\nroom Side 6,7,3.6 right=Hall\nroom Back 7,6,4 behind=Hall\n\
             entrance Hall front\nend\n"
        );
        let checked = check(&text);
        assert!(checked.get("hints").is_none(), "{ruin}: {checked}");
    }
}

/// Both ends of a hall, with two leaves from a certain width on.
#[test]
fn a_hall_counts_its_doorways_along() {
    let hall =
        |doors: &str| format!("world D\nquality blockout\nhall 8,12,5 style=castle{doors}\n");
    assert_eq!(hung(&unpack(&hall(" doors=2,true"))), 2);
    assert_eq!(hung(&unpack(&hall(" doors=true"))), 1);
    assert_eq!(unpack(&hall(" doors=1")), unpack(&hall("")));
    let (ok, out) = run(&hall(" doors=3,true"), &["--check"]);
    assert!(!ok && out.contains("doors=2,true"), "{out}");
}

/// Without the word a chest stays the solid thing that it was.
#[test]
fn chests_open_only_when_they_are_asked_to() {
    for style in STYLES {
        let scene = |word: &str| {
            format!("world C seed=2\n{word}prefab Box chest style={style}\nput Box 0,0,0\n")
        };
        assert!(!unpack(&scene("")).contains("usable"));
        let text = unpack(&scene("interactive chests\n"));
        assert_eq!(text.matches("usable turn").count(), 1, "{style}");
        let checked = check(&scene("interactive chests\n"));
        assert!(checked.get("hints").is_none(), "{style}: {checked}");
        // One prototype for the chest, one for its lid.
        assert_eq!(checked["instances"], 2, "{style}");
    }
    let (ok, out) = run(
        "world C\ninteractive doors\nput chest 0,0,0\n",
        &["--check"],
    );
    assert!(
        !ok && out.contains("chests,lamps,fires,seats,beds"),
        "{out}"
    );
}

/// Godot gets a node with its values for everything somebody can use.
#[test]
fn the_export_knows_what_can_be_used() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("area.ths");
    let text = "world U seed=1\nquality blockout\ninteractive\nput campfire 0,0,0\nput bench 3,0,0\n\
                put bed 6,0,0\nput chest 9,0,0\nput door 12,0,0\n";
    fs::write(&file, text).unwrap();
    let out = dir.path().join("out");
    let (ok, said) = export(&file, &["--godot-only", "-o", out.to_str().unwrap()]);
    assert!(ok, "{said}");
    let scene = fs::read_to_string(out.join("world.tscn")).unwrap();
    assert!(out.join("use.gd").exists());
    for part in [
        "name=\"Use\"",
        "\"turn\"",
        "name=\"Sit",
        "name=\"Lie",
        "burns = [",
    ] {
        assert!(scene.contains(part), "{part} is missing");
    }
    let plain = "world U seed=1\nquality blockout\nput campfire 0,0,0\nput chest 9,0,0\n";
    fs::write(&file, plain).unwrap();
    let out = dir.path().join("plain");
    assert!(export(&file, &["--godot-only", "-o", out.to_str().unwrap()]).0);
    assert!(!out.join("use.gd").exists());
}

/// The words of an own model, and what is wrong with them.
#[test]
fn own_models_move() {
    let gate = |line: &str| {
        format!(
            "world G\nmat Wood 7a5636 detail=wood\nmodel Gate colliders=2\nbox Wood -1.1,0,1 .2,.2,2\n{line}\n\
             box Wood 0,0,1 1.9,.08,1.9\nend\nput Gate 0,0,0\n"
        )
    };
    let good = check(&gate(
        "usable turn at=-.97,-.04,0 angle=95 colliders=1 as=gate",
    ));
    assert_eq!(good["instances"], 2, "{good}");
    for (line, word) in [
        ("usable turn", "at=x,y,z"),
        ("usable slide", "by=x,y,z"),
        ("usable wheel", "unknown usable"),
        ("usable turn at=0,0,0 axis=0,0,0", "axis"),
    ] {
        let (ok, out) = run(&gate(line), &["--check"]);
        assert!(
            !ok && out.contains(word) && out.contains("\"line\":5"),
            "{line}: {out}"
        );
    }
}

#[test]
fn lamps_of_rooms_take_their_light_along() {
    let hall = "world L\ninteractive lamps\nhall 8,8,4 style=castle lamps=1\n";
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("area.ths");
    fs::write(&file, hall).unwrap();
    let out = dir.path().join("out");
    let (ok, text) = export(&file, &["--godot-only", "-o", out.to_str().unwrap()]);
    assert!(ok, "{text}");
    let scene = fs::read_to_string(out.join("world.tscn")).unwrap();
    let lamp = scene
        .split("[node ")
        .find(|n| n.contains("kind = \"lamp\""));
    assert!(lamp.unwrap().contains("glows = PackedVector3Array(0, "));
    let still = hall.replace("interactive lamps\n", "");
    assert!(!unpack(&still).contains("usable"));
}
