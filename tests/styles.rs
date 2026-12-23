//! `style=` of the large spaces: every style builds in every size, keeps the
//! free space and the way in, and leaves the plain stone hall alone.
use serde_json::Value;
use std::{
    collections::BTreeSet,
    io::Write,
    process::{Command, Stdio},
};

const HALLS: [&str; 11] = [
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
const ROCKS: [&str; 9] = [
    "rock",
    "ice",
    "lava",
    "moss",
    "sandstone",
    "limestone",
    "dune",
    "crystal",
    "abyss",
];
const CHECK: &[&str] = &["script", "-", "--check", "--draft"];

fn raw(args: &[&str], text: &str, ok: bool) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_theo"))
        .args(args)
        .env("THEO_JOBS", "2")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(text.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let result = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.success(), ok, "{text}\n{result}");
    result
}
fn check(text: &str) -> Value {
    serde_json::from_str(&raw(CHECK, text, true)).unwrap()
}
fn unpack(text: &str) -> String {
    raw(&["script", "-", "--unpack"], text, true)
}
/// Boxes of one unpacked model: centre and size.
fn boxes(text: &str, model: &str) -> Vec<[[f64; 3]; 2]> {
    let start = text.find(&format!("model {model} ")).expect(model);
    let body = text[start..].split("\nend").next().unwrap();
    let point = |s: &str| {
        let v: Vec<f64> = s.split(',').map(|n| n.parse().unwrap()).collect();
        [v[0], v[1], v[2]]
    };
    body.lines()
        .filter(|l| l.starts_with("  box"))
        .map(|l| {
            let w: Vec<_> = l.split_whitespace().collect();
            [point(w[2]), point(w[3])]
        })
        .collect()
}

#[test]
fn halls_keep_the_planned_size_in_every_style() {
    for style in HALLS {
        for (size, more) in [
            ("6,10,4", ""),
            ("24,60,18", "columns=6 arch=round"),
            ("9,14,5", "roof=vault windows=high doors=2 glass=true"),
            ("40,30,9", "arch=pointed lamps=0"),
            // Windows fill most of so short a wall, so a plan calls it open.
            ("9,3,30", "roof=flat windows=none"),
        ] {
            let src = format!(
                "world A seed=3\nquality blockout\nplan room {size}\nhall {size} style={style} {more}"
            );
            let v = check(&src);
            for issue in v["plan"]["issues"].as_array().unwrap() {
                let why = issue["why"].as_str().unwrap();
                assert!(matches!(why, "empty" | "crowded"), "{src}: {issue}");
            }
            assert!(v.get("hints").is_none(), "{src}: {v}");
        }
    }
}

#[test]
fn every_roof_arch_and_quality_builds() {
    for style in &HALLS[1..] {
        for (i, roof) in ["beams", "vault", "flat", "pitched", "open"]
            .iter()
            .enumerate()
        {
            let arch = ["round", "pointed", "flat"][i % 3];
            let quality = ["standard", "blockout", "hero"][i % 3];
            check(&format!(
                "world A\nquality {quality}\nhall 12,18,6 style={style} roof={roof} arch={arch} windows=tall"
            ));
        }
    }
}

#[test]
fn unusual_sizes_build_without_thin_faces() {
    for hall in [
        "12,30,5.8 style=underworld roof=beams",
        "4.6,60,43 style=dwarven roof=vault",
    ] {
        check(&format!("world A\nquality hero\nhall {hall}"));
    }
    // Leaves of a hatch have little room beside so narrow an end wall.
    check("world A\nquality blockout\nhall 3.2,29.8,3.6 style=station roof=pitched arch=pointed");
}

#[test]
fn stone_is_the_default_and_unchanged() {
    let hall = |more: &str| unpack(&format!("world A\nhall 12,30,8{more}"));
    let plain = hall("");
    assert_eq!(plain, hall(" style=stone"));
    let cave = |more: &str| unpack(&format!("world A\ncave 14,18,6{more}"));
    assert_eq!(cave(""), cave(" style=rock"));
    let looks: BTreeSet<_> = HALLS.iter().map(|s| hall(&format!(" style={s}"))).collect();
    assert_eq!(looks.len(), HALLS.len());
}

#[test]
fn styles_have_their_own_materials_and_stand_side_by_side() {
    for styles in HALLS.chunks(4) {
        let mut src = "world A\nquality blockout\n".to_owned();
        for (i, style) in styles.iter().enumerate() {
            src += &format!("hall 9,12,6 style={style} id=Hall{i} at={},0\n", 20 * i);
        }
        check(&src);
    }
    let mut src = "world A\nquality blockout\nmat ThCastleWall 112233\n".to_owned();
    for (i, style) in HALLS[..5].iter().enumerate() {
        src += &format!("hall 9,12,6 style={style} id=Hall{i} at={},0\n", 20 * i);
        if i == 1 {
            // Also after the first space, as long as its style is still new.
            src += "mat ThTempleTrim 445566\n";
        }
    }
    check(&src);
    let plain = unpack(&src);
    for (line, n) in [
        ("mat ThCastleWall 112233", 1),
        ("mat ThCastleWall ", 1),
        ("mat ThTempleTrim 445566", 1),
        ("mat ThTempleTrim ", 1),
        ("mat ThIndustrialBrick ", 1),
    ] {
        assert_eq!(plain.matches(line).count(), n, "{line}");
    }
    // Eight lights at most, two of them for `lighting`.
    assert!(plain.lines().filter(|l| l.starts_with("light ")).count() <= 6);
}

#[test]
fn styled_halls_follow_units_and_unpack() {
    let head = "world A seed=5\nquality blockout\n";
    let expand = |text: &str| raw(&["script", "-", "--expand"], text, true);
    for style in &HALLS[1..] {
        let m = format!("{head}hall 12,20,6 style={style} at=1,2 yaw=30");
        let cm = format!("{head}unit cm\nhall 1200,2000,600 style={style} at=100,200 yaw=30");
        let a = expand(&m);
        assert_eq!(a, expand(&cm), "{style}");
        assert_eq!(a, expand(&unpack(&m)), "{style}");
    }
}

#[test]
fn doorways_stay_open_down_to_the_floor() {
    for style in &HALLS[1..] {
        for size in ["6,10,4", "24,40,12"] {
            let width: f64 = size.split(',').next().unwrap().parse().unwrap();
            let plain = unpack(&format!(
                "world A\nhall {size} style={style} arch=flat doors=2"
            ));
            let solid = boxes(&plain, "ThHallDoor");
            let line = plain
                .lines()
                .find(|l| l.starts_with("put ThHallDoor "))
                .unwrap();
            // The door model starts at the outer corner of the side wall.
            let x: f64 = line.split([' ', ',']).nth(2).unwrap().parse().unwrap();
            let middle = x.abs();
            assert!(middle > 0.5 * width);
            for [p, d] in solid {
                let covers = (p[0] - middle).abs() < 0.5 * d[0] + 0.4;
                assert!(
                    !covers || p[2] - 0.5 * d[2] > 1.95,
                    "{style} {size}: {p:?} {d:?}"
                );
            }
            // Nothing decorative with a collision stands in the way.
            let gate = plain
                .lines()
                .find(|l| l.starts_with("model ThHallGate"))
                .unwrap();
            assert!(!gate.contains("colliders"), "{gate}");
        }
    }
}

/// The lowest edge above the way through the door, from boxes and lofts.
fn lintel(plain: &str) -> f64 {
    let list = |s: &str| -> Vec<f64> { s.split(',').map(|n| n.parse().unwrap()).collect() };
    let start = plain.find("model ThHallDoor ").unwrap();
    let body = plain[start..].split("\nend").next().unwrap();
    let mut spans = vec![];
    for line in body.lines().skip(1) {
        let w: Vec<_> = line.split_whitespace().collect();
        let [x, z] = match w[0] {
            "box" => {
                let (p, d) = (list(w[2]), list(w[3]));
                [0, 2].map(|k| [p[k] - 0.5 * d[k], p[k] + 0.5 * d[k]])
            }
            "loft" => {
                let all: Vec<_> = w[2..].iter().flat_map(|r| r.split('|')).map(list).collect();
                [0, 2].map(|k| {
                    let v = all.iter().map(|p| p[k]);
                    [
                        v.clone().fold(f64::MAX, f64::min),
                        v.fold(f64::MIN, f64::max),
                    ]
                })
            }
            other => panic!("{other}"),
        };
        spans.push((x, z));
    }
    let end = spans.iter().map(|s| s.0[1]).fold(0., f64::max);
    let over = |x: &[f64; 2]| x[0] < 0.5 * end - 0.4 && x[1] > 0.5 * end + 0.4;
    let above = spans.iter().filter(|s| over(&s.0)).map(|s| s.1[0]);
    above.fold(f64::MAX, f64::min)
}

#[test]
fn people_pass_the_door_of_low_and_vaulted_halls() {
    for style in HALLS {
        for hall in [
            "6,8,4 roof=vault",
            "5,8,3 roof=vault",
            "6,8,2.4 arch=pointed",
            "3,3,2.4 roof=vault arch=round",
        ] {
            let z = lintel(&unpack(&format!("world A\nhall {hall} style={style}")));
            assert!(z > 1.8 && z < 4., "{hall} {style}: {z}");
        }
    }
}

#[test]
fn columns_come_only_with_room_or_on_request() {
    let count = |line: &str| {
        unpack(&format!("world A\nquality blockout\nhall {line}"))
            .lines()
            .any(|l| l.starts_with("model ThHallColumn"))
    };
    for style in &HALLS[1..] {
        assert!(count(&format!("24,60,18 style={style}")));
        assert!(!count(&format!("24,60,18 style={style} columns=0")));
        assert!(!count(&format!("6,10,4 style={style}")));
        assert!(count(&format!("6,10,4 style={style} columns=2")));
    }
    // One hall leaves room for other models in the scene.
    for style in HALLS {
        for more in ["", " glass=true roof=vault windows=tall", " roof=pitched"] {
            if style == "stone" && more.contains("pitched") {
                continue;
            }
            let plain = unpack(&format!("world A\nhall 24,60,18 style={style}{more}"));
            let n = plain.lines().filter(|l| l.starts_with("model ")).count();
            assert!(n <= 20, "{style}{more}: {n}");
        }
    }
    // The aisles of so low a vault would be lower than a door.
    assert!(!count("14,24,2.4 style=castle roof=vault"));
    assert!(count("14,24,3 style=castle roof=vault"));
}

#[test]
fn rock_styles_change_the_materials_only() {
    for space in ["cave 14,18,6", "canyon 8,60,15"] {
        let mut shapes = BTreeSet::new();
        for style in ROCKS {
            let src = format!("world A\nquality blockout\n{space} style={style}");
            check(&src);
            let plain = unpack(&src);
            let line = plain
                .lines()
                .find(|l| l.starts_with("  cavern ") || l.starts_with("  gorge "))
                .unwrap();
            let (mats, rest) = line
                .trim()
                .split_once(' ')
                .unwrap()
                .1
                .split_once(' ')
                .unwrap();
            for m in mats.split('/') {
                assert!(plain.contains(&format!("mat {m} ")), "{m}");
            }
            shapes.insert(rest.to_owned());
        }
        assert_eq!(shapes.len(), 1);
    }
}

#[test]
fn mistakes_name_the_choices() {
    for (line, word) in [
        (
            "hall 9,20,6 style=gothic",
            "desert, station, nordic or underworld",
        ),
        ("hall 9,20,6 style=castle roof=dome", "pitched"),
        ("hall 9,20,6 style=timber columns=41", "0..40"),
        ("hall 9,20,6 style=timber columns=30", "fewer columns"),
        (
            "cave 14,18,6 style=castle",
            "limestone, dune, crystal or abyss",
        ),
        ("canyon 8,60,15 style=snow", "rock, ice, lava"),
        ("canyon 8,60,15 style=Ice", "rock, ice, lava"),
    ] {
        let src = format!("world A\nquality blockout\n{line}");
        let v: Value = serde_json::from_str(&raw(CHECK, &src, false)).unwrap();
        assert_eq!(v["line"], 3, "{line}: {v}");
        assert!(v.to_string().contains(word), "{line}: {v}");
    }
}
/// The heavy styles once needed 301,000 and 38,000 triangles for this hall.
#[test]
fn elven_and_station_halls_stay_light() {
    for (style, most) in [("elven", 235_000), ("station", 30_000)] {
        let v = check(&format!(
            "world T seed=5\nquality standard\nhall 9,14,6 style={style} at=0,0\n"
        ));
        let n = v["triangles"].as_u64().unwrap();
        assert!(n < most, "{style}: {n}");
    }
}
/// The slabs of the floor end as an edge in the ground. The opening for the
/// stairs cuts them on whole centimetres.
#[test]
fn stairs_cut_the_elven_floor() {
    for size in ["7,8,3.2", "10,7,3", "12,14,4"] {
        check(&format!(
            "world T seed=5\nquality standard\nbuilding H style=elven\n  room A {size}\n  room B {size} above=A\nend\n"
        ));
    }
}
