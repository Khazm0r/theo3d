//! Houses and furniture of the styles `temple` and `desert`.
use serde_json::Value;
use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};

const STYLES: [&str; 2] = ["temple", "desert"];
const ROOMS: &str = "room A 8,10,6\nroom B 6,6,4 right=A roof=flat\nroom C 6,6,4 behind=A gap=2\nroom D 6,6,4 above=B\nroom E 5,5,3 under=A roof=flat";

fn raw(args: &[&str], text: &str) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_theo"))
        .args(args)
        .env("THEO_JOBS", "2")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut pipe = child.stdin.take().unwrap();
    pipe.write_all(text.as_bytes()).unwrap();
    drop(pipe);
    let out = child.wait_with_output().unwrap();
    let result = String::from_utf8(out.stdout).unwrap();
    assert!(out.status.success(), "{text}\n{result}");
    result
}
fn check(text: &str) -> Value {
    serde_json::from_str(&raw(&["script", "-", "--check"], text)).unwrap()
}
fn house(quality: &str, options: &str, rooms: &str) -> String {
    format!("world T seed=4\nquality {quality}\nbuilding B {options}\n{rooms}\nend\n")
}
/// The exported scene for Godot.
fn scene(text: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out");
    let args = ["script", "-", "-o", out.to_str().unwrap(), "--godot-only"];
    raw(&args, text);
    fs::read_to_string(out.join("world.tscn")).unwrap()
}

#[test]
fn the_outside_builds_under_every_roof() {
    std::thread::scope(|s| {
        for style in STYLES {
            s.spawn(move || {
                for roof in ["flat", "beams", "pitched", "open"] {
                    let options = format!("style={style} roof={roof} at=0,0,1");
                    let bare = check(&house("blockout", &options, ROOMS));
                    let full = check(&house("standard", &options, ROOMS));
                    let count = |v: &Value| v["triangles"].as_u64().unwrap();
                    assert!(count(&full) > 2 * count(&bare), "{style} {roof}");
                }
            });
        }
    });
}

#[test]
fn no_doorway_takes_the_ceiling_or_a_lamp_away() {
    for style in ["temple", "desert"] {
        let rooms = "room Mid 10,12,4\nroom East 7,7,4 right=Mid\nroom North 7,7,4 behind=Mid gap=2\nroom Low 7,7,4 under=Mid";
        let args = ["script", "-", "--unpack"];
        let text = raw(&args, &house("standard", &format!("style={style}"), rooms));
        let count = |part: &str| {
            let prefix = format!("put B{}{}{part}", style[..1].to_uppercase(), &style[1..]);
            let same = |l: &&str| {
                let rest = l.strip_prefix(prefix.as_str());
                rest.is_some_and(|r| r.starts_with([' ', '_']))
            };
            text.lines().filter(same).count()
        };
        // The outer roof has one piece for each bay as well.
        assert_eq!(count("Roof"), count("RoofOutTrim"), "{style}");
        // One of them in the passage.
        assert_eq!(count("Lamp"), 5, "{style}");
    }
}

#[test]
fn a_raised_house_has_steps_to_walk_up() {
    for style in STYLES {
        let rooms = "room A 8,10,6";
        let at = |z: &str| {
            let text = house("blockout", &format!("style={style} at=0,0,{z}"), rooms);
            raw(&["script", "-", "--unpack"], &text)
        };
        let text = at("1");
        assert_eq!(text, at("1"), "{style} is not the same twice");
        let steps = |l: &&str| l.starts_with("model ") && l.contains("Steps");
        let line = text.lines().find(steps);
        assert!(line.is_some_and(|l| l.contains("ramp=true")), "{style}");
    }
}

#[test]
fn a_seat_is_as_high_as_its_collision_box() {
    for style in STYLES {
        for quality in ["blockout", "standard", "hero"] {
            let text =
                format!("world T seed=1\nquality {quality}\nprefab X chair style={style} at=0,0\n");
            let text = scene(&text);
            let mut lines = text.lines();
            let mut tops = vec![];
            while let Some(l) = lines.next() {
                if l.starts_with("[sub_resource type=\"BoxShape3D\"") {
                    let size = lines.next().unwrap();
                    tops.push(size.split(", ").nth(1).unwrap().parse::<f64>().unwrap());
                }
            }
            let seat = tops.iter().copied().find(|h| (0.42..=0.5).contains(h));
            assert!(seat.is_some(), "{style} {quality} {tops:?}");
        }
    }
}

#[test]
fn small_things_stay_light() {
    for style in STYLES {
        for (kind, most) in [
            ("jug", 1800),
            ("chair", 1900),
            ("chest", 3200),
            ("fence", 2300),
        ] {
            let text =
                format!("world T seed=1\nquality standard\nprefab X {kind} style={style} at=0,0\n");
            let n = check(&text)["triangles"].as_u64().unwrap();
            assert!(n <= most, "{style} {kind} {n}");
        }
    }
}
