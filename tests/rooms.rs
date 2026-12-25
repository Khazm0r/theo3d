//! `building`: rooms that share walls, doorways, stairs and corridors.
use serde_json::Value;
use std::{
    collections::BTreeSet,
    fs,
    io::Write,
    process::{Command, Stdio},
};

const STYLES: [&str; 11] = [
    "stone",
    "castle",
    "temple",
    "industrial",
    "timber",
    "elven",
    "dwarven",
    "desert",
    "station",
    "nordic",
    "underworld",
];

fn raw(args: &[&str], text: &str, ok: bool) -> String {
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
fn script(head: &str, rooms: &str) -> String {
    format!("world T seed=4\nquality blockout\nbuilding B {head}\n{rooms}\nend\n")
}
fn check(text: &str) -> Value {
    let args = ["script", "-", "--check", "--draft", "-s"];
    serde_json::from_str(&raw(&args, text, true)).unwrap()
}
fn unpack(text: &str) -> String {
    raw(&["script", "-", "--unpack"], text, true)
}
fn fails(rooms: &str) -> Value {
    let args = ["script", "-", "--check", "--draft"];
    serde_json::from_str(&raw(&args, &script("", rooms), false)).unwrap()
}
fn zone(text: &str, name: &str) -> [f64; 3] {
    let line = text
        .lines()
        .find(|l| l.starts_with(&format!("zone B {name} ")))
        .expect(name);
    let v: Vec<f64> = line
        .split(' ')
        .nth(3)
        .unwrap()
        .split(',')
        .map(|n| n.parse().unwrap())
        .collect();
    [v[0], v[1], v[2]]
}

/// Exported collision boxes: middle, half size and turn, Z up.
struct Walls(Vec<([f64; 3], [f64; 3], f64)>);
impl Walls {
    fn of(text: &str) -> (Self, String) {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out");
        raw(
            &["script", "-", "-o", out.to_str().unwrap(), "--godot-only"],
            text,
            true,
        );
        let scene = fs::read_to_string(out.join("world.tscn")).unwrap();
        let point = |s: &str| {
            let v: Vec<f64> = s
                .trim_end_matches(')')
                .split(',')
                .map(|n| n.trim().parse().unwrap())
                .collect();
            [v[0], v[1], v[2]]
        };
        let mut sizes = std::collections::BTreeMap::new();
        let mut list = vec![];
        let (mut id, mut at, mut yaw) = (String::new(), [0.; 3], 0.);
        for l in scene.lines() {
            if let Some(s) = l.strip_prefix("[sub_resource type=\"BoxShape3D\" id=\"") {
                id = s.trim_end_matches("\"]").into();
            } else if let Some(s) = l.strip_prefix("size = Vector3(") {
                sizes.insert(id.clone(), point(s));
            } else if let Some(s) = l.strip_prefix("position = Vector3(") {
                at = point(s);
            } else if let Some(s) = l.strip_prefix("rotation = Vector3(") {
                yaw = point(s)[1];
            } else if let Some(s) = l.strip_prefix("shape = SubResource(\"") {
                if let Some([x, y, z]) = sizes.get(s.trim_end_matches("\")")) {
                    let half = [0.5 * x, 0.5 * z, 0.5 * y];
                    list.push(([at[0], -at[2], at[1]], half, yaw));
                }
            }
        }
        assert!(!list.is_empty());
        (Self(list), scene)
    }
    /// Whether an upright body of 0.7 m width and 1.8 m height stands free.
    fn free(&self, [x, y, z]: [f64; 3]) -> bool {
        self.0.iter().all(|(c, half, yaw)| {
            let (s, k) = yaw.sin_cos();
            let (dx, dy) = (x - c[0], y - c[1]);
            let (u, v) = (dx * k + dy * s, dy * k - dx * s);
            let gap = |d: f64, h: f64| (d.abs() - h).max(0.);
            let away = gap(u, half[0]).hypot(gap(v, half[1]));
            let over = c[2] - half[2] >= z + 1.8 || c[2] + half[2] <= z + 0.15;
            over || away >= 0.35
        })
    }
}

#[test]
fn every_style_has_a_free_way_through_side_and_end_walls() {
    for style in STYLES {
        let text = script(
            &format!("style={style}"),
            "room Mid 8,8,4\nroom East 6,6,4 right=Mid\nroom West 6,6,4 left=Mid\nroom North 6,6,4 behind=Mid gap=2",
        );
        let (walls, scene) = Walls::of(&text);
        for x in -100..=100 {
            let x = x as f64 * 0.1;
            assert!(walls.free([x, 0., 0.]), "{style} x={x}");
        }
        for y in -48..=100 {
            let y = y as f64 * 0.1;
            assert!(walls.free([0., y, 0.]), "{style} y={y}");
        }
        // A wall is still a wall beside the doorway.
        assert!((0..60).any(|i| !walls.free([i as f64 * 0.1, 2.5, 0.])));
        for name in ["Mid", "East", "West", "North", "entrance"] {
            assert!(scene.contains(&format!(
                "[node name=\"{name}\" type=\"Marker3D\" parent=\"Rooms/B\"]"
            )));
        }
    }
}

#[test]
fn walls_touch_without_a_gap_and_have_no_window_to_a_neighbour() {
    for style in STYLES {
        let rooms = "room A 6,6,4\nroom B 6,6,4 right=A";
        let text = unpack(&script(&format!("style={style}"), rooms));
        let far = zone(&text, "B")[0];
        // Both walls between two rooms of 6 m.
        let thick = 0.5 * (far - 6.);
        assert!((0.1..=1.3).contains(&thick), "{style} {thick}");
        let glass = unpack(&script(&format!("style={style} glass=true"), rooms));
        let glass = glass
            .lines()
            .filter(|l| l.starts_with("put ") && l.contains("Glass"));
        for l in glass {
            let x: f64 = l.split([' ', ',']).nth(2).unwrap().parse().unwrap();
            assert!(!(2.9..far - 2.9).contains(&x), "{style} {l}");
        }
    }
}

#[test]
fn rooms_of_one_style_share_their_models() {
    let mut rooms = String::from("room R0 8,8,4");
    for i in 1..20 {
        let side = if i % 5 == 0 { "behind" } else { "right" };
        let of = if i % 5 == 0 { i - 5 } else { i - 1 };
        rooms += &format!("\nroom R{i} 8,8,4 {side}=R{of}");
    }
    for style in ["castle", "station"] {
        let text = script(&format!("style={style}"), &rooms);
        let few = check(&script(
            &format!("style={style}"),
            "room R0 8,8,4\nroom R1 8,8,4 right=R0",
        ));
        let many = check(&text);
        let models = |v: &Value| v["models"].as_u64().unwrap();
        assert!(models(&many) < models(&few) + 40, "{style} {many}");
        assert!(many["colliders"].as_u64().unwrap() < 4000, "{many}");
        assert_eq!(unpack(&text), unpack(&text));
    }
}

/// The lines of the first model whose name ends like this.
fn model(plain: &str, part: &str) -> String {
    let named = |l: &&str| {
        let name = l.strip_prefix("model ").and_then(|l| l.split(' ').next());
        name.is_some_and(|n| n.ends_with(part))
    };
    let lines = plain.lines().skip_while(|l| !named(l)).skip(1);
    lines.take_while(|l| *l != "end").collect()
}

#[test]
fn every_style_has_its_own_rail_in_the_same_box() {
    let rooms = "room Low 7,9,3\nroom Up 7,9,3 above=Low";
    let mut seen = BTreeSet::new();
    for style in STYLES {
        let rough = script(&format!("style={style}"), rooms);
        let text = rough.replace("quality blockout\n", "");
        let rail = model(&unpack(&text), "Rail");
        // Their shapes differ, not just the names of the materials.
        let shapes: Vec<_> = rail
            .split_whitespace()
            .filter(|w| !w.starts_with("Th"))
            .collect();
        assert!(seen.insert(shapes.join(" ")), "{style} shares its rail");
        if ["temple", "desert", "industrial", "station"].contains(&style) {
            continue;
        }
        // One box each beside and before the opening, 4 cm longer at each end.
        let (_, scene) = Walls::of(&text);
        let boxes: Vec<Vec<f64>> = scene
            .lines()
            .filter_map(|l| l.strip_prefix("size = Vector3(")?.strip_suffix(')'))
            .map(|l| l.split(", ").map(|v| v.parse().unwrap()).collect())
            .collect();
        for long in [4.66, 1.46] {
            let same = |b: &&Vec<f64>| {
                let near = |i: usize, v: f64| (b[i] - v).abs() < 2e-3;
                near(0, long) && near(1, 1.045) && near(2, 0.1)
            };
            assert_eq!(boxes.iter().filter(same).count(), 1, "{style} {long}");
        }
    }
}

#[test]
fn stairs_of_a_timber_house_are_wood() {
    // Short rooms get stairs with a landing.
    for (style, wood, stone) in [
        ("timber", "ThTimberBoard", "ThTimberStone"),
        ("nordic", "ThNordicWall", "ThNordicStone"),
    ] {
        for rooms in [
            "room Low 7,9,3\nroom Up 7,9,3 above=Low",
            "room Low 6,5,3\nroom Up 6,5,3 above=Low",
        ] {
            let rough = script(&format!("style={style}"), rooms);
            for text in [rough.replace("blockout", "standard"), rough] {
                let plain = unpack(&text);
                for part in ["Flight", "Landing"] {
                    assert!(!model(&plain, part).contains(stone), "{style} {part}");
                }
                assert!(model(&plain, "Flight").contains(wood), "{style}");
            }
        }
    }
}

#[test]
fn free_sides_of_stairs_are_built_like_the_style() {
    for style in STYLES {
        let rooms = "room Up 9,11,4\nroom Low 8,8,4 under=Up";
        let text = script(&format!("style={style}"), rooms).replace("blockout", "standard");
        let plain = unpack(&text);
        let sides = plain
            .lines()
            .filter(|l| l.starts_with("put B") && l.split(' ').nth(1).unwrap().contains("Side"));
        assert!(sides.count() >= 3, "{style}");
        let body = model(&plain, "Side");
        assert!(body.matches("  ").count() > 12, "{style}");
        // The boxes belong to the steps alone.
        let boxed = |l: &str| l.contains("Side") && l.contains("colliders");
        let mut models = plain.lines().filter(|l| l.starts_with("model B"));
        assert!(!models.any(boxed), "{style}");
        // Landing and foot of the second flight keep their whole boxes.
        let starts: Vec<[f64; 2]> = plain
            .lines()
            .filter(|l| l.starts_with("put B") && l.split(' ').nth(1).unwrap().contains("Flight"))
            .map(|l| {
                let mut at = l.split([' ', ',']).skip(2).map(|v| v.parse().unwrap());
                [at.next().unwrap(), at.next().unwrap()]
            })
            .collect();
        let [first, second] = starts[..] else {
            panic!("{style} {starts:?}");
        };
        let wide = second[0] - first[0];
        let (walls, _) = Walls::of(&text);
        let boxed = |x: f64, long: bool| {
            walls.0.iter().any(|(at, half, _)| {
                let hit = (at[0] + half[0] - second[0]).abs() < 0.03;
                let deep = if long { 2.5..4. } else { 0.8..1.4 };
                hit && half[2] > 0.8
                    && (2. * half[0] - x).abs() < 0.21
                    && deep.contains(&(2. * half[1]))
            })
        };
        assert!(boxed(wide, false), "{style} landing");
        assert!(boxed(0.5 * wide, true), "{style} foot");
    }
}

#[test]
fn bowls_of_embers_light_the_aisles_of_a_dwarven_hall() {
    let text =
        |size: &str| format!("world T seed=4\nbuilding B style=dwarven\nroom A {size}\nend\n");
    let hall = unpack(&text("12,18,8"));
    assert_eq!(model(&hall, "NookL").matches("  glow ").count(), 1);
    // The lamps reach every corner of a room without piers.
    assert!(!unpack(&text("6,7,4")).contains("  glow "));
    // They count as lamps, and a dark hall stays dark.
    assert!(!unpack(&text("12,18,8 lamps=0")).contains("  glow "));
    let mut many = text("12,18,8 furnish=tavern");
    for i in 1..12 {
        let (side, of) = if i % 4 > 0 {
            ("right", i - 1)
        } else {
            ("behind", i - 4)
        };
        many = many.replace("room A", "room R0").replace(
            "\nend",
            &format!("\nroom R{i} 12,18,8 {side}=R{of} furnish=tavern\nend"),
        );
    }
    let lit = check(&many)["lamps"]["glow"].as_u64().unwrap();
    // No hall goes without, also beyond the 160 lamps of earlier versions.
    let one = check(&text("12,18,8 furnish=tavern"))["lamps"]["glow"]
        .as_u64()
        .unwrap();
    assert!(lit > 160 && lit >= 10 * one, "{lit} {one}");
}

#[test]
fn dwarven_corners_are_pale_and_leave_doorways_free() {
    let one = "world T seed=4\nbuilding B style=dwarven\nroom Main 9,12,4.5\nend\n";
    let count = |text: &str| {
        let plain = unpack(text);
        assert!(model(&plain, "NookL").contains("ThDwarvenTrim"));
        let puts = plain.lines().filter(|l| l.starts_with("put BDwarvenNook"));
        puts.count()
    };
    assert_eq!(count(one), 4);
    // A doorway right beside a corner takes the place of its stones.
    let side = one.replace("end\n", "room Side 6,4,3.4 right=Main shift=4\nend\n");
    assert!(count(&side) < 8, "{}", count(&side));
}

#[test]
fn underworld_end_walls_carry_bones() {
    let text = "world T seed=4\nhall 8,12,4 style=underworld doors=1\n";
    let plain = unpack(text);
    for part in ["Gate", "Back"] {
        let body = model(&plain, part);
        assert!(body.matches("tube ThUnderworldBone").count() >= 6, "{part}");
    }
    assert!(!model(&plain, "Door").contains("tube"));
}

/// The horns of an open hall would come through the floor of a room above it,
/// and furniture then closes the ways between them.
#[test]
fn underworld_ribs_end_below_the_room_above() {
    let low = unpack(&script(
        "style=underworld",
        "room A 9,12,4\nroom K 7,9,3 under=A",
    ));
    let ribs = low
        .lines()
        .find(|l| l.contains("Claw") && l.contains(",-3.6 "));
    let name = ribs.expect("ribs of the cellar").split(' ').nth(1).unwrap();
    let from = low.find(&format!("model {name}\n")).unwrap();
    let body = &low[from..from + low[from..].find("\nend").unwrap()];
    let heights = body
        .split([' ', '|', '\n'])
        .filter(|p| p.split(',').count() == 3)
        .filter_map(|p| p.split(',').nth(2)?.parse::<f64>().ok());
    let top = heights.fold(0., f64::max);
    assert!((2.9..3.1).contains(&top), "{top}");
    for seed in 1..=4 {
        let text = format!(
            "world T seed={seed}\nquality blockout\nbuilding B style=underworld furnish=auto\n\
             room A 7.6,13,4.9 furnish=kitchen\nroom K 6.5,7.2,4.1 under=A furnish=store\n\
             room O 6.9,11.4,2.8 above=A furnish=kitchen\n\
             room N 7.2,6.6,2.8 right=A furnish=store\nend\n"
        );
        let v = check(&text);
        assert!(v.get("hints").is_none(), "{seed}: {}", v["hints"]);
    }
}

#[test]
fn stairs_lead_through_the_ceiling() {
    let text = script(
        "style=castle",
        "room Hall 9,10,4\nroom Attic 9,10,3 above=Hall\nroom Cellar 8,9,3 under=Hall",
    );
    let (walls, scene) = Walls::of(&text);
    assert_eq!(
        scene.matches("type=\"ConvexPolygonShape3D\"").count(),
        2,
        "one flight each"
    );
    let plain = unpack(&text);
    assert!((zone(&plain, "Attic")[2] - 4.6).abs() < 1e-6);
    assert!((zone(&plain, "Cellar")[2] + 3.6).abs() < 1e-6);
    // Free places on every floor.
    for z in [-3.6, 0., 4.6] {
        let any =
            (-35..35).any(|x| (-35..35).any(|y| walls.free([x as f64 * 0.1, y as f64 * 0.1, z])));
        assert!(any, "{z}");
    }
    assert!(plain.contains(" ramp=true"));
}

/// Stairs to a smaller room keep the line from the door through the larger one
/// free, whether they lead down or up.
#[test]
fn stairs_stay_out_of_the_line_from_the_door() {
    for (style, rooms) in [
        (
            "castle",
            "room Hall 14,22,9\nroom Side 8,9,4 right=Hall\nroom Cellar 9,9,4 under=Hall",
        ),
        ("elven", "room Hall 13,20,7\nroom Cellar 8,8,3.4 under=Hall"),
        ("stone", "room Hall 12,18,4\nroom Cellar 8,8,4 under=Hall"),
        (
            "timber",
            "room Hall 12,16,3.4\nroom Chamber 8,8,3 above=Hall",
        ),
    ] {
        let (walls, _) = Walls::of(&script(&format!("style={style}"), rooms));
        for y in -60..=60 {
            for x in [-0.6, 0., 0.6] {
                let at = [x, y as f64 * 0.1, 0.];
                assert!(walls.free(at), "{style} {at:?}");
            }
        }
    }
}

/// A width in the script is never made smaller for a better place.
#[test]
fn stairs_keep_the_width_of_the_script() {
    let rooms = "room Hall 14,22,9\nroom Cellar 9,9,4 under=Hall";
    let width = |door: &str| {
        let plain = unpack(&script("style=castle", &format!("{rooms}{door}")));
        let flight = model(&plain, "Flight").to_owned();
        let size = flight.lines().find_map(|l| l.trim().strip_prefix("box "));
        let size = size.unwrap().split(' ').nth(2).unwrap();
        size.split(',').next().unwrap().parse::<f64>().unwrap()
    };
    assert_eq!(width(""), 1.);
    assert_eq!(width(" door=1.2"), 1.2);
}

/// The better place for the stairs of one floor may not take the only one of
/// the next, and an opening that nearly meets a slab still gets cut.
#[test]
fn better_stairs_never_break_a_building() {
    for (seed, head, rooms) in [
        (
            6678,
            "style=castle yaw=7",
            "room R0 8.4,6.9,5.7\nroom R1 10.3,10.9,4 under=R0 windows=none along=x\n\
             room R2 10.9,6,5.8 under=R1\nroom R3 10.2,10.3,5.8 left=R0 shift=-2.3\n\
             room R4 8.1,11.9,3.4 right=R0 roof=open\nentrance R1 front",
        ),
        (
            1794,
            "style=castle yaw=270",
            "room R0 6.5,6,5.5 roof=open\nroom R1 8.7,8.7,5.9 behind=R0 shift=1.3\n\
             room R3 5,7,3.4 left=R0 gap=3.2\nroom R4 6.1,5.1,3 under=R0 shift=.1",
        ),
    ] {
        let text = script(head, rooms)
            .replace("seed=4", &format!("seed={seed}"))
            .replace("quality blockout", "quality standard");
        assert_eq!(check(&text)["ok"], true, "{seed}");
    }
}

#[test]
fn furniture_and_the_whole_house_turn_together() {
    let text = "world T\nbuilding B at=10,20,1 yaw=90\nroom A 6,6,3\nroom C 6,4,3 right=A\nend\nmodel Box\nbox Stone 0,0,.5 1,1,1\nend\nput Box 1,2 in=C yaw=10\n";
    let plain = unpack(text);
    let [x, y, z] = zone(&plain, "C");
    assert!((x - 10.).abs() < 1e-4 && y > 26. && z == 1., "{x} {y} {z}");
    let line = plain.lines().find(|l| l.starts_with("put Box ")).unwrap();
    let w: Vec<_> = line.split(' ').collect();
    let p: Vec<f64> = w[2].split(',').map(|v| v.parse().unwrap()).collect();
    assert!(
        (p[0] - 8.).abs() < 1e-4 && (p[1] - y - 1.).abs() < 1e-4,
        "{line}"
    );
    assert_eq!(w[3], "yaw=100");
}

#[test]
fn faults_name_the_line_and_both_rooms() {
    for (rooms, line, words) in [
        (
            "room A 6,6,3\nroom B 6,6,3 right=A\nroom C 6,6,3 right=A",
            6,
            &["B", "C", "overlap"][..],
        ),
        (
            "room A 6,6,3\nroom B 6,6,3 right=A door=none",
            5,
            &["B", "A", "no way"],
        ),
        ("room A 6,6,3\nroom B 6,6,3 right=Hall", 5, &["Hall"]),
        ("room A 6,6,3\nroom B 6,6,3", 5, &["B", "right="]),
        ("room A 6,6,3\nroom A 6,6,3 right=A", 5, &["A"]),
        ("room entrance 6,6,3", 4, &["entrance"]),
        (
            "room A 6,6,3\nroom B 6,6,3 right=A shift=9",
            5,
            &["A", "B", "shift"],
        ),
        (
            "room A 6,6,3\nroom B 6,6,3 right=A\nroom C 6,6,3 right=B\nlink A C",
            7,
            &["A", "C", "corridor"],
        ),
        ("room A 6,6,3\nwindow A", 5, &["room"]),
        ("room A 6,6,3 style=gothic", 4, &["castle"]),
    ] {
        let v = fails(rooms);
        assert_eq!(v["line"], line, "{rooms}\n{v}");
        let why = v["message"].as_str().unwrap();
        for w in words {
            assert!(why.contains(w), "{rooms}\n{why}");
        }
    }
    let v: Value = serde_json::from_str(&raw(
        &["script", "-", "--check"],
        "world T\nbuilding B\nroom A 6,6,3\n",
        false,
    ))
    .unwrap();
    assert_eq!(v["line"], 2);
}

#[test]
fn a_corridor_joins_rooms_that_do_not_touch() {
    let rooms = "room A 6,6,3\nroom B 6,6,3 right=A gap=8 door=none shift=6\ncorridor A B";
    let plain = unpack(&script("", rooms));
    let ways: BTreeSet<_> = plain
        .lines()
        .filter(|l| l.starts_with("zone B A-B"))
        .collect();
    assert!(!ways.is_empty(), "{plain}");
    assert!(
        fails(&rooms.replace("\ncorridor A B", ""))["message"]
            .as_str()
            .unwrap()
            .contains('B')
    );
}

#[test]
fn many_rooms_stay_within_the_lights_of_a_scene() {
    let mut rooms = String::from("room R0 8,16,4");
    for i in 1..9 {
        rooms += &format!("\nroom R{i} 8,16,4 right=R{}", i - 1);
    }
    let plain = unpack(&script("style=timber", &rooms)) + "";
    let lights = plain.lines().filter(|l| l.starts_with("light ")).count();
    // Every room has light, and a picture takes 256 lamps.
    assert!((9..=160).contains(&lights), "{lights}");
}

#[test]
fn deep_styles_have_an_outside_with_every_roof() {
    for style in ["dwarven", "underworld"] {
        for roof in ["beams", "vault", "pitched", "flat", "open"] {
            let rooms = "room Hall 9,12,6\nroom East 5,6,3.4 right=Hall along=x\nroom Side 7,9,3 left=Hall shift=1 roof=beams\nroom Top 7,9,3 above=Side roof=beams\nentrance Hall front";
            let head = format!("style={style} roof={roof} windows=tall");
            let text = script(&head, rooms).replace("blockout", "standard");
            let all = unpack(&text);
            assert_eq!(all, unpack(&text), "{style} {roof}");
            let has = |part: &str| {
                all.lines()
                    .any(|l| l.starts_with("model ") && l.contains(part))
            };
            assert!(has("Facade") && has("Corner"), "{style} {roof}");
            // The tower is covered in any case.
            assert!(has("RoofOut") && has("GableOut"), "{style} {roof}");
            assert!(check(&text)["models"].as_u64().unwrap() < 256);
        }
    }
}

#[test]
fn deep_styles_keep_doors_free_in_full_detail() {
    for style in ["dwarven", "underworld"] {
        let rooms = "room Mid 8,8,4\nroom East 6,6,4 right=Mid\nroom North 6,6,4 behind=Mid";
        let text = script(&format!("style={style} roof=beams"), rooms);
        let (walls, _) = Walls::of(&text.replace("blockout", "standard"));
        for i in -80..=100 {
            let y = i as f64 * 0.1;
            assert!(walls.free([0., y, 0.]), "{style} y={y}");
            let x = y.max(0.);
            assert!(walls.free([x, 0., 0.]), "{style} x={x}");
        }
    }
}

#[test]
fn a_doorway_leaves_the_whole_ceiling() {
    // Small ornaments of a ceiling once counted as things in the way.
    for style in STYLES {
        let rooms = "room A 8,8,4\nroom C 8,8,4 behind=A";
        let text = unpack(&script(&format!("style={style}"), rooms));
        let roof = |low: f64, high: f64| {
            let puts = text.lines().filter_map(|l| l.strip_prefix("put "));
            puts.filter(|l| l.split(' ').next().unwrap().contains("Roof"))
                .filter(|l| {
                    let at = l.split(' ').nth(1).unwrap();
                    let y: f64 = at.split(',').nth(1).unwrap().parse().unwrap();
                    low < y && y < high
                })
                .count()
        };
        assert_eq!(roof(-4.1, 3.9), roof(4.2, 14.), "{style}");
    }
}

#[test]
fn every_floor_keeps_its_slabs_up_to_a_stair() {
    for style in STYLES {
        let rooms = "room Hall 9,12,5\nroom Cellar 7,8,3 under=Hall";
        let text = script(&format!("style={style}"), rooms).replace("blockout", "standard");
        let plain = unpack(&text);
        let mut cuts = 0;
        for model in plain.split("\nmodel ").skip(1) {
            let body = model.split("\nend").next().unwrap();
            let name = body.split_whitespace().next().unwrap();
            assert!(!name.contains("Patch"), "{style} {name}");
            cuts += usize::from(body.contains("\n  cut "));
        }
        assert!(cuts > 0, "{style}");
        assert_eq!(check(&text)["ok"], true, "{style}");
    }
}
