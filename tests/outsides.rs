//! Buildings in castle and stone from outside: roofs, facades and corners.
use std::{
    collections::BTreeSet,
    io::Write,
    process::{Command, Stdio},
};

fn unpack(text: &str) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_theo"))
        .args(["script", "-", "--unpack"])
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
    assert!(out.status.success(), "{text}\n{result}");
    result
}
/// Names of all models with the lines inside them.
fn models(text: &str) -> Vec<(&str, Vec<&str>)> {
    let mut all: Vec<(&str, Vec<&str>)> = vec![];
    let mut inside = false;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("model ") {
            all.push((rest.split(' ').next().unwrap(), vec![]));
            inside = true;
        } else if line == "end" {
            inside = false;
        } else if inside {
            all.last_mut().unwrap().1.push(line);
        }
    }
    all
}
fn materials(text: &str, part: &str) -> BTreeSet<String> {
    models(text)
        .iter()
        .filter(|(name, _)| name.contains(part))
        .flat_map(|(_, lines)| lines)
        .filter_map(|l| l.split_whitespace().nth(1))
        .map(str::to_owned)
        .collect()
}
const ROOMS: &str = "room Hall 9,12,6\nroom Side 6,8,3.6 right=Hall\nroom Tower 6,6,11 left=Hall";

#[test]
fn each_style_has_its_own_facade_roof_and_corners() {
    for (style, facade, outside) in [
        (
            "castle",
            ["ThCastleAshlar", "ThCastleDressed"],
            ["ThCastleSlate", "ThCastleDressed"],
        ),
        (
            "stone",
            ["ThHouseStone", "ThHousePale"],
            ["ThHouseTile", "ThHouseBeam"],
        ),
    ] {
        let src = format!("world A\nbuilding B style={style}\n{ROOMS}\nend\n");
        let text = unpack(&src);
        for (part, want) in [("Facade", facade), ("Outside", outside)] {
            let found = materials(&text, part);
            for mat in want {
                assert!(found.contains(mat), "{style} {part} {mat}: {found:?}");
            }
        }
        assert!(models(&text).iter().any(|(n, _)| n.contains("Corner")));
        assert_eq!(text, unpack(&src), "{style} differs from run to run");
    }
}

#[test]
fn single_halls_get_no_outside() {
    for style in ["castle", "stone"] {
        let text = unpack(&format!("world A\nhall 9,12,6 style={style}"));
        let names: Vec<_> = models(&text).into_iter().map(|m| m.0).collect();
        assert!(
            !names
                .iter()
                .any(|n| n.contains("Facade") || n.contains("Outside")),
            "{names:?}"
        );
    }
}

#[test]
fn every_roof_quality_and_neighbour_builds() {
    let odd = [
        // Stones cut by a roof edge once became too thin here.
        "yaw=90\nroom R0 6,10,6 style=castle\nroom R1 11,10,4 behind=R0 shift=2.5\n\
         room R2 5,18,4 front=R0\nroom R3 6,18,6 behind=R1 gap=1.5",
        "yaw=-135\nroom R0 15,18,6\nroom R1 8,18,6 right=R0 shift=1 gap=7 along=x\n\
         room R2 6,5,4 front=R1 shift=-2 glass=true",
    ];
    let roofs = "\nroom A 8,10,4 roof=pitched\nroom B 7,8,4 right=A roof=flat\n\
                 room C 7,8,5 right=B roof=vault\nroom D 7,8,4 left=A roof=open\n\
                 room E 6,6,3 behind=A gap=4 along=x\nroom F 6,6,3 above=B";
    std::thread::scope(|s| {
        for style in ["castle", "stone"] {
            for quality in ["blockout", "standard", "hero"] {
                s.spawn(move || {
                    for rooms in odd.iter().chain([&roofs]) {
                        unpack(&format!(
                            "world A seed=36\nquality {quality}\nbuilding B style={style} {rooms}\nend\n"
                        ));
                    }
                });
            }
        }
    });
}

#[test]
fn barrels_of_castle_and_stone_differ_in_shape_and_material() {
    let barrel = |style: &str| {
        let text = unpack(&format!(
            "world A\nprefab P barrel style={style}\nput P 0,0"
        ));
        let all = materials(&text, "");
        all.into_iter().collect::<Vec<_>>().join(" ")
    };
    let [castle, stone] = ["castle", "stone"].map(barrel);
    assert!(
        stone.contains("Apple") && stone.contains("Withy"),
        "{stone}"
    );
    assert!(
        castle.contains("Metal") && !castle.contains("Apple"),
        "{castle}"
    );
}

/// Earth lies behind the walls of a cellar, so no style may open a window.
#[test]
fn cellars_in_the_ground_have_no_windows() {
    let house = |style: &str, ground: &str, windows: &str| {
        unpack(&format!(
            "world Deep seed=5\nquality blockout\n{ground}building H style={style}\nroom Hall 9,12,4\n\
             room Cellar 7,8,3 under=Hall windows={windows}\nend\n"
        ))
    };
    let ground = "ground size=80 cover=meadow\n";
    for style in [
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
    ] {
        let [tall, none] = ["tall", "none"].map(|w| house(style, ground, w));
        assert_eq!(tall, none, "{style}");
    }
    // A station in space keeps the view from its lower deck.
    assert_ne!(house("station", "", "tall"), house("station", "", "none"));
}

/// Pieces that once crossed themselves: ribbons and stones of narrow nordic
/// walls, the collar and the doors of a small airlock, the last row of tiles,
/// the porch of a low castle and leaves on a small hollow roof.
#[test]
fn narrow_walls_and_flat_corners_stay_sound() {
    for text in [
        "building H style=nordic\nroom Hall 10,14,6\nroom Kitchen 7,8,4 right=Hall\nroom Store 6,6,4 behind=Hall\nend",
        "building H style=nordic\nroom A 9.5,10.7,3.4 roof=pitched windows=none\nroom B 10.3,12.4,4.3 right=A gap=3.4 roof=open\nroom C 10.3,7.9,4.7 behind=B shift=-1.1 door=1.2\nroom D 4.7,7.7,4.7 left=A\nend",
        "quality blockout\nbuilding H style=station roof=vault windows=tall arch=round\nroom A 7.2,4.3,3.9 along=x\nroom B 18.0,9.1,6.7 right=A shift=0.3\nend",
        "quality blockout\nbuilding H style=nordic yaw=90\nroom A 9.7,8.4,3.9\nroom B 21.3,12.3,8.3 right=A gap=3.9 style=stone\nend",
        "building H style=castle\nroom A 18.2,20.2,9.4 style=station\nroom B 5.6,10.2,3.1 right=A gap=2.1 shift=0.4\nroom C 9.4,11.9,4.7 front=A shift=2.6\nroom D 5.1,3.8,4.9 behind=A style=industrial\nend",
        "building H style=castle\nroom A 4.7,12.6,2.6 roof=flat\nroom B 9.6,6.0,3.3 above=A style=underworld\nend",
        "quality hero\nbuilding H style=temple glass=true\nroom A 9.8,16.6,5.5 style=underworld columns=0\nroom B 10.1,4.6,4.4 left=A shift=0.5 style=stone\nend",
        "quality blockout\nstyle Own from=industrial wall=1.18\nbuilding H style=Own\nroom A 3.3,3.8,4.1 along=x\nroom B 7.4,8.2,3.4 behind=A shift=1.2\nend",
        "quality hero\nbuilding H style=station yaw=180 windows=high\nroom A 3.8,5.2,3.3 style=elven along=x\nroom B 4.4,10.5,5.9 behind=A shift=2.7 windows=none columns=2\nend",
    ] {
        let text = format!("world Sound seed=4\n{text}\n");
        assert!(unpack(&text).contains("model H"));
    }
}

/// The stairs of a small cellar stand in its middle, where the lamp would be.
#[test]
fn a_lamp_keeps_away_from_stairs() {
    let text = unpack(
        "world Deep seed=5\nquality blockout\nbuilding H style=temple\nroom Hall 9,12,4\n\
         room Cellar 7,8,3 under=Hall\nend\n",
    );
    let lamps: Vec<_> = text
        .lines()
        .filter(|l| l.starts_with("light {\"at\""))
        .collect();
    let below: Vec<_> = lamps.iter().filter(|l| l.contains(",-1.74]")).collect();
    assert_eq!(below.len(), 1, "{lamps:?}");
    assert!(!below[0].contains("[0,0,-1.74]"), "{below:?}");
}
