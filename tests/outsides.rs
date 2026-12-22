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
