//! `furnish`: rooms full of furniture that people can still walk through.
use serde_json::Value;
use std::{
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
const KINDS: [&str; 17] = [
    "tavern",
    "kitchen",
    "bedroom",
    "dormitory",
    "dining",
    "study",
    "library",
    "store",
    "treasury",
    "throne",
    "guard",
    "workshop",
    "bath",
    "crypt",
    "shrine",
    "cells",
    "empty",
];

fn raw(args: &[&str], text: &str, ok: bool) -> String {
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
fn unpack(body: &str) -> String {
    let text = format!("world T seed=4\nquality blockout\n{body}\n");
    raw(&["script", "-", "--unpack"], &text, true)
}
fn fails(body: &str) -> Value {
    let text = format!("world T seed=4\nquality blockout\n{body}\n");
    serde_json::from_str(&raw(&["script", "-", "--check"], &text, false)).unwrap()
}

#[derive(Debug, Clone)]
struct Piece {
    kind: String,
    style: String,
    at: [f64; 3],
    yaw: f64,
}
/// Furniture that `furnish` placed.
fn pieces(text: &str) -> Vec<Piece> {
    let lines = text.lines().filter_map(|l| l.strip_prefix("put Th_"));
    lines
        .map(|l| {
            let w: Vec<_> = l.split(' ').collect();
            let (kind, style) = w[0].split_once('_').unwrap();
            let at: Vec<f64> = w[1].split(',').map(|v| v.parse().unwrap()).collect();
            let yaw = w.iter().find_map(|w| w.strip_prefix("yaw="));
            Piece {
                kind: kind.into(),
                style: style
                    .trim_end_matches(|c: char| c == '_' || c.is_ascii_digit())
                    .into(),
                at: [at[0], at[1], *at.get(2).unwrap_or(&0.)],
                yaw: yaw.map_or(0., |v| v.parse().unwrap()),
            }
        })
        .collect()
}
fn kinds(text: &str) -> Vec<String> {
    let mut all: Vec<_> = pieces(text).into_iter().map(|p| p.kind).collect();
    all.sort();
    all.dedup();
    all
}
fn has(text: &str, kind: &str) -> bool {
    pieces(text).iter().any(|p| p.kind == kind)
}

#[test]
fn every_kind_has_its_furniture() {
    let needs = |kind| match kind {
        "tavern" => "counter",
        "kitchen" => "stove",
        "bedroom" | "dormitory" => "bed",
        "dining" => "table",
        "study" => "desk",
        "library" => "shelf",
        "store" => "crate",
        "treasury" => "hoard",
        "throne" => "throne",
        "guard" => "rack",
        "workshop" => "workbench",
        "bath" => "washstand",
        "crypt" => "sarcophagus",
        "shrine" => "altar",
        "cells" => "cage",
        _ => "",
    };
    std::thread::scope(|s| {
        for part in STYLES.chunks(3) {
            s.spawn(move || {
                for style in part {
                    for kind in KINDS {
                        let hall = format!("hall 7,8,4 style={style} id=R furnish={kind}");
                        let text = unpack(&hall);
                        let need = needs(kind);
                        let all = kinds(&text);
                        assert!(!all.is_empty(), "{kind} {style}");
                        assert!(
                            need.is_empty() || has(&text, need),
                            "{kind} {style}: {all:?}"
                        );
                        for p in pieces(&text) {
                            let why = format!("{kind} {style}: {p:?}");
                            assert_eq!(p.style, *style);
                            assert!(p.at[0].abs() < 3.5 && p.at[1].abs() < 4., "{why}");
                            // The first 1.4 m behind the door stay free.
                            let door = p.at[0].abs() < 0.6 && p.at[1] < -2.6;
                            let flat = matches!(p.kind.as_str(), "rug" | "runner");
                            assert!(flat || !door, "{why}");
                        }
                    }
                }
            });
        }
    });
    let camp = unpack("furnish 0,0,0 camp size=16,14 style=timber");
    assert!(has(&camp, "tent") && has(&camp, "campfire"));
}

#[test]
fn the_seed_changes_the_room_and_nothing_else_does() {
    let room = |tail: &str| {
        unpack(&format!(
            "hall 9,12,5 style=castle id=R\nfurnish R tavern{tail}"
        ))
    };
    let first = room("");
    assert_eq!(first, room(""));
    assert_ne!(first, room(" seed=2"));
    let few = pieces(&room(" density=.4")).len();
    assert!(few < pieces(&first).len());
    // The last word for a room counts.
    let twice = unpack("hall 9,12,5 style=castle id=R furnish=store\nfurnish R tavern");
    assert_eq!(pieces(&twice).len(), pieces(&first).len());
    // Unpacked text builds the same area.
    let args = ["script", "-", "--check"];
    let [a, b] = [
        "world T seed=4\nquality blockout\nhall 9,12,5 style=castle id=R\nfurnish R tavern\n",
        &first,
    ]
    .map(|t| serde_json::from_str::<Value>(&raw(&args, t, true)).unwrap());
    assert_eq!(a["instances"], b["instances"]);
    assert_eq!(a["models"], b["models"]);
    // The size of a unit does not change the furniture.
    let cm = unpack("unit cm\nhall 900,1200,500 style=castle id=R\nfurnish R tavern");
    assert_eq!(pieces(&cm).len(), pieces(&first).len());
}

#[test]
fn seats_look_at_a_table_or_the_fire() {
    let text = unpack("hall 9,12,5 style=timber id=R furnish=dining");
    let all = pieces(&text);
    let seats = all.iter().filter(|p| p.kind == "chair");
    for s in seats {
        let near = all
            .iter()
            .filter(|t| matches!(t.kind.as_str(), "table" | "desk" | "stand" | "stove"))
            .map(|t| [t.at[0] - s.at[0], t.at[1] - s.at[1]])
            .min_by(|a, b| a[0].hypot(a[1]).total_cmp(&b[0].hypot(b[1])))
            .unwrap();
        // The front of a chair is -Y.
        let (sin, cos) = s.yaw.to_radians().sin_cos();
        assert!(near[0] * sin - near[1] * cos > 0., "{s:?}");
    }
    // Crockery stands on something.
    assert!(
        all.iter()
            .filter(|p| p.kind == "plate")
            .all(|p| p.at[2] > 0.5)
    );
}

#[test]
fn one_word_furnishes_a_building() {
    let house = |head: &str, kitchen: &str| {
        unpack(&format!(
            "style Frost from=nordic\n mat Wood 334455\nend\n\
             building B style=castle {head}\nroom Hall 10,12,5\n\
             room Kitchen 7,7,4 right=Hall style=dwarven {kitchen}\n\
             room Bedroom 6,7,4 left=Hall style=Frost\nend"
        ))
    };
    let text = house("furnish=auto", "");
    let inside = |x0: f64, x1: f64| {
        let list = pieces(&text).into_iter();
        list.filter(move |p| (x0..x1).contains(&p.at[0]))
            .collect::<Vec<_>>()
    };
    // Every room has its own style, an own one as well.
    assert!(inside(5.5, 13.).iter().all(|p| p.style == "dwarven"));
    assert!(inside(5.5, 13.).iter().any(|p| p.kind == "stove"));
    assert!(inside(-12., -5.5).iter().any(|p| p.kind == "bed"));
    assert!(
        inside(-12., -5.5)
            .iter()
            .all(|p| p.style.contains("Frost") || p.style.contains("frost"))
    );
    assert!(inside(-5., 5.).iter().all(|p| p.style == "castle"));
    // The room line wins, `none` leaves a room empty.
    let text = house("furnish=auto", "furnish=none");
    assert!(pieces(&text).iter().all(|p| p.style != "dwarven"));
    let text = house("", "furnish=store");
    assert!(pieces(&text).iter().all(|p| p.style == "dwarven"));
    // Without the word nothing changes.
    assert!(pieces(&house("", "")).is_empty());
}

#[test]
fn buildings_may_name_their_rooms_alike() {
    let text = unpack(
        "building A style=stone\nroom Hall 8,9,4\nend\n\
         building B style=stone at=30,0\nroom Hall 8,9,4\nend\nfurnish A tavern",
    );
    let list = pieces(&text);
    assert!(list.len() > 5 && list.iter().all(|p| p.at[0] < 5.));

    // The name of a room means each of them that has no word of its own.
    let sides = |first: &str, line: &str| {
        let text = unpack(&format!(
            "building A style=stone\nroom Hall 8,9,4 {first}\nend\n{line}\n\
             building B style=stone at=30,0\nroom Hall 8,9,4\nend\nfurnish Hall store"
        ));
        let list = pieces(&text);
        let near = list.iter().filter(|p| p.at[0] < 5.).count();
        [near, list.len() - near]
    };
    let [a, b] = sides("", "");
    assert!(a > 5 && b > 5);
    assert_eq!(sides("furnish=none", ""), [0, b]);
    assert_eq!(sides("", "furnish Hall bedroom")[1], b);
    assert_ne!(sides("", "furnish Hall bedroom")[0], a);
}

/// A word on the line of a room and a line of its own do the same, and the
/// check looks at both.
#[test]
fn both_forms_give_the_same_sound_room() {
    let run = |text: &str| -> Value {
        let text = format!("world Same seed=1\n{text}");
        serde_json::from_str(raw(&["script", "-", "--check"], &text, true).trim()).unwrap()
    };
    for (one, two) in [
        (
            "hall 12,14,6 id=East furnish=tavern",
            "hall 12,14,6 id=East\nfurnish East tavern",
        ),
        (
            "hall 12,14,6 id=East furnish=store",
            "hall 12,14,6 id=East\nfurnish East store",
        ),
        (
            "building K style=castle furnish=auto\nroom A 9,10,5\nroom B 8,8,4 right=A\nend",
            "building K style=castle\nroom A 9,10,5\nroom B 8,8,4 right=A\nend\nfurnish K",
        ),
    ] {
        let [a, b] = [one, two].map(run);
        assert_eq!(a, b, "{two}");
        assert!(a.get("hints").is_none(), "{two}\n{a}");
    }
}

#[test]
fn single_things_take_the_style_of_their_room() {
    let text = unpack(
        "style Frost from=castle\n mat Wood 334455\nend\n\
         building B style=stone\nroom Hall 8,8,4\nroom Den 6,6,4 right=Hall style=dwarven\n\
         room Ice 6,6,4 left=Hall style=Frost\nend\n\
         put table 0,0 in=Hall\nput chest 0,0 in=Den\nput bed 0,0 in=Ice",
    );
    assert!(text.contains("ThStoneGood") && text.contains("ThDwarvenGood"));
    assert!(text.to_lowercase().contains("frost"));
}

#[test]
fn errors_name_the_line_and_the_way_out() {
    let hall = "hall 9,12,5 style=castle id=R";
    for (body, line, want) in [
        (format!("{hall}\nfurnish R ballroom"), 4, "tavern"),
        (format!("{hall}\nfurnish Q tavern"), 4, "use R"),
        ("furnish R tavern".into(), 3, "above this line"),
        ("furnish 0,0,0 camp".into(), 3, "size=width,depth"),
        (
            "furnish 0,0,0 size=6,6".into(),
            3,
            "name what belongs there",
        ),
        (
            format!("{hall}\nfurnish R tavern style=baroque"),
            4,
            "style=nordic",
        ),
        (format!("{hall} furnish=ballroom"), 3, "tavern"),
        (
            "building B\nroom A 8,8,4 furnish=ballroom\nend".into(),
            4,
            "tavern",
        ),
    ] {
        let v = fails(&body);
        assert_eq!(v["line"], line, "{body}\n{v}");
        assert!(v.to_string().contains(want), "{body}\n{v}");
    }
}

#[test]
fn a_kitchen_hangs_its_pans_and_shelves_differ() {
    for style in STYLES {
        let text = unpack(&format!("hall 9,12,4.6 style={style} id=R furnish=kitchen"));
        let hooks: Vec<_> = pieces(&text)
            .into_iter()
            .filter(|p| p.kind == "hooks")
            .collect();
        // Panels and lights cover most walls of a station.
        assert!(!hooks.is_empty() || style == "station", "{style}");
        for p in hooks {
            // On a wall, above the counters.
            assert!(p.at[2] > 1.3, "{style}: {p:?}");
            let wall = p.at[0].abs() > 4. || p.at[1].abs() > 5.5;
            assert!(wall, "{style}: {p:?}");
        }
        let text = unpack(&format!("hall 9,12,4.6 style={style} id=R furnish=library"));
        let mut shelves: Vec<_> = text
            .lines()
            .filter(|l| l.starts_with("model Th_shelf"))
            .collect();
        shelves.dedup();
        assert!(shelves.len() > 2, "{style}: {shelves:?}");
    }
}

/// The cook works close to the fire, food stands together, and a large kitchen
/// has more than one place to work.
#[test]
fn a_kitchen_is_a_place_to_work() {
    let away = |a: &Piece, b: &Piece| (a.at[0] - b.at[0]).hypot(a.at[1] - b.at[1]);
    let (mut ovens, mut stores) = (0, 0);
    for style in STYLES.into_iter().filter(|s| *s != "station") {
        for (size, tables, fires) in [("7,8,4", 2, 1), ("9,12,4.5", 3, 2)] {
            let text = unpack(&format!("hall {size} style={style} id=R furnish=kitchen"));
            let all = pieces(&text);
            let some = |kind: &str| all.iter().filter(|p| p.kind == kind).collect::<Vec<_>>();
            let why = format!("{style} {size}");
            assert!(some("table").len() >= tables, "{why}");
            assert!(some("stove").len() <= fires, "{why}");
            ovens += usize::from(some("stove").len() == 2);
            assert!(!some("counter").is_empty(), "{why}");
            let near = |a: &str, b: &str, far: f64| {
                let b = some(b);
                some(a).iter().any(|a| b.iter().any(|b| away(a, b) < far))
            };
            assert!(near("table", "stove", 3.6), "{why}");
            stores += usize::from(near("sack", "shelf", 2.));
            // Crockery on tables and counters alike.
            let low = |p: &&&Piece| (0.7..0.9).contains(&p.at[2]);
            let bowls = some("bowl");
            let n = bowls.iter().filter(low).count();
            assert!(n > 0 && n < bowls.len(), "{why}");
        }
    }
    // Windows and pilasters leave no room for a second fire in some.
    assert!(ovens > 6 && stores > 14, "{ovens} {stores}");
}

#[test]
fn rooms_of_many_styles_fit_into_one_scene() {
    let kinds = ["kitchen", "bedroom", "library", "tavern", "store", "guard"];
    let rooms: String = (0..8)
        .map(|i| {
            format!(
                "hall 8,9,4.5 style={} id=R{i} at={},0,0 furnish={}\n",
                STYLES[i],
                24 * i,
                kinds[i % 6]
            )
        })
        .collect();
    let text = unpack(&rooms);
    let count = |word| text.lines().filter(|l| l.starts_with(word)).count();
    assert!(count("mat ") + count("material ") <= 256);
    assert!(has(&text, "counter") && has(&text, "hooks"));
}

/// Rooms in which furniture once cut off a part of the floor, stood before or
/// inside other furniture or hung in the air.
#[test]
fn full_rooms_stay_open_and_nothing_overlaps() {
    let hall = |size: &str, style: &str, kind: &str, seed: u32, tail: &str| {
        format!("world A seed={seed}\nhall {size} style={style} id=E\nfurnish E {kind}{tail}")
    };
    let house = |seed: u32, style: &str, rooms: &str| {
        format!("world B seed={seed}\nbuilding H style={style}\n{rooms}\nend")
    };
    let scenes = [
        // Blocked, narrow or a step onto a bench.
        hall("7,8,4", "desert", "store", 1, ""),
        hall("5,6,3.5", "desert", "store", 1, ""),
        hall("5,6,3.5", "desert", "workshop", 1, ""),
        hall("5,6,3.5", "underworld", "dining", 1, ""),
        hall("7,8,4", "dwarven", "camp", 1, ""),
        hall("7,8,4", "underworld", "camp", 1, ""),
        // A shelf before a shelf, and upper crates in each other.
        hall("7,8,4", "temple", "library", 1, ""),
        hall("5,6,3.5", "nordic", "library", 1, ""),
        hall("12,14,6", "stone", "workshop", 1, ""),
        hall("7,8,4", "timber", "kitchen", 1, ""),
        // Piles of plates, tables below windows and two fires.
        hall("3,4,2.8", "elven", "kitchen", 2, ""),
        hall("6,7,3", "castle", "kitchen", 3, ""),
        hall("12,9,4", "nordic", "kitchen", 1, ""),
        house(
            1302,
            "timber",
            "room R0 7.2,10.8,3.5 furnish=tavern\nroom R1 7.8,9.7,4.7 under=R0 furnish=guard\n\
             room R2 8.1,7.3,4 right=R1 furnish=study",
        ),
        // Boards with pans before the ribs of a wall.
        house(
            8423,
            "elven",
            "room R0 9.4,11.1,4.2 furnish=kitchen\nroom R1 9.1,9.6,4.3 behind=R0\n\
             room R2 8.2,9,3.9 right=R0",
        ),
        // A jug on the iron strap of a lid, which only a full model has.
        house(
            4492,
            "nordic",
            "room R0 9.1,11.8,4.4 furnish=throne\nroom R1 4.5,6.3,3.6 right=R0 furnish=dining\n\
             room R2 4.3,6.1,3.1 left=R0 furnish=empty",
        )
        .replacen('\n', "\nquality standard\n", 1),
        // The floor of a cave lies a little lower than its middle.
        "world C seed=5\ncave 14,16,6 id=E\nfurnish E tavern".into(),
        "world C seed=5\ncave 16,24,7 id=E\nfurnish E throne".into(),
    ];
    std::thread::scope(|s| {
        for part in scenes.chunks(4) {
            s.spawn(move || {
                for text in part {
                    let mut text = format!("{text}\n");
                    if !text.contains("quality") {
                        text = text.replacen('\n', "\nquality blockout\n", 1);
                    }
                    let v: Value =
                        serde_json::from_str(&raw(&["script", "-", "--check"], &text, true))
                            .unwrap();
                    assert!(v.get("hints").is_none(), "{text}{}", v["hints"]);
                }
            });
        }
    });
}

#[test]
fn a_small_camp_has_at_least_its_fire() {
    let text = unpack("hall 5,6,3.5 style=desert id=R furnish=camp");
    assert!(has(&text, "campfire"));
    let text = unpack("hall 3.8,4.2,3 style=desert id=R furnish=camp");
    assert!(has(&text, "campfire"), "{text}");
}

/// Rooms of a station have goods of their own, and no sacks, swords or
/// candles. The largest room without a word is where it is steered from.
#[test]
fn a_station_is_furnished_like_one() {
    let wants = [
        ("tavern", "shelf_station_25"),
        ("kitchen", "counter_station_22"),
        ("bedroom", "bed_station_21"),
        ("dormitory", "bed_station_21"),
        ("dining", "wardrobe_station_21"),
        ("study", "counter_station_21"),
        ("library", "shelf_station_21"),
        ("store", "shelf_station_23"),
        ("treasury", "wardrobe_station"),
        ("throne", "table_station_21"),
        ("guard", "counter_station_21"),
        ("workshop", "stove_station_21"),
        ("bath", "shower_station"),
        ("camp", "crate_station_21"),
        ("auto", "table_station_21"),
    ];
    for (kind, want) in wants {
        let text = unpack(&format!("hall 9,12,4.5 style=station furnish={kind}"));
        assert!(text.contains(&format!("put Th_{want} ")), "{kind}: {want}");
        for old in ["sack", "candle"] {
            assert!(!has(&text, old), "{kind}: {old}");
        }
        // The middle of the room holds something in all of them.
        let near = |p: &Piece| p.at[0].abs() < 2.5 && p.at[1].abs() < 3.;
        assert!(pieces(&text).iter().any(near), "{kind}");
    }
    let house = |style: &str| {
        let text = unpack(&format!(
            "building B style={style} furnish=auto\nroom Middle 13,18,5\n\
             room Side 8,8,4 right=Middle furnish=study\nend"
        ));
        let list = pieces(&text).into_iter().filter(|p| p.at[0] < 6.5);
        list.map(|p| p.kind).collect::<Vec<_>>()
    };
    let deck = house("station");
    assert!(deck.iter().any(|k| k == "throne") && deck.iter().any(|k| k == "counter"));
    assert!(deck.iter().all(|k| k != "plate"), "{deck:?}");
    assert!(house("industrial").iter().any(|k| k == "plate"));
    // Such forms are only for the style they were made for.
    let text = unpack("hall 9,12,4.5 style=industrial furnish=throne");
    assert!(!text.contains("_21 "), "{text}");
}

/// Whoever comes in from outside looks at the throne, also where a door to
/// the next room comes first.
#[test]
fn a_throne_faces_the_way_in() {
    let text = unpack(
        "building B style=castle\nroom Hall 14,22,9 furnish=throne\n\
         room Kitchen 8,9,4 right=Hall furnish=kitchen\nend",
    );
    let all = pieces(&text);
    let throne = all.iter().find(|p| p.kind == "throne").unwrap();
    assert!(throne.at[1] > 8. && throne.yaw.abs() < 1., "{throne:?}");
}

/// People walk between a table of a large room and the rail around its stairs.
#[test]
fn tables_leave_a_way_along_the_rail_of_a_stair() {
    for seed in 1..=3 {
        rail_and_tables(seed);
    }
}
fn rail_and_tables(seed: u32) {
    let text = format!(
        "world T seed={seed}\nquality blockout\nbuilding B style=temple\n\
         room Hall 13,20,8 furnish=auto\nroom Crypt 8,8,4 under=Hall furnish=auto\nend\n",
    );
    let text = raw(&["script", "-", "--unpack"], &text, true);
    let rails = |l: &&str| l.starts_with("put B") && l.contains("Rail");
    let ends: Vec<Vec<f64>> = text
        .lines()
        .filter(rails)
        .map(|l| {
            let at = l.split(' ').nth(2).unwrap().split(',');
            at.map(|v| v.parse().unwrap()).collect()
        })
        .collect();
    let edge =
        |i: usize, far: fn(f64, f64) -> f64, from: f64| ends.iter().map(|p| p[i]).fold(from, far);
    let low = [0, 1].map(|i| edge(i, f64::min, 99.));
    let high = [0, 1].map(|i| edge(i, f64::max, -99.));
    let tables = pieces(&text).into_iter().filter(|p| p.kind == "table");
    let mut n = 0;
    for t in tables.filter(|t| t.at[2] > -0.1) {
        let half = if (t.yaw.to_radians().sin()).abs() > 0.7 {
            [0.4, 0.9]
        } else {
            [0.9, 0.4]
        };
        let gap = |i: usize| (low[i] - t.at[i]).max(t.at[i] - high[i]) - half[i];
        assert!(gap(0).max(gap(1)) > 0.65, "{t:?} {low:?} {high:?}");
        n += 1;
    }
    assert!(n > 3, "{n}");
}

/// A room called so becomes a bath in every style: a tub in a small one, a
/// pool in a large one, and never a cabin with a shower off a station.
#[test]
fn a_bath_has_water_and_goes_by_its_name() {
    std::thread::scope(|s| {
        for part in STYLES.chunks(3) {
            s.spawn(move || {
                for style in part {
                    let house = |name: &str, size: &str| {
                        unpack(&format!(
                            "building B style={style} furnish=auto\nroom Middle 9,10,4.5\n\
                             room {name} {size} right=Middle\nend"
                        ))
                    };
                    let small = house("Bad", "4,5,3");
                    for need in ["tub", "washstand", "towels"] {
                        assert!(has(&small, need), "{style}: {need}");
                    }
                    assert_eq!(has(&small, "shower"), *style == "station");
                    let large = house("Therme", "9,12,4.5");
                    for need in ["pool", "water", "washstand", "towels", "bench"] {
                        assert!(has(&large, need), "{style}: {need}");
                    }
                    // The water lies in its pool.
                    let all = pieces(&large);
                    let find = |kind| all.iter().find(|p| p.kind == kind).unwrap();
                    let (pool, water) = (find("pool"), find("water"));
                    assert_eq!((pool.at, pool.yaw), (water.at, water.yaw));
                    // The name decides, and only for its own room.
                    let other = house("Badlands", "4,5,3");
                    assert!(!has(&other, "washstand"), "{style}");
                    let rest = |s: &str| -> Vec<_> {
                        let all = pieces(s).into_iter();
                        let all = all.filter(|p| p.at[0] < 4.5);
                        all.map(|p| (p.kind, p.at)).collect()
                    };
                    assert_eq!(rest(&small), rest(&other), "{style}");
                }
            });
        }
    });
}

#[test]
fn baths_of_all_sizes_are_sound() {
    let sizes = ["3,3,2.8", "4,5,3", "7,8,4", "12,9,4.5"];
    std::thread::scope(|s| {
        for part in STYLES.chunks(3) {
            s.spawn(move || {
                for style in part {
                    for (seed, size) in sizes.iter().enumerate() {
                        let text = format!(
                            "world A seed={seed}\nquality blockout\n\
                             hall {size} style={style} furnish=bath\n"
                        );
                        let v: Value =
                            serde_json::from_str(&raw(&["script", "-", "--check"], &text, true))
                                .unwrap();
                        assert!(v.get("hints").is_none(), "{text}{}", v["hints"]);
                    }
                }
            });
        }
    });
}
