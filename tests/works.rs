//! Factories and stations: outsides, doorways and lighter furniture.
use serde_json::Value;
use std::{
    io::Write,
    process::{Command, Stdio},
};

const STYLES: [&str; 2] = ["industrial", "station"];

fn raw(args: &[&str], text: &str) -> String {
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
    assert!(out.status.success(), "{text}\n{result}");
    result
}
fn check(text: &str) -> Value {
    let args = ["script", "-", "--check", "--draft", "-s"];
    serde_json::from_str(&raw(&args, text)).unwrap()
}
fn house(style: &str, quality: &str, options: &str) -> String {
    format!(
        "world T seed=4\nquality {quality}\nbuilding B style={style} glass=true {options}\n\
         room Mid 9,11,4 roof=flat\nroom East 6,7,5 right=Mid\nroom West 5,5,4.5 left=Mid gap=3\n\
         room Up 8,8,4 above=Mid\nroom Low 9,9,4 under=Mid roof=flat\nend\n"
    )
}
/// Lines of all models whose name starts like this.
fn models<'a>(text: &'a str, name: &str) -> Vec<Vec<&'a str>> {
    let mut all: Vec<Vec<&str>> = vec![];
    let mut on = false;
    for l in text.lines() {
        if let Some(rest) = l.strip_prefix("model ") {
            on = rest.starts_with(name);
            if on {
                all.push(vec![]);
            }
        } else if l == "end" {
            on = false;
        } else if on {
            all.last_mut().unwrap().push(l);
        }
    }
    all
}

#[test]
fn every_roof_and_arch_builds_a_whole_house() {
    std::thread::scope(|s| {
        for style in STYLES {
            s.spawn(move || {
                for roof in ["beams", "vault", "flat", "open", "pitched"] {
                    for (arch, quality) in [
                        ("round", "blockout"),
                        ("pointed", "standard"),
                        ("flat", "blockout"),
                    ] {
                        let options = format!("arch={arch} roof={roof}");
                        let v = check(&house(style, quality, &options));
                        assert!(v["models"].as_u64().unwrap() > 20, "{style} {v}");
                    }
                }
                check(&house(style, "hero", ""));
            });
        }
    });
}

#[test]
fn outsides_have_walls_corners_edges_and_roofs() {
    for (style, name) in STYLES.into_iter().zip(["BIndustrial", "BStation"]) {
        let text = raw(
            &["script", "-", "--unpack"],
            &house(style, "standard", "roof=flat"),
        );
        for part in ["FacadeTrim", "CornerTrim", "EavesTrim", "RoofOutTrim"] {
            let found = models(&text, &format!("{name}{part}"));
            assert!(found.iter().any(|m| m.len() > 1), "{name}{part}");
        }
    }
    // A station also hangs in space.
    let text = raw(
        &["script", "-", "--unpack"],
        &house("station", "standard", ""),
    );
    assert!(!models(&text, "BStationBelowTrim").is_empty());
}

#[test]
fn a_doorway_keeps_the_end_wall_of_a_station() {
    let text = raw(
        &["script", "-", "--unpack"],
        "world T seed=4\nquality standard\nbuilding B style=station\n\
         room A 8,10,4\nroom C 8,8,4 behind=A\nend\n",
    );
    let ends = models(&text, "BStationFrame");
    let full =
        |m: &&Vec<&str>| ["Screen", "Light"].map(|p| m.iter().any(|l| l.contains(p))) == [true; 2];
    // Both sides of the doorway look alike and share one model.
    assert_eq!(ends.iter().filter(full).count(), 1, "{ends:#?}");
}

#[test]
fn shelves_and_chests_stay_light_at_standard_quality() {
    for style in STYLES {
        for (kind, most) in [("shelf", 3300), ("chest", 1600)] {
            let count = |quality: &str| {
                let v = check(&format!(
                    "world T seed=1\nquality {quality}\nprefab X {kind} style={style} at=0,0,0\n"
                ));
                v["stored_triangles"].as_u64().unwrap()
            };
            let n = count("standard");
            assert!((800..most).contains(&n), "{style} {kind} {n}");
            assert!(count("hero") > n);
        }
    }
}

/// Beside a higher room a roof goes on up to its wall instead of sloping down
/// to it, and the blind windows there begin above that roof.
#[test]
fn roofs_lean_on_a_higher_room() {
    for (style, name) in STYLES.into_iter().zip(["BIndustrial", "BStation"]) {
        for roof in ["pitched", "vault"] {
            let text = format!(
                "world R seed=4\nquality standard\nbuilding B style={style}\n\
                 room Low 7,12,5 roof={roof}\nroom Tall 8,9,11 right=Low roof=beams\nend\n"
            );
            let text = raw(&["script", "-", "--unpack"], &text);
            let roofs = models(&text, &format!("{name}RoofOutTrim"));
            let points = roofs.iter().flatten().flat_map(|l| {
                let words = l.split_ascii_whitespace().filter(|w| !w.contains('='));
                words.skip(2).flat_map(|w| w.split('|'))
            });
            let points = points.filter_map(|p| {
                let v: Vec<f64> = p.split(',').filter_map(|v| v.parse().ok()).collect();
                <[f64; 3]>::try_from(v).ok()
            });
            // The room is 7 m wide, its walls end at about 5 m.
            let high = points.filter(|p| p[0] > 3.4 && (5.5..8.).contains(&p[2]));
            assert!(high.count() > 0, "{style} {roof}");
            if style == "station" {
                continue;
            }
            let walls = models(&text, "BIndustrialFacadeTrim");
            let panes = walls.iter().flatten().filter(|l| l.contains("Pane"));
            let mut n = 0;
            for l in panes {
                let w: Vec<_> = l.split_ascii_whitespace().collect();
                let z = |s: &str| s.rsplit(',').next().unwrap().parse::<f64>().unwrap();
                let low = z(w[2]) - 0.5 * z(w[3]);
                let ridge = if roof == "vault" { 5.7 } else { 6.6 };
                assert!(low < 3. || low > ridge, "{roof}: a window from {low} m");
                n += usize::from(low > 3.);
            }
            assert!(n > 0, "no window above the {roof} roof");
        }
    }
}
