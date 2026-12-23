//! Public boundary: the same procedure with a project binary on a fresh machine.
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::Path,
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
    if !text.is_empty() {
        child
            .stdin
            .take()
            .unwrap()
            .write_all(text.as_bytes())
            .unwrap();
    }
    let out = child.wait_with_output().unwrap();
    let result = String::from_utf8(out.stdout).unwrap();
    assert!(
        out.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(out.status.success(), ok, "{args:?} {result}");
    result
}
fn read(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path.join("review.json")).unwrap()).unwrap()
}
fn run(args: &[&str], text: &str, ok: bool) -> Value {
    serde_json::from_str(&raw(args, text, ok)).unwrap()
}

const SMALL: &str = "world Quay seed=91
camera 1,-7,3 0,0,1 fov=41
quality blockout
prefab Beacon lamp at=0,0,0
lighting overcast size=96,54 samples=2";

#[test]
fn capability_report_and_area_help_agree() {
    let v = run(&["info", "--check"], "", true);
    assert_eq!(v["check"]["areas"], true);
    assert_eq!(v["contracts"]["areas"], 1);
    assert_eq!(v["script_features"]["review"], 1);
    assert_eq!(v["source_id"], env!("THEO_SOURCE_ID"));
    let help = raw(&["spec", "areas"], "", true);
    for term in [
        "prefab",
        "biome",
        "settlement",
        "lighting",
        "river",
        "decorate",
        "hall",
        "cave",
        "canyon",
        "landscape",
        "--unpack",
        "--review",
        "--godot-stage",
    ] {
        assert!(help.contains(term), "{term}");
    }
}

#[test]
fn editable_source_recompiles_to_the_same_world_and_studio() {
    let code = SMALL.replace("prefab", "mat ThGilt 91aabb\nprefab");
    let plain = raw(&["script", "-", "--unpack"], &code, true);
    assert!(plain.contains("model Beacon"));
    assert!(!plain.contains("prefab"));
    assert_eq!(plain.matches("mat ThGilt ").count(), 1);
    assert!(plain.contains("mat ThGilt 91aabb"));
    let dir = tempfile::tempdir().unwrap();
    for (n, s) in [("a", &code), ("b", &plain)] {
        let path = dir.path().join(n);
        run(&["script", "-", "-o", path.to_str().unwrap()], s, true);
    }
    for file in ["world.glb", "source.json", "studio.json", "placements.bin"] {
        let a = fs::read(dir.path().join("a").join(file)).unwrap();
        let b = fs::read(dir.path().join("b").join(file)).unwrap();
        assert!(a == b, "{file}");
    }
}

#[test]
fn diagnostics_refer_to_original_with_bom_comments_and_expanded_blocks() {
    for (line, cmd) in [
        (5, "quality fastest"),
        (5, "prefab ID bad"),
        (5, "decorate moss moss"),
        (5, "river mountain width=-1"),
        (5, "river stream waterfalls=6"),
        (5, "lighting dusk"),
        (5, "lighting overcast size=5.1,2"),
        (5, "landmark gate strange=1"),
        (5, "prefab Test root bad=1"),
        (5, "prefab Same lamp at=1,2,3 at=2,3,4"),
        (5, "prefab Test lamp at=0,0,0 atlas=192"),
        (5, "biome alpine tornado"),
        (6, "model B\nprefab ID lamp\nend"),
        (6, "model B\nbox Moss 0,0,0 -1,2,3\nend"),
    ] {
        let src = format!("\u{feff}# notes\r\nworld A\r\n\r\nprefab T lamp at=0,0,0\r\n{cmd}");
        let v = run(&["script", "-", "--check", "--draft"], &src, false);
        assert_eq!(v["line"], line, "{v} for {cmd}");
    }
}

#[test]
fn stages_are_separate_and_camera_direction_survives_axis_conversion() {
    let tmp = tempfile::tempdir().unwrap();
    for (i, option) in ["--godot-only", "--godot-stage"].iter().enumerate() {
        let path = tmp.path().join(i.to_string());
        let res = run(
            &["script", "-", "-o", path.to_str().unwrap(), option],
            SMALL,
            true,
        );
        assert_eq!(fs::read_dir(&path).unwrap().count(), 3);
        let text = fs::read_to_string(path.join("world.tscn")).unwrap();
        assert_eq!(text.contains("TheoCamera"), i == 1);
        assert_eq!(text.contains("full_detail = true"), i == 1);
        assert_eq!(text.contains("DirectionalLight3D"), i == 1);
        if i == 1 {
            assert_eq!(res["stage"]["lights"], 1);
            let line = text
                .lines()
                .find(|line| line.starts_with("transform = Transform3D("))
                .unwrap();
            let nums: Vec<f64> = line
                .split_once('(')
                .unwrap()
                .1
                .trim_end_matches(')')
                .split(',')
                .map(|s| s.trim().parse().unwrap())
                .collect();
            assert_eq!(nums[9..], [1., 3., 7.]);
            for (j, expected) in [1., 2., 7.].iter().enumerate() {
                assert!((nums[2 + 3 * j] * 54f64.sqrt() - expected).abs() < 1e-6);
            }
        }
    }
    assert!(
        fs::read(tmp.path().join("0/library.glb")).unwrap()
            == fs::read(tmp.path().join("1/library.glb")).unwrap()
    );
}

#[test]
fn two_views_have_no_glbs_and_isolate_camera_and_placement_drift() {
    let root = tempfile::tempdir().unwrap();
    let mut reports = vec![];
    for (i, src) in [
        SMALL.to_owned(),
        SMALL.replace("1,-7,3", "2,-8,3"),
        SMALL.replace("at=0,0,0", "at=1,0,0"),
    ]
    .iter()
    .enumerate()
    {
        let path = root.path().join(format!("case {i}"));
        let receipt = run(
            &[
                "script",
                "-",
                "--review",
                "--device",
                "cpu",
                "-o",
                path.to_str().unwrap(),
            ],
            src,
            true,
        );
        assert_eq!(receipt["review"]["status"], "attention");
        assert_eq!(fs::read_dir(&path).unwrap().count(), 3);
        let report = read(&path);
        assert!(
            report["issues"]
                .as_array()
                .unwrap()
                .contains(&json!("blockout"))
        );
        assert_ne!(report["views"][0]["eye"], report["views"][1]["eye"]);
        for name in ["world.png", "angle.png"] {
            assert!(fs::read(path.join(name)).unwrap().starts_with(b"\x89PNG"));
        }
        reports.push(report);
    }
    for f in ["geometry_id", "shading_id", "placement_id"] {
        assert_eq!(reports[0][f], reports[1][f]);
    }
    assert_ne!(reports[0]["studio_id"], reports[1]["studio_id"]);
    assert_ne!(reports[0]["placement_id"], reports[2]["placement_id"]);
    assert_eq!(reports[0]["geometry_id"], reports[2]["geometry_id"]);
}

#[test]
fn review_exposes_basic_primitives_and_a_missed_subject() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("new");
    let src = "world Away\ncamera 0,-4,1 9,0,1 fov=20\nstudio {\"size\":[64,36],\"samples\":1}\nmodel Box at=0,0,0\nbox Stone 0,0,1 2,1,1\nend";
    let args = ["script", "-", "--review", "-o", path.to_str().unwrap()];
    let r = run(&args, src, true);
    let list = r["review"]["issues"].as_array().unwrap();
    for name in ["coarse_geometry", "little_or_no_subject", "flat_materials"] {
        assert!(list.contains(&json!(name)), "{list:?}");
    }
    let old = read(&path);
    run(&args, SMALL, false);
    assert_eq!(old, read(&path));
}

#[test]
fn no_silent_export_mode_changes() {
    let tmp = tempfile::tempdir().unwrap();
    let p = tmp.path().join("out");
    for (a, b) in [
        ("--unpack", "--check"),
        ("--unpack", "--draft"),
        ("--review", "--meshopt"),
        ("--review", "--preview"),
        ("--review", "--godot-only"),
        ("--review", "--godot-stage"),
        ("--godot-stage", "--meshopt"),
        ("--godot-stage", "--draft"),
        ("--godot-stage", "--godot-only"),
    ] {
        let value = run(&["script", "-", a, b, "-o", p.to_str().unwrap()], "", false);
        assert_eq!(value["err"], "cli");
        assert!(!p.exists());
    }
}

#[test]
fn inset_masonry_keeps_short_end_stones_convex() {
    for (name, cmd) in [
        ("Preview", "prefab Theo gate at=0,0,0"),
        ("Water", "river mountain width=.7 waterfalls=5"),
    ] {
        let seed = if name == "Preview" { 100 } else { 1 };
        let src = format!("world {name} seed={seed}\nquality blockout\n{cmd}");
        run(&["script", "-", "--check"], &src, true);
    }
}

#[test]
fn profile_changes_geometry_draft_keeps_it() {
    let mut previous = 0;
    for q in ["blockout", "standard", "hero"] {
        let src = format!("world Nature\nquality {q}\nprefab T fir at=0,0,0");
        let v = run(
            &["script", "-", "--check", "--stats", "--draft"],
            &src,
            true,
        );
        assert_eq!(v["quality"], q);
        assert_eq!(v["draft"], true);
        assert!(v["triangles"].as_u64().unwrap() > previous);
        previous = v["triangles"].as_u64().unwrap();
    }
}

#[test]
fn mixed_world_limits_and_reuse_survive_inserted_recipes() {
    let src = "world Mixed\nasset Mid rock at=2,0,0\nprefab A lamp at=0,0,0\nprefab B lamp at=1,0,0\nasset End rock at=3,0,0";
    let dir = tempfile::tempdir().unwrap();
    let initial = dir.path().join("start.ths");
    fs::write(&initial, src).unwrap();
    let out = dir.path().join("out");
    let updates = json!({"replace":["at=0,0,0","at=0,1,0"]});
    let recolor = json!({"source":src.replace("asset Mid","mat ThGilt ff8800\nasset Mid")});
    let reply = raw(
        &[
            "script",
            initial.to_str().unwrap(),
            "-i",
            "-o",
            out.to_str().unwrap(),
            "--godot-only",
            "--delta",
        ],
        &format!("{updates}\n{recolor}\n"),
        true,
    );
    let events: Vec<Value> = reply
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(events[1]["reused"], 4);
    assert_eq!(events[1]["files"], json!(["world.tscn"]));
    assert_eq!(events[2]["reused"], 2);
    assert_eq!(events[2]["files"], json!(["world.tscn", "library.glb"]));
}

#[test]
fn foreground_check_identifies_a_crude_prop_in_a_complex_scene() {
    let dir = tempfile::tempdir().unwrap();
    let src = "world Props
camera 1,-7,2 0,0,1 fov=47
studio {\"size\":[128,72],\"samples\":1}
model Hero at=0,0,0
 box Stone 0,0,1 2,1,2
end
prefab Beacon lamp at=2,2,0";
    let out = dir.path().join("view");
    let args = [
        "script",
        "-",
        "-o",
        out.to_str().unwrap(),
        "--review",
        "--focus",
        "Missing",
    ];
    let err = run(&args, src, false);
    assert_eq!(err["field"], "focus");
    assert!(!out.exists());
    let mut args = args;
    args[6] = "Hero";
    let receipt = run(&args, src, true);
    let list = receipt["review"]["issues"].as_array().unwrap();
    assert!(list.contains(&json!("coarse_focus")));
    assert!(!list.contains(&json!("coarse_geometry")));
    let data = read(&out);
    let frame = &data["views"][1];
    assert_eq!(frame["visibility"]["prominent"][0]["model"], "Hero");
    assert!(frame["visibility"]["focus_coverage"].as_f64().unwrap() > 0.05);
}

#[test]
fn tiny_foam_near_the_end_of_a_long_channel_keeps_its_glb_volume() {
    run(
        &["script", "-", "--check"],
        "world Preview seed=9812\nquality blockout\nriver mountain waterfalls=5 width=.7",
        true,
    );
}

fn export(dir: &Path, name: &str, text: &str) -> Vec<Vec<u8>> {
    let path = dir.join(name);
    run(&["script", "-", "-o", path.to_str().unwrap()], text, true);
    ["world.glb", "source.json", "placements.bin"]
        .map(|f| fs::read(path.join(f)).unwrap())
        .to_vec()
}

#[test]
fn catalog_models_need_no_declaration() {
    let dir = tempfile::tempdir().unwrap();
    let long = "world A seed=5
quality blockout
prefab lamp lamp
put lamp 2.5,1.2,0
row lamp 3 0,0,0 0,2,0
asset rock rock
scatter rock 4 4,4,9,9 spacing=1
prefab oak oak
put oak -5,3,0 yaw=20";
    let short = "world A seed=5
quality blockout
put lamp 2.5,1.2
row lamp 3 0,0 0,2
scatter rock 4 4,4,9,9 spacing=1
put oak -5,3 yaw=20";
    let cm = "world A seed=5
quality blockout
unit cm
put lamp 250,120
row lamp 3 0,0 0,200
scatter rock 4 400,400,900,900 spacing=100
put oak -500,300 yaw=20";
    let a = export(dir.path(), "a", long);
    assert!(a == export(dir.path(), "b", short));
    assert!(a == export(dir.path(), "c", cm));
    let plain = raw(&["script", "-", "--unpack"], cm, true);
    assert!(a == export(dir.path(), "d", &plain));
}

#[test]
fn own_names_win_over_the_catalog() {
    let own = "world A\nmodel lamp\nbox Moss 0,0,1 1,1,2\nend\nput lamp 0,0,0";
    let v = run(&["script", "-", "--check"], own, true);
    assert_eq!(v["triangles"], 12);
    // A later declaration is still a missing one here, never a silent mix.
    let late = "world A\nput lamp 0,0,0\nmodel lamp\nbox Moss 0,0,1 1,1,2\nend";
    let v = run(&["script", "-", "--check"], late, false);
    assert_eq!(v["line"], 2);
    let v = run(&["script", "-", "--check"], "world A\nput lampe 0,0", false);
    assert_eq!(v["line"], 2);
}

#[test]
fn every_listed_catalog_name_can_be_placed() {
    let spec = raw(&["spec", "areas"], "", true);
    let list = spec
        .lines()
        .find_map(|s| s.strip_prefix("areas KIND "))
        .unwrap();
    let mut kinds: Vec<_> = list
        .split('.')
        .next()
        .unwrap()
        .split_ascii_whitespace()
        .collect();
    assert_eq!(kinds.len(), 17);
    kinds.extend("pine grass rock house wall window corner tower roof".split(' '));
    let mut src = "world A\nquality blockout\n".to_owned();
    for (i, k) in kinds.iter().enumerate() {
        src.push_str(&format!("put {k} {},0\n", i * 20));
    }
    let v = run(&["script", "-", "--check"], &src, true);
    assert!(v["instances"].as_u64().unwrap() >= kinds.len() as u64);
}

const SPACES: [(&str, &str); 4] = [
    ("room 24,60,18", "hall 24,60,18 columns=8 windows=tall"),
    ("room 30,45,12", "cave 30,45,12 rough=.6 openings=2"),
    ("area 20,200", "canyon 20,200,40 bends=3"),
    ("area 300,200", "landscape 300,200"),
];

#[test]
fn large_spaces_have_the_planned_size() {
    for (plan, line) in SPACES {
        let size = plan.split_once(' ').unwrap().1;
        for seed in [1, 2] {
            let src = format!("world A seed={seed}\nquality blockout\nplan {plan}\n{line}");
            let v = run(&["script", "-", "--check"], &src, true);
            for issue in v["plan"]["issues"].as_array().unwrap() {
                let why = issue["why"].as_str().unwrap();
                assert!(matches!(why, "empty" | "crowded"), "{line}: {issue}");
            }
            for (i, goal) in size.split(',').enumerate() {
                let goal: f64 = goal.parse().unwrap();
                let built = v["plan"]["built"][i].as_f64().unwrap();
                // Relief leads away from the room, bands stand out a little.
                let range = 0.97 * goal..1.25 * goal;
                assert!(range.contains(&built), "{line}: {built} instead of {goal}");
            }
        }
    }
}

#[test]
fn collision_boxes_leave_the_floor_between_slanting_rock_free() {
    // Corners of every closed panel. Each one gets an upright box.
    let panels = |line: &str, model: &str| -> Vec<Vec<[f64; 3]>> {
        let world = run(
            &["script", "-", "--expand"],
            &format!("world A\n{line}"),
            true,
        );
        let list = world["prototypes"].as_array().unwrap();
        let model = list.iter().find(|p| p["id"] == model).unwrap();
        let parts = model["model"]["parts"].as_array().unwrap();
        assert!(parts.len() <= 256 && model["colliders"] == 256);
        let rings = parts
            .iter()
            .filter_map(|p| p["shape"]["loft"]["rings"].as_array());
        rings
            .map(|r| {
                serde_json::from_value::<Vec<Vec<[f64; 3]>>>(json!(r))
                    .unwrap()
                    .concat()
            })
            .collect()
    };
    // Share of the free floor taken by boxes between two heights.
    let taken = |panels: &[Vec<[f64; 3]>], [w, d]: [f64; 2], [low, high]: [f64; 2]| {
        let bounds = |p: &Vec<[f64; 3]>| -> [[f64; 2]; 3] {
            std::array::from_fn(|k| {
                let v = p.iter().map(|p| p[k]);
                [
                    v.clone().fold(f64::MAX, f64::min),
                    v.fold(f64::MIN, f64::max),
                ]
            })
        };
        let mut boxes: Vec<_> = panels.iter().map(bounds).collect();
        boxes.retain(|b| b[2][1] > low && b[2][0] < high);
        let [mut free, mut hit] = [0., 0.];
        for i in 0..100 {
            for j in 0..100 {
                let [u, v] = [i, j].map(|k| (f64::from(k) + 0.5) / 50. - 1.);
                if u.abs().powf(3.4) + v.abs().powf(3.4) < 1. {
                    let p = [0.5 * w * u, 0.5 * d * v];
                    let inside =
                        |b: &[[f64; 2]; 3]| (0..2).all(|k| b[k][0] < p[k] && p[k] < b[k][1]);
                    free += 1.;
                    hit += f64::from(u8::from(boxes.iter().any(inside)));
                }
            }
        }
        hit / free
    };
    for (size, line, most) in [
        ([20., 30.], "cave 20,30,9 stones=0", 0.07),
        ([20., 30.], "cave 20,30,9 openings=4", 0.07),
        ([12., 60.], "cave 12,60,7 openings=2", 0.03),
    ] {
        let share = taken(&panels(line, "ThCave"), size, [0.35, 1.8]);
        assert!(share < most, "{line}: {share}");
    }
    let edge = panels("landscape 120,120", "ThEdge");
    assert!(taken(&edge, [120., 120.], [2.6, 4.]) < 0.02);
    // The visible rock begins there too. Two metres behind the edge it is
    // higher than the ground, which rises to 2.1 m at most.
    let foot = edge
        .iter()
        .flatten()
        .filter(|p| p[0] > 62. && p[0] < 64. && p[1].abs() < 20.);
    let (count, low) = foot.fold((0, f64::MAX), |(n, z), p| {
        // The lower side of a panel lies below the ground.
        if p[2] > 0. {
            (n + 1, z.min(p[2]))
        } else {
            (n, z)
        }
    });
    assert!(count > 8 && low > 2.1, "{count} {low}");
}

#[test]
fn distant_tiles_are_exported_with_mipmaps_but_an_atlas_is_not() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out");
    let source = r#"world A
material Brick {"color":"86402c","texture":{"pattern":"brick","size":64}}
model Wall at=0,0,0
box Brick 0,0,1 3,.4,2
end
model Baked at=5,0,0 bake=auto atlas=64
box Brick 0,0,1 1,1,2
end"#;
    let args = ["script", "-", "--godot-only", "-o", out.to_str().unwrap()];
    run(&args, source, true);
    let glb = fs::read(out.join("library.glb")).unwrap();
    let end = 20 + u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
    let doc: Value = serde_json::from_slice(&glb[20..end]).unwrap();
    let mut kinds: Vec<_> = doc["samplers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            [
                s["wrapS"].as_u64().unwrap(),
                s["minFilter"].as_u64().unwrap(),
            ]
        })
        .collect();
    kinds.sort_unstable();
    assert_eq!(kinds, [[10497, 9987], [33071, 9729]]);
}

#[test]
fn large_spaces_follow_units_and_stay_editable() {
    let head = "world A seed=5\nquality blockout\n";
    for (m, cm) in [
        (
            "hall 9,20,6 roof=vault at=1,2",
            "hall 900,2000,600 roof=vault at=100,200",
        ),
        (
            "cave 14,18,6 mouth=3 openings=4 pillars=3",
            "cave 1400,1800,600 mouth=300 openings=4 pillars=3",
        ),
        ("canyon 8,60,15 sway=4", "canyon 800,6000,1500 sway=400"),
        ("landscape 90,60 relief=4", "landscape 9000,6000 relief=400"),
    ] {
        let expand = |text: &str| raw(&["script", "-", "--expand"], text, true);
        let a = expand(&format!("{head}{m}"));
        assert_eq!(a, expand(&format!("{head}unit cm\n{cm}")), "{m}");
        let plain = raw(&["script", "-", "--unpack"], &format!("{head}{m}"), true);
        assert_eq!(a, expand(&plain), "{m}");
    }
}

#[test]
fn large_spaces_combine_and_explain_mistakes() {
    let head = "world A\nquality blockout\n";
    let all = "hall 9,20,6
hall 9,20,6 id=East at=40,0 yaw=90
cave 14,18,6 at=0,60
canyon 8,60,15 at=0,-80
lighting overcast";
    let v = run(&["script", "-", "--check"], &format!("{head}{all}"), true);
    assert!(v["models"].as_u64().unwrap() > 15);
    for (line, word) in [
        ("hall 1,20,6", "width"),
        ("hall 9,20", "3 comma"),
        ("hall 9,20,6 columns=30", "fewer columns"),
        ("hall 9,20,6 roof=dome", "roof=beams"),
        ("cave 4,200,6", "narrow side"),
        ("cave 9,9,6 openings=5", "1..4"),
        ("canyon 8,60,15 colour=red", "colour"),
        ("landscape 10,10", "40 to 2000"),
    ] {
        let v = run(&["script", "-", "--check"], &format!("{head}{line}"), false);
        assert_eq!(v["line"], 3, "{line}: {v}");
        assert!(v.to_string().contains(word), "{line}: {v}");
    }
}

#[test]
fn doorways_have_no_hidden_threshold() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("hall");
    let src = "world A\nquality blockout\nhall 12,20,8 doors=2";
    let args = ["script", "-", "--godot-only", "-o", out.to_str().unwrap()];
    run(&args, src, true);
    let scene = std::fs::read_to_string(out.join("world.tscn")).unwrap();
    // Five kinds of model with collision, and none of them is the arch.
    assert!(scene.contains("BoxShape3D"));
    let plain = raw(&["script", "-", "--unpack"], src, true);
    let door = plain.split("model ThHallDoor").nth(1).unwrap();
    let door = door.split("end").next().unwrap();
    assert!(!door.contains("arcade"));
    for row in door
        .lines()
        .filter(|s| s.contains(" box ") || s.starts_with("  box"))
    {
        let words: Vec<_> = row.split_whitespace().collect();
        let n = |s: &str| {
            s.split(',')
                .map(|v| v.parse().unwrap())
                .collect::<Vec<f64>>()
        };
        let (p, d) = (n(words[2]), n(words[3]));
        let middle = 6.36;
        let covers = (p[0] - middle).abs() < 0.5 * d[0];
        assert!(!covers || p[2] - 0.5 * d[2] > 2., "{row}");
    }
}

#[test]
fn godot_receives_the_fine_structure_of_plain_materials() {
    let dir = tempfile::tempdir().unwrap();
    let scene = |name: &str, src: &str| {
        let out = dir.path().join(name);
        let args = ["script", "-", "--godot-only", "-o", out.to_str().unwrap()];
        run(&args, src, true);
        std::fs::read_to_string(out.join("world.tscn")).unwrap()
    };
    let rock = "world A
mat Cut 807060 detail=stone frequency=2 bump=.1 contrast=.3
mat Wood 604020 detail=bark
mat Lake 204060 detail=ripples
mat Plain 808080
model M at=0,0,0
box Cut 0,0,1 1,1,2
box Wood 2,0,1 1,1,2
box Lake 4,0,1 1,1,2
box Plain 6,0,1 1,1,2
end";
    let text = scene("rock", rock);
    let line = text.lines().find(|s| s.starts_with("finishes = ")).unwrap();
    let v: serde_json::Value = serde_json::from_str(&line["finishes = ".len()..]).unwrap();
    assert_eq!(v["Cut"], serde_json::json!([2., 0.1, 0.3, 0., 1.]));
    assert_eq!(v["Wood"][4], 5.);
    assert_eq!(v.as_object().unwrap().len(), 2);
    // A baked surface keeps its own maps.
    let baked = rock.replace("at=0,0,0", "at=0,0,0 bake=auto atlas=64");
    assert!(!scene("baked", &baked).contains("finishes"));
}

/// The beam of a golden morning belongs to a small scene around the origin.
#[test]
fn a_golden_morning_throws_no_beam_on_houses() {
    let beams = |lines: &str| {
        let area = format!("world Open seed=2\nquality blockout\ncamera 0,-20,4 0,0,2\n{lines}\n");
        let text = raw(&["script", "-", "--unpack"], &area, true);
        let count = |start: &str| text.lines().filter(|l| l.starts_with(start)).count();
        [count("shaft "), count("light {\"at\":[3.55,")]
    };
    let house = "building Hut style=timber at=0,4\n  room Hall 8,8,3\nend";
    let morning = "lighting golden_morning";
    assert_eq!(beams(&format!("{morning}\nput lamp 2,1")), [1, 1]);
    assert_eq!(beams(&format!("{morning}\n{house}")), [0, 0]);
    assert_eq!(beams(&format!("landscape 60,60\n{morning}")), [0, 0]);
    assert_eq!(beams(&format!("{house}\n{morning} shaft=true")), [1, 1]);
}
