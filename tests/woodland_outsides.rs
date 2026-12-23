//! Buildings in timber, nordic and elven: outsides, ways in and free ways.
use std::{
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
/// Every line inside a model, with the name of the model.
fn parts(text: &str) -> Vec<(&str, &str)> {
    let mut name = None;
    let mut all = vec![];
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("model ") {
            name = rest.split(' ').next();
        } else if line == "end" {
            name = None;
        } else if let Some(n) = name {
            all.push((n, line.trim()));
        }
    }
    all
}
fn uses(text: &str, part: &str, mat: &str) -> bool {
    parts(text)
        .iter()
        .any(|(n, l)| n.contains(part) && l.split(' ').nth(1) == Some(mat))
}
const STYLES: [&str; 3] = ["timber", "nordic", "elven"];
const ROOMS: &str = "room Hall 9,12,6\nroom Side 6,8,3.6 right=Hall\nroom Tower 6,6,9 left=Hall";

#[test]
fn each_style_has_its_own_facade_roof_and_corners() {
    for (style, facade, roof) in [
        ("timber", "ThTimberPlaster", "ThTimberShingle"),
        ("nordic", "ThNordicWall", "ThNordicShingle"),
        ("elven", "ThElvenFront", "ThElvenTile"),
    ] {
        let src = format!("world A\nbuilding B style={style}\n{ROOMS}\nend\n");
        let text = unpack(&src);
        assert!(uses(&text, "Facade", facade), "{style} facade");
        assert!(uses(&text, "Out", roof), "{style} roof");
        assert!(parts(&text).iter().any(|(n, _)| n.contains("Corner")));
        assert_eq!(text, unpack(&src), "{style} differs from run to run");
    }
}

#[test]
fn single_halls_get_no_outside() {
    for style in STYLES {
        let text = unpack(&format!("world A\nhall 9,12,6 style={style}"));
        for (name, _) in parts(&text) {
            assert!(
                !name.contains("Facade") && !name.contains("Out"),
                "{style} {name}"
            );
        }
    }
}

#[test]
fn every_roof_and_quality_builds() {
    let rooms = "room A 8,10,4 roof=pitched\nroom B 7,8,4 right=A roof=flat\n\
                 room C 7,8,5 right=B roof=vault\nroom D 7,8,4 left=A roof=open\n\
                 room E 6,6,3 behind=A gap=4 along=x\nroom F 6,6,3 above=B";
    std::thread::scope(|s| {
        for style in STYLES {
            for quality in ["blockout", "standard", "hero"] {
                s.spawn(move || {
                    unpack(&format!(
                        "world A seed=36\nquality {quality}\nbuilding B style={style} yaw=90\n{rooms}\nend\n"
                    ))
                });
            }
        }
    });
}

#[test]
fn elven_doors_have_two_lamps() {
    let text = unpack("world A\nbuilding B style=elven\nroom Hall 8,12,5\nend\n");
    let lamps = parts(&text)
        .iter()
        .filter(|(n, l)| n.contains("Facade") && l.starts_with("lathe ThElvenLight"))
        .count();
    assert_eq!(lamps, 2);
}

/// Stairs once stood so close to a bench that nobody reached the next room.
#[test]
fn nordic_benches_stay_away_from_stairs() {
    let rooms = "room Mid 10,12,4\nroom East 7,7,4 right=Mid\nroom West 8,8,4 left=Mid";
    // Benches on the left wall of the hall, up to 1.3 m behind the stairs.
    let benches = |more: &str| {
        let text = unpack(&format!(
            "world B seed=4\nbuilding B style=nordic\n{rooms}{more}\nend\n"
        ));
        let deep = |name: &str| {
            parts(&text)
                .iter()
                .any(|(n, l)| *n == name && l.starts_with("box ThNordicPlank"))
        };
        text.lines()
            .filter_map(|l| l.strip_prefix("put "))
            .filter(|l| {
                let mut words = l.split(' ');
                let name = words.next().unwrap();
                let at: Vec<f64> = words
                    .next()
                    .unwrap()
                    .split(',')
                    .map(|v| v.parse().unwrap())
                    .collect();
                at[0] == -5. && at[1] < 3.5 && name.contains("Bay") && deep(name)
            })
            .count()
    };
    assert!(benches("") > 0);
    assert_eq!(benches("\nroom Up 8,8,4 above=Mid"), 0);
}
