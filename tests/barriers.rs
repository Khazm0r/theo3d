//! `barrier` lines and `ruin=`: what they build, that the check stays silent
//! and that a ruin is the same one each time.
use serde_json::Value;
use std::{
    io::Write,
    process::{Command, Stdio},
};

const KINDS: [&str; 11] = [
    "fieldstone",
    "ashlar",
    "brick",
    "plaster",
    "town",
    "palisade",
    "planks",
    "wattle",
    "rails",
    "iron",
    "hedge",
];
const GROUND: &str = "world Yard seed=5\nground cover=earth size=60 relief=1\n";

fn raw(text: &str, more: &[&str]) -> (bool, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_theo"))
        .args(["script", "-"])
        .args(more)
        .env("THEO_JOBS", "3")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    input.write_all(text.as_bytes()).unwrap();
    drop(input);
    let out = child.wait_with_output().unwrap();
    (out.status.success(), String::from_utf8(out.stdout).unwrap())
}
fn check(text: &str) -> Value {
    let (ok, out) = raw(text, &["--check"]);
    assert!(ok, "{text}\n{out}");
    serde_json::from_str(&out).unwrap()
}
fn silent(text: &str) -> Value {
    let v = check(text);
    assert!(v.get("hints").is_none(), "{text}\n{v}");
    v
}
fn unpack(text: &str) -> String {
    let (ok, out) = raw(text, &["--unpack"]);
    assert!(ok, "{text}\n{out}");
    out
}

#[test]
fn every_kind_joins_corners_and_follows_a_slope() {
    for kind in KINDS {
        for ruin in ["0", ".6"] {
            silent(&format!(
                "{GROUND}path 0,-25 0,25\nbarrier -14,0 14,0 6,14 -14,12 close=true kind={kind} ruin={ruin}\n"
            ));
        }
    }
}

#[test]
fn a_long_fence_repeats_its_pieces() {
    // One kilometre in five rows.
    let mut line = "barrier".to_owned();
    for i in 0..5 {
        let (a, b) = if i % 2 == 0 { (-100, 100) } else { (100, -100) };
        let y = 40 * i - 80;
        line += &format!(" {a},{y} {b},{y}");
    }
    let v = silent(&format!(
        "world Long seed=2\nground cover=earth size=240 relief=2\n{line} kind=rails\n"
    ));
    assert!(v["models"].as_u64().unwrap() <= 200, "{v}");
    assert!(v["instances"].as_u64().unwrap() >= 400, "{v}");
}

#[test]
fn no_ruin_changes_nothing_and_a_ruin_repeats() {
    let wall = |more: &str| format!("{GROUND}barrier -9,0 9,0 kind=ashlar{more}\n");
    assert_eq!(unpack(&wall("")), unpack(&wall(" ruin=0")));
    assert_ne!(unpack(&wall("")), unpack(&wall(" ruin=.5")));
    assert_eq!(unpack(&wall(" ruin=.5")), unpack(&wall(" ruin=.5")));
    let house =
        |more: &str| format!("{GROUND}building Keep style=castle{more}\nroom A 8,9,5\nend\n");
    assert_eq!(unpack(&house("")), unpack(&house(" ruin=0")));
    assert_ne!(unpack(&house("")), unpack(&house(" ruin=.5")));
}

#[test]
fn ruined_halls_and_buildings_pass_the_check() {
    for ruin in [".3", ".6", ".9"] {
        silent(&format!(
            "world Hall seed=3\nhall 10,18,8 style=stone ruin={ruin}\n"
        ));
        silent(&format!(
            "{GROUND}building Keep style=castle ruin={ruin}\nroom A 9,13,5.5\nroom B 6,7,4 right=A\nend\n"
        ));
    }
}

#[test]
fn fires_of_an_old_ruin_are_out() {
    let lamps = |more: &str| {
        let keep = format!("{GROUND}building Keep style=castle {more}\nroom A 9,13,5.5\nend\n");
        let size = &check(&keep)["triangles"];
        size.as_u64().unwrap()
    };
    assert_eq!(lamps("ruin=.2"), lamps("ruin=.2 lit=true"));
    assert!(lamps("ruin=.35") < lamps("ruin=.35 lit=true"));
    let hall = |ruin: &str| {
        let text = unpack(&format!(
            "world Hall seed=3\nhall 8,12,6 style=castle {ruin}\n"
        ));
        // The line of the script carries the lights, the ruin takes them away.
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out");
        let (ok, told) = raw(&text, &["-o", out.to_str().unwrap()]);
        assert!(ok, "{told}");
        std::fs::read_to_string(out.join("studio.json")).unwrap_or_default()
    };
    assert!(hall("ruin=0").contains("\"range\""));
    assert!(!hall("ruin=.6").contains("\"range\""));
}

#[test]
fn an_unpacked_ruin_is_the_same_ruin() {
    let text = "world Hall seed=3\nhall 8,12,6 style=stone ruin=.6\n";
    let (one, two) = (check(text), check(&unpack(text)));
    for key in ["models", "instances", "triangles"] {
        assert_eq!(one[key], two[key], "{key}");
    }
}

#[test]
fn mistakes_name_the_option() {
    for (line, option) in [
        ("barrier 0,0 9,0 kind=lava", "kind"),
        ("barrier 0,0 9,0 towers=2", "towers"),
        ("barrier 0,0 9,0 ruin=2", "ruin"),
    ] {
        let (ok, out) = raw(&format!("{GROUND}{line}\n"), &["--check"]);
        assert!(!ok && out.contains(option), "{line}\n{out}");
    }
}

/// A few seeds each time, more of them with THEO_SEEDS.
fn seeds() -> usize {
    let more = std::env::var("THEO_SEEDS").ok();
    more.and_then(|n| n.parse().ok()).unwrap_or(2)
}
/// Edge of the cells in which a ruin is looked at.
const CELL: f64 = 0.25;
type Cells = std::collections::BTreeSet<[i64; 3]>;
/// Cells that the surfaces of a finished world meet, Z up. Moss, rubble and
/// what lies on the ground stay out.
fn cells(text: &str) -> Cells {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out");
    let (ok, told) = raw(text, &["-o", out.to_str().unwrap()]);
    assert!(ok, "{text}\n{told}");
    let glb = std::fs::read(out.join("world.glb")).unwrap();
    let u32_at = |i: usize| u32::from_le_bytes(glb[i..i + 4].try_into().unwrap());
    let long = u32_at(12) as usize;
    let doc: Value = serde_json::from_slice(&glb[20..20 + long]).unwrap();
    let data = 28 + long;
    let num = |v: &Value| v.as_u64().unwrap_or(0) as usize;
    let start = |a: &Value| {
        let view = &doc["bufferViews"][num(&a["bufferView"])];
        let from = data + num(&view["byteOffset"]) + num(&a["byteOffset"]);
        (from, num(&view["byteStride"]))
    };
    let mut all = Cells::new();
    for node in doc["nodes"].as_array().unwrap() {
        let name = node["name"].as_str().unwrap_or("");
        let skip = ["ThRuinMoss", "ThRubble", "Ground", "Terrain"];
        if node.get("mesh").is_none() || skip.iter().any(|s| name.starts_with(s)) {
            continue;
        }
        let list = |key: &str, or: &[f64]| {
            let given = node[key].as_array();
            given.map_or(or.to_vec(), |l| {
                l.iter().map(|v| v.as_f64().unwrap()).collect::<Vec<_>>()
            })
        };
        let at = list("translation", &[0.; 3]);
        let turn = list("rotation", &[0., 0., 0., 1.]);
        let scale = list("scale", &[1.; 3])[0];
        let (s, c) = (2. * turn[1].atan2(turn[3])).sin_cos();
        for part in doc["meshes"][num(&node["mesh"])]["primitives"]
            .as_array()
            .unwrap()
        {
            let places = &doc["accessors"][num(&part["attributes"]["POSITION"])];
            let (from, step) = start(places);
            let point = |i: usize| {
                let p = from + i * step.max(12);
                let [x, y, z] = [0, 4, 8].map(|k| scale * f64::from(f32::from_bits(u32_at(p + k))));
                // Y up in the file.
                [c * x + s * z + at[0], s * x - c * z - at[2], y + at[1]]
            };
            let index = &doc["accessors"][num(&part["indices"])];
            let (from, _) = start(index);
            let wide = num(&index["componentType"]) == 5125;
            let corner = |i: usize| {
                if wide {
                    u32_at(from + 4 * i) as usize
                } else {
                    usize::from(u16::from_le_bytes([
                        glb[from + 2 * i],
                        glb[from + 2 * i + 1],
                    ]))
                }
            };
            for t in 0..num(&index["count"]) / 3 {
                let [a, b, c] = [0, 1, 2].map(|k| point(corner(3 * t + k)));
                let d = |p: [f64; 3], q: [f64; 3]| {
                    (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f64>().sqrt()
                };
                let n = ((d(a, b).max(d(b, c)).max(d(c, a)) / 0.18).ceil() as usize).max(1);
                for i in 0..=n {
                    for j in 0..=n - i {
                        let (u, v) = (i as f64 / n as f64, j as f64 / n as f64);
                        all.insert([0, 1, 2].map(|k| {
                            let p = a[k] + (b[k] - a[k]) * u + (c[k] - a[k]) * v;
                            (p / CELL).floor() as i64
                        }));
                    }
                }
            }
        }
    }
    all
}
/// Places that hang in the air or reach too far out from what carries them.
fn hanging(all: &Cells, reach: f64) -> Vec<[f64; 3]> {
    let around =
        |[x, y, z]: [i64; 3], up: i64| (0..9).map(move |n| [x + n % 3 - 1, y + n / 3 - 1, z + up]);
    let low = all.iter().map(|c| c[2]).min().unwrap();
    let mut order: Vec<_> = all.iter().copied().collect();
    order.sort_by_key(|c| c[2]);
    // What stands on something, from the ground up.
    let mut stands = Cells::new();
    for c in order.iter().copied() {
        let below = (1..3).any(|d| around(c, -d).any(|b| stands.contains(&b)));
        if c[2] < low + 6 || below {
            stands.insert(c);
        }
    }
    // What lies beside it, step by step.
    let mut far: std::collections::BTreeMap<[i64; 3], f64> =
        stands.iter().map(|c| (*c, 0.)).collect();
    let mut next: Vec<_> = stands.iter().copied().collect();
    while !next.is_empty() {
        for c in std::mem::take(&mut next) {
            let own = far[&c];
            for n in (-1..2).flat_map(|up| around(c, up)) {
                let step = CELL * ((n[0] - c[0]) as f64).hypot((n[1] - c[1]) as f64);
                if all.contains(&n) && far.get(&n).is_none_or(|d| *d > own + step + 1e-9) {
                    far.insert(n, own + step);
                    next.push(n);
                }
            }
        }
    }
    let bad = all.iter().filter(|c| {
        let Some(d) = far.get(*c) else { return true };
        // A roof whose walls all stand spans the room below it.
        let ends = [[1, 0], [-1, 0], [0, 1], [0, -1]].iter().all(|w| {
            let on = |n: i64, up: i64| [c[0] + n * w[0], c[1] + n * w[1], c[2] + up];
            (1..24)
                .take_while(|n| (-1..2).any(|up| all.contains(&on(*n, up))))
                .any(|n| (-1..2).any(|up| stands.contains(&on(n, up))))
        });
        *d > reach && !ends
    });
    bad.map(|c| c.map(|v| v as f64 * CELL)).collect()
}

#[test]
fn nothing_hangs_from_a_ruined_town_wall() {
    for seed in 1..=seeds() {
        let mut text = format!("world Town seed={seed}\n");
        for (i, ruin) in [".2", ".35", ".45", ".6", ".8"].iter().enumerate() {
            let x = 40 * i + 2;
            text += &format!(
                "barrier {x},0 {},2 {},20 {},17 close=true kind=town ruin={ruin} towers=corners style=castle seed={}\n",
                x + 20,
                x + 23,
                x - 2,
                10 * seed + i
            );
        }
        let bad = hanging(&cells(&text), 1.8);
        assert!(
            bad.is_empty(),
            "{text}{} {:?}",
            bad.len(),
            &bad[..bad.len().min(12)]
        );
    }
}

#[test]
fn a_ruined_tower_breaks_like_masonry() {
    for seed in 1..=seeds() {
        for ruin in [".25", ".35", ".5"] {
            let text = format!(
                "world Tower seed={seed}\ntower Watch 9,5 floors=3 style=castle ruin={ruin}\n"
            );
            let all = cells(&text);
            // Height of the wall in each direction, windows do not count.
            let mut tops = [0_f64; 72];
            for c in &all {
                let [x, y, z] = c.map(|v| (v as f64 + 0.5) * CELL);
                if (4.0..5.2).contains(&x.hypot(y)) {
                    let i = (y.atan2(x).to_degrees().rem_euclid(360.) / 5.) as usize % 72;
                    tops[i] = tops[i].max(z);
                }
            }
            let wide = 4.6 * 5_f64.to_radians();
            for (i, top) in tops.iter().enumerate() {
                // Down to the foot of a peak on both sides.
                for high in [3., 5., 8.] {
                    let side = |way: usize| (1..72).find(|n| tops[(i + n * way) % 72] < top - high);
                    let (Some(a), Some(b)) = (side(1), side(71)) else {
                        continue;
                    };
                    let long = (a + b - 1) as f64 * wide;
                    assert!(
                        long > 0.5 * high,
                        "{text}{long} m wide, {high} m high at {i}: {tops:?}"
                    );
                }
            }
        }
    }
}
