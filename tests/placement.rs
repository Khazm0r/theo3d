//! Grids, rings, repeated blocks and placements beside another copy.
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

fn raw(args: &[&str], src: &str, ok: bool) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_theo"))
        .args(args)
        .env("THEO_JOBS", "3")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    input.write_all(src.as_bytes()).unwrap();
    drop(input);
    let out = child.wait_with_output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.success(), ok, "{src}\n{text}");
    text
}
fn expand(src: &str) -> Value {
    serde_json::from_str(&raw(&["script", "-", "--expand"], src, true)).unwrap()
}
fn fails(src: &str) -> Value {
    serde_json::from_str(&raw(&["script", "-", "--check"], src, false)).unwrap()
}

struct Copy {
    id: String,
    at: [f64; 3],
    yaw: f64,
    scale: f64,
}
fn copies(world: &Value) -> Vec<Copy> {
    let list = world["place"].as_array().unwrap().iter();
    list.map(|p| Copy {
        id: p["id"].as_str().unwrap().into(),
        at: serde_json::from_value(p["at"].clone()).unwrap(),
        yaw: p["yaw"].as_f64().unwrap_or(0.),
        scale: p["scale"].as_f64().unwrap_or(1.),
    })
    .collect()
}
fn same(a: &str, b: &str) {
    let (a, b) = (copies(&expand(a)), copies(&expand(b)));
    assert_eq!(a.len(), b.len());
    for (a, b) in a.iter().zip(&b) {
        assert_eq!((&a.id, a.scale), (&b.id, b.scale));
        let turn = (a.yaw - b.yaw).rem_euclid(360.);
        assert!(turn.min(360. - turn) < 1e-6, "{} {}", a.yaw, b.yaw);
        for k in 0..3 {
            assert!((a.at[k] - b.at[k]).abs() < 1e-6, "{:?} {:?}", a.at, b.at);
        }
    }
}

type Box3 = [[f64; 3]; 2];
/// Bounds of the built prototypes, measured by the export.
fn sizes(src: &str) -> BTreeMap<String, Box3> {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out");
    raw(&["script", "-", "-o", out.to_str().unwrap()], src, true);
    let text = fs::read(out.join("world.json")).unwrap();
    let report: Value = serde_json::from_slice(&text).unwrap();
    let list = report["prototypes"].as_array().unwrap().iter();
    list.map(|p| {
        let bounds = serde_json::from_value(p["bounds"].clone()).unwrap();
        (p["id"].as_str().unwrap().to_owned(), bounds)
    })
    .collect()
}
/// Box of a copy in metres along the axes of another one. Relative turns
/// here are quarter turns, so the box stays exact.
fn seen(copy: &Copy, from: &Copy, size: Box3) -> Box3 {
    let turn = |p: [f64; 3], deg: f64| {
        let (s, c) = deg.to_radians().sin_cos();
        [c * p[0] - s * p[1], s * p[0] + c * p[1], p[2]]
    };
    let mut b = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
    for i in 0..8 {
        let corner = [0, 1, 2].map(|k| size[i >> k & 1][k] * copy.scale);
        let p = turn(corner, copy.yaw);
        let p = turn([0, 1, 2].map(|k| p[k] + copy.at[k] - from.at[k]), -from.yaw);
        for k in 0..3 {
            b[0][k] = b[0][k].min(p[k]);
            b[1][k] = b[1][k].max(p[k]);
        }
    }
    b
}
fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 2e-6, "{a} instead of {b}");
}
/// The gap along +X between two copies, the rest centred on a common base.
fn beside(a: &Copy, b: &Copy, size: [Box3; 2], gap: f64) {
    let a_box = seen(a, a, size[0]);
    let b_box = seen(b, a, size[1]);
    close(b_box[0][0] - a_box[1][0], gap);
    close(b_box[0][1] + b_box[1][1], a_box[0][1] + a_box[1][1]);
    close(b_box[0][2], a_box[0][2]);
}

const MODELS: &str = "world Place seed=5
model Crate
 box Bark .3,-.2,.5 1,.6,.8
end
model Tall
 box Stone 0,.4,1.4 .5,.9,3
 orb Gold .1,0,3 .3,.3,.3
end
model Drum
 cylinder Bronze 0,0,.5 .5 1 sides=64
end
";

#[test]
fn grids_and_rings_equal_single_placements() {
    let with = |s: &str| format!("{MODELS}put Crate 0,0\nput Tall 9,0\nput Drum -9,0\n{s}");
    same(
        &with("grid Crate 3,2 5,6,1 2,1.5 yaw=20 scale=.5"),
        &with("row Crate 3 5,6,1 2,0 yaw=20 scale=.5\nrow Crate 3 5,7.5,1 2,0 yaw=20 scale=.5"),
    );
    same(
        &with("grid Crate 3,2 5,6 2,1.5 center=true"),
        &with("grid Crate 3,2 3,5.25 2,1.5"),
    );
    same(
        &with("ring Drum 4 1,2,3 5 yaw=10"),
        &with(
            "put Drum 6,2,3 yaw=-80\nput Drum 1,7,3 yaw=10\nput Drum -4,2,3 yaw=100\nput Drum 1,-3,3 yaw=190",
        ),
    );
    // An open arc ends with a copy, a full one does not repeat its first.
    same(
        &with("ring Drum 3 0,0 2 from=-90 arc=180"),
        &with("put Drum 0,-2 yaw=180\nput Drum 2,0 yaw=-90\nput Drum 0,2"),
    );
    same(
        &with("ring Drum 1 0,0 2 arc=180"),
        &with("put Drum 0,2 yaw=0"),
    );
    // The front, -Y, looks at the middle.
    for p in copies(&expand(&with("ring Drum 7 0,0 5 from=13")))
        .iter()
        .skip(3)
    {
        let (s, c) = p.yaw.to_radians().sin_cos();
        close(p.at[0] + 5. * s, 0.);
        close(p.at[1] - 5. * c, 0.);
    }
}

#[test]
fn repeated_blocks_shift_turn_and_nest() {
    let row = "world A\nmodel Post at=1,0 yaw=5\nbox Bark 0,0,1 .2,.2,2\nend\nput Post 3,1";
    let block = |inner: &str| {
        format!("world A\n{inner}").replace(
            "@",
            "model Post at=1,0 yaw=5\nbox Bark 0,0,1 .2,.2,2\nend\nput Post 3,1",
        )
    };
    // A definition inside the block is made once.
    same(
        &block("repeat 3 by=0,4,.5 turn=90 # three\n @\nend"),
        &format!(
            "{row}\nput Post 0,5,.5 yaw=95\nput Post -1,7,.5 yaw=90\nput Post -1,8,1 yaw=185\nput Post -3,7,1 yaw=180"
        ),
    );
    same(
        &block("repeat 4 turn=90 about=1,1\n @\nend"),
        &format!(
            "{row}\nput Post 2,1 yaw=95\nput Post 1,3 yaw=90\nput Post 1,2 yaw=185\nput Post -1,1 yaw=180\nput Post 0,1 yaw=275\nput Post 1,-1 yaw=270"
        ),
    );
    same(
        &block("repeat 2 by=0,10\nrepeat 3 by=2,0\n @\nend\nput Post 0,-3\nend"),
        &format!(
            "{row}\nput Post 3,0 yaw=5\nput Post 5,1\nput Post 5,0 yaw=5\nput Post 7,1\nput Post 0,-3
put Post 1,10 yaw=5\nput Post 3,11\nput Post 3,10 yaw=5\nput Post 5,11\nput Post 5,10 yaw=5\nput Post 7,11\nput Post 0,7"
        ),
    );
    same(&block("repeat 1 by=1,0\n @\nend"), row);
}

#[test]
fn neighbours_keep_the_exact_gap_on_every_side() {
    let head = format!("{MODELS}put Tall 2,-3,.7 yaw=37 scale=1.7\nput Drum 0,0\nput Crate 0,0\n");
    let size = sizes(&head);
    for (own, scale) in [(0, 1.), (90, 0.6), (-90, 2.3)] {
        for side in ["right", "left", "front", "behind", "on", "under"] {
            let line = format!("put Crate {side}=Tall gap=.13 yaw={own} scale={scale}");
            let world = expand(&format!("{head}{line}"));
            let list = copies(&world);
            let (tall, crate_) = (&list[0], &list[3]);
            let a = seen(tall, tall, size["Tall"]);
            let b = seen(crate_, tall, size["Crate"]);
            let (axis, up) = match side {
                "right" => (0, true),
                "left" => (0, false),
                "front" => (1, false),
                "behind" => (1, true),
                "on" => (2, true),
                _ => (2, false),
            };
            let gap = if up {
                b[0][axis] - a[1][axis]
            } else {
                a[0][axis] - b[1][axis]
            };
            close(gap, 0.13);
            for k in 0..3 {
                if k == 2 && axis != 2 {
                    close(b[0][2], a[0][2]);
                } else if k != axis {
                    close(b[0][k] + b[1][k], a[0][k] + a[1][k]);
                }
            }
            // shift follows the axes of the target.
            let moved = copies(&expand(&format!("{head}{line} shift=.5,-1,2")));
            let c = seen(&moved[3], tall, size["Crate"]);
            for (k, by) in [0.5, -1., 2.].into_iter().enumerate() {
                close(c[0][k] - b[0][k], by);
            }
        }
    }
    // A round model does not gain a gap by turning.
    let v = copies(&expand(&format!("{head}put Drum right=Drum yaw=45")));
    close(v[3].at[0], 1.);
}

#[test]
fn chains_numbers_and_units_agree() {
    let m = format!(
        "{MODELS}put Drum 0,5\nput Tall 0,9
put Crate 1,2 yaw=30\nput Crate right=Crate gap=.1\nput Crate right=Crate gap=.1
put Drum on=Crate:2 scale=.4 shift=.1,-.05\nput Drum behind=Crate:1 yaw=15"
    );
    let v = copies(&expand(&m));
    let size = sizes(&m);
    for i in [2, 3] {
        beside(&v[i], &v[i + 1], [size["Crate"]; 2], 0.1);
        assert_eq!(v[i + 1].yaw, 30.);
    }
    assert_eq!(v[6].yaw, 45.);
    let placed = m.split_once("put Drum 0,5").unwrap();
    let cm = format!(
        "{}unit cm\nput Drum 0,500{}",
        placed.0,
        (placed.1)
            .replace("0,9", "0,900")
            .replace("1,2 yaw", "100,200 yaw")
            .replace("gap=.1", "gap=10")
            .replace("shift=.1,-.05", "shift=10,-5")
    );
    assert_eq!(expand(&m), expand(&cm));
    let extra = "grid Drum 2,3 1,2 3,4 center=true\nring Drum 5 1,1 4\nrepeat 3 by=1,2 turn=30 about=2,1\nput Drum 7,7\nend";
    let short = "unit cm\ngrid Drum 2,3 100,200 300,400 center=true\nring Drum 5 100,100 400\nrepeat 3 by=100,200 turn=30 about=200,100\nput Drum 700,700\nend";
    assert_eq!(
        expand(&format!("{m}\n{extra}")),
        expand(&format!("{m}\n{short}"))
    );
    // A move before the reference counts.
    let v = copies(&expand(&format!(
        "{m}\nmove Tall 1 0,0,3 factor=2\nput Crate right=Tall"
    )));
    beside(&v[1], &v[7], [size["Tall"], size["Crate"]], 0.);
}

#[test]
fn every_kind_of_model_can_be_a_neighbour() {
    let mut big = "model Big\n".to_owned();
    for i in 0..300 {
        big.push_str(&format!("box Stone {},0,.5 .08,.5,1\n", i as f64 * 0.1));
    }
    let program = json!({"model":{"v":1,"parts":[{"id":"a","shape":{"box":[1,2,3]},"ops":[{"move":[1,2,3]}]}]}});
    let src = format!(
        "world Kinds seed=3\nquality blockout\n{big}end
program Bit b2;c.5 4;-\nproto Raw {program}\nasset Fir pine height=4
put Big 0,0 yaw=20\nput lamp right=Big gap=.2\nput Fir right=lamp gap=.2
put Bit right=Fir gap=.2\nput Raw right=Bit gap=.2\nput rock right=Raw gap=.2"
    );
    let v = copies(&expand(&src));
    let mut size = sizes(&src);
    assert!(size["Big__2"][1][0] > size["Big"][1][0]);
    size.get_mut("Big").unwrap()[1][0] = size["Big__2"][1][0];
    let one: Vec<_> = v.iter().filter(|p| p.id != "Big__2").collect();
    assert_eq!(one.len(), 6);
    for p in one.windows(2) {
        beside(p[0], p[1], [size[&p[0].id], size[&p[1].id]], 0.2);
    }
}

#[test]
fn copies_of_a_block_keep_relations_despite_variants() {
    let src = "world Many seed=8
model Stone variants=4
 boulder Stone .5,.6,.4
end
model Post
 box Bark 0,0,1 .2,.2,2
end
repeat 9 by=0,3 turn=10
 put Stone 0,0 yaw=10
 put Post right=Stone gap=.05
 put Stone right=Post gap=.05 scale=1.4
end";
    let v = copies(&expand(src));
    let size = sizes(src);
    let kinds: std::collections::BTreeSet<_> = v.iter().map(|p| &p.id).collect();
    assert_eq!(kinds.len(), 5);
    for group in v.chunks(3) {
        for p in group.windows(2) {
            beside(&p[0], &p[1], [size[&p[0].id], size[&p[1].id]], 0.05);
        }
    }
}

#[test]
fn neighbours_on_terrain_follow_it() {
    let head = format!(
        "{}ground first=-1,-1 grid=2,2 size=24 cells=12 relief=3\n",
        MODELS
    );
    let src = format!(
        "{head}repeat 3 by=5,4\nput Crate -6,-5,.1 snap=true\nput Tall right=Crate gap=.1\nput Drum on=Crate\nput Drum right=Crate snap=false\nend"
    );
    let world = expand(&src);
    for p in world["place"].as_array().unwrap().chunks(4) {
        assert_eq!(p[1]["snap"], true);
        assert!(p[2].get("snap").is_none() && p[3].get("snap").is_none());
    }
    // The drum lies on the crate as built.
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out");
    raw(&["script", "-", "-o", out.to_str().unwrap()], &src, true);
    let data = fs::read(out.join("placements.bin")).unwrap();
    let built: Vec<_> = data
        .chunks_exact(20)
        .map(|row| [0, 1, 2].map(|k| f32::from_le_bytes(row[4 * k..4 * k + 4].try_into().unwrap())))
        .collect();
    let height = |at: &Value| {
        let near = |p: &&[f32; 3]| {
            (0..2).all(|k| (f64::from(p[k]) - at[k].as_f64().unwrap()).abs() < 1e-5)
        };
        f64::from(built.iter().find(near).unwrap()[2])
    };
    let mut heights = vec![];
    for p in world["place"].as_array().unwrap().chunks(4) {
        let ground = height(&p[0]["at"]);
        close(p[2]["at"][2].as_f64().unwrap(), ground + 0.9);
        close(p[3]["at"][2].as_f64().unwrap(), ground + 0.1);
        heights.push(ground);
    }
    assert!((heights[0] - heights[1]).abs() > 0.05);
    let late = src.replace("ground first", "# ground first");
    let e = fails(&late);
    assert_eq!(e["line"], 16);
    assert!(e["message"].as_str().unwrap().contains("ground"));
}

#[test]
fn catalog_shorthand_and_libraries_work_inside_blocks() {
    let head = "world Yard seed=2\nquality blockout\n";
    let short = format!(
        "{head}grid rock 2,2 0,0 3,3\nring lamp 5 0,0 9\nrepeat 2 by=0,30\nput oak 20,0\nprefab Lodge lodge at=30,0\nput rock right=Lodge gap=1\nend"
    );
    let v = copies(&expand(&short));
    assert_eq!(v.len(), 4 + 5 + 2 * v.iter().skip(9).count().div_ceil(2));
    assert_eq!(v.iter().filter(|p| p.id == "rock").count(), 6);
    assert_eq!(v.iter().filter(|p| p.id == "Lodge").count(), 2);
    let plain = raw(&["script", "-", "--unpack"], &short, true);
    assert!(plain.contains("repeat 2"));
    assert_eq!(expand(&short), expand(&plain));

    let dir = tempfile::tempdir().unwrap();
    let path = |name: &str| dir.path().join(name).to_str().unwrap().to_owned();
    fs::write(
        path("kit.thlib"),
        "theolib 1\nmodel Post unit=cm\n box Bark 0,0,100 20,20,200\nend\n",
    )
    .unwrap();
    let scene = "world Fence\nunit cm\nrepeat 5 by=200,0\nuse Post as=Pole at=0,50\nmodel Rail\nbox Bark 0,0,5 180,4,10\nend\nput Rail right=Pole shift=0,0,90\nend";
    fs::write(path("fence.ths"), scene).unwrap();
    let kit = ["--library", &path("kit.thlib")];
    let args = ["script", &path("fence.ths"), "--expand", kit[0], kit[1]];
    let world: Value = serde_json::from_str(&raw(&args, "", true)).unwrap();
    let v = copies(&world);
    assert_eq!(v.len(), 10);
    assert_eq!(v[9].at, [9., 0.5, 0.9]);
    // Splitting verifies that the shared parts rebuild the same world.
    let args = ["library", "split", &path("fence.ths"), "-o", &path("split")];
    raw(&[&args[..], &kit[..]].concat(), "", true);
    let text = fs::read_to_string(Path::new(&path("split")).join("scene.ths")).unwrap();
    assert!(text.contains("repeat 5 by=200,0") && text.contains("use Rail"));
}

#[test]
fn an_open_session_measures_changed_models_again() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("a.ths");
    let base = format!("{MODELS}put Tall 0,0\nput Drum 5,0\nput Crate right=Tall\n");
    fs::write(&file, &base).unwrap();
    let edits = [["1.4 .5,.9,3", "1.4 1.5,.9,3"], ["Tall 0,0", "Tall 1,0"]];
    let input: String = edits
        .iter()
        .map(|e| json!({"replace":e}).to_string() + "\n")
        .collect();
    let out = dir.path().join("out");
    let args = [
        "script",
        file.to_str().unwrap(),
        "-i",
        "-o",
        out.to_str().unwrap(),
    ];
    let replies = raw(&args, &input, true);
    assert_eq!(replies.lines().count(), 3);
    let mut src = base;
    for (i, [a, b]) in edits.iter().enumerate() {
        src = src.replace(a, b);
        let fresh = dir.path().join(format!("fresh{i}"));
        raw(&["script", "-", "-o", fresh.to_str().unwrap()], &src, true);
        let read = |d: &Path| fs::read(d.join("placements.bin")).unwrap();
        assert!(read(&fresh) == read(&out.join(format!("{:04}", i + 1))));
    }
}

#[test]
fn the_market_example_and_the_capability_report_agree() {
    let v = raw(
        &["script", "-", "--check"],
        include_str!("../examples/script/market.ths"),
        true,
    );
    let v: Value = serde_json::from_str(&v).unwrap();
    assert_eq!((&v["instances"], v.get("hints")), (&json!(51), None));
    let info: Value = serde_json::from_str(&raw(&["info"], "", true)).unwrap();
    let list = &info["script_features"]["placement"];
    assert_eq!(*list, json!(["grid", "ring", "repeat", "relative"]));
}

#[test]
fn mistakes_are_explained_at_their_line() {
    for (code, line, why) in [
        ("put Crate right=Crate", 12, "place Crate before"),
        ("put Crate right=Barrel", 12, "define model Barrel"),
        (
            "put Crate 0,0\nput Crate right=Crate:2",
            13,
            "missing Crate placement 2",
        ),
        ("put Crate 0,0\nput Crate right=Crate:0", 13, "whole number"),
        (
            "put Crate 0,0\nput Crate 1,1 right=Crate",
            13,
            "a position or right=",
        ),
        (
            "put Crate 0,0\nput Crate right=Crate on=Crate",
            13,
            "not both",
        ),
        (
            "put Crate 0,0\nrow Crate 3 right=Crate",
            13,
            "works with put",
        ),
        (
            "put Crate 0,0\nput Crate on=Crate snap=true",
            13,
            "height comes from Crate",
        ),
        ("put Crate 0,0 gap=1", 12, "unexpected argument gap"),
        (
            "repeat 3 by=1,0\nput Crate 0,0",
            12,
            "missing end for repeat",
        ),
        (
            "repeat 3 by=1,0\nmodel Late\nbox Bark 0,0,0 1,1,1\nend",
            12,
            "missing end for repeat",
        ),
        ("repeat 3\nput Crate 0,0\nend", 12, "needs by="),
        ("repeat 3 by=1,0\nend", 12, "no placement"),
        (
            "repeat 3 by=1,0\nlight power=5\nend",
            13,
            "move light outside",
        ),
        (
            "repeat 3 by=1,0\nput lamp 0,0\nhall 9,9,5\nend",
            14,
            "move hall outside",
        ),
        ("repeat 0 by=1,0\nend", 12, "whole number"),
        ("put Crate 0,0\nend", 13, "end without model or repeat"),
        (
            "model Late\nrepeat 3 by=1,0\nend",
            13,
            "outside model blocks",
        ),
        ("grid Crate 3 0,0 1,1", 12, "two counts"),
        ("ring Crate 3 0,0", 12, "positive number"),
        ("ring Crate 3 0,0 2 arc=400", 12, "-360..360"),
        ("put Crate on=oak", 12, "place oak before using on=oak"),
        // The block is at fault, not its last line.
        (
            "repeat 3 by=900000,0\nput Crate 0,0\nend",
            12,
            "out of bounds",
        ),
        (
            "repeat 2 by=600000,0\nrepeat 2 by=600000,0\nput Crate 0,0\nend\nend",
            12,
            "out of bounds",
        ),
    ] {
        let v = fails(&format!("{MODELS}{code}"));
        assert_eq!(v["line"], line, "{code}: {v}");
        assert!(v["message"].as_str().unwrap().contains(why), "{code}: {v}");
    }
    // A broken neighbour is reported where it was made.
    let v = fails(
        "world A\nmodel Bad\nbox Bark 0,0,0 1,1,1\npart Bark {\"box\":[1,1]}\nend\nput Bad 0,0\nput Bad right=Bad",
    );
    assert!(v["line"] == 4 || v["line"] == 2, "{v}");
    // Limits hold for blocks inside blocks.
    let many = "repeat 500 by=1,0\nrepeat 500 by=0,1\nput Crate 0,0\nend\nend";
    assert_eq!(fails(&format!("{MODELS}{many}"))["max"], 200_000);
}

fn drums(count: usize) -> String {
    let drum = |i| {
        let shape = json!({"cylinder":{"radius":1,"height":1,"segments":2048}});
        let part = json!({"shape":shape,"ops":[{"rotate":[0,0,i]}]});
        format!("part Stone {part}\n")
    };
    (0..count).map(drum).collect()
}

#[test]
fn measured_models_share_the_triangles_of_a_world() {
    // Each one is allowed, all together are more than a world may store.
    // The finished world would notice this at the last definition, `Few`.
    let ball = "ico Stone 0,0,1 1,1,1 level=5 repeat=48 by=3,0,0";
    let many: String = (1..=9)
        .map(|i| format!("model Many{i}\n{ball}\nend\n"))
        .collect();
    let puts: String = (2..=9)
        .rev()
        .map(|i| format!("put Many{} on=Many{i}\n", i - 1))
        .collect();
    let src = format!(
        "world Full\n{many}model Few\n{}end\nput Few 0,0\nput Many9 on=Few\n{puts}",
        drums(4),
    );
    let v = raw(&["script", "-", "--expand"], &src, false);
    let v: Value = serde_json::from_str(&v).unwrap();
    assert_eq!(v["resource"], "world_triangles", "{v}");
    assert_eq!(v["model"], "Many1", "{v}");
    assert_eq!(v["max"], 8_000_000);
}

#[test]
fn a_cut_model_counts_with_what_is_left_of_it() {
    // The two balls need more triangles than remain beside `Row`.
    let src = "world Cut\nprogram Lens i1 5;i1 5@x1.9;&\nmodel Row\nico Stone 0,0,1 1,1,1 level=5 repeat=48 by=3,0,0\nend\nput Row 0,0\nput Lens right=Row gap=.1";
    let v: Value = serde_json::from_str(&raw(&["script", "-", "--check"], src, true)).unwrap();
    assert!(v["triangles"].as_u64().unwrap() > 983_040, "{v}");
}

#[test]
fn copies_beside_a_very_round_model_stay_cheap() {
    // The target is measured once, however many corners its outline has.
    let src = format!(
        "world Round\nmodel Disc\n{}end\nmodel Chip variants=2\nbox Stone 0,0,.1 .1,.1,.2\nend\nput Disc 0,0\nrepeat 20000 by=.00001,0\nput Chip on=Disc\nend",
        drums(4)
    );
    raw(&["script", "-", "--check"], &src, true);
}

#[test]
fn repeated_variants_count_as_placement_work() {
    // Two variants alternate, so every other copy of three is measured anew.
    let src = format!(
        "world Work\nmodel A variants=2\n{}end\nput A 0,0\nrepeat 16000 by=0,.001 turn=.01\nput A 0,0 yaw=7\nput A on=A\nput A on=A\nend",
        drums(4)
    );
    let v = fails(&src);
    assert_eq!(v["resource"], "placement_work", "{v}");
    assert_eq!(v["line"], 9, "{v}");
}
