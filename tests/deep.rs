//! Rooms of a dungeon lie below the ground, on hills, beside lower houses and
//! under cellars. What does not fit says so.
use serde_json::Value;
use std::{
    io::Write,
    process::{Command, Stdio},
};

fn run(args: &[&str], text: &str, ok: bool) -> String {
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
    assert_eq!(out.status.success(), ok, "{text}\n{result}");
    result
}
fn unpack(text: &str) -> String {
    run(&["script", "-", "--unpack"], text, true)
}
fn hints(text: &str) -> Vec<Value> {
    let out = run(&["script", "-", "--check", "--draft"], text, true);
    let result: Value = serde_json::from_str(&out).unwrap();
    result["hints"].as_array().cloned().unwrap_or_default()
}
fn sound(text: &str) {
    assert_eq!(hints(text), Vec::<Value>::new(), "{text}");
}
fn scene(seed: usize, land: &str, body: &str) -> String {
    format!("world Deep seed={seed}\nquality blockout\n{land}\n{body}\n")
}
fn level(plain: &str, name: &str) -> f64 {
    let start = format!("plot {name} ");
    let line = plain.lines().find(|l| l.starts_with(&start)).unwrap();
    let word = line.split(' ').find_map(|w| w.strip_prefix("level="));
    word.unwrap().parse().unwrap()
}
const LAND: &str = "landscape 260,260 relief=6 edge=open ground=meadow";
const KEEP: &str = "style=castle\nroom Hall 14,16,6";

#[test]
fn every_room_lies_in_the_ground() {
    let lands = [
        LAND,
        "landscape 300,300 relief=14 edge=open ground=meadow",
        "landscape 340,340 kind=desert",
        "landscape 340,340 kind=swamp",
        "landscape 460,460 kind=coast",
    ];
    let styles = ["stone", "nordic", "dwarven", "castle", "underworld"];
    std::thread::scope(|s| {
        for (i, land) in lands.into_iter().enumerate() {
            s.spawn(move || {
                for hill in [0, 1] {
                    let y = if i == 4 { -120 } else { 0 };
                    let hill = ["", "hill 0,Y height=12 top=50,40 slope=.6\n"][hill];
                    let hill = hill.replace('Y', &y.to_string());
                    let seed = 3 * i + hill.len() % 7;
                    let body = format!(
                        "{hill}dungeon Den style={} rooms=8 seed={seed} at=0,{y}",
                        styles[i]
                    );
                    sound(&scene(seed, land, &body));
                }
            });
        }
    });
}

/// The banks of many houses at its foot took metres off the top of a hill.
#[test]
fn a_village_leaves_the_hill_beside_it_alone() {
    let body = "hill -90,0 height=20 top=70,60 slope=.4\nvillage Dale houses=8 at=90,0\n\
                building Keep style=castle at=-90,14\nroom Hall 12,14,6\nend\n\
                dungeon Den rooms=8 seed=5 at=-100,-10";
    let land = "landscape 460,320 relief=5 edge=open ground=meadow";
    // The village turns into buildings first, and those into plots.
    let plain = unpack(&unpack(&scene(4, land, body)));
    let top = plain.lines().find(|l| l.starts_with("hill ")).unwrap();
    let top = top.split(' ').find_map(|w| w.strip_prefix("level="));
    let top: f64 = top.unwrap().parse().unwrap();
    for name in ["Keep", "Den"] {
        assert!((level(&plain, name) - top).abs() < 0.02, "{name}: {top}");
    }
}

#[test]
fn a_dungeon_goes_deeper_below_lower_ground_and_cellars() {
    for (keep, stairs) in [
        (format!("building Keep at=10,30 {KEEP}\nend"), 4.),
        (format!("building Keep at=10,30,-1.5 {KEEP}\nend"), 5.),
        (
            format!("building Keep at=10,30 {KEEP}\nroom Cellar 8,8,3 under=Hall\nend"),
            7.,
        ),
    ] {
        let text = scene(
            2,
            LAND,
            &format!("{keep}\ndungeon Den rooms=12 seed=5 at=0,0,0"),
        );
        let plain = unpack(&text);
        let room = plain.lines().find(|l| l.contains("room Landing")).unwrap();
        let size = room.split(' ').find(|w| w.contains(',')).unwrap();
        let high: f64 = size.rsplit(',').next().unwrap().parse().unwrap();
        assert!(high >= stairs, "{room}");
        sound(&text);
    }
}

#[test]
fn what_does_not_fit_names_its_line() {
    let den = "dungeon Den rooms=12 seed=5 at=0,0,1";
    let deep = format!("{KEEP}\nroom Cellar 8,8,3 under=Hall\nend");
    for (body, line, words) in [
        (
            format!("building Keep at=10,30,-9 {KEEP}\nend\n{den}"),
            7,
            "beside Keep",
        ),
        (
            format!("{den}\nbuilding Keep at=10,30,-2 {KEEP}\nend"),
            5,
            "rooms of Den would show",
        ),
        (
            format!("{den}\nbuilding Keep at=10,30,1 {deep}"),
            5,
            "run into those of Den",
        ),
    ] {
        let out = run(
            &["script", "-", "--check", "--draft"],
            &scene(2, LAND, &body),
            false,
        );
        let e: Value = serde_json::from_str(&out).unwrap();
        assert!(e["message"].as_str().unwrap().contains(words), "{out}");
        assert_eq!(e["line"], line, "{out}");
    }
}

/// A castle yard three metres below the gate, as banks once made it.
#[test]
fn the_check_sees_rooms_above_the_ground() {
    let body =
        format!("building Keep at=10,30,1 {KEEP}\nend\ndungeon Den rooms=12 seed=5 at=0,0,1");
    let plain = unpack(&scene(2, LAND, &body));
    let low: Vec<_> = plain
        .lines()
        .map(|l| match l.strip_prefix("plot Keep ") {
            Some(_) => l.replace("level=1 ", "level=-2 "),
            None => l.to_owned(),
        })
        .collect();
    let low = low.join("\n");
    assert_ne!(low, plain.trim_end());
    let seen = hints(&low);
    let shown = seen.iter().filter(|h| h["why"] == "exposed").count();
    assert!(shown > 1, "{seen:?}");
    assert!(hints(&plain).iter().all(|h| h["why"] != "exposed"));
}

/// The box of the whole arch hung 1.7 m above the way in.
#[test]
fn a_person_walks_into_a_tomb() {
    for yaw in [0, 30, 90] {
        let body = format!("dungeon Den gate=tomb rooms=6 seed=5 yaw={yaw}");
        let text = scene(3, LAND, &body);
        sound(&text);
        let plain = unpack(&text);
        let front = "model DenGateFront colliders=6";
        assert!(plain.contains(front), "{yaw}");
    }
}
