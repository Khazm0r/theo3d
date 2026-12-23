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
