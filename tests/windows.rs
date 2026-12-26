//! Distant buildings show a pretended room behind their open windows.
use std::{fs, process::Command};

fn export(script: &str, more: &[&str]) -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("a.ths");
    fs::write(&file, script).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_theo"))
        .arg("script")
        .arg(&file)
        .arg("-o")
        .arg(dir.path().join("out"))
        .arg("--godot-only")
        .args(more)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let scene = fs::read_to_string(dir.path().join("out/world.tscn")).unwrap();
    (dir, scene)
}
fn rooms(scene: &str) -> Vec<Vec<f64>> {
    let line = scene.lines().find_map(|l| l.strip_prefix("rooms = "));
    serde_json::from_str(line.unwrap_or("[]")).unwrap()
}
const GROUND: &str =
    "world W seed=1\nlandscape 400,400 relief=0 edge=open cover=none density=0 ground=meadow\n";

#[test]
fn a_room_brings_its_size_its_lamp_and_its_colours() {
    let house = |name: &str, x: i32, style: &str, more: &str| {
        format!(
            "building {name} at={x},0 style={style} yaw=90\n  room A 6,7,3 furnish=bedroom{more}\n  room B 5,7,3 left=A furnish=store{more}\nend\n"
        )
    };
    let text = format!(
        "{GROUND}{}{}{}",
        house("H0", -60, "stone", ""),
        house("H1", 0, "timber", ""),
        house("H2", 60, "stone", " lamps=0")
    );
    let (_dir, scene) = export(&text, &[]);
    assert!(scene.contains("id=\"Room\"") && scene.contains("room = SubResource(\"Room\")"));
    let rows = rooms(&scene);
    assert_eq!(rows.len(), 6, "{rows:?}");
    for r in &rows {
        assert_eq!(r.len(), 26);
        assert!(r[5..8] == [6., 3., 7.] || r[5..8] == [5., 3., 7.], "{r:?}");
        // Colours of surfaces, neither missing nor white.
        assert!(r[17..].iter().all(|v| (0.005..0.95).contains(v)), "{r:?}");
    }
    let of = |home: f64| rows.iter().filter(move |r| r[0] == home);
    for r in of(0.).chain(of(1.)) {
        // Its lamp hangs in the room, warm and with a range.
        assert!(r[8].abs() < 0.5 * r[5] && r[10].abs() < 0.5 * r[7] && r[9] > 0. && r[9] < r[6]);
        assert!(r[11] > 1. && r[12] > r[14] && r[14] > 0., "{r:?}");
    }
    let sum = |home: f64| of(home).map(|r| r[12]).sum::<f64>();
    assert!(sum(2.) < 0.2 * sum(0.), "{} {}", sum(2.), sum(0.));
    let walls = |home: f64| of(home).next().unwrap()[17..20].to_vec();
    assert_ne!(walls(0.), walls(1.));
    assert_eq!(walls(0.), walls(2.));
}

#[test]
fn an_open_house_has_no_pretended_room_and_a_dark_scene_no_light() {
    let house = "building H at=0,0 style=stone\n  room A 6,7,3 furnish=bedroom\nend\n";
    let (_dir, scene) = export(&format!("{GROUND}{house}"), &["--no-lights"]);
    let rows = rooms(&scene);
    assert_eq!(rows.len(), 1);
    assert!(rows[0][8..16].iter().all(|v| *v == 0.), "{rows:?}");
    let (_dir, scene) = export(
        &format!("{GROUND}building H at=0,0 style=stone roof=open\n  room A 6,7,3\nend\n"),
        &[],
    );
    assert!(scene.contains("\nhomes = ") && rooms(&scene).is_empty());
    // Too small for simple models.
    let (_dir, scene) = export(&format!("world W seed=1\n{house}"), &[]);
    assert!(!scene.contains("id=\"Room\"") && rooms(&scene).is_empty());
}

#[test]
fn tiles_hold_the_same_rooms() {
    let mut text = GROUND.to_owned();
    for (i, x) in [-120, -40, 40, 120].iter().enumerate() {
        text +=
            &format!("building H{i} at={x},50 style=nordic\n  room A 6,7,3 furnish=study\nend\n");
    }
    let (_dir, whole) = export(&text, &[]);
    let (dir, main) = export(&text, &["--tiles", "100"]);
    assert!(rooms(&main).is_empty());
    let mut all = vec![];
    for f in fs::read_dir(dir.path().join("out")).unwrap() {
        let path = f.unwrap().path();
        if path.extension().is_some_and(|e| e == "tscn") {
            let scene = fs::read_to_string(&path).unwrap();
            let rows = rooms(&scene);
            // The main scene shows those of tiles that are not loaded.
            let away = scene.contains("\npretended = ");
            assert_eq!(scene.contains("id=\"Room\""), away || !rows.is_empty());
            all.extend(rows);
        }
    }
    let bare = |mut rows: Vec<Vec<f64>>| {
        // Buildings are counted per tile.
        rows.iter_mut().for_each(|r| r[0] = 0.);
        rows.sort_by(|a, b| a.partial_cmp(b).unwrap());
        rows
    };
    assert_eq!(all.len(), 4);
    assert_eq!(bare(all), bare(rooms(&whole)));
}
