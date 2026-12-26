//! Furniture and everyday things: every kind builds in every style, has the
//! documented size, stands on the floor and has no floating parts.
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
type Kind = (&'static str, [f64; 3]);
const SEATS: [Kind; 4] = [
    ("table", [1.8, 0.9, 0.75]),
    ("chair", [0.5, 0.55, 1.05]),
    ("bench", [1.6, 0.4, 0.46]),
    ("bed", [1.1, 2.1, 1.0]),
];
const STORES: [Kind; 4] = [
    ("shelf", [1.2, 0.4, 1.9]),
    ("chest", [1.0, 0.55, 0.6]),
    ("barrel", [0.66, 0.66, 0.9]),
    ("crate", [0.7, 0.7, 0.6]),
];
const OUTSIDE: [Kind; 4] = [
    ("jug", [0.2, 0.17, 0.28]),
    ("candle", [0.14, 0.14, 0.3]),
    ("tent", [3.2, 3.2, 2.5]),
    ("fence", [2.0, 0.14, 1.1]),
];
/// Pieces of a furnished home. The numbers are those of the table in
/// docs/areas.md.
const HOME: [Kind; 15] = [
    ("counter", [1.6, 0.7, 1.05]),
    ("stove", [1.4, 0.8, 2.1]),
    ("wardrobe", [1.25, 0.6, 2.05]),
    ("desk", [1.4, 0.7, 0.78]),
    ("stand", [0.5, 0.5, 0.6]),
    ("stool", [0.4, 0.4, 0.46]),
    ("lectern", [0.62, 0.52, 1.25]),
    ("throne", [1., 0.9, 1.95]),
    ("rack", [1.4, 0.45, 1.85]),
    ("workbench", [1.8, 0.8, 1.7]),
    ("anvil", [0.65, 0.58, 0.79]),
    ("hoard", [1.5, 1.2, 0.46]),
    ("campfire", [1.2, 1.2, 0.66]),
    ("rug", [1.7, 2.5, 0.022]),
    ("hooks", [1.5, 0.24, 0.7]),
];
/// What stands in the streets and yards of a village.
const YARD: [Kind; 16] = [
    ("well", [2.3, 1.9, 2.75]),
    ("stall", [2.7, 1.7, 2.55]),
    ("cart", [1.72, 3.5, 1.3]),
    ("haystack", [2.7, 2.65, 2.7]),
    ("woodpile", [2.1, 0.62, 1.2]),
    ("gravestone", [0.7, 2.1, 0.92]),
    ("trough", [1.9, 0.7, 0.56]),
    ("beehive", [0.62, 0.62, 1.15]),
    ("signpost", [1.5, 0.9, 2.6]),
    ("lantern_post", [0.35, 1.03, 2.95]),
    ("clothesline", [3.7, 0.7, 1.95]),
    ("privy", [1.3, 1.62, 2.35]),
    ("inn_sign", [1.15, 0.24, 2.7]),
    ("smithy_sign", [1.15, 0.24, 2.7]),
    ("bakery_sign", [1.15, 0.24, 2.7]),
    ("store_sign", [1.15, 0.24, 2.7]),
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
    let mut input = child.stdin.take().unwrap();
    input.write_all(text.as_bytes()).unwrap();
    drop(input);
    let out = child.wait_with_output().unwrap();
    let result = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.success(), ok, "{text}\n{result}");
    result
}
fn check(text: &str) -> Value {
    serde_json::from_str(&raw(&["script", "-", "--check", "--draft"], text, true)).unwrap()
}
fn unpack(text: &str) -> String {
    raw(&["script", "-", "--unpack"], text, true)
}

/// Size and lowest point of the finished models in the library of an export,
/// named P000L0 and so on in their order. Files have Y up.
fn bounds(text: &str, tag: &str) -> Vec<(String, [f64; 3], f64)> {
    let dir = std::env::temp_dir().join(format!("theo-goods-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.to_str().unwrap();
    raw(&["script", "-", "-o", path, "--godot-only"], text, true);
    let glb = std::fs::read(dir.join("library.glb")).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    let n = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
    let v: Value = serde_json::from_slice(&glb[20..20 + n]).unwrap();
    let mut all = vec![];
    for mesh in v["meshes"].as_array().unwrap() {
        let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
        for p in mesh["primitives"].as_array().unwrap() {
            let a = &v["accessors"][p["attributes"]["POSITION"].as_u64().unwrap() as usize];
            for i in 0..3 {
                lo[i] = lo[i].min(a["min"][i].as_f64().unwrap());
                hi[i] = hi[i].max(a["max"][i].as_f64().unwrap());
            }
        }
        let size = [hi[0] - lo[0], hi[2] - lo[2], hi[1] - lo[1]];
        all.push((mesh["name"].as_str().unwrap_or("").into(), size, lo[1]));
    }
    all
}

/// One scene per style with all things of a group, in all three qualities.
fn group(things: &[Kind]) {
    std::thread::scope(|s| {
        for part in STYLES.chunks(3) {
            s.spawn(move || part.iter().for_each(|style| build(things, style)));
        }
    });
}
fn build(things: &[Kind], style: &str) {
    for quality in ["blockout", "standard", "hero"] {
        let mut src = format!("world A seed=3\nquality {quality}\n");
        for (i, (kind, _)) in things.iter().enumerate() {
            src += &format!("prefab X{kind} {kind} style={style} at={},0,0\n", 5 * i);
        }
        let all = bounds(&src, &format!("{}-{style}-{quality}", things[0].0));
        for (i, (kind, want)) in things.iter().enumerate() {
            let name = format!("P{i:03}L0");
            let (_, size, low) = all
                .iter()
                .find(|(n, ..)| *n == name)
                .unwrap_or_else(|| panic!("{name} missing in {all:?}"));
            let why = format!("{style} {kind} {quality}: {size:?}, lowest point {low}");
            for i in 0..3 {
                let slack = (0.12 * want[i]).max(0.02);
                assert!((size[i] - want[i]).abs() <= slack, "{why}, want {want:?}");
            }
            assert!(low.abs() <= 0.012, "{why}");
        }
        // Unpacked models are ordinary ones, whose loose parts are reported.
        let v = check(&unpack(&src));
        assert!(
            v.get("hints").is_none(),
            "{style} {quality}: {}",
            v["hints"]
        );
    }
}

#[test]
fn seats_build_in_every_style() {
    group(&SEATS);
}
#[test]
fn stores_build_in_every_style() {
    group(&STORES);
}
#[test]
fn outside_builds_in_every_style() {
    group(&OUTSIDE);
}

#[test]
fn home_pieces_build_in_every_style() {
    group(&HOME);
}

#[test]
fn yard_pieces_build_in_every_style() {
    group(&YARD);
}

#[test]
fn copies_differ_but_share_a_few_models() {
    let mut src = "world A seed=2\nquality blockout\n".to_owned();
    for i in 0..6 {
        let kind = if i < 4 { "shelf" } else { "bed" };
        let x = 3 * i;
        src += &format!("put {kind} {x},0\nput {kind} {x},4\n");
    }
    let v = check(&src);
    assert_eq!(v["models"], 4 + 3, "{v}");
    assert_eq!(v["instances"], 12);
    // The unpacked text keeps who looks how.
    assert_eq!(check(&unpack(&src))["models"], 7);
}

#[test]
fn seats_face_their_table() {
    let turn = |line: &str| {
        let text = unpack(&format!("world A\nput table 0,0\nput {line}"));
        let last = text.lines().rfind(|l| l.starts_with("put ")).unwrap();
        last.split("yaw=")
            .nth(1)
            .map_or(0., |v| v.split(' ').next().unwrap().parse::<f64>().unwrap())
    };
    assert_eq!(turn("chair front=table").rem_euclid(360.), 180.);
    assert_eq!(turn("chair right=table").rem_euclid(360.), 270.);
    assert_eq!(turn("chair left=table").rem_euclid(360.), 90.);
    assert_eq!(turn("chair behind=table").rem_euclid(360.), 0.);
    // An angle in the script wins, and other things keep theirs.
    assert_eq!(turn("chair front=table yaw=20"), 20.);
    assert_eq!(turn("chest front=table"), 0.);
}

#[test]
fn furniture_follows_the_hall() {
    let hall = "world A\nquality blockout\nhall 8,10,4 style=dwarven\n";
    let text = unpack(&format!("{hall}put table 0,0\nput chair front=table"));
    assert!(text.contains("ThDwarvenGood") && !text.contains("ThStoneGood"));
    // A named style wins, and a hall further down counts as well.
    let text = unpack(&format!("{hall}prefab T table style=elven at=0,0,0"));
    assert!(text.contains("ThElvenGood") && !text.contains("ThDwarvenGood"));
    let text = unpack("world A\nquality blockout\nput chest 0,0\nhall 8,10,4 style=nordic");
    assert!(text.contains("ThNordicGood"));
    // Without a hall it is plain.
    assert!(unpack("world A\nput table 0,0").contains("ThStoneGood"));
}

#[test]
fn own_models_and_materials_win() {
    let own = "world A\nmat Red ff0000\nmodel table\n  box Red 0,0,.5 1,1,1\nend\nput table 0,0";
    assert!(!unpack(own).contains("Good"));
    let mat = "world A\nmat ThStoneGoodWood 112233\nput table 0,0";
    assert_eq!(unpack(mat).matches(" ThStoneGoodWood ").count(), {
        let body = unpack(mat);
        1 + body
            .lines()
            .filter(|l| l.starts_with("  ") && l.contains(" ThStoneGoodWood "))
            .count()
    });
}

#[test]
fn wrong_styles_are_named() {
    let v = raw(
        &["script", "-", "--check"],
        "world A\nprefab T table style=baroque at=0,0,0",
        false,
    );
    assert!(v.contains("dwarven") && v.contains("\"line\":2"), "{v}");
    let v = raw(
        &["script", "-", "--check"],
        "world A\nprefab T oak style=castle at=0,0,0",
        false,
    );
    assert!(v.contains("furniture"), "{v}");
}

#[test]
fn centimetres_give_the_same_furniture() {
    let m = bounds("world A\nquality blockout\nput table 2,1", "m");
    let cm = bounds(
        "world A\nunit cm\nquality blockout\nput table 200,100",
        "cm",
    );
    assert_eq!(m, cm);
}

#[test]
fn deep_styles_keep_their_goods_light() {
    for style in ["dwarven", "underworld"] {
        for (kind, most) in [
            ("table", 3200),
            ("chair", 1600),
            ("bench", 3200),
            ("bed", 6000),
            ("shelf", 3200),
            ("chest", 2000),
            ("barrel", 2000),
            ("crate", 2000),
            ("jug", 1600),
            ("candle", 1600),
            ("tent", 6000),
            ("fence", 2400),
        ] {
            let src =
                format!("world A\nquality standard\nprefab X {kind} style={style} at=0,0,0\n");
            let n = check(&src)["triangles"].as_u64().unwrap();
            assert!(n <= most, "{style} {kind} has {n} triangles");
        }
    }
}

/// One model of a furnished room with its materials, as an ordinary one.
fn alone(room: &str, name: &str, quality: &str) -> String {
    let head = format!("model Th_{name} ");
    // Models without a box have no options.
    let from = room
        .find(&head)
        .or_else(|| room.find(&format!("model Th_{name}\n")));
    let from = from.unwrap_or_else(|| panic!("no {name}"));
    let len = room[from..].find("\nend").unwrap() + 5;
    let model = &room[from..from + len];
    let mats = room
        .lines()
        .filter(|l| l.starts_with("mat ") || l.starts_with("material "));
    let used = mats.filter(|l| {
        let own = l.split(' ').nth(1).unwrap();
        model.split([' ', '/', '\n', '=']).any(|w| w == own)
    });
    let used: Vec<_> = used.collect();
    format!(
        "world A\nquality {quality}\n{}\n{model}put Th_{name} 0,0\n",
        used.join("\n")
    )
}

/// Shelves of furnished rooms: books in a study, jars in a cellar. Each kind
/// of room has copies of its own, all without loose parts and not too heavy.
#[test]
fn shelves_fit_their_room_and_have_no_loose_parts() {
    let kinds = ["library", "tavern", "store", "workshop", "dormitory"];
    let test = |style: &str| {
        let mut seen = std::collections::BTreeSet::new();
        for kind in kinds {
            let room = unpack(&format!(
                "world A seed=3\nquality standard\nhall 14,18,5 style={style} id=R\nfurnish R {kind} density=2\n"
            ));
            let (mut text, mut names) = (String::new(), vec![]);
            for part in room.split("\nmodel ").skip(1) {
                if part.starts_with("Th_shelf") {
                    let end = part.find("\nend").unwrap() + 4;
                    text += &format!("model {}\n", &part[..end]);
                    names.push(part.split_whitespace().next().unwrap().to_owned());
                }
            }
            if names.is_empty() {
                // Some dormitories have wardrobes only.
                assert_eq!(kind, "dormitory", "{style}");
                continue;
            }
            for name in &names {
                assert!(seen.insert(name.clone()), "{style}: {name} in two kinds");
            }
            let mut src = "world A\nquality standard\n".to_owned();
            for l in room.lines() {
                let own = l.split(' ').nth(1).unwrap_or("");
                if l.starts_with("mat")
                    && text.split([' ', '/', '=', '\n']).any(|w| w == own)
                    && !src.contains(&format!("{l}\n"))
                {
                    src += &format!("{l}\n");
                }
            }
            src += &text;
            for (i, name) in names.iter().enumerate() {
                src += &format!("put {name} {},0\n", 3 * i);
            }
            let v = check(&src);
            assert!(v.get("hints").is_none(), "{style} {kind}: {}", v["hints"]);
            let n = v["triangles"].as_u64().unwrap() / names.len() as u64;
            assert!(n < 7000, "{style} {kind}: {n} triangles");
        }
    };
    std::thread::scope(|s| {
        for part in STYLES.chunks(4) {
            let usual = part.iter().filter(|s| **s != "station");
            s.spawn(move || usual.for_each(|style| test(style)));
        }
    });
}

/// Forms of a thing that only the rooms of a station use, with their size.
const FORMS: [(&str, &str, [f64; 3]); 16] = [
    ("throne", "counter_station_21", [1.6, 0.8, 1.08]),
    ("kitchen", "counter_station_22", [1.6, 0.7, 1.05]),
    ("throne", "table_station_21", [2.1, 2.1, 1.9]),
    ("study", "desk_station_21", [1.5, 0.75, 1.2]),
    ("library", "shelf_station_21", [1.2, 0.6, 2.05]),
    ("library", "shelf_station_22", [1.2, 0.6, 2.05]),
    ("store", "shelf_station_23", [1.7, 0.62, 2.]),
    ("store", "shelf_station_24", [1.7, 0.62, 2.]),
    ("store", "shelf_station_27", [1.7, 0.62, 2.]),
    ("kitchen", "shelf_station_25", [1.3, 0.5, 1.8]),
    ("library", "shelf_station_26", [1.2, 0.6, 2.05]),
    ("dormitory", "bed_station_21", [1.1, 2.1, 2.05]),
    ("dining", "wardrobe_station_21", [1.3, 0.7, 2.05]),
    ("workshop", "stove_station_21", [1.6, 0.9, 2.]),
    ("store", "crate_station_21", [1.2, 0.8, 0.76]),
    ("store", "crate_station_22", [1.2, 0.8, 0.76]),
];
#[test]
fn forms_of_a_station_are_sound_and_light() {
    let test = |quality: &str| {
        let mut rooms = std::collections::BTreeMap::new();
        for (kind, name, want) in FORMS {
            let room: &String = rooms.entry(kind).or_insert_with(|| {
                unpack(&format!(
                    "world A seed=3\nquality {quality}\nhall 10,13,5 style=station furnish={kind}"
                ))
            });
            let src = alone(room, name, quality);
            let v = check(&src);
            assert!(v.get("hints").is_none(), "{name} {quality}: {}", v["hints"]);
            let most = if quality == "hero" { 9000 } else { 4000 };
            assert!(v["triangles"].as_u64().unwrap() < most, "{name}: {v}");
            let all = bounds(&src, &format!("{name}-{quality}"));
            let (_, size, low) = &all[0];
            for i in 0..3 {
                let slack = (0.12 * want[i]).max(0.02);
                let why = format!("{name} {quality}: {size:?}, want {want:?}");
                assert!((size[i] - want[i]).abs() <= slack, "{why}");
            }
            assert!(low.abs() <= 0.012, "{name} {quality}: {low}");
        }
    };
    std::thread::scope(|s| {
        for quality in ["blockout", "standard", "hero"] {
            s.spawn(move || test(quality));
        }
    });
}

/// Things that only a bath has, with their size.
const BATH: [(&str, [f64; 3]); 10] = [
    ("tub", [1.7, 0.85, 0.62]),
    ("washstand", [0.9, 0.5, 1.72]),
    ("towels", [0.9, 0.36, 0.98]),
    ("bucket", [0.36, 0.33, 0.38]),
    ("mat", [0.62, 1., 0.022]),
    ("pool", [3.2, 2.4, 0.46]),
    ("pool_2", [5., 3.4, 0.46]),
    ("water", [2.68, 1.88, 0.158]),
    ("water_2", [4.48, 2.88, 0.158]),
    ("shower", [1., 1., 2.12]),
];
/// Every style builds them in their size, without loose parts and no heavier
/// than its bed.
#[test]
fn things_of_a_bath_are_sound_and_light() {
    let test = |style: &str| {
        for quality in ["blockout", "standard", "hero"] {
            let room = unpack(&format!(
                "world A seed=3\nquality {quality}\n\
                 building B style={style} furnish=empty\nroom M 6,6,4\n\
                 room Large 12,12,5 right=M furnish=bath\n\
                 room Small 9,9,4 left=M furnish=bath\nend\n\
                 hall 5,6,3.5 style={style} id=C at=80,0,0 furnish=bath\n"
            ));
            let bed = check(&format!(
                "world A\nquality {quality}\nprefab X bed style={style} at=0,0,0\n"
            ));
            for (name, want) in BATH {
                if name == "shower" && style != "station" {
                    continue;
                }
                let (kind, number) = name.split_once('_').unwrap_or((name, ""));
                let mut name = format!("{kind}_{style}");
                if !number.is_empty() {
                    name += &format!("_{number}");
                }
                let src = alone(&room, &name, quality);
                let v = check(&src);
                assert!(v.get("hints").is_none(), "{name} {quality}: {}", v["hints"]);
                let [n, most] = [&v, &bed].map(|v| v["triangles"].as_u64().unwrap());
                assert!(
                    kind == "pool" || n <= most.max(700),
                    "{name} {quality}: {n}"
                );
                assert!(n < 9000, "{name} {quality}: {n}");
                if quality == "hero" {
                    continue;
                }
                let all = bounds(&src, &format!("{name}-{quality}"));
                let (_, size, low) = &all[0];
                for i in 0..3 {
                    let slack = (0.12 * want[i]).max(0.02);
                    let why = format!("{name} {quality}: {size:?}, want {want:?}");
                    assert!((size[i] - want[i]).abs() <= slack, "{why}");
                }
                let foot = if kind == "water" { 0.202 } else { 0. };
                assert!((low - foot).abs() <= 0.012, "{name} {quality}: {low}");
            }
        }
    };
    std::thread::scope(|s| {
        for part in STYLES.chunks(3) {
            s.spawn(move || part.iter().for_each(|style| test(style)));
        }
    });
}
