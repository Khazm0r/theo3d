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

fn numbers(s: &str) -> [f64; 2] {
    let mut all = s.split(',').map(|v| v.parse().unwrap());
    [all.next().unwrap(), all.next().unwrap()]
}
/// All straight pieces of the fences and walls.
fn fences(text: &str) -> Vec<[[f64; 2]; 2]> {
    let mut sides = vec![];
    for l in text.lines().filter(|l| l.starts_with("barrier ")) {
        let words = l.split(' ').skip(1).filter(|w| !w.contains('='));
        let mut line: Vec<_> = words.map(numbers).collect();
        if l.contains("close=true") {
            line.push(line[0]);
        }
        sides.extend(line.windows(2).map(|w| [w[0], w[1]]));
    }
    sides
}
fn far(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
fn off(p: [f64; 2], [a, b]: [[f64; 2]; 2]) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let k = (p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1];
    let k = (k / (d[0] * d[0] + d[1] * d[1])).clamp(0., 1.);
    (a[0] + k * d[0] - p[0]).hypot(a[1] + k * d[1] - p[1])
}

/// Trunks and roots stay off every fence, in the yards and beside them.
#[test]
fn trees_stay_off_the_fences() {
    let kinds = ["birch", "linden", "beech", "oak_tree", "willow"];
    let (mut trees, mut fences) = (0, 0);
    for seed in 1..=6 {
        let town = if seed % 4 == 0 { "town" } else { "village" };
        let houses = 6 + seed * 3;
        let text = unpack(&format!(
            "world W seed=1\nquality blockout\nlandscape 500,500 relief=8 ground=meadow edge=hills cover=none\n{town} A houses={houses} seed={seed} furnish=false"
        ));
        let sides = self::fences(&text);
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
            for side in &sides {
                let off = off(p, *side);
                assert!(
                    off > 1.1 * scale,
                    "seed {seed}: {l} is {off:.2} m off a fence"
                );
            }
        }
    }
    assert!(trees > 40 && fences > 100, "{trees} {fences}");
}

/// What stands before a house does not reach into a neighbour's fence.
#[test]
fn things_of_a_house_stay_off_the_fences_of_others() {
    // Half the length and half the depth of what a village sets.
    let kinds = [
        ("woodpile", [1., 0.3]),
        ("bench", [0.75, 0.2]),
        ("barrel", [0.3, 0.3]),
        ("crate", [0.35, 0.35]),
        ("sack", [0.25, 0.25]),
        ("lantern_post", [0.1, 0.1]),
        ("cart", [0.7, 1.5]),
        ("trough", [0.8, 0.3]),
        ("well", [1., 1.]),
    ];
    let (mut things, mut faults) = (0, vec![]);
    // Places where such a fence is close.
    for (seed, houses, kind) in [
        (22, 30, "village"),
        (28, 20, "village"),
        (48, 30, "village"),
        (54, 20, "village"),
        (80, 40, "town"),
    ] {
        let text = unpack(&format!(
            "world W seed={seed}\nquality blockout\nlandscape 500,500 relief=8 ground=meadow cover=none\n{kind} A houses={houses} seed={seed} furnish=false"
        ));
        let sides = fences(&text);
        for l in text.lines().filter_map(|l| l.strip_prefix("put ")) {
            let words: Vec<_> = l.split(' ').collect();
            let Some((_, [x, y])) = kinds.iter().find(|k| k.0 == words[0]) else {
                continue;
            };
            things += 1;
            let p = numbers(words[1]);
            let yaw = words.iter().find_map(|w| w.strip_prefix("yaw="));
            let (s, c) = yaw.unwrap().parse::<f64>().unwrap().to_radians().sin_cos();
            // Points on a net over the whole thing.
            let hit = (0..81).any(|i| {
                let [u, v] = [i % 9, i / 9].map(|k| f64::from(k) / 4. - 1.);
                let (u, v) = (u * x, v * y);
                let at = [p[0] + u * c - v * s, p[1] + u * s + v * c];
                sides.iter().any(|side| off(at, *side) < 0.1)
            });
            if hit {
                faults.push(format!("seed {seed}: {l}"));
            }
        }
    }
    assert!(things > 300, "{things}");
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A person gets from the gate of a yard to all of it, past what stands there.
#[test]
fn nothing_cuts_a_yard_in_two() {
    let kinds = [
        ("haystack", [1.2, 1.2]),
        ("cart", [0.7, 1.5]),
        ("trough", [0.8, 0.3]),
        ("woodpile", [1., 0.3]),
        ("barrel", [0.3, 0.3]),
        ("sack", [0.25, 0.25]),
        ("crate", [0.35, 0.35]),
        ("privy", [0.6, 0.7]),
        ("beehive", [0.25, 0.25]),
        ("bench", [0.75, 0.2]),
        ("birch", [0.2, 0.2]),
    ];
    // Distance of `p` from a box in its own frame.
    let apart = |p: [f64; 2], mid: [f64; 2], yaw: f64, half: [f64; 2]| {
        let (s, c) = yaw.sin_cos();
        let d = [p[0] - mid[0], p[1] - mid[1]];
        let u = ((d[0] * c + d[1] * s).abs() - half[0]).max(0.);
        u.hypot(((d[1] * c - d[0] * s).abs() - half[1]).max(0.))
    };
    let mut yards = 0;
    for (seed, houses, land) in [
        (30, 30, "relief=8 ground=meadow cover=none"),
        (58, 40, "relief=14 ground=meadow edge=hills cover=none"),
        (4, 40, "relief=8 ground=meadow cover=none"),
        (104, 30, "kind=coast height=8"),
        (115, 30, "relief=8 ground=meadow cover=none"),
    ] {
        let kind = if seed == 104 { "town" } else { "village" };
        let text = unpack(&format!(
            "world W seed={seed}\nquality blockout\nlandscape 500,500 {land}\n{kind} A houses={houses} seed={seed} furnish=false"
        ));
        let mut things = vec![];
        for l in text.lines().filter_map(|l| l.strip_prefix("put ")) {
            let words: Vec<_> = l.split(' ').collect();
            if let Some((_, half)) = kinds.iter().find(|k| k.0 == words[0]) {
                let yaw = words.iter().find_map(|w| w.strip_prefix("yaw="));
                let yaw = yaw.unwrap().parse::<f64>().unwrap().to_radians();
                things.push((numbers(words[1]), yaw, *half));
            }
        }
        for l in text.lines().filter(|l| l.contains(",1.2 crossing=none")) {
            let words: Vec<_> = l.split(' ').collect();
            let [a, b, c] = [1, 2, 3].map(|i| numbers(words[i]));
            let gate = words.iter().find_map(|w| w.strip_prefix("gate="));
            let gate = numbers(gate.unwrap());
            let (long, wide) = (far(a, b), far(b, c));
            let n = [wide, long].map(|v| (v / 0.2) as usize);
            // From side to side and from the house to the back.
            let at = |k: usize| {
                let [x, y] = [
                    (k % n[0]) as f64 / n[0] as f64,
                    (k / n[0]) as f64 / n[1] as f64,
                ];
                [0, 1].map(|i| a[i] + y * (b[i] - a[i]) + x * (c[i] - b[i]))
            };
            let sides = [[a, b], [b, c], [[0, 1].map(|i| a[i] + c[i] - b[i]), c]];
            let mut free: Vec<_> = (0..n[0] * n[1])
                .map(|k| {
                    let p = at(k);
                    sides.iter().all(|s| off(p, *s) > 0.4)
                        && things
                            .iter()
                            .all(|(m, yaw, half)| apart(p, *m, *yaw, *half) > 0.31)
                })
                .collect();
            let all = free.iter().filter(|f| **f).count();
            let first = (0..free.len()).filter(|k| free[*k]);
            let first = first.min_by(|i, j| far(at(*i), gate).total_cmp(&far(at(*j), gate)));
            let mut next = vec![first.unwrap()];
            let mut near = things
                .iter()
                .map(|(m, yaw, half)| apart(gate, *m, *yaw, *half));
            assert!(near.all(|v| v > 0.95), "seed {seed}, gate closed: {l}");
            let mut reached = 0;
            while let Some(k) = next.pop() {
                if !std::mem::take(&mut free[k]) {
                    continue;
                }
                reached += 1;
                next.extend((k % n[0] > 0).then(|| k - 1));
                next.extend((k % n[0] + 1 < n[0]).then_some(k + 1));
                next.extend(k.checked_sub(n[0]));
                next.extend((k + n[0] < free.len()).then_some(k + n[0]));
            }
            assert!(
                10 * reached >= 8 * all,
                "seed {seed}, {reached} of {all} places: {l}"
            );
            yards += 1;
        }
    }
    assert!(yards > 80, "{yards}");
}
