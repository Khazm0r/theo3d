//! Buildings on generated ground.
use serde_json::Value;
use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};

fn run(args: &[&str], text: &str, ok: bool) -> String {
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
    assert_eq!(out.status.success(), ok, "{text}\n{result}");
    result
}
fn unpack(text: &str) -> String {
    run(&["script", "-", "--unpack"], text, true)
}
fn fails(text: &str, words: &str) -> Value {
    let out = run(&["script", "-", "--check", "--draft"], text, false);
    assert!(out.contains(words), "{out}");
    serde_json::from_str(&out).unwrap()
}
fn line<'a>(text: &'a str, start: &str) -> &'a str {
    text.lines().find(|l| l.starts_with(start)).expect(start)
}
fn option(line: &str, key: &str) -> Vec<f64> {
    let mut words = line.split(' ');
    let s = words.find_map(|w| w.strip_prefix(key)).expect(key);
    s.split([',', '|']).map(|v| v.parse().unwrap()).collect()
}

const HEAD: &str = "world Hill seed=9\nquality blockout\n";
const LAND: &str = "ground first=-1,-1 grid=2,2 size=40 cells=20 relief=8 cover=meadow\n";
const HOUSE: &str = "building Keep at=3,4 yaw=20
  room Hall 10,12,5
  room Cellar 8,8,3.5 under=Hall
end
";

#[test]
fn a_house_settles_on_the_ground_and_a_path_finds_its_door() {
    let more = "path -30,-30 to=Keep\npath from=Keep 3,30\n";
    let text = unpack(&format!("{HEAD}{LAND}{HOUSE}{more}"));
    let plot = line(&text, "plot Keep ");
    assert_eq!(option(plot, "at="), [3., 4.]);
    let level = option(plot, "level=")[0];
    assert!(level.abs() < 5. && level != 0.);
    // The floor of the hall lies at that height, the cellar below it.
    let floor = |name: &str| {
        let zone = line(&text, &format!("zone Keep {name} "));
        let at = zone.split(' ').nth(3).unwrap();
        at.split(',').nth(2).unwrap().parse::<f64>().unwrap()
    };
    assert_eq!(floor("Hall"), level);
    assert!((floor("Cellar") - level + 4.1).abs() < 1e-6);
    assert_eq!(option(plot, "cellars=").len(), 4);
    assert_eq!(option(plot, "holes=").len(), 4);
    let points = |l: &str| -> Vec<[f64; 2]> {
        let words = l.split(' ').skip(1).filter(|w| !w.contains('='));
        words
            .map(|w| {
                let (x, y) = w.split_once(',').unwrap();
                [x.parse().unwrap(), y.parse().unwrap()]
            })
            .collect()
    };
    let paths: Vec<_> = text
        .lines()
        .filter(|l| l.starts_with("path "))
        .map(points)
        .collect();
    let end = paths[0].last().unwrap();
    let door = line(&text, "zone Keep entrance ")
        .split(' ')
        .nth(3)
        .unwrap();
    let door: Vec<f64> = door.split(',').map(|v| v.parse().unwrap()).collect();
    assert!((end[0] - door[0]).hypot(end[1] - door[1]) < 1.);
    // The second leads around the house to the other side.
    assert!(paths[1].len() > 3, "{:?}", paths[1]);
    // Lengths in centimetres mean the same.
    let small = format!(
        "{HEAD}{LAND}unit cm\nbuilding Keep at=300,400 yaw=20\n  room Hall 1000,1200,500\n  room Cellar 800,800,350 under=Hall\nend\npath -3000,-3000 to=Keep\n"
    );
    let small = unpack(&small);
    assert_eq!(line(&small, "plot Keep "), plot);
    let same = points(line(&small, "path "));
    for (a, b) in same.iter().zip(&paths[0]) {
        assert!((0..2).all(|k| (0.01 * a[k] - b[k]).abs() < 1e-6));
    }
    // A height in at= wins.
    let high = HOUSE.replace("at=3,4", "at=3,4,7");
    let text = unpack(&format!("{HEAD}{LAND}{high}"));
    assert_eq!(option(line(&text, "plot Keep "), "level="), [7.]);
}

#[test]
fn stairs_open_the_ground_and_nothing_grows_inside() {
    let more = "asset Bush grass height=.3 blades=8 variants=1\nscatter Bush 500 -30,-30,30,30 snap=true\n";
    let text = format!("{HEAD}{LAND}{HOUSE}{more}");
    let plain = unpack(&text);
    let plot = line(&plain, "plot Keep ");
    let level = option(plot, "level=")[0];
    let (s, c) = 20_f64.to_radians().sin_cos();
    let inside = |rect: &[f64], x: f64, y: f64| {
        let (x, y) = (x - 3., y - 4.);
        let (x, y) = (c * x + s * y, c * y - s * x);
        rect[0] < x && x < rect[1] && rect[2] < y && y < rect[3]
    };
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out");
    run(
        &["script", "-", "-o", out.to_str().unwrap(), "--godot-only"],
        &text,
        true,
    );
    let scene = fs::read_to_string(out.join("world.tscn")).unwrap();
    // Bodies without height maps carry triangles in metres.
    let list = |s: &str| -> Vec<f64> {
        let s = s.split_once('(').unwrap().1.trim_end_matches(')');
        s.split(',').map(|v| v.trim().parse().unwrap()).collect()
    };
    let hole = option(plot, "holes=");
    let mut faces = 0;
    let mut low = f64::INFINITY;
    for (i, _) in scene.match_indices("[sub_resource type=\"ConcavePolygonShape3D\"") {
        let mut rest = scene[i..].lines();
        let id = rest.next().unwrap().split('"').nth(3).unwrap();
        let points = list(rest.next().unwrap());
        let end = scene.find(&format!("shape = SubResource(\"{id}\")"));
        let node = &scene[scene[..end.unwrap()].rfind("[node").unwrap()..];
        let at = list(line(node, "position = "));
        for f in points.chunks(9) {
            let mid = |k: usize| (f[k] + f[k + 3] + f[k + 6]) / 3.;
            let (x, y) = (mid(0) + at[0], -mid(2) - at[2]);
            assert!(!inside(&hole, x, y), "ground over the stairs at {x},{y}");
            // Clockwise from above is the front.
            let turn = (f[3] - f[0]) * (f[8] - f[2]) - (f[5] - f[2]) * (f[6] - f[0]);
            assert!(turn > 0.);
            if inside(&option(plot, "rooms=")[..4], x, y) {
                low = low.min(mid(1) + at[1]);
            }
            faces += 1;
        }
    }
    assert!(faces > 10);
    // All other ground consists of height maps, none over the stairs.
    let mut heights = 0;
    for (i, _) in scene.match_indices("[sub_resource type=\"HeightMapShape3D\"") {
        let mut rest = scene[i..].lines();
        let id = rest.next().unwrap().split('"').nth(3).unwrap();
        let mut size = || -> usize {
            let l = rest.next().unwrap();
            l.split(" = ").nth(1).unwrap().parse().unwrap()
        };
        let (wide, deep) = (size(), size());
        let data = list(rest.next().unwrap());
        // The grass reads heights of its own.
        let Some(end) = scene.find(&format!("shape = SubResource(\"{id}\")")) else {
            continue;
        };
        let node = &scene[scene[..end].rfind("[node").unwrap()..];
        let (at, step) = (
            list(line(node, "position = ")),
            list(line(node, "scale = "))[0],
        );
        for (k, h) in data.iter().enumerate() {
            let off = |k: usize, n: usize| (k as f64 - 0.5 * (n - 1) as f64) * step;
            let (x, y) = (at[0] + off(k % wide, wide), -at[2] - off(k / wide, deep));
            assert!(!inside(&hole, x, y), "ground over the stairs at {x},{y}");
            if inside(&option(plot, "rooms=")[..4], x, y) {
                low = low.min(h * step + at[1]);
            }
            heights += 1;
        }
    }
    assert!(heights > 1000);
    // Below the floor, but not deep enough to fall over.
    assert!((level - low - 0.04).abs() < 1e-4, "{level} {low}");
    // Every bush of the export stands outside.
    let args = ["script", "-", "--expand"];
    let job: Value = serde_json::from_str(&run(&args, &text, true)).unwrap();
    let bushes: Vec<_> = job["place"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["id"].as_str().unwrap_or("").starts_with("Bush"))
        .map(|p| [0, 1].map(|k| p["at"][k].as_f64().unwrap()))
        .collect();
    assert!(bushes.len() > 300, "{}", bushes.len());
    let rooms = option(plot, "rooms=");
    assert!(bushes.iter().all(|p| !inside(&rooms, p[0], p[1])));
}

#[test]
fn water_and_buildings_share_a_landscape() {
    let land = "landscape 120,120 ground=meadow\n";
    let lake = "lake 20,16 at=-30,0\nsea 120,40 at=0,60\n";
    let pond = "basin 2,2 at=3,6\n";
    let text = unpack(&format!("{HEAD}{land}{HOUSE}{lake}{pond}"));
    let dig = |shape: &str| {
        let l = line(&text, &format!("dig {shape} "));
        option(l, "raised=")[0]
    };
    // Outside they are dug into the ground, indoors they stand on the floor.
    assert_eq!(dig("lake 20,16"), 0.);
    assert_eq!(dig("sea 120,40"), 0.);
    assert!(dig("canal 2,2") > 0.);
}

#[test]
fn faults_say_what_to_change() {
    let e = fails(&format!("{HEAD}{HOUSE}{LAND}"), "above building Keep");
    assert_eq!(e["line"], 3);
    let far = HOUSE.replace("at=3,4", "at=36,4");
    fails(&format!("{HEAD}{LAND}{far}"), "beyond the ground");
    let lake = "lake 20,20 at=3,-6\n";
    let e = fails(&format!("{HEAD}{lake}{LAND}{HOUSE}"), "stands in the lake");
    assert_eq!(e["line"], 5);
    let e = fails(
        &format!("{HEAD}{LAND}{HOUSE}path 0,-30 to=Barn\n"),
        "unknown building Barn",
    );
    assert_eq!((&e["line"], &e["option"]), (&8.into(), &"to".into()));
    let shut = HOUSE.replace("end", "  entrance none\nend");
    fails(
        &format!("{HEAD}{LAND}{shut}path 0,-30 to=Keep\n"),
        "no entrance",
    );
}

#[test]
fn a_base_lifts_the_floor_and_not_the_ground() {
    let house = |base: &str| {
        let ground = "world T seed=4\nground size=80 cover=meadow";
        let rooms = "room A 10,16,6\nroom C 7,7,4 under=A";
        format!("{ground}\nbuilding Hall style=temple{base}\n{rooms}\nend\n")
    };
    let floor = |text: &str| -> f64 {
        let line = line(text, "zone Hall entrance ");
        let at = line.split_ascii_whitespace().nth(3).unwrap();
        at.split(',').nth(2).unwrap().parse().unwrap()
    };
    let (low, high) = (unpack(&house("")), unpack(&house(" base=1.2")));
    assert!((floor(&high) - floor(&low) - 1.2).abs() < 1e-6);
    let level = |text: &str| option(line(text, "plot Hall "), "level=")[0];
    assert_eq!(level(&low), level(&high));
    // The cellar still opens the ground, and steps lead up to the door.
    assert_eq!(option(line(&high, "plot Hall "), "holes=").len(), 8);
    let steps = |text: &str| {
        let steps = |l: &str| l.starts_with("model ") && l.contains("TempleSteps ");
        text.lines().any(steps)
    };
    assert!(steps(&high) && !steps(&low));
    let bad = house(" base=1.2").replace("temple", "timber");
    fails(&bad, "leave it out");
    fails(&house(" base=5"), "0 to 3");
}

#[test]
fn boulders_of_a_landscape_keep_off_the_way() {
    let text = "world T seed=23\nquality blockout\nlandscape 180,160 ground=meadow cover=none\n\
        path 0,-70 0,70\npath -80,0 80,0\n";
    let job: Value = serde_json::from_str(&run(&["script", "-", "--expand"], text, true)).unwrap();
    let list = job["place"].as_array().unwrap();
    let rocks = list
        .iter()
        .filter(|p| p["id"].as_str().unwrap_or("").starts_with("ThBoulder"));
    let mut n = 0;
    for p in rocks {
        let [x, y] = [0, 1].map(|k| p["at"][k].as_f64().unwrap().abs());
        assert!(x.min(y) > 3.1, "a boulder on the way at {x},{y}");
        n += 1;
    }
    assert!(n > 10, "{n}");
}

#[test]
fn the_ground_before_a_porch_is_level() {
    // Steps down to a slope were too high for a walker.
    let text = "world T seed=22\nquality blockout\n\
        landscape 220,200 ground=meadow relief=6 edge=hills cover=none\n\
        building Shrine style=temple base=1.4 at=0,46\nroom Hall 13,20,8\nend\n\
        building Court style=desert base=1.2 at=-34,20 yaw=20\nroom Yard 14,22,6\nend\n";
    let out = run(&["script", "-", "--check"], text, true);
    assert!(!out.contains("\"why\":\"step\""), "{out}");
    let rooms = option(line(&unpack(text), "plot Shrine "), "rooms=");
    assert_eq!(rooms.len(), 8, "a room and its porch");
}

/// A cellar as wide as a tile leaves two pieces of ground there.
#[test]
fn an_opening_may_cut_a_tile_in_two() {
    let text = "world Split seed=157\nquality blockout\nground size=160 cover=meadow\n\
        building H style=industrial yaw=45\nroom Hall 10.7,10.4,4.5 columns=5\n\
        room Cellar 9.5,7.4,5.5 under=Hall shift=-1.2 roof=beams along=x\nend\n";
    let out = run(&["script", "-", "--check"], text, true);
    assert!(out.contains("\"ok\":true"), "{out}");
    // Openings that meet in one corner.
    let text = "world Corner seed=2779\nquality blockout\n\
        landscape 160,160 relief=7 ground=meadow edge=hills cover=oak\n\
        building H style=desert yaw=20 base=0.4\nroom A 6.3,6.5,2.9\n\
        room B 8.1,7.7,5.9 left=A shift=2.6 door=1.2 columns=3\nroom C 10.3,6.0,2.6 under=B\n\
        room D 4.7,10.4,4.5 front=C gap=2.8\nend\n";
    let out = run(&["script", "-", "--check"], text, true);
    assert!(out.contains("\"ok\":true"), "{out}");
}

/// The roots of an old oak reach more than three metres from its trunk.
#[test]
fn the_roots_of_an_ancient_forest_stay_out_of_a_house() {
    let mut n = 0;
    for seed in 1..6 {
        let text = format!(
            "world T seed={seed}\nquality blockout\nbiome ancient_forest\n\
             building A style=stone at=12,14\nroom Hall 9,10,4\nend\n\
             building B style=timber at=-15,12\nroom Hall 8,9,4\nend\n"
        );
        let job: Value =
            serde_json::from_str(&run(&["script", "-", "--expand"], &text, true)).unwrap();
        let list = job["place"].as_array().unwrap().iter();
        for p in list.filter(|p| p["id"].as_str().unwrap_or("").starts_with("ThCanopy")) {
            let [x, y] = [0, 1].map(|k| p["at"][k].as_f64().unwrap());
            for (at, half) in [([12., 14.], [4.5, 5.]), ([-15., 12.], [4., 4.5])] {
                let [a, b] = [f64::abs(x - at[0]) - half[0], f64::abs(y - at[1]) - half[1]];
                let away = a.max(0.).hypot(b.max(0.));
                let reach = 3.2 * p["scale"].as_f64().unwrap_or(1.);
                assert!(away > reach, "seed {seed}: an oak {away} m from a house");
            }
            n += 1;
        }
    }
    assert!(n > 60, "{n}");
}

/// A cellar wider than its house reaches below the yard. The way from the door
/// turns before the next wing and not where the cellar ends.
#[test]
fn a_wide_cellar_does_not_lead_a_path_into_a_wall() {
    let text = "world Way seed=505\nquality blockout\nground size=160 cover=meadow\n\
        building H style=underworld at=-20,-15 yaw=45\nroom A 10.9,10.7,3.9\n\
        room B 6.6,12.1,5.3 right=A shift=-2.1\nroom C 12.7,13.1,9.6 under=B\n\
        room D 8.6,5.6,4 front=A gap=2.6 shift=-2\nend\npath from=H 25,-15\n";
    let text = unpack(text);
    let way = line(&text, "path ").split(' ').skip(1);
    let way: Vec<[f64; 2]> = way
        .take_while(|w| !w.contains('='))
        .map(|w| {
            let (x, y) = w.split_once(',').unwrap();
            [x.parse().unwrap(), y.parse().unwrap()]
        })
        .collect();
    let rooms: Vec<Vec<f64>> = text
        .lines()
        .filter(|l| l.starts_with("zone H D "))
        .map(|l| {
            let words = l.split(' ').skip(3).take(2);
            words
                .flat_map(|w| w.split(',').map(|v| v.parse().unwrap()))
                .collect()
        })
        .collect();
    let [x, y, _, w, d, _] = rooms[0][..] else {
        panic!("{rooms:?}")
    };
    let half = [0.5 * w, 0.5 * d];
    for (a, b) in way.iter().zip(&way[1..]) {
        for i in 0..=100 {
            let t = f64::from(i) / 100.;
            let p = [0, 1].map(|k| a[k] + t * (b[k] - a[k]));
            let (dx, dy) = (p[0] - x, p[1] - y);
            // The building stands at 45 degrees.
            let turned = [(dx + dy).abs(), (dy - dx).abs()].map(|v| v * 0.5f64.sqrt());
            let out = (turned[0] - half[0]).max(turned[1] - half[1]);
            // Walls, their buttresses and half a person take up 1.7 m.
            assert!(out > 1.8, "{out} from the room at {p:?}");
        }
    }
}

#[test]
fn everything_stands_on_the_ground_that_a_high_building_raised() {
    let scene = |seed: u32| {
        format!(
            "world Hill seed={seed}\nquality blockout\n\
             landscape 260,260 relief=6 edge=open ground=meadow\n\
             building Keep style=castle at=0,10,14\nroom Hall 14,18,6\nend\n\
             tower Watch 7,5 floors=2 at=-17,12\n\
             dungeon Crypt rooms=6 seed={seed} at=16,2\n\
             building Far at=95,-90\nroom Den 6,6,3\nend\n\
             path 10,-90 0,-24 to=Keep\n"
        )
    };
    for seed in [1, 4, 9] {
        let body = scene(seed);
        let text = unpack(&body);
        let level = |name: &str| option(line(&text, &format!("plot {name}")), "level=")[0];
        // The slope beside the keep, and not the valley far below it.
        assert!((8.0..=14.).contains(&level("Watch")), "{}", level("Watch"));
        assert!((8.0..=14.).contains(&level("Crypt")), "{}", level("Crypt"));
        assert!(level("Far").abs() < 6., "{}", level("Far"));
        // The rooms of a dungeon only keep earth over them.
        assert_eq!(option(line(&text, "plot Crypt"), "rooms=").len(), 8);
        assert!(line(&text, "plot Crypt").contains(" cover="));
        let result: Value =
            serde_json::from_str(&run(&["script", "-", "--check", "--draft"], &body, true))
                .unwrap();
        assert!(result.get("hints").is_none(), "{result}");
    }
}
