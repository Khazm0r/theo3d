//! `style NAME from=castle`: own styles, their names, their files and the
//! promise that built-in styles and older libraries stay as they are.
use serde_json::Value;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

fn raw(args: &[&str], text: &str, ok: bool) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_theo"))
        .args(args)
        .env("THEO_JOBS", "2")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // A refused file closes the pipe before the script arrives.
    let _ = child.stdin.take().unwrap().write_all(text.as_bytes());
    let out = child.wait_with_output().unwrap();
    let result = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.success(), ok, "{args:?}\n{text}\n{result}");
    result
}
fn call(args: &[&str], text: &str, ok: bool) -> Value {
    serde_json::from_str(&raw(args, text, ok)).unwrap()
}
fn unpack(text: &str) -> String {
    raw(&["script", "-", "--unpack"], text, true)
}
fn fails(text: &str, line: u64, word: &str) {
    let v = call(&["script", "-", "--check"], text, false);
    assert_eq!(v["line"], line, "{text}\n{v}");
    assert!(v["message"].as_str().unwrap().contains(word), "{text}\n{v}");
}
/// The settings of a material in unpacked text.
fn material(text: &str, name: &str) -> Value {
    let start = format!("material {name} ");
    let line = text.lines().find_map(|l| l.trim().strip_prefix(&start));
    serde_json::from_str(line.unwrap_or_else(|| panic!("no {name}"))).unwrap()
}
/// Everything but materials and lamps.
fn shapes(text: &str) -> String {
    let keep = |l: &&str| {
        !["mat ", "material ", "light "]
            .iter()
            .any(|s| l.starts_with(s))
    };
    text.lines().filter(keep).collect::<Vec<_>>().join("\n")
}
fn path(p: &Path) -> &str {
    p.to_str().unwrap()
}

const FROST: &str = "style Frost from=castle rock=ice roof=vault windows=high lamp=cfe4ff
  mat Wall 9fb2bd rough=.7
  mat Cloth 2c4a66 detail=fabric
end
";

#[test]
fn every_built_in_style_can_be_the_base() {
    let halls = [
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
    for name in halls {
        let scene = |style: &str, own: &str| {
            unpack(&format!(
                "world A\nquality blockout\n{own}hall 20,24,8 style={style} glass=true\nput table 0,0\nput chest 2,0"
            ))
        };
        let own = scene("Mine", &format!("style Mine from={name}\n"));
        let base = scene(name, "");
        assert!(own.contains("Mine_") && own.contains("Mine_Good"), "{name}");
        // The same shapes, and no material of the base is left in them.
        let own = shapes(&own);
        assert!(
            !own.contains(" ThStone") && !own.contains(" ThGlass"),
            "{name}"
        );
        assert_eq!(own.lines().count(), shapes(&base).lines().count(), "{name}");
        for line in own.lines().filter(|l| l.starts_with("  ")) {
            let mat = line.split_whitespace().nth(1).unwrap();
            assert!(
                mat.split('/').all(|m| m.starts_with("Mine_")),
                "{name}: {line}"
            );
        }
    }
    for name in [
        "rock",
        "ice",
        "lava",
        "moss",
        "sandstone",
        "limestone",
        "dune",
        "crystal",
        "abyss",
    ] {
        let text = unpack(&format!(
            "world A\nquality blockout\nstyle Mine from={name}\ncave 9,9,4 style=Mine\ncanyon 6,20,8 style=Mine at=30,0"
        ));
        assert!(text.contains("  cavern Mine_CaveRock/Mine_CaveFloor/Mine_CaveStone "));
        assert!(text.contains("  gorge Mine_CaveRock/Mine_CaveFloor/Mine_CaveStone "));
    }
}

#[test]
fn a_building_takes_own_styles_with_all_their_options() {
    let scene = |style: &str, own: &str| {
        unpack(&format!(
            "world A\nquality blockout\n{own}building B style={style}
  room Hall 14,20,6
  room Side 8,8,4 right=Hall
  room Top 8,8,4 above=Side
  room Cellar 9,9,4 under=Hall
end"
        ))
    };
    for name in ["stone", "castle", "temple", "station", "nordic"] {
        let own = scene("Mine", &format!("style Mine from={name}\n"));
        let own = shapes(&own);
        for line in own.lines().filter(|l| l.starts_with("  ")) {
            let mat = line.split_whitespace().nth(1).unwrap();
            assert!(
                mat.split('/').all(|m| m.starts_with("Mine_")),
                "{name}: {line}"
            );
        }
        let base = shapes(&scene(name, ""));
        assert_eq!(own.lines().count(), base.lines().count(), "{name}");
    }
    // Two styles from one base share no model, and both keep their materials.
    let two = "world A\nquality blockout\nstyle Red from=castle palette=802010 wall=1.1
style Blue from=castle palette=103080
building B style=Red
  room Low 9,9,4
  room Next 9,9,4 right=Low style=Blue
  room Top 9,9,4 above=Low style=Blue
end\nput table 0,0 in=Low";
    let text = unpack(two);
    for name in ["Red_Wall", "Blue_Wall", "Red_GoodWood"] {
        assert!(text.contains(&format!("material {name} ")), "{name}");
    }
    let shapes = shapes(&text);
    assert!(shapes.contains(" Red_Wall ") && shapes.contains(" Blue_Wall "));
    assert!(!shapes.contains(" ThCastle"));
    // wall= moves the neighbour outwards.
    let zone = |t: &str| {
        let l = t.lines().find(|l| l.starts_with("zone B Next ")).unwrap();
        let at = l.split(' ').nth(3).unwrap();
        at.split(',').next().unwrap().parse::<f64>().unwrap()
    };
    let usual = unpack(&two.replace(" wall=1.1", ""));
    assert!((zone(&text) - zone(&usual)).abs() > 0.2);
    let bad = two.replace("style=Red", "style=Green");
    assert!(raw(&["script", "-", "--check"], &bad, false).contains("unknown style Green"));
}

#[test]
fn a_role_keeps_what_the_line_does_not_say() {
    let text = unpack(&format!(
        "world A\nquality blockout\n{FROST}hall 14,24,9 style=Frost\nput table 0,0\ncave 9,9,4 style=Frost at=40,0"
    ));
    let wall = material(&text, "Frost_Wall");
    assert_eq!(wall["color"], "9fb2bd");
    assert_eq!(wall["roughness"], 0.7);
    assert_eq!(wall["detail"]["pattern"], "hewn");
    assert_eq!(wall["detail"]["scale"], 3.);
    assert_eq!(material(&text, "Frost_Trim")["color"], "a3988a");
    assert_eq!(material(&text, "Frost_CaveRock")["color"], "8fb4c4");
    // Fire has the colour of the lamps.
    let fire = material(&text, "Frost_Flame");
    let glow: Vec<_> = (0..3)
        .map(|i| fire["emission"][i].as_f64().unwrap())
        .collect();
    assert!(glow[2] > glow[0], "{fire}");
    assert!(text.contains("\"color\":\"cfe4ff\""));
    // The roof of the style, unless the hall names another one.
    let flat = unpack(&format!(
        "world A\nquality blockout\n{FROST}hall 14,24,9 style=Frost roof=flat"
    ));
    let castle = |more: &str| {
        shapes(&unpack(&format!(
            "world A\nquality blockout\nhall 14,24,9 style=castle windows=high {more}"
        )))
    };
    assert_eq!(
        shapes(&flat).replace("Frost_", "ThCastle"),
        castle("roof=flat")
    );
    // A mat of the scene still wins over the style.
    let own = unpack(&format!(
        "world A\nquality blockout\n{FROST}mat Frost_Wall 112233\nhall 14,24,9 style=Frost"
    ));
    assert_eq!(own.matches("Frost_Wall 112233").count(), 1);
    assert!(!own.contains("material Frost_Wall "));
}

#[test]
fn wood_covers_boards_and_floors_stay_apart() {
    let text = unpack(
        "world A\nquality blockout\nhall 9,9,4 style=My\nput table 0,0\ncave 9,9,4 style=My at=30,0
style My from=timber
  mat Wood 334455
  mat Floor 556677
  mat CaveStone 778899
end",
    );
    assert_eq!(material(&text, "My_GoodWood")["color"], "334455");
    assert_eq!(material(&text, "My_Floor")["color"], "556677");
    assert_ne!(material(&text, "My_CaveFloor")["color"], "556677");
    assert_eq!(material(&text, "My_CaveStone")["color"], "778899");
}

#[test]
fn tint_shade_and_palette_change_everything_at_once() {
    let get = |options: &str, role: &str| {
        let text = unpack(&format!(
            "world A\nquality blockout\nstyle My from=castle {options}\nhall 14,24,9 style=My"
        ));
        let v = material(&text, &format!("My_{role}"));
        let n = u32::from_str_radix(v["color"].as_str().unwrap(), 16).unwrap();
        [n >> 16 & 255, n >> 8 & 255, n & 255]
    };
    let [r, _, b] = get("tint=3366ff", "Wall");
    assert!(b > r + 30);
    assert_eq!(get("tint=3366ff,0", "Wall"), get("", "Wall"));
    assert!(get("shade=.5", "Wall")[0] < get("", "Wall")[0]);
    let palette = "palette=406080,604020,802040,a0a0a0";
    assert_eq!(get(palette, "Wall"), [0x40, 0x60, 0x80]);
    assert_eq!(get(palette, "Cloth"), [0x80, 0x20, 0x40]);
    // Trim is lighter than the wall, as in the base.
    assert!(get(palette, "Trim")[2] > 0x80);
}

#[test]
fn sizes_follow_the_unit_of_the_scene() {
    let metres = unpack(
        "world A\nquality blockout\nstyle My from=castle wall=.9 aisles=30\nhall 14,24,9 style=My",
    );
    let centimetres = unpack(
        "world A\nunit cm\nquality blockout\nstyle My from=castle wall=90 aisles=3000\nhall 1400,2400,900 style=My",
    );
    assert!(!metres.contains("Column"));
    let bare = |s: &str| {
        let keep = |l: &&str| !l.starts_with("unit");
        s.lines().filter(keep).collect::<Vec<_>>().join("\n")
    };
    assert_eq!(bare(&metres), bare(&centimetres));
}

#[test]
fn mistakes_name_the_line_and_the_way_out() {
    let hall = "hall 9,9,4 style=My";
    for (text, line, word) in [
        ("style Castle from=castle", 2, "built in"),
        ("style My_Own from=castle", 2, "letters"),
        ("style My from=castel", 2, "use from=stone"),
        ("style My from=castle color=112233", 2, "tint="),
        ("style My from=ice rock=lava", 2, "from=castle rock=ice"),
        ("style My from=stone roof=pitched", 2, "use roof="),
        ("style My from=castle tint=blue", 2, "RRGGBB"),
        (
            "style My from=castle\nstyle My from=temple",
            3,
            "duplicate style",
        ),
        ("style My from=castle\n mat Wal 112233\nend", 3, "use Wall"),
        ("style My from=castle\n mat Wall 11223g\nend", 3, "RRGGBB"),
        ("style My from=castle\n\n mat Wall wet=1\nend", 4, "2 comma"),
        (
            "style My from=castle\nmat Wall 112233\nhall 9,9,4",
            2,
            "end",
        ),
        ("hall 9,9,4 style=Other", 2, "style NAME from=castle"),
        ("style My from=castle\nhall 9,9,4 style=my", 3, "or use My"),
        ("repeat 2 by=1,0\nstyle My from=castle\nend", 3, "outside"),
    ] {
        fails(&format!("world A\n{text}\n{hall}"), line, word);
    }
}

#[test]
fn a_collection_carries_styles_and_older_files_stay_the_same() {
    let dir = tempfile::tempdir().unwrap();
    let d = |name: &str| dir.path().join(name);
    let (scene, pack) = (d("a.ths"), d("a.thlib"));
    std::fs::write(
        &scene,
        format!("world A\n{FROST}style Moss2 from=moss tint=88aa44\n"),
    )
    .unwrap();
    let v = call(
        &["library", "save", path(&scene), "-o", path(&pack)],
        "",
        true,
    );
    assert_eq!(
        (v["models"].as_u64(), v["styles"].as_u64()),
        (Some(0), Some(2))
    );
    // An older Theo stops at the first line, which says why.
    let text = std::fs::read_to_string(&pack).unwrap();
    assert!(
        text.starts_with("theolib 2 # Styles need Theo3D 1.4 or newer\nstyle Frost from=castle ")
    );
    let v = call(&["library", "list", path(&pack), "--find", "fro"], "", true);
    assert!(
        v["styles"]["Frost"]
            .as_str()
            .unwrap()
            .contains("roof=vault")
    );
    assert!(v["styles"].get("Moss2").is_none());
    let v = call(&["library", "check", path(&pack)], "", true);
    assert_eq!(v["checked"], 2);

    // Directly by its long name, and changed under a new one.
    let kit = format!("kit={}", path(&pack));
    let own = raw(
        &["script", "-", "--unpack", "--library", &kit],
        "world B\nquality blockout\nuse kit:Frost as=Night shade=.4\nhall 9,14,5 style=kit:Frost\nhall 9,14,5 style=Night at=30,0 id=B",
        true,
    );
    assert_eq!(material(&own, "kit_Frost_Wall")["color"], "9fb2bd");
    assert!(own.contains("material Night_Wall "));
    assert!(!own.contains("style") && !own.contains("use "));
    // The unpacked scene is complete without the file.
    call(&["script", "-", "--check"], &own, true);

    // A merged file keeps what is selected. Without styles it is version 1.
    let one = d("one.thlib");
    raw(
        &[
            "library",
            "merge",
            &kit,
            "-o",
            path(&one),
            "--only",
            "kit:Frost",
        ],
        "",
        true,
    );
    assert!(
        std::fs::read_to_string(&one)
            .unwrap()
            .contains("\nstyle kit-Frost from=castle")
    );
    let plain = d("plain.thlib");
    let sun = "examples/library/sun.thlib";
    raw(&["library", "merge", sun, "-o", path(&plain)], "", true);
    assert!(
        std::fs::read_to_string(&plain)
            .unwrap()
            .starts_with("theolib 1\nmodel ")
    );
    // Both kinds in one file, and version 1 never holds a style.
    let both = d("both.thlib");
    let v = call(
        &["library", "merge", sun, path(&pack), "-o", path(&both)],
        "",
        true,
    );
    assert_eq!(v["styles"], 2);
    let bad = d("bad.thlib");
    std::fs::write(&bad, "theolib 1\nstyle Frost from=castle\n").unwrap();
    let v = call(&["library", "list", path(&bad)], "", false);
    assert!(v["message"].as_str().unwrap().contains("theolib 2"));
}

#[test]
fn split_keeps_the_world_and_the_style() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("split");
    let text = format!(
        "world A\nquality blockout\n{FROST}hall 9,14,5 style=Frost\ncave 9,9,4 style=Frost at=30,0\nput table 0,0"
    );
    let v = call(&["library", "split", "-", "-o", path(&out)], &text, true);
    assert_eq!(
        (&v["verified"], &v["styles"]),
        (&Value::Bool(true), &1.into())
    );
}

#[test]
fn built_in_styles_are_listed_and_examples_draw_a_sheet() {
    let v = call(&["library", "list"], "", true);
    assert_eq!(v["halls"].as_object().unwrap().len(), 11);
    assert_eq!(v["caves"].as_object().unwrap().len(), 9);
    assert!(
        v["halls"]["castle"]
            .as_str()
            .unwrap()
            .contains("| Wall Stone Trim")
    );
    let v = call(
        &["library", "list", "--find", "castle", "--details"],
        "",
        true,
    );
    assert_eq!(v["halls"]["castle"]["hall"]["Wall"], "8c8375");
    for file in ["jade", "reef", "retro"] {
        let file = format!("examples/styles/{file}.ths");
        call(&["script", &file, "--check", "--draft"], "", true);
    }
    let v = call(
        &["library", "check", "examples/library/styles.thlib"],
        "",
        true,
    );
    assert_eq!(v["checked"], 3);
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("jade.png");
    let args = [
        "library",
        "sheet",
        "examples/library/styles.thlib",
        "Jade",
        "-o",
        path(&out),
        "--device",
        "cpu",
        "--samples",
        "1",
    ];
    let v = call(&args, "", true);
    assert_eq!(v["size"], serde_json::json!([1280, 882]));
    assert!(std::fs::metadata(&out).unwrap().len() > 100_000);
    // An existing picture stays.
    call(&args, "", false);
}
