//! Worlds near the limits: they build, and a limit names the way out.
use serde_json::Value;
use std::io::Write;
use std::process::{Command, Stdio};

fn check(text: &str, jobs: &str, ok: bool) -> Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_theo"))
        .args(["script", "-", "--check", "--stats"])
        .env("THEO_JOBS", jobs)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let _ = child.stdin.take().unwrap().write_all(text.as_bytes());
    let out = child.wait_with_output().unwrap();
    let result = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.success(), ok, "{result}");
    serde_json::from_str(&result).unwrap()
}

#[test]
fn a_castle_of_sixty_rooms_fits_into_a_landscape() {
    let mut text = String::from(
        "world A\nquality blockout\nlandscape 300,300 relief=6\nbuilding Keep style=castle\n  room R0 8,8,4\n",
    );
    for i in 1..60 {
        // Rows of ten rooms, one behind the other.
        let place = if i % 10 == 0 {
            format!("behind=R{}", i - 10)
        } else {
            format!("right=R{}", i - 1)
        };
        text += &format!("  room R{i} 8,8,4 {place}\n");
    }
    text += "end\n";
    let r = check(&text, "4", true);
    assert!(r["models"].as_u64().unwrap() < 400, "{r}");
    assert!(r["colliders"].as_u64().unwrap() < 8192, "{r}");
}

#[test]
fn falls_far_from_the_origin_keep_their_shape() {
    let text = "world A
landscape 1000,1000 ground=meadow
river mountain course=-300,400|-200,100|-250,-300 width=12 waterfalls=3";
    let one = check(text, "1", true);
    let many = check(text, "8", true);
    for key in ["models", "triangles", "stored_triangles", "mesh_bytes"] {
        assert_eq!(one[key], many[key], "{key}");
    }
}

#[test]
fn a_reached_limit_says_what_to_change() {
    let text = "world A
model Wall colliders=2
  box Stone 0,0,1 1,.2,2
  box Stone 0,0,3 .5,.2,2
end
mat Stone 888888
grid Wall 200,200 0,0 2,2";
    let r = check(text, "2", false);
    assert_eq!(r["resource"], "colliders");
    let message = r["message"].as_str().unwrap();
    assert!(message.contains("lower colliders="), "{message}");
}

fn exported(text: &str) -> String {
    let root = tempfile::tempdir().unwrap();
    let (file, dir) = (root.path().join("a.ths"), root.path().join("out"));
    std::fs::write(&file, text).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_theo"))
        .arg("script")
        .arg(&file)
        .args(["--godot-only", "-o"])
        .arg(&dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    std::fs::read_to_string(dir.join("world.tscn")).unwrap()
}

#[test]
fn a_furnished_village_beside_a_ruin_needs_no_certain_number_of_threads() {
    // Furniture reads the finished world once before. What that has worked
    // out is used again.
    let text = "world A seed=3
quality blockout
landscape 300,300 relief=6
village Weiler houses=5 at=40,40
building Keep style=castle at=-90,-90 ruin=.4
  room Hall 10,8,5 furnish=dining
end
marks start enemies=4 routes=2";
    let [one, many] = ["1", "8"].map(|jobs| {
        let root = tempfile::tempdir().unwrap();
        let (file, dir) = (root.path().join("a.ths"), root.path().join("out"));
        std::fs::write(&file, text).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_theo"))
            .env("THEO_JOBS", jobs)
            .env("THEO_CACHE", "off")
            .arg("script")
            .arg(&file)
            .args(["--godot-only", "-o"])
            .arg(&dir)
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        let mut files: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.is_file())
            .map(|p| (p.file_name().unwrap().to_owned(), std::fs::read(p).unwrap()))
            .collect();
        files.sort();
        files
    });
    assert_eq!(one.len(), many.len());
    for (a, b) in one.iter().zip(&many) {
        assert!(a == b, "{:?} differs", a.0);
    }
}

#[test]
fn rooms_get_occluders_and_a_body_per_chunk() {
    let scene = exported(
        "world A\nquality blockout\nbuilding B style=castle
  room Hall 9,12,5\n  room Side 8,8,4 right=Hall\n  entrance Hall front\nend
put table 0,1 in=Hall",
    );
    assert!(scene.contains("[node name=\"Collision\" type=\"Node3D\" parent=\".\"]"));
    assert!(scene.contains("type=\"StaticBody3D\" parent=\"Collision\"]"));
    assert!(!scene.contains("type=\"CollisionShape3D\" parent=\"Collision\"]"));
    let value = |key: &str| {
        let line = scene.lines().find_map(|l| l.strip_prefix(key));
        line.unwrap_or_else(|| panic!("no {key}"))
    };
    let faces: Value = serde_json::from_str(value("occluders = ")).unwrap();
    let faces = faces.as_object().unwrap();
    assert!(!faces.is_empty());
    for (_, list) in faces {
        let n = list.as_array().unwrap().len();
        assert!(n > 0 && n % 9 == 0 && n <= 32 * 9);
    }

    // Lamps keep their finished shadows until something really changes.
    assert!(scene.contains("if light.shadow_enabled != (share.y > 0.0):"));

    // A single hall stays as it was.
    let plain = exported("world A\nquality blockout\nhall 8,8,4 style=castle");
    assert!(plain.contains("[node name=\"Collision\" type=\"StaticBody3D\" parent=\".\"]"));
    assert!(!plain.contains("occluders = "));
}
