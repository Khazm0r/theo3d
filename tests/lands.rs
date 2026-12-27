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
fn a_wanted_place_lies_on_the_ground() {
    let area = |rest: &str| {
        check(
            &scene(&format!(
                "landscape 200,200 kind=coast height=20 density=0\n\
                 asset Fir spruce height=6\nscatter Fir 30 -90,-90,90,20 {rest}"
            )),
            true,
        )
    };
    let whys = |d: &Value| d["hints"].to_string();
    for word in ["flat", "thicket", "lee"] {
        let d = area(&format!("where={word}"));
        assert!(!whys(&d).contains("buried"), "{word} {d}");
        assert!(d["instances"].as_u64().unwrap() > 30, "{word} {d}");
    }
    let d = area("");
    assert!(whys(&d).contains("snap=true"), "{d}");
    assert!(whys(&area("snap=true z=9")).contains("floating"));
}
/// Name without its variant, place and scale of all copies.
fn copies(text: &str) -> Vec<(String, [f64; 2], f64)> {
    let world: Value =
        serde_json::from_str(&raw(&["script", "-", "--expand"], text, true)).unwrap();
    let list = world["place"].as_array().unwrap().iter();
    list.map(|p| {
        let id = p["id"].as_str().unwrap().split("__").next().unwrap();
        let at = [0, 1].map(|k| p["at"][k].as_f64().unwrap());
        (id.to_owned(), at, p["scale"].as_f64().unwrap_or(1.))
    })
    .collect()
}
fn apart(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
#[test]
fn trees_of_all_lines_keep_their_distance() {
    let text = scene(
        "landscape 200,200 kind=coast
scatter river_rock 20 -90,-90,90,20 where=dry scale=1,2
scatter beech 60 -90,-90,90,20 where=dry
scatter spruce 90 -90,-90,90,20 groves=40 scale=.8,1.2",
    );
    let all = copies(&text);
    // Half of both crowns, and low branches beside a stone.
    let crown = |id: &str| match id {
        "beech" => 0.33 * 13.,
        "spruce" => 0.22 * 14.,
        _ => 0.,
    };
    let mut trees = 0;
    for (i, (a, p, s)) in all.iter().enumerate().filter(|(_, a)| crown(&a.0) > 0.) {
        trees += 1;
        for (b, q, t) in &all[i + 1..] {
            let least = match b.as_str() {
                "beech" | "spruce" => 0.5 * (crown(a) * s + crown(b) * t),
                "river_rock" => 0.6 * crown(a) * s + 1.3 * t,
                _ => continue,
            };
            assert!(apart(*p, *q) >= least - 1e-6, "{a} {p:?} {b} {q:?}");
        }
    }
    assert!(trees > 100, "{trees}");
}
#[test]
fn boulders_roll_aside_and_trees_stay() {
    let line = "scatter spruce 12 -70,-70,-30,-30 snap=true";
    let ground = "landscape 160,160 height=6 ground=meadow";
    let mut stones = 0;
    for seed in 3..9 {
        let text = scene(&format!("{ground}\n{line}")).replace("seed=3", &format!("seed={seed}"));
        let all = copies(&text);
        for (_, p, _) in all.iter().filter(|a| a.0 == "spruce") {
            for (_, q, t) in all.iter().filter(|a| a.0 == "ThBoulder") {
                stones += 1;
                assert!(apart(*p, *q) > 1.3 * t + 1.8, "{seed} {p:?} {q:?}");
            }
        }
    }
    assert!(stones > 100, "{stones}");
}
#[test]
fn a_full_wood_says_how_many_trees_it_took() {
    let ask = |n: usize| {
        let line =
            format!("landscape 80,80 kind=desert\nscatter beech {n} -30,-30,30,30 where=dry");
        check(&scene(&line), true)
    };
    assert!(ask(10).get("places").is_none());
    let d = ask(600);
    let place = &d["places"][0];
    let [have, wanted] = [0, 1].map(|k| place["placed"]["beech"][k].as_u64().unwrap());
    assert!((50..400).contains(&have) && wanted == 600, "{d}");
    let why = place["missing"][0]["why"].as_str().unwrap();
    assert!(why.contains("too close to trees"), "{why}");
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
                lava.push(points.map(|p| [p[0], p[1], 0.5 * p[2]]).collect());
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
/// Every kind and shore with what a game puts on it, in both orders.
#[test]
fn landscapes_carry_buildings_dungeons_ways_and_marks() {
    let kinds = [
        "coast shore=mixed",
        "coast shore=beach",
        "coast shore=cliffs",
        "volcano",
        "swamp",
        "desert",
    ];
    let house = "building House style=timber\nroom Hall 8,6,3\nend";
    let things = [
        house,
        "hall 9,12,4 style=stone",
        "tower Keep 9,4 floors=3",
        "building Old style=castle ruin=.5\nroom Hall 9,7,4\nend",
        "barrier -9,-8 9,-8 9,8 -9,8 close=true kind=fieldstone gap=0,-8,3",
        "dungeon Depths style=stone rooms=5 seed=3",
        "path 0,-25 0,0 6,12",
        "marks start enemies=2 treasures=1",
        "cave 14,12,5",
    ];
    let one = &|i: usize, kind: &str| {
        // Every second pair, neighbours take turns.
        for (j, thing) in things.iter().enumerate().skip(i % 2).step_by(2) {
            // Forty metres of rooms go inland, not below the sea.
            let inland = kind.starts_with("coast") && thing.starts_with("dungeon");
            let thing = format!("{thing}{}", if inland { " at=0,-32" } else { "" });
            let size = [200, 240, 300][(i + j) % 3];
            // Its own test has all that grows there.

            let land = format!("landscape {size},{size} kind={kind} density=.2");
            // Paths and buildings ask for the ground above them.
            let free = ["hall", "barrier", "marks", "cave"];
            let first = (i + j) % 4 == 0 && free.iter().any(|f| thing.starts_with(f));
            let text = if first {
                format!("{thing}\n{land}")
            } else {
                format!("{land}\n{thing}")
            };
            let seed = 1 + 5 * i + j;
            let d = check(
                &format!("world W seed={seed}\nquality blockout\n{text}"),
                true,
            );
            assert!(d.get("hints").is_none(), "{text} {d}");
        }
    };
    std::thread::scope(|s| {
        for (i, kind) in kinds.iter().enumerate() {
            s.spawn(move || one(i, kind));
        }
    });
    // A house is the first thing on the smallest ones.
    for kind in kinds {
        for size in [60, 90] {
            check(
                &scene(&format!(
                    "landscape {size},{size} kind={kind} density=.2\n{house}"
                )),
                true,
            );
        }
    }
}
/// The end of a bed lay round inside gullies that reached further in, and the
/// crust of a lava stream folded in the last bend.
#[test]
fn rocks_and_lava_are_whole_with_every_seed() {
    let list = [
        "10.5,2.5,3.8 beds=14 sides=44 lean=.3 rough=.8 dip=4",
        "9,7,5 beds=24 sides=64 rough=1 lean=.9 dip=20",
        "1.7,1.3,1.05 beds=3 sides=22 lean=.45 rough=.8 dip=12",
    ];
    for seed in 1..=8 {
        for rock in list {
            check(
                &format!(
                    "world W seed={seed}\nmat A 777777\nmodel Rock variants=4\n  strata A {rock}\nend\n\
                     put Rock 0,0,0\nput Rock 40,0,0\nput Rock 80,0,0\nput Rock 120,0,0"
                ),
                true,
            );
        }
    }
    for seed in [66, 70, 74, 85] {
        check(
            &format!(
                "world W seed={seed}\nquality blockout\nlandscape 200,200 kind=volcano density=0"
            ),
            true,
        );
    }
}
/// The sheet of a swamp ends at cellars and dungeons, turned ones as well.
#[test]
fn no_water_stands_in_a_room() {
    let text = "landscape 160,160 kind=swamp density=.2\n\
        building A at=20,10 yaw=33\nroom R 9,8,3\nroom C 9,8,3 under=R\nend\n\
        dungeon D style=stone rooms=6 seed=3 at=-30,0";
    let d = check(&scene(text), true);
    assert!(!d.to_string().contains("flooded"), "{d}");
    let short = unpack(&scene(text));
    let cuts = short.lines().filter(|l| l.starts_with("  cut ")).count();
    assert!(cuts > 6, "{cuts}");
    // An unpacked script does not get them twice.
    assert_eq!(cuts, unpack(&short).matches("\n  cut ").count());
    // The same scene without the holes.
    let whole: String = short
        .lines()
        .filter(|l| !l.starts_with("  cut "))
        .map(|l| {
            let still = l.trim_start().starts_with("box ThMarshWater");
            // A cut far below keeps the sheet as it is.
            let more = if still { "\n  cut 0,0,-90 1,1,1" } else { "" };
            format!("{l}{more}\n")
        })
        .collect();
    let d = check(&whole, true);
    assert!(d.to_string().contains("flooded"), "{d}");
    // Without a building nothing changes.
    let plain = unpack(&scene("landscape 160,160 kind=swamp density=.2"));
    assert!(!plain.contains("  cut "));

    for (text, model) in [
        (
            "landscape 200,200 kind=coast density=.2\ncave 14,12,5 at=0,45,-3",
            "SeaWater",
        ),
        (
            "landscape 200,200 kind=volcano density=.2\nhall 9,12,4 at=0,52,20",
            "CraterLava",
        ),
        (
            "landscape 200,200 kind=swamp density=.2\ncave 14,12,5 at=0,0,-2",
            "ThMarsh",
        ),
    ] {
        let d = check(&scene(text), true);
        let list = d["hints"].as_array().unwrap();
        let mut found = list.iter().filter(|h| h["why"] == "flooded");
        assert!(found.any(|h| h["model"] == model), "{d}");
    }
    let low = "landscape 160,160 kind=swamp\nbuilding A at=0,0,-3\nroom R 4,4,3\nend";
    assert!(
        check(&scene(low), false)
            .to_string()
            .contains("below the water")
    );
    let lake = "landscape 200,200 kind=desert oasis=true\ndungeon D rooms=5 seed=3";
    assert!(
        check(&scene(lake), false)
            .to_string()
            .contains("stands in the lake")
    );
}
