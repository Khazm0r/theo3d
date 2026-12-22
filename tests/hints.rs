//! Hints about loose parts, ivy beside its wall and roots through stones.
use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

fn call(dir: &Path, args: &[&str], input: &str) -> Vec<Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_theo"))
        .args(args)
        .env("THEO_JOBS", "3")
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut pipe = child.stdin.take().unwrap();
    pipe.write_all(input.as_bytes()).unwrap();
    drop(pipe);
    let result = child.wait_with_output().unwrap();
    let answer = String::from_utf8(result.stdout).unwrap();
    assert!(result.status.success(), "{answer}");
    answer
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}
/// Hints of a scene in centimetres. Line 3 is the first line of `body`.
fn hints(body: &str) -> Value {
    let dir = tempfile::tempdir().unwrap();
    let scene = format!("world Test\nunit cm\n{body}\ncamera 300,-900,300 0,0,100\n");
    let answer = call(dir.path(), &["script", "-", "--check"], &scene).remove(0);
    assert_eq!(answer["ok"], true);
    answer["hints"].clone()
}

#[test]
fn a_table_top_above_its_leg_is_reported_with_the_missing_distance() {
    let table = |z: f64| {
        hints(&format!(
            "model Table\nbox Bark 0,0,{z} 120,70,4\nbox Bark 0,0,36 6,6,72\nend\nput Table 0,0,0"
        ))
    };
    assert_eq!(
        table(75.5),
        json!([{"model":"Table","line":4,"near":5,"why":"gap","gap":[0.0,0.0,-1.5]}])
    );
    assert_eq!(table(74.), Value::Null);
    // Metres stay metres.
    let dir = tempfile::tempdir().unwrap();
    let scene = "world Test\nmodel Table at=0,0\nbox Bark 0,0,.755 1.2,.7,.04\nbox Bark 0,0,.36 .06,.06,.72\nend\ncamera 3,-9,3 0,0,1\n";
    let answer = call(dir.path(), &["script", "-", "--check"], scene).remove(0);
    assert_eq!(answer["hints"][0]["gap"], json!([0.0, 0.0, -0.015]));
}

#[test]
fn separate_things_on_the_ground_and_distant_parts_stay_silent() {
    for body in [
        // Crates next to each other.
        "model A at=0,0\nbox Bark 0,0,20 40,40,40\nbox Bark 48,0,20 40,40,40\nend",
        // A crystal that hovers on purpose.
        "model A at=0,0\nbox Stone 0,0,50 40,40,100\norb Gold 0,0,150 8,8,14\nend",
        // Planks with joints on two beams.
        "model A at=0,0\nbox Bark 0,0,42 200,16,4 repeat=5 by=0,18\nbox Bark -80,36,20 10,90,40\nbox Bark 80,36,20 10,90,40\nend",
        // Loose stones, and a ball resting on the ground beside a wall.
        "model A at=0,0\nboulder Stone 20,20,16 at=0,0,14\nboulder Stone 20,20,16 at=41,0,14\nend",
    ] {
        assert_eq!(hints(body), Value::Null, "{body}");
    }
    // A slit between two walls is another matter. Repeats are listed once.
    let walls = "model A at=0,0\nbox Stone 0,0,100 200,20,200\nbox Stone 202,0,100 200,20,200\nend";
    let found = hints(walls);
    assert_eq!(found.as_array().unwrap().len(), 1);
    assert_eq!(found[0]["gap"], json!([2.0, 0.0, 0.0]));
    let knobs = "model A at=0,0\nbox Bark 0,0,100 90,4,200\norb Gold 30,-6,40 3,3,3 repeat=3 by=0,0,60\nend";
    let found = hints(knobs);
    assert_eq!(found.as_array().unwrap().len(), 1);
    assert_eq!(
        (&found[0]["count"], &found[0]["line"]),
        (&json!(3), &json!(5))
    );
}

#[test]
fn another_placed_model_can_hold_a_part() {
    let rope = |x: i32| {
        hints(&format!(
            "model Line at=0,0\nbox Bark 0,0,100 10,10,200\nbox Bark 0,8,0 60,2,10\ntube Moss 8,0,150,2 200,0,150,2\nend\n\
             model Post\nbox Bark 0,0,100 10,10,200\nend\nput Post {x},0,0"
        ))
    };
    assert_eq!(rope(202), Value::Null);
    let found = rope(260);
    assert_eq!(found.as_array().unwrap().len(), 1);
    assert_eq!(
        (&found[0]["line"], &found[0]["near"]),
        (&json!(6), &json!(4))
    );
}

#[test]
fn ivy_must_follow_a_wall_of_its_own_or_another_model() {
    let ivy = |y: i32| {
        hints(&format!(
            "model Wall at=0,0\nbox Stone 0,0,150 400,30,300\n\
             ivy Leaf/Moss 0,{y},0,3 10,{y},100,3 40,{y},200,2 50,{y},280,1\nend"
        ))
    };
    assert_eq!(ivy(-17), Value::Null);
    let found = ivy(-60);
    assert_eq!(found.as_array().unwrap().len(), 1);
    assert_eq!(
        (&found[0]["why"], &found[0]["line"], &found[0]["near"]),
        (&json!("unattached"), &json!(5), &json!(4))
    );
    assert_eq!(found[0]["free"], 1.0);
    assert_eq!(found[0]["gap"], json!([0.0, 45.0, 0.0]));

    let apart = |y: i32| {
        hints(&format!(
            "model Ivy\nivy Leaf/Moss 0,0,0,3 10,0,100,3 0,0,200,2\nend\n\
             model Wall\nbox Stone 0,0,150 200,20,300\nend\nput Wall 0,0,0 yaw=90\nput Ivy {y},0,0 yaw=90"
        ))
    };
    assert_eq!(apart(12), Value::Null);
    let found = apart(40);
    assert_eq!(found[0]["why"], "unattached");
    assert_eq!(found[0]["near"], Value::Null);
}

#[test]
fn a_root_may_grow_out_of_a_stone_or_over_it_but_not_through_it() {
    let root = |path: &str| {
        hints(&format!(
            "model Rock at=0,0\nboulder Stone 40,40,40 at=0,0,40\nroot Bark {path}\nend"
        ))
    };
    let found = root("-100,0,30,6 -50,0,40,6 0,0,45,6 50,0,40,5 100,0,30,3");
    assert_eq!(found.as_array().unwrap().len(), 1);
    assert_eq!(
        (&found[0]["why"], &found[0]["line"], &found[0]["near"]),
        (&json!("through"), &json!(5), &json!(4))
    );
    assert!(found[0]["at"][0].as_f64().unwrap().abs() < 40.);
    assert_eq!(root("0,0,60,6 0,-60,30,5 0,-120,3,2"), Value::Null);
    assert_eq!(root("-100,90,3,6 0,90,5,6 100,90,3,4"), Value::Null);
    assert_eq!(
        root("-100,0,8,6 -50,0,8,6 50,0,8,5 100,0,8,3 around=auto"),
        Value::Null
    );
}

#[test]
fn reviews_and_edits_carry_the_hints_without_changing_the_export() {
    let dir = tempfile::tempdir().unwrap();
    let scene = "world Test\nunit cm\nmodel Table at=0,0\nbox Bark 0,0,75.5 120,70,4\nbox Bark 0,0,36 6,6,72\nend\ncamera 200,-300,150 0,0,40\nstudio {\"size\":[96,64],\"samples\":1}\n";
    fs::write(dir.path().join("t.ths"), scene).unwrap();
    let r = call(
        dir.path(),
        &["script", "t.ths", "-o", "r", "--review", "--brief"],
        "",
    )
    .remove(0);
    assert_eq!(r["hints"][0]["line"], 4);
    assert_eq!(r["review"]["hints"], Value::Null);
    assert_eq!(r["review"]["status"], "attention");
    let issues = r["review"]["issues"].as_array().unwrap();
    assert!(issues.contains(&json!("model_hints")));
    for file in ["review.json", "review.short.json"] {
        let saved: Value =
            serde_json::from_slice(&fs::read(dir.path().join("r").join(file)).unwrap()).unwrap();
        assert_eq!(saved["hints"], r["hints"]);
    }
    let edits = [
        r#"{"replace":["at=0,0","at=50,0"]}"#,
        r#"{"replace":["model Table","\nmodel Table"]}"#,
        r#"{"replace":["75.5","74"]}"#,
    ]
    .join("\n");
    let args = ["script", "t.ths", "-o", "i", "-i", "--godot-only"];
    let all = call(dir.path(), &args, &edits);
    assert_eq!(all[1]["reused"], 1);
    assert_eq!(all[1]["hints"], all[0]["hints"]);
    assert_eq!(
        (&all[2]["reused"], &all[2]["hints"][0]["line"]),
        (&json!(1), &json!(5))
    );
    assert_eq!(all[3]["hints"], Value::Null);
}

#[test]
fn a_single_object_names_its_parts_and_ignores_clearances() {
    let dir = tempfile::tempdir().unwrap();
    let ask = |text: &str| call(dir.path(), &[text], "").remove(0);
    assert_eq!(
        ask("cm;a:b10 10 10;c:b10 10 10@x10.3"),
        json!({"ok":true,"hints":[{"part":"a","near":"c","why":"gap","gap":[0.003,0.0,0.0]}]})
    );
    assert_eq!(ask("cm;a:b10 10 10;c:b10 10 10@x10"), json!({"ok":true}));
    assert_eq!(ask("cm;a:b10 10 10;c:b10 10 10@x10.03"), json!({"ok":true}));
}
