//! `barrier` lines and `ruin=`: what they build, that the check stays silent
//! and that a ruin is the same one each time.
use serde_json::Value;
use std::{
    io::Write,
    process::{Command, Stdio},
};

const KINDS: [&str; 11] = [
    "fieldstone",
    "ashlar",
    "brick",
    "plaster",
    "town",
    "palisade",
    "planks",
    "wattle",
    "rails",
    "iron",
    "hedge",
];
const GROUND: &str = "world Yard seed=5\nground cover=earth size=60 relief=1\n";

fn raw(text: &str, more: &[&str]) -> (bool, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_theo"))
        .args(["script", "-"])
        .args(more)
        .env("THEO_JOBS", "3")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    input.write_all(text.as_bytes()).unwrap();
    drop(input);
    let out = child.wait_with_output().unwrap();
    (out.status.success(), String::from_utf8(out.stdout).unwrap())
}
fn check(text: &str) -> Value {
    let (ok, out) = raw(text, &["--check"]);
    assert!(ok, "{text}\n{out}");
    serde_json::from_str(&out).unwrap()
}
fn silent(text: &str) -> Value {
    let v = check(text);
    assert!(v.get("hints").is_none(), "{text}\n{v}");
    v
}
fn unpack(text: &str) -> String {
    let (ok, out) = raw(text, &["--unpack"]);
    assert!(ok, "{text}\n{out}");
    out
}

#[test]
fn every_kind_joins_corners_and_follows_a_slope() {
    for kind in KINDS {
        for ruin in ["0", ".6"] {
            silent(&format!(
                "{GROUND}path 0,-25 0,25\nbarrier -14,0 14,0 6,14 -14,12 close=true kind={kind} ruin={ruin}\n"
            ));
        }
    }
}

#[test]
fn a_long_fence_repeats_its_pieces() {
    // One kilometre in five rows.
    let mut line = "barrier".to_owned();
    for i in 0..5 {
        let (a, b) = if i % 2 == 0 { (-100, 100) } else { (100, -100) };
        let y = 40 * i - 80;
        line += &format!(" {a},{y} {b},{y}");
    }
    let v = silent(&format!(
        "world Long seed=2\nground cover=earth size=240 relief=2\n{line} kind=rails\n"
    ));
    assert!(v["models"].as_u64().unwrap() <= 200, "{v}");
    assert!(v["instances"].as_u64().unwrap() >= 400, "{v}");
}

#[test]
fn no_ruin_changes_nothing_and_a_ruin_repeats() {
    let wall = |more: &str| format!("{GROUND}barrier -9,0 9,0 kind=ashlar{more}\n");
    assert_eq!(unpack(&wall("")), unpack(&wall(" ruin=0")));
    assert_ne!(unpack(&wall("")), unpack(&wall(" ruin=.5")));
    assert_eq!(unpack(&wall(" ruin=.5")), unpack(&wall(" ruin=.5")));
    let house =
        |more: &str| format!("{GROUND}building Keep style=castle{more}\nroom A 8,9,5\nend\n");
    assert_eq!(unpack(&house("")), unpack(&house(" ruin=0")));
    assert_ne!(unpack(&house("")), unpack(&house(" ruin=.5")));
}

#[test]
fn ruined_halls_and_buildings_pass_the_check() {
    for ruin in [".3", ".6", ".9"] {
        silent(&format!(
            "world Hall seed=3\nhall 10,18,8 style=stone ruin={ruin}\n"
        ));
        silent(&format!(
            "{GROUND}building Keep style=castle ruin={ruin}\nroom A 9,13,5.5\nroom B 6,7,4 right=A\nend\n"
        ));
    }
}

#[test]
fn fires_of_an_old_ruin_are_out() {
    let lamps = |more: &str| {
        let keep = format!("{GROUND}building Keep style=castle {more}\nroom A 9,13,5.5\nend\n");
        let size = &check(&keep)["triangles"];
        size.as_u64().unwrap()
    };
    assert_eq!(lamps("ruin=.2"), lamps("ruin=.2 lit=true"));
    assert!(lamps("ruin=.35") < lamps("ruin=.35 lit=true"));
    let hall = |ruin: &str| {
        let text = unpack(&format!(
            "world Hall seed=3\nhall 8,12,6 style=castle {ruin}\n"
        ));
        // The line of the script carries the lights, the ruin takes them away.
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out");
        let (ok, told) = raw(&text, &["-o", out.to_str().unwrap()]);
        assert!(ok, "{told}");
        std::fs::read_to_string(out.join("studio.json")).unwrap_or_default()
    };
    assert!(hall("ruin=0").contains("\"range\""));
    assert!(!hall("ruin=.6").contains("\"range\""));
}

#[test]
fn an_unpacked_ruin_is_the_same_ruin() {
    let text = "world Hall seed=3\nhall 8,12,6 style=stone ruin=.6\n";
    let (one, two) = (check(text), check(&unpack(text)));
    for key in ["models", "instances", "triangles"] {
        assert_eq!(one[key], two[key], "{key}");
    }
}

#[test]
fn mistakes_name_the_option() {
    for (line, option) in [
        ("barrier 0,0 9,0 kind=lava", "kind"),
        ("barrier 0,0 9,0 towers=2", "towers"),
        ("barrier 0,0 9,0 ruin=2", "ruin"),
    ] {
        let (ok, out) = raw(&format!("{GROUND}{line}\n"), &["--check"]);
        assert!(!ok && out.contains(option), "{line}\n{out}");
    }
}
