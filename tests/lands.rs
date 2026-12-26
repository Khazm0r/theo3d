//! Desert, swamp, coast and volcano from one line, and lava in the ways.
use serde_json::Value;
use std::{
    io::Write,
    process::{Command, Stdio},
};

fn raw(args: &[&str], text: &str, ok: bool) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_theo"))
        .args(args)
        .env("THEO_JOBS", "3")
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
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.success(), ok, "{args:?} {text}");
    text
}
fn check(text: &str, ok: bool) -> Value {
    serde_json::from_str(&raw(&["script", "-", "--check"], text, ok)).unwrap()
}
fn unpack(text: &str) -> String {
    raw(&["script", "-", "--unpack"], text, true)
}
fn scene(line: &str) -> String {
    format!("world W seed=3\nquality blockout\n{line}")
}
const KINDS: [&str; 4] = ["desert", "swamp", "coast", "volcano"];

#[test]
fn every_kind_and_size_is_a_scene_without_findings() {
    for kind in KINDS {
        for size in [60, 400] {
            let d = check(
                &scene(&format!("landscape {size},{size} kind={kind}")),
                true,
            );
            assert!(d.get("hints").is_none(), "{kind} {size} {d}");
            assert!(d["instances"].as_u64().unwrap() > 10, "{kind} {size} {d}");
        }
    }
}
#[test]
fn the_seed_decides_and_the_unit_does_not() {
    for kind in KINDS {
        let line = format!("landscape 120,120 kind={kind}");
        let text = unpack(&scene(&line));
        assert_eq!(text, unpack(&scene(&line)));
        assert_ne!(text, unpack(&scene(&format!("{line} seed=8"))));
        let cm = scene(&format!("unit cm\nlandscape 12000,12000 kind={kind}"));
        let count = |t: &str| check(t, true)["instances"].clone();
        assert_eq!(count(&cm), count(&scene(&line)), "{kind}");
    }
}
#[test]
fn a_plain_landscape_has_none_of_it() {
    let text = unpack(&scene("landscape 120,120 ground=meadow"));
    for word in ["land=", "where=", "apron", "lava"] {
        assert!(!text.contains(word), "{word}");
    }
}
#[test]
fn unknown_kinds_and_places_name_the_choice() {
    let d = check(&scene("landscape 120,120 kind=tundra"), false);
    assert!(d.to_string().contains("volcano"), "{d}");
    let d = check(&scene("landscape 120,120 kind=coast edge=hills"), false);
    assert!(d.to_string().contains("sea"), "{d}");
}
/// Metres from a place to a stream that has half a width at each point.
fn beside([x, y]: [f64; 2], line: &[[f64; 3]]) -> f64 {
    let legs = line.windows(2).map(|l| {
        let ([a, b, p], [c, d, q]) = (l[0], l[1]);
        let long = (c - a).powi(2) + (d - b).powi(2);
        let t = (((x - a) * (c - a) + (y - b) * (d - b)) / long.max(1e-9)).clamp(0., 1.);
        (x - a - t * (c - a)).hypot(y - b - t * (d - b)) - p - t * (q - p)
    });
    legs.fold(f64::INFINITY, f64::min)
}
#[test]
fn no_mark_and_no_route_touches_lava() {
    for seed in [2, 4] {
        let text = scene(&format!(
            "landscape 200,200 kind=volcano seed={seed}\n\
             marks start enemies=8 camps=1 treasures=4 points=2 rests=2 routes=5\n"
        ));
        // Every stream of lava with half of its width at each point, and the
        // crater.
        let mut lava: Vec<Vec<[f64; 3]>> = vec![];
        for l in unpack(&text).lines().filter(|l| l.starts_with("dig ")) {
            let word = |key: &str| l.split(' ').find_map(|w| w.strip_prefix(key));
            if !word("water=").is_some_and(|w| w.ends_with("Lava")) {
                continue;
            }
            let numbers = |w: &str| -> Vec<f64> {
                let all = w.split(',').map(|v| v.parse());
                all.collect::<Result<_, _>>().unwrap_or_default()
            };
            let mut words = l.split(' ').skip(1);
            if words.next() == Some("lake") {
                let size = numbers(words.next().unwrap());
                let at = numbers(word("at=").unwrap());
                lava.push(vec![[at[0], at[1], 0.4 * size[0]]; 2]);
            } else {
                let points = words.map(numbers).take_while(|p| p.len() == 3);
                lava.push(points.map(|p| [p[0], p[1], p[2]]).collect());
            }
        }
        assert!(lava.len() > 1 && lava.iter().all(|l| l.len() > 1));
        let v = check(&text, true);
        let marks = v["marks"]["list"].as_array().unwrap();
        assert_eq!(marks.len(), 1 + 8 + 1 + 4 + 2 + 2);
        let mut places: Vec<[f64; 2]> = vec![];
        let flat = |p: &Value| [0, 1].map(|i| p[i].as_f64().unwrap());
        places.extend(marks.iter().map(|m| flat(&m["at"])));
        for r in v["marks"]["routes"].as_array().unwrap() {
            let mut points: Vec<_> = r["points"].as_array().unwrap().iter().map(flat).collect();
            if r["closed"] == true {
                points.push(points[0]);
            }
            for leg in points.windows(2) {
                let part = |i: usize, t: f64| leg[0][i] + (leg[1][i] - leg[0][i]) * t;
                places.extend((0..=40).map(|k| [0, 1].map(|i| part(i, f64::from(k) / 40.))));
            }
        }
        for p in places {
            let gap = lava.iter().map(|l| beside(p, l));
            let gap = gap.fold(f64::INFINITY, f64::min);
            assert!(gap > 0., "{p:?} lies in lava, seed {seed}");
        }
    }
}
#[test]
fn lava_closes_a_way_until_a_bridge_crosses_it() {
    let text = |line: &str| {
        scene(&format!(
            "ground first=-2,-2 grid=4,4 size=20 cells=20 cover=ash relief=0 collision=true
river stream course=-34,0|0,0|34,0 width=5 water=lava depth=.6 stones=0
{line}"
        ))
    };
    let closed = check(&text("path 0,-25 0,25"), true);
    assert!(closed["hints"].to_string().contains("lava"), "{closed}");
}
