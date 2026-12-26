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
    assert!(fails("dungeon D gate=trapdoor").contains("gate"));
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
fn every_gate_leads_down() {
    std::thread::scope(|s| {
        for (i, gate) in ["steps", "vault", "arch", "tomb", "barrow", "house"]
            .into_iter()
            .enumerate()
        {
            s.spawn(move || {
                let style = ["stone", "castle", "nordic"][i % 3];
                for seed in [2, 9] {
                    sound(&format!(
                        "landscape 150,150 relief=5 edge=open ground=meadow\n\
                         dungeon D style={style} rooms=7 seed={seed} yaw={} gate={gate}\n\
                         path 5,-60 to=D",
                        40 * i
                    ));
                }
            });
        }
    });
}

#[test]
fn a_gate_fits_its_style_and_what_stands_around() {
    let gate = |body: &str| {
        let text = unpack(body);
        let rooms = text.lines().filter(|l| l.contains(" room "));
        let word = rooms
            .flat_map(|l| l.split(' '))
            .find_map(|w| w.strip_prefix("gate="));
        word.unwrap_or("house").to_owned()
    };
    let hall = "building Keep style=castle at=0,30 ruin=.5\nroom A 9,9,5\nend\n";
    for seed in 1..5 {
        let line = format!("dungeon D rooms=6 seed={seed}");
        // Whole masonry on open ground, broken one between ruins.
        let plain = gate(&line);
        assert!(["vault", "tomb"].contains(&&*plain), "{plain}");
        let old = gate(&format!("{hall}{line}"));
        assert!(["arch", "steps"].contains(&&*old), "{old}");
        // Nothing far away counts.
        assert_eq!(gate(&format!("{hall}{line} at=200,0")), plain);
        assert_eq!(gate(&format!("{line} style=nordic")), "barrow");
        assert_eq!(gate(&format!("{line} goal=crypt")), "tomb");
        assert_eq!(gate(&format!("{line} style=station")), "house");
    }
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
