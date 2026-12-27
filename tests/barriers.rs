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
/// A collision box of a placed model.
struct Solid {
    name: String,
    at: [f64; 3],
    turn: [f64; 2],
    lo: [f64; 3],
    hi: [f64; 3],
}
impl Solid {
    fn local(&self, p: [f64; 3]) -> [f64; 3] {
        let ([s, c], [x, y]) = (self.turn, [p[0] - self.at[0], p[1] - self.at[1]]);
        [c * x + s * y, c * y - s * x, p[2] - self.at[2]]
    }
    fn holds(&self, p: [f64; 3], gap: f64) -> bool {
        let p = self.local(p);
        (0..3).all(|k| self.lo[k] - gap <= p[k] && p[k] <= self.hi[k] + gap)
    }
    /// Share of the box, seen from above, with nothing drawn below its top.
    fn air(&self, all: &Cells) -> f64 {
        let n = [0, 1].map(|k| ((self.hi[k] - self.lo[k]) / 0.2).ceil() as usize);
        let cell = |v: f64| (v / CELL).floor() as i64;
        let top = self.at[2] + self.hi[2];
        let low = (self.at[2] + self.lo[2]).max(top - 0.9);
        let ([s, c], mut none) = (self.turn, 0);
        for i in 0..n[0] * n[1] {
            let [x, y] = [(0, i % n[0]), (1, i / n[0])].map(|(k, i)| {
                self.lo[k] + (self.hi[k] - self.lo[k]) * (i as f64 + 0.5) / n[k] as f64
            });
            let x0 = cell(self.at[0] + c * x - s * y);
            let y0 = cell(self.at[1] + s * x + c * y);
            let seen = (cell(low - 0.2)..=cell(top + 0.3))
                .any(|z| (0..9).any(|k| all.contains(&[x0 + k % 3 - 1, y0 + k / 3 - 1, z])));
            none += usize::from(!seen);
        }
        none as f64 / (n[0] * n[1]) as f64
    }
}
fn cells(text: &str) -> Cells {
    seen(text).0
}
/// Cells that the surfaces of a finished world meet, Z up, and its collision.
/// Moss, rubble and what lies on the ground stay out.
fn seen(text: &str) -> (Cells, Vec<Solid>) {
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
    let world = std::fs::read(out.join("world.json")).unwrap();
    let world: Value = serde_json::from_slice(&world).unwrap();
    let boxes: std::collections::BTreeMap<_, _> = (world["prototypes"].as_array().unwrap().iter())
        .map(|p| (p["id"].as_str().unwrap(), p["boxes"].as_array().unwrap()))
        .collect();
    let mut solids = vec![];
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
        let id = name.rsplit_once('_').map_or(name, |n| n.0);
        for b in boxes.get(id).into_iter().copied().flatten() {
            let get = |key: &str, k: usize| scale * b[key][k].as_f64().unwrap();
            let end = |way: f64| [0, 1, 2].map(|k| get("center", k) + way * get("size", k));
            solids.push(Solid {
                name: name.to_owned(),
                at: [at[0], -at[2], at[1]],
                turn: [s, c],
                lo: end(-0.5),
                hi: end(0.5),
            });
        }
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
    (all, solids)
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

/// Places as high as a body where a surface is seen and nothing is solid.
fn soft((all, solids): &(Cells, Vec<Solid>)) -> std::collections::BTreeSet<[i64; 2]> {
    let mut open = std::collections::BTreeMap::new();
    for c in all.iter().filter(|c| (2..6).contains(&c[2])) {
        let p = c.map(|v| (v as f64 + 0.5) * CELL);
        if !solids.iter().any(|b| b.holds(p, 0.35)) {
            *open.entry([c[0], c[1]]).or_insert(0) += 1;
        }
    }
    open.retain(|_, n| *n == 4);
    open.into_keys().collect()
}

#[test]
fn what_is_solid_in_a_ruin_can_be_seen() {
    let mut bad = vec![];
    for seed in 1..=seeds().div_ceil(2) {
        for part in [
            "barrier 0,0 26,2 24,22 -2,17 close=true kind=town towers=corners style=castle RUIN\n",
            "tower Watch 9,5 floors=3 style=castle RUIN\n",
            "building Keep style=castle RUIN\nroom A 9,13,5.5\nroom B 6,7,4 right=A\nend\n",
        ] {
            let text = |ruin: &str| {
                let part = part.replace("RUIN", &format!("ruin={ruin}"));
                format!("world Ruin seed={seed}\n{part}")
            };
            // Slender trim is not solid in a whole house either.
            let whole = soft(&seen(&text("0")));
            for ruin in [".25", ".5"] {
                let text = text(ruin);
                let left = seen(&text);
                assert!(left.1.len() > 20, "{text}{}", left.1.len());
                for b in left.1.iter().filter(|b| b.air(&left.0) > 0.5) {
                    bad.push(format!(
                        "{text}air {} {:?} {:?}",
                        b.name,
                        b.at,
                        [b.lo, b.hi]
                    ));
                }
                let near = |p: &[i64; 2]| {
                    (0..9).any(|n| whole.contains(&[p[0] + n % 3 - 1, p[1] + n / 3 - 1]))
                };
                for p in soft(&left).iter().filter(|p| !near(p)) {
                    bad.push(format!("{text}soft {:?}", p.map(|v| v as f64 * CELL)));
                }
            }
        }
    }
    assert!(
        bad.is_empty(),
        "{}\n{}",
        bad.len(),
        bad[..bad.len().min(40)].join("\n")
    );
}

#[test]
fn banners_hang_on_the_walls_of_a_round_tower() {
    let text = unpack("world Tower seed=1\ntower Watch 9,5 floors=2 style=castle\n");
    let mut count = 0;
    for line in text
        .lines()
        .filter(|l| l.starts_with("put WatchCastleBanner "))
    {
        let words: Vec<_> = line.split(' ').collect();
        let at: Vec<f64> = words[2].split(',').map(|v| v.parse().unwrap()).collect();
        // Twelve walls, 4.5 m from the middle, and each banner looks away from its own.
        assert!((at[0].hypot(at[1]) - 4.5).abs() < 0.01, "{line}");
        let wall = (-at[0]).atan2(at[1]).to_degrees().rem_euclid(360.);
        let yaw: f64 = words[3].strip_prefix("yaw=").unwrap().parse().unwrap();
        assert!((wall - yaw).abs() < 0.1 && yaw % 30. < 0.1, "{line}");
        count += 1;
    }
    assert!(count >= 4, "{count}");
}

const KEEP: &str = "interactive\nbuilding Keep style=castle furnish=auto RUIN\nroom Hall 9,11,5\n\
    room Side 6,7,3.6 right=Hall\nroom Loft 6,7,3 above=Side\nentrance Hall front\nend\n\
    tower Watch 7,3.6 floors=4 at=-26,0 style=castle furnish=auto RUIN\n";

fn lost(v: &Value) -> Vec<String> {
    let all = v["closed"].as_array().into_iter().flatten();
    let name = |r: &Value, k: &str| r[k].as_str().unwrap().to_owned();
    all.map(|r| name(r, "building") + "/" + &name(r, "room"))
        .collect()
}

/// A tower that lost little keeps its floors and winding stairs with their
/// slopes, and more ruin closes more floors from the top.
#[test]
fn a_ruined_tower_loses_its_floors_from_the_top() {
    for style in ["castle", "timber"] {
        let mut last = 0;
        for ruin in [".05", ".3", ".6"] {
            let v = silent(&format!(
                "{GROUND}tower Watch 7,3.6 floors=4 style={style} ruin={ruin} seed=4\n"
            ));
            let lost = lost(&v);
            assert!(lost.len() >= last, "{style} {ruin}: {lost:?}");
            assert!(ruin != ".05" || lost.is_empty(), "{style}: {lost:?}");
            last = lost.len();
        }
        assert!(last > 0, "{style}");
    }
    // Rooms beside it end between two of its floors.
    let v = silent(&format!(
        "{GROUND}building Keep style=castle ruin=.05 seed=4\nroom Hall 9,11,5\n\
         room Side 6,7,3.6 right=Hall\nroom Back 7,6,4 behind=Hall\n\
         tower Turm 6,3.4 floors=3 left=Hall\nentrance Hall front\nend\n"
    ));
    assert_eq!(lost(&v), [""; 0], "{v}");
}

/// Nothing for a game stands in a room that nobody reaches, and its things
/// have fallen with the floor.
#[test]
fn lost_rooms_of_a_ruin_are_named_and_stay_empty() {
    let text = GROUND.replace("relief=1", "relief=0") + KEEP;
    let marks = "marks start enemies=12 treasures=6 rests=3 seed=2\n";
    let text = text.replace("RUIN", "ruin=.6 seed=11") + marks;
    let (ok, out) = raw(&text, &["--check", "--route"]);
    assert!(ok, "{out}");
    let v: Value = serde_json::from_str(&out).unwrap();
    assert!(v.get("hints").is_none(), "{v}");
    let lost = lost(&v);
    assert!(lost.contains(&"Watch/Watch_4".to_owned()), "{lost:?}");
    // Furniture belongs to the ruin and falls with its floor.
    let (mut falls, mut count) = (false, 0);
    for line in unpack(&text).lines() {
        if line.starts_with("crumble") {
            falls = line != "crumble off";
        } else if line.starts_with("put Th_") {
            assert!(falls, "{line}");
            count += 1;
        }
    }
    assert!(count > 20, "{count}");
    for m in v["marks"]["list"].as_array().unwrap() {
        let room = [&m["building"], &m["room"]].map(|v| v.as_str().unwrap_or(""));
        assert!(!lost.contains(&room.join("/")), "{m}");
    }
    for leg in v["route"]["legs"].as_array().unwrap() {
        for g in leg["goals"].as_array().unwrap() {
            let name = [&leg["name"], &g["name"]].map(|v| v.as_str().unwrap());
            assert!(!lost.contains(&name.join("/")), "{name:?}");
        }
    }
    // Rooms of the same name in a whole building are still looked at.
    let block = "building Home at=30,0\nroom Hall 8,8,3\nroom Loft 6,6,3 above=Hall\nend\n\
                 model Block colliders=1\nbox Stone 0,0,1.5 8,8,3\nend\nput Block 30,0,3.2\n";
    let v = check(&(text.replace("ground", "mat Stone 888888\nground") + block));
    let faults = v["hints"].as_array().unwrap();
    assert!(faults.iter().any(|f| f["room"] == "Loft"), "{v}");
}

/// The markers of an export tell a game the same.
#[test]
fn an_export_marks_lost_rooms() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out");
    let text = format!("{GROUND}tower Watch 7,3.6 floors=4 style=castle ruin=.6 seed=4\n");
    let (ok, said) = raw(&text, &["--godot-only", "-o", out.to_str().unwrap()]);
    assert!(ok, "{said}");
    let receipt: Value = serde_json::from_str(&said).unwrap();
    let scene = std::fs::read_to_string(out.join("world.tscn")).unwrap();
    let count = scene.matches("metadata/closed = true").count();
    assert!(count > 0 && count == lost(&receipt).len(), "{said}");
}
/// Colliders of a broken wall leave its doorways open.
#[test]
fn doorways_of_a_ruin_stay_open() {
    let text = "world Y seed=11
ground cover=earth size=60 relief=0
interactive
building Keep style=station doors=true ruin=.3 seed=11
room Hall 9,11,5
room Back 7,6,4 behind=Hall
entrance Hall front
end";
    let v = check(text);
    assert_eq!(v["hints"], Value::Null, "{v}");
    assert_eq!(lost(&v), [""; 0], "{v}");
}
/// The last step of a stair without the floor above it is no room.
#[test]
fn a_stair_into_the_air_reaches_no_room() {
    let text = "world D seed=11
ground cover=earth size=60 relief=0
interactive
building Keep style=dwarven doors=true ruin=.6 seed=4
room Hall 9,11,5
room Side 6,7,3.6 right=Hall
room Loft 6,7,3 above=Side
tower Turm 6,3.4 floors=3 left=Hall
entrance Hall front
end";
    let v = check(text);
    assert_eq!(v["hints"], Value::Null, "{v}");
    let lost = lost(&v);
    assert!(lost.contains(&"Keep/Turm_2".to_owned()), "{lost:?}");
}
/// Lights of the furniture go out in a ruin. It keeps its use without them.
#[test]
fn furniture_of_a_dark_ruin_can_be_used() {
    let text = "world D seed=11
ground cover=earth size=60 relief=0
interactive
tower Watch 7,3.6 floors=4 style=station furnish=auto ruin=.3 seed=11";
    let dir = tempfile::tempdir().unwrap();
    let to = dir.path().join("out");
    let (ok, said) = raw(text, &["--godot-only", "-o", to.to_str().unwrap()]);
    assert!(ok, "{said}");
    let scene = std::fs::read_to_string(to.join("world.tscn")).unwrap();
    for kind in ["chest", "seat"] {
        assert!(scene.contains(&format!("kind = \"{kind}\"")), "{kind}");
    }
}

#[test]
fn the_filling_of_a_broken_tower_is_solid_where_it_is_seen() {
    let mut count = 0;
    for seed in 1..=seeds() {
        let text = format!(
            "world Core seed={seed}\nbarrier 0,0 26,2 24,22 -2,17 close=true kind=town ruin=.45 towers=corners style=castle\n"
        );
        let (all, solids) = seen(&text);
        // Only the filling begins at this depth.
        for b in solids.iter().filter(|b| (b.lo[2] + 1.2).abs() < 0.01) {
            count += 1;
            let ([s, c], top) = (b.turn, b.at[2] + b.hi[2]);
            for n in 0..25 {
                let [x, y] = [(0, n % 5), (1, n / 5)]
                    .map(|(k, i)| b.lo[k] + (b.hi[k] - b.lo[k]) * (i as f64 + 0.5) / 5.);
                let at = [b.at[0] + c * x - s * y, b.at[1] + s * x + c * y];
                let [i, j] = at.map(|v| (v / CELL).floor() as i64);
                let from = ((top - 0.75) / CELL).floor() as i64;
                assert!(
                    (from..from + 40).any(|k| all.contains(&[i, j, k])),
                    "{text}nothing is seen at {at:?} below {top}"
                );
            }
        }
    }
    assert!(count >= 20, "{count}");
}
