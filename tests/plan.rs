//! The planned size of a scene against rays through what was built.
use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

fn call(dir: &Path, args: &[&str], input: &str) -> (bool, Value) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_theo"))
        .args(args)
        .env("THEO_JOBS", "2")
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut pipe = child.stdin.take().unwrap();
    pipe.write_all(input.as_bytes()).unwrap();
    drop(pipe);
    let result = child.wait_with_output().unwrap();
    let value = serde_json::from_slice(&result.stdout).unwrap();
    (result.status.success(), value)
}
fn check(scene: &str) -> Value {
    let dir = tempfile::tempdir().unwrap();
    let (ok, answer) = call(dir.path(), &["script", "-", "--check"], scene);
    assert!(ok, "{answer}");
    answer["plan"].clone()
}
/// Floor, two long walls, an end wall and a ceiling. Open behind the camera.
fn hall(w: f64, d: f64, h: f64) -> String {
    let (x, y, z) = (w / 2. + 0.1, d / 2. + 0.1, h / 2.);
    format!(
        "model Shell at=0,0
box Stone 0,0,-.1 {fw},{d},.2
box Stone -{x},0,{z} .2,{d},{h}
box Stone {x},0,{z} .2,{d},{h}
box Stone 0,{y},{z} {fw},.2,{h}
box Stone 0,0,{top} {fw},{d},.2
end
",
        fw = w + 0.4,
        top = h + 0.1
    )
}
fn room(plan: &str, [w, d, h]: [f64; 3], more: &str) -> Value {
    let near = d / 2. - 0.5;
    check(&format!(
        "world Test\n{plan}\n{}{more}\ncamera 0,-{near},1.7 0,{near},1.7 fov=60\n",
        hall(w, d, h)
    ))
}
fn reasons(plan: &Value) -> Vec<&str> {
    let list = plan["issues"].as_array().unwrap().iter();
    list.map(|i| i["why"].as_str().unwrap()).collect()
}

#[test]
fn a_room_of_the_planned_size_is_clean_and_a_small_one_names_both_numbers() {
    let good = room("plan room 20,50,12 eye=1.7", [20., 50., 12.], "");
    assert_eq!(good["built"], json!([20.0, 50.0, 12.0]));
    assert_eq!(good["issues"], json!([]));
    assert_eq!(good["open"], json!(["near"]));
    assert_eq!(good["eye"], 1.7);

    let small = room("plan room 20,50,12", [8., 14., 5.], "");
    assert_eq!(reasons(&small), ["width", "depth", "height", "empty"]);
    assert_eq!(
        small["issues"][2],
        json!({"why":"height","line":2,"planned":12.0,"built":5.0})
    );
    let depth = small["built"][1].as_f64().unwrap();
    assert!((13.0..=15.0).contains(&depth), "{depth}");
    let wide = room("plan room 8,14,5", [20., 50., 12.], "");
    assert_eq!(reasons(&wide), ["width", "depth", "height"]);
}

#[test]
fn columns_and_a_statue_in_the_middle_do_not_shrink_the_room() {
    let more = "model Column\ntube Stone 0,0,0,.6 0,0,12,.5\nend
row Column 6 -6,-20 0,8,0\nrow Column 6 6,-20 0,8,0
model Statue at=0,0\nbox Bronze 0,0,2.5 3,3,5\nend";
    let plan = room("plan room 20,50,12", [20., 50., 12.], more);
    assert_eq!(plan["built"], json!([20.0, 50.0, 12.0]));
    assert_eq!(plan["issues"], json!([]));
}

#[test]
fn missing_walls_and_ceilings_are_open_and_turned_plans_keep_their_axes() {
    let walls = "model Shell at=0,0
box Stone 0,0,-.1 30,12,.2
box Stone 15.1,0,3 .2,12,6
box Stone 0,6.1,3 30,.2,6
end
camera -14,0,1.7 14,0,1.7 fov=60";
    // The camera looks along the planned width.
    let plan = check(&format!("world Test\nplan room 30,12,6\n{walls}\n"));
    assert_eq!(plan["open"], json!(["right", "near", "top"]));
    assert_eq!(plan["built"][0], 30.0);
    assert_eq!(plan["built"][2], Value::Null);
    assert_eq!(reasons(&plan), ["open"]);
    let same = check(&format!("world Test\nplan room 12,30,6 yaw=90\n{walls}\n"));
    assert_eq!(same["built"][1], 30.0);
}

#[test]
fn an_area_needs_ground_and_things_in_its_distance() {
    let scene = |plan: &str, body: &str| {
        check(&format!(
            "world Test\n{plan}\nground first=-4,-4 grid=8,8 size=24 relief=0 cells=4\n\
             model Post\nbox Stone 0,0,2 1,1,4\nend\n{body}\ncamera 0,-60,8 0,60,2 fov=50\n"
        ))
    };
    let near = scene(
        "plan area 120,120 layers=30,70",
        "row Post 5 -10,-50 5,0,0\nrow Post 5 -10,-40 5,0,0",
    );
    assert_eq!(near["built"], json!([120.0, 120.0, 4.0]));
    let issues = near["issues"].as_array().unwrap();
    let empty: Vec<_> = issues.iter().filter_map(|i| i["layer"].as_str()).collect();
    assert_eq!(empty, ["middle", "back"]);
    assert!(reasons(&near).contains(&"crowded"));
    // Ground alone ends early.
    let vast = scene("plan area 400,400", "put Post 0,0");
    assert_eq!(vast["issues"][0]["why"], "width");
    assert_eq!(vast["issues"][0]["planned"], 400.0);
}

#[test]
fn gauges_compare_known_things_in_the_unit_of_the_script() {
    let door = |h: f64, scale: f64| {
        let scene = format!(
            "world Test\nunit cm\nplan area 1000,1000\ngauge Door door\ngauge Stair step count=10\n\
             model Floor at=0,0\nbox Stone 0,0,-10 1000,1000,20\nend\n\
             model Door\nbox Bark 0,0,{z} 100,10,{h}\nend\nput Door 0,300 scale={scale}\n\
             model Stair at=-200,0\nbox Stone 0,0,85 100,300,170\nend\ncamera 0,-450,170 0,0,100\n",
            z = h / 2.
        );
        let list = check(&scene);
        assert_eq!(list["unit"], "cm");
        let issues = list["issues"].as_array().unwrap().clone();
        issues
            .into_iter()
            .filter(|i| i["why"] == "gauge")
            .collect::<Vec<_>>()
    };
    assert!(door(210., 1.).is_empty());
    assert_eq!(
        door(210., 0.5),
        [
            json!({"why":"gauge","line":4,"model":"Door","axis":"height",
            "planned":[190.0,300.0],"built":[105.0,105.0]})
        ]
    );
}

#[test]
fn a_review_draws_the_scale_and_leaves_the_plain_views_alone() {
    let dir = tempfile::tempdir().unwrap();
    let scene = |plan: &str| {
        format!(
            "world Test\n{plan}{}camera 0,-24,1.7 0,24,1.7 fov=60\nstudio size=320,180 samples=1\n",
            hall(20., 50., 12.)
        )
    };
    let run = |name: &str, plan: &str| {
        let args = ["script", "-", "--review", "--brief", "-o", name];
        let (ok, answer) = call(dir.path(), &args, &scene(plan));
        assert!(ok, "{answer}");
        answer
    };
    let plain = run("plain", "");
    assert!(plain.get("plan").is_none());
    assert!(!dir.path().join("plain/plan.png").exists());
    let planned = run("planned", "plan room 20,50,12\n");
    let again = run("again", "plan room 20,50,12\n");
    assert_eq!(planned, again);
    let files = json!(["scale.png", "plan.png", "eye.png"]);
    assert_eq!(planned["plan"]["files"], files);
    let read = |path: &str| fs::read(dir.path().join(path)).unwrap();
    for name in ["scale.png", "plan.png", "eye.png"] {
        assert_eq!(
            read(&format!("planned/{name}")),
            read(&format!("again/{name}"))
        );
    }
    for name in ["world.png", "angle.png"] {
        assert_eq!(
            read(&format!("planned/{name}")),
            read(&format!("plain/{name}"))
        );
    }
    assert_ne!(read("planned/scale.png"), read("planned/world.png"));
    let short: Value = serde_json::from_slice(&read("planned/review.short.json")).unwrap();
    assert_eq!(short["plan"], planned["plan"]);
    let small = run("small", "plan room 60,150,40\n");
    let issues = small["review"]["issues"].as_array().unwrap();
    assert!(issues.contains(&json!("plan_mismatch")));
}

#[test]
fn a_plan_never_changes_the_export_and_wrong_lines_are_explained() {
    let dir = tempfile::tempdir().unwrap();
    let scene = |plan: &str| {
        format!(
            "world Test\n{}camera 0,-4,1.7 0,4,1.7\n{plan}",
            hall(6., 10., 3.)
        )
    };
    for (name, plan) in [("a", ""), ("b", "plan room 6,10,3\ngauge Shell height=3.4")] {
        let args = ["script", "-", "--godot-only", "-o", name];
        assert!(call(dir.path(), &args, &scene(plan)).0);
    }
    for name in ["library.glb", "world.tscn"] {
        let read = |d: &str| fs::read(dir.path().join(d).join(name)).unwrap();
        assert_eq!(read("a"), read("b"), "{name}");
    }
    for bad in [
        "plan cave 6,10,3",
        "plan room 6,10",
        "plan room 6,10,0",
        "plan room 6,10,3 layers=5,2",
        "plan room 6,10,3\nplan area 5,5",
        "gauge Shell door",
        "plan room 6,10,3\ngauge Shell unicorn",
        "plan room 6,10,3\ngauge Shell",
        "plan room 6,10,3\ngauge Nobody door",
    ] {
        let (ok, answer) = call(dir.path(), &["script", "-", "--check"], &scene(bad));
        assert!(!ok, "{bad}");
        let line = scene(bad).lines().count();
        assert_eq!(
            answer["error"]["line"].as_u64().or(answer["line"].as_u64()),
            Some(line as u64),
            "{answer}"
        );
    }
}
