//! Lamps of a script and of placed models in the game.
use serde_json::Value;
use std::path::Path;
use std::process::Command;

fn theo(dir: &Path, source: &str, extra: &[&str]) -> (Value, bool) {
    let file = dir.join("area.ths");
    std::fs::write(&file, source).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_theo"))
        .arg("script")
        .arg(&file)
        .args(extra)
        .output()
        .unwrap();
    let text = if out.stdout.is_empty() {
        out.stderr
    } else {
        out.stdout
    };
    let value = serde_json::from_slice(&text)
        .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&text).into_owned()));
    (value, out.status.success())
}
/// Build into `name` and read its scene.
fn game(dir: &Path, name: &str, source: &str, extra: &[&str]) -> (Value, String) {
    let out = dir.join(name);
    let mut args = vec!["-o", out.to_str().unwrap()];
    args.extend(extra);
    let (receipt, ok) = theo(dir, source, &args);
    assert!(ok, "{receipt}");
    let scene = std::fs::read_to_string(out.join("world.tscn")).unwrap();
    (receipt, scene)
}

const ROOM: &str = "world Room seed=3
mat Flame ffb050 glow=9,5,2
model Candle
 cylinder Stone 0,0,.1 .02 .2
 orb Flame 0,0,.24 .01,.01,.03
 glow 0,0,.24 power=.4 range=3 color=ffc070 flicker=.2
end
model Floor at=0,0
 box Stone 0,0,-.1 6,6,.2
end
put Candle 1,2,0 scale=2
put Candle -1,0,1 yaw=40
light from=1,2,3 power=2
light at=0,0,3 power=10 range=8 color=ffffff flicker=.1
light {\"at\":[2,0,3],\"power\":20,\"spot\":{\"target\":[2,0,0],\"inner\":10,\"outer\":30}}
light at=0,1,3 power=5 game=false
shaft 3,3,6 0,0,0 200
";

#[test]
fn lamps_and_glows_reach_the_game() {
    let dir = tempfile::tempdir().unwrap();
    let (receipt, scene) = game(dir.path(), "a", ROOM, &["--godot-only"]);
    assert_eq!(receipt["lamps"]["glow"], 2);
    // Neither the sun nor the shaft nor the light kept for the preview.
    assert_eq!(receipt["lamps"]["light"], 2);
    assert_eq!(scene.matches("type=\"OmniLight3D\"").count(), 1);
    assert_eq!(scene.matches("type=\"SpotLight3D\"").count(), 1);
    assert!(!scene.contains("DirectionalLight3D"));
    assert!(scene.contains("metadata/flicker = 0.1"));
    assert!(scene.contains("spot_angle = 30"));
    let glows = scene.split("glows = PackedFloat32Array(").nth(1).unwrap();
    let glows: Vec<f64> = glows
        .split(')')
        .next()
        .unwrap()
        .split(", ")
        .map(|v| v.parse().unwrap())
        .collect();
    assert_eq!(glows.len(), 18);
    // X, Z, -Y. Twice the size has four times the power and twice the range.
    let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-5, "{a} {b}");
    for (v, want) in glows.iter().zip([1., 0.48, -2.]) {
        near(*v, want);
    }
    near(glows[6], 4. * glows[15]);
    near(glows[7], 2. * glows[16]);

    // Three files, and the same scene again.
    let files = std::fs::read_dir(dir.path().join("a")).unwrap().count();
    assert_eq!(files, 3);
    assert_eq!(scene, game(dir.path(), "b", ROOM, &["--godot-only"]).1);
}

#[test]
fn old_exports_stay_available() {
    let dir = tempfile::tempdir().unwrap();
    let (_, dark) = game(dir.path(), "a", ROOM, &["--godot-only", "--no-lights"]);
    assert!(!dark.contains("Light"));
    // A scene without lamps has no trace of them.
    let plain: String = ROOM
        .lines()
        .filter(|l| {
            !l.starts_with("light at") && !l.starts_with("light {") && !l.contains(" glow ")
        })
        .map(|l| format!("{l}\n"))
        .collect();
    let (receipt, scene) = game(dir.path(), "b", &plain, &["--godot-only"]);
    assert!(receipt["lamps"].is_null());
    assert_eq!(scene, dark);
}

#[test]
fn a_stage_keeps_its_lights_and_adds_the_glow() {
    let dir = tempfile::tempdir().unwrap();
    let (receipt, scene) = game(dir.path(), "a", ROOM, &["--godot-stage"]);
    assert_eq!(receipt["stage"]["lights"], 5);
    assert_eq!(scene.matches("name=\"TheoLight").count(), 5);
    assert_eq!(scene.matches("name=\"Lights\"").count(), 1);
    assert_eq!(scene.matches("name=\"Lamp").count(), 0);
}

#[test]
fn a_catalog_lamp_can_be_lit() {
    let dir = tempfile::tempdir().unwrap();
    let area = |extra| format!("world A\nquality blockout\nprefab Post lamp at=0,0{extra}\n");
    let (dark, _) = theo(dir.path(), &area(""), &["--check"]);
    let (lit, _) = theo(dir.path(), &area(" lit=true"), &["--check"]);
    assert!(dark["lamps"].is_null());
    assert_eq!(lit["lamps"]["glow"], 1);
    assert_eq!(lit["triangles"], dark["triangles"]);
    let (no, ok) = theo(
        dir.path(),
        "world A\nprefab Tree oak at=0,0 lit=true\n",
        &["--check"],
    );
    assert!(
        !ok && no.to_string().contains("lit=true is for lamp"),
        "{no}"
    );
}

#[test]
fn hundreds_of_candles_and_lamps_build() {
    let dir = tempfile::tempdir().unwrap();
    let mut area = ROOM.to_owned();
    area += "grid Candle 20,20 0,0,0 .3,.3\n";
    for i in 0..60 {
        area += &format!("light at={},0,3 power=1 range=2\n", i as f64 * 0.1);
    }
    area += "studio size=32,18 samples=1\n";
    let (receipt, _) = game(dir.path(), "a", &area, &["--godot-only"]);
    assert_eq!(
        (&receipt["lamps"]["glow"], &receipt["lamps"]["light"]),
        (&402.into(), &62.into())
    );
    let out = dir.path().join("view");
    let (receipt, ok) = theo(
        dir.path(),
        &area,
        &["-o", out.to_str().unwrap(), "--preview"],
    );
    assert!(ok, "{receipt}");
    // The renderer takes 256 lights, 65 are written in the script.
    assert_eq!(receipt["lamps"]["seen"], 191);
}

#[test]
fn mistakes_name_the_line() {
    let dir = tempfile::tempdir().unwrap();
    let model =
        |line: &str| format!("world A\nmodel M at=0,0\n box Stone 0,0,0 1,1,1\n {line}\nend\n");
    for (line, text) in [
        ("glow 0,0", "comma"),
        ("glow 0,0,1 power=0", "0.0001"),
        ("glow 0,0,1 color=red", "RRGGBB"),
        ("glow 0,0,1 flicker=2", "0..1"),
        ("glow 0,0,1 size=2", "size"),
    ] {
        let (e, ok) = theo(dir.path(), &model(line), &["--check"]);
        assert!(!ok, "{line}");
        let e = e.to_string();
        assert!(e.contains(text) && e.contains("\"line\":4"), "{line}: {e}");
    }
    let many = format!(
        "world A\nasset Fir pine at=0,0\n{}",
        "light at=0,0,3\n".repeat(257)
    );
    let (e, ok) = theo(dir.path(), &many, &["--check"]);
    let e = e.to_string();
    assert!(
        !ok && e.contains("at most 256 light lines") && e.contains("\"line\":259"),
        "{e}"
    );
}

#[test]
fn a_model_of_a_library_brings_its_light() {
    let dir = tempfile::tempdir().unwrap();
    let pack = dir.path().join("home.thlib");
    std::fs::write(
        &pack,
        "theolib 1\nmodel Taper\n param height .2\n mat Wax e8dcc0\n cylinder Wax 0,0,.1 .02 .2\n glow 0,0,$height power=.3 flicker=.2\nend\n",
    )
    .unwrap();
    let area = "world A\nuse home:Taper\nput Taper 0,0,0\nput Taper 1,0,0\n";
    let lib = format!("home={}", pack.display());
    let (receipt, ok) = theo(dir.path(), area, &["--check", "--library", &lib]);
    assert!(ok, "{receipt}");
    assert_eq!(receipt["lamps"]["glow"], 2);
}
