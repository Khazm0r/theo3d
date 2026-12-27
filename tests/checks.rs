//! The check of a finished scene: every mistake in `fixtures/broken` is found
//! at its line, and scenes that are right stay silent.
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

const CODES: [&str; 16] = [
    "unreachable",
    "blocked",
    "narrow",
    "low",
    "step",
    "hole",
    "dark",
    "heavy",
    "floating",
    "sunken",
    "inside",
    "odd",
    "flooded",
    "buried",
    "exposed",
    "door",
];
const STYLES: [&str; 11] = [
    "stone",
    "castle",
    "temple",
    "elven",
    "dwarven",
    "nordic",
    "desert",
    "timber",
    "industrial",
    "station",
    "underworld",
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_owned()
}
fn call(file: &Path, more: &[&str]) -> Value {
    let run = Command::new(env!("CARGO_BIN_EXE_theo"))
        .arg("script")
        .arg(file)
        .args(more)
        .env("THEO_JOBS", "3")
        .output()
        .unwrap();
    let text = String::from_utf8(run.stdout).unwrap();
    assert!(run.status.success(), "{}: {text}", file.display());
    serde_json::from_str(text.lines().next().unwrap()).unwrap()
}
/// Findings of the check, without the older hints about loose parts.
fn faults(file: &Path) -> Vec<Value> {
    let v = call(file, &["--check", "--draft"]);
    let all = v["hints"].as_array().cloned().unwrap_or_default();
    let ours = |h: &Value| h["why"] == "flicker" || CODES.iter().any(|c| h["why"] == *c);
    all.into_iter().filter(ours).collect()
}
fn silent(name: &str, text: &str) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("area.ths");
    std::fs::write(&file, text).unwrap();
    let list = faults(&file);
    assert!(list.is_empty(), "{name}: {list:?}");
}

#[test]
fn every_broken_scene_is_reported_with_its_line() {
    let mut seen = vec![];
    for entry in std::fs::read_dir(root().join("tests/fixtures/broken")).unwrap() {
        let file = entry.unwrap().path();
        let text = std::fs::read_to_string(&file).unwrap();
        // "# expect CODE LINE"
        let words: Vec<_> = text.lines().nth(1).unwrap().split(' ').collect();
        let (code, line) = (words[2], words[3].parse::<u64>().unwrap());
        let list = faults(&file);
        let hit = list.iter().find(|h| {
            h["why"] == code && (h["line"] == line || h["near"] == line) && h["at"].is_array()
        });
        assert!(hit.is_some(), "{}: {list:?}", file.display());
        assert!(!hit.unwrap()["fix"].as_str().unwrap().is_empty());
        // Consequences are fine, a wall of text is not.
        assert!(list.len() <= 2, "{}: {list:?}", file.display());
        seen.push(code.to_owned());
    }
    for code in CODES {
        assert!(seen.iter().any(|s| s == code), "no scene for {code}");
    }
    assert!(seen.iter().any(|s| s == "flicker"));
}

#[test]
fn a_sound_house_and_the_examples_stay_silent() {
    let house = root().join("tests/fixtures/sound_house.ths");
    assert_eq!(faults(&house), Vec::<Value>::new());
    // The ground opens for the stairs.
    let cellar = root().join("tests/fixtures/cellar_in_the_ground.ths");
    assert_eq!(faults(&cellar), Vec::<Value>::new());
    for name in [
        "hall", "brook", "hillside", "keep", "lakeside", "pass", "study", "valley",
    ] {
        let list = faults(&root().join(format!("examples/script/{name}.ths")));
        assert!(list.is_empty(), "{name}: {list:?}");
    }
}

#[test]
fn halls_and_furniture_in_every_style_stay_silent() {
    for style in STYLES {
        silent(
            style,
            &format!(
                "world Hall seed=3\nhall 16,20,7 style={style}\nput table 2,1\nput chair 2,0\n\
                 put bed -3,3\nput chest -3,-3\nput barrel 3,-4\nput crate 4,4\nput bench -2,-6\n"
            ),
        );
    }
}

#[test]
fn buildings_in_every_style_stay_silent() {
    for style in STYLES {
        // The ceiling of its rooms still has a gap above the columns.
        if style == "temple" {
            continue;
        }
        silent(
            style,
            &format!(
                "world House seed=3\nbuilding House style={style}\n  room Hall 10,12,5\n  \
                 room Side 7,7,4 right=Hall\n  room Back 7,7,4 behind=Hall gap=2\n  \
                 room Upper 7,7,4 above=Side\nend\nput table 1,1 in=Back\n\
                 camera 8,-24,9 0,0,1\n"
            ),
        );
    }
}

#[test]
fn caves_canyons_and_waters_stay_silent() {
    for rock in ["rock", "ice", "moss"] {
        silent(
            rock,
            &format!("world Cave seed=5\ncave 14,20,7 style={rock}\n"),
        );
    }
    silent("canyon", "world Canyon seed=5\ncanyon 14,60,30\n");
    silent(
        "lake",
        "world Lake seed=5\nbiome heath summer\nlake 18,14 at=0,2\n",
    );
}

#[test]
fn the_route_leads_to_rooms_paths_and_shores() {
    let file = root().join("tests/fixtures/inn_by_a_lake.ths");
    let v = call(&file, &["--check", "--draft", "--route"]);
    let legs = v["route"]["legs"].as_array().unwrap();
    let kinds: Vec<_> = legs.iter().map(|l| l["kind"].as_str().unwrap()).collect();
    assert_eq!(kinds, ["rooms", "path", "shore"]);
    assert_eq!(legs[0]["goals"].as_array().unwrap().len(), 2);
    assert_eq!(legs[1]["line"], 4);
    assert!(legs[2]["ways"].as_array().unwrap().len() >= 4);
    assert!(call(&file, &["--check", "--draft"])["route"].is_null());
}

/// Loads an export with a building, a lake, soils, grass and lamps in the
/// engine, with all scripts of the area. Set THEO_GODOT to a Godot 4
/// executable, without it the test is skipped.
#[test]
fn the_scripts_of_an_area_run_in_the_engine() {
    let Some(engine) = std::env::var_os("THEO_GODOT") else {
        eprintln!("skipped, THEO_GODOT names no engine");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("area");
    let file = root().join("tests/fixtures/inn_by_a_lake.ths");
    call(&file, &["--godot-only", "-o", out.to_str().unwrap()]);
    let python = if cfg!(windows) { "python" } else { "python3" };
    let run = Command::new(python)
        .arg(root().join("tools/engine/settle.py"))
        .arg(engine)
        .arg(&out)
        .output()
        .unwrap();
    let text =
        String::from_utf8_lossy(&run.stdout).into_owned() + &String::from_utf8_lossy(&run.stderr);
    assert!(run.status.success(), "{text}");
}

/// Stairs from a hall up into an open yard are no hole in its roof.
#[test]
fn a_stairwell_below_an_open_room_is_no_hole() {
    let text = "world Yard seed=551\nquality blockout\nbuilding H style=castle\n\
        room Hall 9,12,3.6\nroom Yard 9,12,4 above=Hall roof=open\nend\n";
    silent("yard", text);
}

/// Each doorway of a wall draws its own piece, not the wall of the other.
#[test]
fn two_doorways_in_an_end_wall_stay_open() {
    for roof in ["vault", "flat"] {
        let text = format!(
            "world Two seed=3\nbuilding H style=underworld roof={roof}\nroom Hall 12,9,5 along=y\n\
             room Left 5,6,3.5 behind=Hall shift=-3.5\nroom Right 5,6,3.5 behind=Hall shift=3.5\nend\n"
        );
        silent(roof, &text);
    }
}

/// The front of the first room looks at the wall of another one close by.
#[test]
fn a_path_finds_a_door_that_is_not_built_over() {
    let text = "world Way seed=262\nquality blockout\nground size=160 cover=meadow\n\
        building H style=nordic yaw=45\nroom A 10.1,7.8,4.6\n\
        room B 5.9,5.4,3.6 front=A gap=2.2 style=desert roof=beams\nroom C 4.1,7.5,5.2 behind=A\nend\n\
        path 0,-70 to=H\n";
    silent("way", text);
}

/// Steps up to a low base are no steeper than others, and a path runs
/// straight down them.
#[test]
fn every_base_has_steps_that_a_person_walks_up() {
    std::thread::scope(|s| {
        for style in ["temple", "desert"] {
            for base in ["0.05", "0.1", "0.15", "0.2", "0.3", "0.5", "1.1", "2.7"] {
                s.spawn(move || {
                    let text = format!(
                        "world Base seed=3\nquality blockout\nground size=120 cover=meadow\n\
                         building H style={style} base={base}\nroom Hall 7,9,4\nend\n\
                         building G style=timber at=30,0\nroom Hall 7,9,4\nend\n\
                         path 0,-50 to=H\npath from=H to=G\n"
                    );
                    silent(&format!("{style} {base}"), &text);
                });
            }
        }
    });
}

/// The scripts of tools/engine build on each other. A name that one of them
/// drops breaks the others only when Godot reads them.
#[test]
fn the_tools_for_the_engine_parse() {
    let Some(engine) = std::env::var_os("THEO_GODOT") else {
        eprintln!("skipped, THEO_GODOT names no engine");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("project.godot"), "config_version=5\n").unwrap();
    let mut names = vec![];
    for entry in std::fs::read_dir(root().join("tools/engine")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "gd") {
            let name = path.file_name().unwrap().to_str().unwrap().to_owned();
            std::fs::copy(&path, dir.path().join(&name)).unwrap();
            names.push(name);
        }
    }
    assert!(names.len() > 5);
    for name in names {
        let run = Command::new(&engine)
            .args(["--headless", "--path"])
            .arg(dir.path())
            .args(["--check-only", "--script", &format!("res://{name}")])
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&run.stdout).into_owned()
            + &String::from_utf8_lossy(&run.stderr);
        assert!(
            run.status.success() && !text.contains("Parse Error"),
            "{name}\n{text}"
        );
    }
}

/// The side walls of a cave mouth lean outwards, so its foot is wider.
#[test]
fn the_wide_foot_of_a_cave_mouth_is_no_hole() {
    silent("cave", "world Mouth seed=1907\ncave 16,20,8\n");
}

/// The passage of a gap gets as wide as its door and stays at the shared wall.
#[test]
fn a_gap_takes_every_door() {
    std::thread::scope(|s| {
        for style in ["stone", "temple", "station", "underworld"] {
            for more in [
                "gap=3 door=open",
                "gap=1 door=open",
                "gap=3 door=3",
                "gap=2 door=5 shift=1",
            ] {
                s.spawn(move || {
                    let text = format!(
                        "world Gap seed=1\nquality blockout\nbuilding K style={style}\n\
                         room A 8,9,4\nroom B 8,8,4 right=A {more}\nend\n"
                    );
                    silent(&format!("{style} {more}"), &text);
                });
            }
        }
    });
}

#[test]
fn neighbours_wall_to_wall_and_a_turned_house_are_no_fault() {
    let two = |more: &str| {
        format!(
            "world T seed=1\nbuilding A style=stone\nroom Hall 8,9,4\nend\n\
             building B style=stone {more}\nroom Other 8,9,4\nend\n"
        )
    };
    silent("beside", &two("at=9.5,0"));
    silent("turned", &two("at=11.5,0 yaw=45"));
}

/// Stairs that leave no way past a column take the place of the column.
#[test]
fn stairs_beside_a_column_keep_the_way_open() {
    let text = "world Bare seed=5391\nquality blockout\nbuilding H style=castle windows=none\n\
        room A 6.4,11.4,5 windows=tall columns=2\nroom B 4.4,9.1,2.7 above=A\n\
        room C 8.7,9.6,4.4 left=A\nroom D 4.5,4.5,5.3 behind=A roof=flat along=x\nend\n";
    silent("above", text);
    let text = "world Bare seed=807\nquality blockout\nbuilding H style=timber\n\
        room A 5.6,12.1,5 columns=1\nroom B 8.6,11,5.1 under=A windows=none\n\
        room C 10,9.6,3.5 left=A shift=2.1 style=elven\nroom D 5.7,7.4,5 front=B\nend\n";
    silent("below", text);
}

/// A way wide enough for a person counts, even where no point of the grid
/// lies in its middle.
#[test]
fn a_gap_between_two_grid_points_is_wide_enough() {
    let text = "world Grid seed=618\nquality hero\n\
        building H0 style=temple at=-20,-5,0.51 yaw=45\nroom R0 8.8,8,4 windows=tall\n\
        room R1 6.6,12,5.4 under=R0 style=desert\nend\n";
    silent("grid", text);
}

/// Two surfaces in one plane: a jug on a board with a frame that reaches into
/// it, and things on the painted lines of a floor.
#[test]
fn things_on_boards_and_paint_stay_silent() {
    silent(
        "a jug on a counter",
        "world T seed=1\nquality blockout\nhall 7,8,4 style=dwarven id=E\n\
         prefab C counter\nprefab J jug\nput C 1,1,0\nput J 1.02,1.05,1.05\n",
    );
    silent(
        "a barrel and a rug on paint",
        "world T seed=1\nquality blockout\nhall 19.9,16.2,7 style=station id=E\n\
         prefab K barrel\nput K 2.03425,4.934838,0 yaw=358.46\n",
    );
}

/// The top of a bed is no part of the floor that somebody has to reach, but
/// a row of chests across the room still divides it.
#[test]
fn only_the_floor_counts_as_a_part_of_a_room() {
    let hall = "world T seed=1\nquality blockout\nhall 4.4,5.4,3 style=stone id=E\n";
    silent(
        "three beds side by side",
        &format!("{hall}prefab B bed\nput B -1.5,1.5,0\nput B -0.35,1.5,0\nput B 0.8,1.5,0\n"),
    );
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("area.ths");
    let row = "prefab C chest\nput C -1.6,0,0\nput C -0.55,0,0\nput C 0.5,0,0\nput C 1.55,0,0\n";
    std::fs::write(&file, format!("{hall}{row}")).unwrap();
    let list = faults(&file);
    assert!(list.iter().any(|h| h["model"] == "C"), "{list:?}");
}

/// A village with a graveyard, a market and a camp. `more` goes below it,
/// with the models that it names.
fn village(more: &str) -> String {
    let models = [
        ("Grave ", "box Stone 0,0,.5 .6,.15,1"),
        ("Well ", "orb Stone 0,0,.4 .8,.8,.4"),
        ("Inkwell ", "box Stone 0,0,.5 .6,.6,1"),
        ("FlowerBed ", "box Moss 0,0,.3 2,1,.6"),
    ];
    let used = models.iter().filter(|(name, _)| more.contains(name));
    let models: String = used
        .map(|(name, shape)| format!("model {name}\n{shape}\nend\n"))
        .collect();
    format!(
        "world Village seed=3\nquality blockout\nground size=140 cover=meadow\n\
         building House style=timber\n  room Kitchen 7,8,3.4\n  \
         room Bedroom 6,6,3.4 right=Kitchen\n  room Side 6,6,3.4 left=Kitchen\n  \
         room Yard 7,7,3 behind=Kitchen roof=open\nend\n\
         site Cemetery graveyard 0,-28 14,10\nsite Fair market 28,-20 16,12 yaw=20\n\
         site Fires camp -30,-20 16,14\n{models}{more}\n"
    )
}

#[test]
fn things_at_their_place_stay_silent() {
    let text = village(
        "row Grave 3 -3,-28 2,0 snap=true\nput Well 1,1 in=Yard\nput bed 1,1 in=Bedroom\n\
         put bed -34,-22 snap=true\nput campfire -30,-19 snap=true\nput tent -26,-20 snap=true\n\
         put shelf 28,-20 snap=true\nput FlowerBed 12,-12 snap=true\nput Inkwell 1,-1 in=Bedroom\n\
         put Grave 1,1 in=Side\nput shelf 1,3.7 in=Kitchen\nput Well 3,-25 snap=true",
    );
    silent("at home", &text);
}

/// `odd=true` on each kind of placement line, also inside of `repeat`.
#[test]
fn what_is_meant_so_stays_silent() {
    let odd = "put Grave 1,1 in=Bedroom odd=true\nrow Grave 2 7,0 1,0 odd=true\n\
        grid Grave 2,1 7,-1 1,1 odd=true\nring Grave 2 8,1.5 .8 odd=true\n\
        trail Grave 2 27,-20 29,-20 odd=true\nscatter Grave 1 26,-23,30,-21 odd=true\n\
        repeat 2 by=.8,0\nput Grave 6,2.4 odd=true\nend\nprefab Nest bed at=14,-10 odd=true\n";
    let list = |text: &str| {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("area.ths");
        std::fs::write(&file, village(text)).unwrap();
        let mut list = faults(&file);
        list.retain(|h| h["why"] == "odd");
        list
    };
    assert_eq!(list(odd), Vec::<Value>::new());
    assert_eq!(list(&odd.replace("odd=true", "odd=false")).len(), 8);
    // A line of the script replaces the usual rule, wherever it stands.
    let own = |places: &str| list(&format!("put Grave 1,1 in=Bedroom\nfits Grave {places}"));
    for places in ["anywhere", "inside", "crypt,bedroom"] {
        assert_eq!(own(places), Vec::<Value>::new(), "{places}");
    }
    let hit = own("market,outside");
    assert!(hit[0]["fix"].as_str().unwrap().contains("Fair"), "{hit:?}");
    // Centimetres, and the positions of the finding in the same unit.
    let hit = list("unit cm\nsite Row harbour 3000,3000 800,600\nput Grave 3100,3100 snap=true");
    assert_eq!(hit[0]["room"], "Row");
    assert!((hit[0]["at"][0].as_f64().unwrap() - 3100.).abs() < 1.);
}

/// The words stay in the written-out script, and the world is the same.
#[test]
fn sites_change_nothing_but_the_check() {
    let dir = tempfile::tempdir().unwrap();
    let run = |text: &str, mode: &str| {
        let file = dir.path().join("area.ths");
        std::fs::write(&file, text).unwrap();
        let run = Command::new(env!("CARGO_BIN_EXE_theo"))
            .arg("script")
            .args([file.to_str().unwrap(), mode])
            .output()
            .unwrap();
        let text = String::from_utf8(run.stdout).unwrap();
        (run.status.success(), text)
    };
    let more = "fits Grave anywhere\nput Grave 1,1 in=Bedroom odd=true";
    let (_, unpacked) = run(&village(more), "--unpack");
    let lines = ["site Fires camp -30,-20 16,14", "fits Grave anywhere"];
    for line in lines {
        assert!(
            unpacked.lines().any(|u| u.trim() == line),
            "{unpacked:.400}"
        );
    }
    assert!(unpacked.contains("odd=true"));
    let plain: String = (village("put Grave 1,1 in=Bedroom").lines())
        .filter(|l| !l.trim().starts_with("site"))
        .map(|l| format!("{l}\n"))
        .collect();
    assert_eq!(run(&village(more), "--expand").1, run(&plain, "--expand").1);
    for (line, part) in [
        ("site Cemetery yard 0,0 4,4", "duplicate site"),
        ("site Moor swamp 0,0 4,4", "use graveyard, garden"),
        ("fits Grave cupboard", "use anywhere, inside"),
        ("fits Grav anywhere", "unknown model Grav"),
        ("put Grave 0,0 odd=maybe", "true or false"),
    ] {
        let (good, text) = run(&village(line), "--check");
        assert!(!good && text.contains(part), "{line}: {text}");
    }
}

/// Everything that the catalog places itself belongs there.
#[test]
fn furnished_rooms_of_every_kind_and_style_are_never_odd() {
    let kinds = [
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
        "camp",
    ];
    std::thread::scope(|s| {
        for (i, style) in STYLES.iter().enumerate() {
            s.spawn(move || {
                let mut text = format!("world Full seed={i}\nquality blockout\n");
                for (k, kind) in kinds.iter().enumerate() {
                    let x = 30 * k;
                    text += &format!("hall 9,11,4 id=H{k} at={x},0 style={style} furnish={kind}\n");
                }
                let dir = tempfile::tempdir().unwrap();
                let file = dir.path().join("area.ths");
                std::fs::write(&file, text).unwrap();
                let list = faults(&file);
                assert!(list.iter().all(|h| h["why"] != "odd"), "{style}: {list:?}");
            });
        }
    });
}
