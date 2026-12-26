//! Round rooms, towers with winding stairs and whole dungeons.
use serde_json::Value;
use std::{
    collections::BTreeSet,
    io::Write,
    process::{Command, Stdio},
};

const STYLES: [&str; 11] = [
    "stone",
    "castle",
    "temple",
    "industrial",
    "timber",
    "elven",
    "dwarven",
    "desert",
    "station",
    "nordic",
    "underworld",
];

fn raw(args: &[&str], body: &str, ok: bool) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_theo"))
        .args(args)
        .env("THEO_JOBS", "2")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let text = format!("world T seed=4\nquality blockout\n{body}\n");
    let mut pipe = child.stdin.take().unwrap();
    pipe.write_all(text.as_bytes()).unwrap();
    drop(pipe);
    let out = child.wait_with_output().unwrap();
    let result = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.success(), ok, "{text}\n{result}");
    result
}
fn check(body: &str) -> Value {
    let args = ["script", "-", "--check", "--draft"];
    serde_json::from_str(&raw(&args, body, true)).unwrap()
}
fn sound(body: &str) {
    let result = check(body);
    assert!(result.get("hints").is_none(), "{body}\n{result}");
}
fn unpack(body: &str) -> String {
    raw(&["script", "-", "--unpack"], body, true)
}
fn fails(body: &str) -> String {
    raw(&["script", "-", "--check", "--draft"], body, false)
}
fn zones<'a>(text: &'a str, house: &str) -> Vec<&'a str> {
    let head = format!("zone {house} ");
    let names = text.lines().filter_map(|l| l.strip_prefix(&head));
    names.map(|l| l.split(' ').next().unwrap()).collect()
}
/// Run a test for each style, a few at a time.
fn styles(test: impl Fn(&str) + Sync) {
    let test = &test;
    std::thread::scope(|s| {
        for part in STYLES.chunks(3) {
            s.spawn(move || part.iter().for_each(|style| test(style)));
        }
    });
}

#[test]
fn towers_of_every_style_can_be_climbed() {
    styles(|style| {
        sound(&format!("tower Keep 7.5,4 floors=3 style={style}"));
        sound(&format!("tower Keep 4.4,3.4 floors=3 style={style}"));
    });
}

#[test]
fn a_tower_joins_a_hall_and_keeps_its_stairs_free() {
    for turn in ["", " yaw=37 at=20,-8,3"] {
        sound(&format!(
            "building B style=castle furnish=auto{turn}\nroom Hall 12,16,6\ntower Keep 8,4 floors=3 right=Hall\nroom Store 6,6,4 right=Keep\nend"
        ));
    }
}

#[test]
fn floors_have_names_and_battlements_a_deck() {
    let text = unpack("tower Keep 8,4 floors=2 style=castle");
    let all: BTreeSet<_> = zones(&text, "Keep").into_iter().collect();
    let want = ["Keep", "Keep_2", "Keep_top", "entrance"];
    assert_eq!(all, want.into_iter().collect());
    let floor = text.lines().find(|l| l.starts_with("zone Keep Keep_2 "));
    assert!(floor.unwrap().ends_with(" sides=12"), "{floor:?}");
    let text = unpack("tower Keep 8,4 floors=2 style=castle top=spire");
    assert!(!zones(&text, "Keep").contains(&"Keep_top"));
}

#[test]
fn errors_say_what_fits() {
    let room = |tail: &str| fails(&format!("building B\nroom A {tail}\nend"));
    assert!(room("8,9,4 sides=8").contains("as deep as it is wide"));
    assert!(room("8,8,4 sides=9").contains("sides=8, 12, 16 or round"));
    assert!(fails("tower T 4,4 stairs=wall").contains("stairs=newel"));
    assert!(fails("tower T 9,4 stairs=newel").contains("stairs=wall"));
    assert!(fails("dungeon D rooms=3").contains("use 5 to 32 rooms"));
    assert!(fails("dungeon D rooms=20 style=desert").contains("use 5 to 12 rooms"));
    assert!(fails("dungeon D rooms=6 levels=4").contains("at least 13 rooms"));
    assert!(fails("dungeon D goal=beach").contains("unknown goal"));
}

#[test]
fn dungeons_of_every_style_are_sound() {
    styles(|style| {
        for (rooms, seed) in [(6, 1), (12, 3)] {
            sound(&format!(
                "dungeon D style={style} rooms={rooms} seed={seed}"
            ));
        }
    });
}

#[test]
fn a_dungeon_has_its_rooms_and_the_seed_changes_them() {
    let line = "dungeon D rooms=12 goal=crypt seed=";
    let one = unpack(&format!("{line}3"));
    assert_eq!(one, unpack(&format!("{line}3")));
    assert_ne!(one, unpack(&format!("{line}4")));
    let all = zones(&one, "D");
    // Corridors are named after both ends, the entrance is a place too.
    let rooms = all.iter().filter(|n| !n.contains('-')).count();
    assert_eq!(rooms, 13, "{all:?}");
    assert!(all.contains(&"Gate") && all.contains(&"Tomb"));
    // The noted lines build a house of the same rooms.
    let lines = one.lines().skip_while(|l| !l.starts_with("# building D"));
    let mut own = String::new();
    for l in lines {
        let l = l.trim_start_matches('#').trim();
        own += &format!("{l}\n");
        if l == "end" {
            break;
        }
    }
    assert_eq!(zones(&unpack(&own), "D"), all);
}

#[test]
fn a_tower_with_a_cellar_opens_the_ground() {
    let house = "building Keep\ntower A 8,4 floors=2 sides=12\nroom B 8,8,4 under=A sides=12\n\
        entrance A front\nend";
    let body = format!("landscape 60,60 relief=4 ground=meadow\n{house}");
    let text = unpack(&body);
    let plot = text.lines().find(|l| l.starts_with("plot Keep")).unwrap();
    assert!(
        plot.contains(" cellars=") && plot.contains(" holes="),
        "{plot}"
    );
    sound(&body);
}
