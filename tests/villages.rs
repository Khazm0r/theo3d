//! `village` and `town`: every house has its place, the check finds nothing,
//! and the lines that `--unpack` prints build the same scene.
use serde_json::Value;
use std::{
    io::Write,
    process::{Command, Stdio},
};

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
fn unpack(text: &str) -> String {
    raw(&["script", "-", "--unpack"], text, true).replace("\r\n", "\n")
}
fn count(text: &str, start: &str) -> usize {
    text.lines().filter(|l| l.starts_with(start)).count()
}

/// Each place in blockout quality, so that the test stays quick.
#[test]
fn places_pass_the_check() {
    let hills = "landscape 420,420 relief=10 ground=meadow edge=hills cover=fir";
    let shore =
        "landscape 420,420 relief=6 ground=meadow edge=open cover=none\nlake 90,60 at=30,40";
    let cases = [
        ("", "village A houses=5 seed=2", 5),
        (hills, "village A houses=16 seed=3", 16),
        (shore, "village A houses=12 seed=4 style=nordic", 12),
        (hills, "town A houses=20 seed=5", 20),
    ];
    std::thread::scope(|s| {
        for (ground, line, houses) in cases {
            s.spawn(move || {
                let text = format!("world W seed=1\nquality blockout\n{ground}\n{line}");
                let v: Value =
                    serde_json::from_str(&raw(&["script", "-", "--check"], &text, true)).unwrap();
                assert!(v.get("hints").is_none(), "{line}: {}", v["hints"]);
                assert_eq!(count(&unpack(&text), "building "), houses, "{line}");
            });
        }
    });
}

#[test]
fn unpacked_lines_build_the_same_place() {
    let text = "world W seed=1\nquality blockout\nvillage Aubach houses=6 seed=2";
    let lines = unpack(text);
    assert_eq!(lines, unpack(text));
    assert_eq!(count(&lines, "village"), 0);
    // Written out once more nothing is left to replace but the catalog.
    let world = |t: &str| raw(&["script", "-", "--expand"], t, true);
    assert_eq!(world(text), world(&lines));
}

#[test]
fn a_place_follows_the_script() {
    let road = "world W seed=1\nquality blockout\nground size=60 grid=6,6 relief=1 cover=meadow\npath -170,-40 0,-20 170,-50 width=5 kind=gravel\n";
    let text = unpack(&format!("{road}village A houses=6 seed=2 furnish=false"));
    // The road is the main street, and nobody sits in empty rooms.
    assert!(!text.contains("width=5 kind=gravel\npath"), "{text}");
    assert!(!text.contains("furnish="));
    let small = "world W seed=1\nlandscape 90,90 ground=meadow\nvillage A houses=60";
    let e = raw(&["script", "-", "--check"], small, false);
    assert!(
        e.contains("houses find a place") && e.contains("\"line\":3"),
        "{e}"
    );
    let e = raw(
        &["script", "-", "--check"],
        "world W\nvillage A style=paper",
        false,
    );
    assert!(
        e.contains("unknown style") && e.contains("\"line\":2"),
        "{e}"
    );
}

/// The check walks along every path, so a gate in the wrong place would be
/// found there as well. Here the roads and gates are counted on their own.
#[test]
fn every_road_leads_through_a_gate() {
    let numbers = |s: &str| -> Vec<f64> { s.split(',').map(|v| v.parse().unwrap()).collect() };
    let points = |l: &str| -> Vec<Vec<f64>> {
        let words = l.split(' ').skip(1).filter(|w| !w.contains('='));
        words.map(numbers).collect()
    };
    for seed in 1..=6 {
        let text = unpack(&format!(
            "world W seed=1\nquality blockout\nlandscape 460,460 relief=8 ground=meadow edge=hills cover=none\ntown A houses=30 seed={seed} furnish=false"
        ));
        let wall = text.lines().find(|l| l.contains("kind=town")).unwrap();
        let ring = points(wall);
        let gates = wall.split(" gate=").nth(1).unwrap();
        let gates: Vec<_> = gates
            .split(' ')
            .next()
            .unwrap()
            .split('|')
            .map(numbers)
            .collect();
        let inside = |p: [f64; 2]| {
            let next = ring.iter().cycle().skip(1);
            let over = ring.iter().zip(next).filter(|(a, b)| {
                (a[1] > p[1]) != (b[1] > p[1])
                    && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0])
            });
            over.count() % 2 == 1
        };
        let mut used = vec![0; gates.len()];
        for road in text
            .lines()
            .filter(|l| l.starts_with("path ") && !l.contains(" to="))
        {
            for s in points(road).windows(2) {
                let at = |i: i32| {
                    let t = f64::from(i) / 400.;
                    [0, 1].map(|k| s[0][k] + t * (s[1][k] - s[0][k]))
                };
                for i in (0..400).filter(|i| inside(at(*i)) != inside(at(i + 1))) {
                    let p = at(i);
                    let near = |g: &Vec<f64>| (g[0] - p[0]).hypot(g[1] - p[1]) < 1.2;
                    let gate = gates.iter().position(near);
                    used[gate.unwrap_or_else(|| panic!("seed {seed}: no gate at {p:?}"))] += 1;
                }
            }
        }
        assert!(
            !used.is_empty() && used.iter().all(|n| *n > 0),
            "seed {seed}: {used:?}"
        );
    }
}

/// Trunks and roots stay off every fence, in the yards and beside them.
#[test]
fn trees_stay_off_the_fences() {
    let numbers = |s: &str| -> [f64; 2] {
        let mut all = s.split(',').map(|v| v.parse().unwrap());
        [all.next().unwrap(), all.next().unwrap()]
    };
    let kinds = ["birch", "linden", "beech", "oak_tree", "willow"];
    let (mut trees, mut fences) = (0, 0);
    for seed in 1..=6 {
        let town = if seed % 4 == 0 { "town" } else { "village" };
        let houses = 6 + seed * 3;
        let text = unpack(&format!(
            "world W seed=1\nquality blockout\nlandscape 500,500 relief=8 ground=meadow edge=hills cover=none\n{town} A houses={houses} seed={seed} furnish=false"
        ));
        let mut sides = vec![];
        for l in text.lines().filter(|l| l.starts_with("barrier ")) {
            let words = l.split(' ').skip(1).filter(|w| !w.contains('='));
            let mut line: Vec<_> = words.map(numbers).collect();
            if l.contains("close=true") {
                line.push(line[0]);
            }
            sides.extend(line.windows(2).map(|w| [w[0], w[1]]));
        }
        fences += sides.len();
        for l in text.lines().filter_map(|l| l.strip_prefix("put ")) {
            let words: Vec<_> = l.split(' ').collect();
            if !kinds.contains(&words[0]) {
                continue;
            }
            trees += 1;
            let p = numbers(words[1]);
            let scale = words.iter().find_map(|w| w.strip_prefix("scale="));
            let scale: f64 = scale.map_or(1., |s| s.parse().unwrap());
            for [a, b] in &sides {
                let d = [b[0] - a[0], b[1] - a[1]];
                let k = (p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1];
                let k = (k / (d[0] * d[0] + d[1] * d[1])).clamp(0., 1.);
                let off = (a[0] + k * d[0] - p[0]).hypot(a[1] + k * d[1] - p[1]);
                assert!(
                    off > 1.1 * scale,
                    "seed {seed}: {l} is {off:.2} m off a fence"
                );
            }
        }
    }
    assert!(trees > 40 && fences > 100, "{trees} {fences}");
}
