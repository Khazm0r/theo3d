//! The comparison names what differs and never touches its inputs.
use serde_json::{Value, json};
use std::fs::{self, File};
use std::path::Path;
use std::process::Command;
use theo_render::{Picture, write_rgba};

fn theo(dir: &Path, args: &[&str]) -> (Value, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_theo"))
        .args(args)
        .env("THEO_JOBS", "3")
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let answer = serde_json::from_slice(&out.stdout).unwrap();
    (answer, out.status.code().unwrap())
}

/// A picture from a colour per pixel, with positions from 0 to 1.
fn paint(file: &Path, [w, h]: [u32; 2], color: impl Fn(f64, f64) -> [u8; 3]) {
    let mut pixels = vec![];
    for y in 0..h {
        for x in 0..w {
            let [r, g, b] = color(f64::from(x) / f64::from(w), f64::from(y) / f64::from(h));
            pixels.extend([r, g, b, 255]);
        }
    }
    write_rgba([w, h], &pixels, File::create(file).unwrap()).unwrap();
}

/// Tiles across the whole picture, so that every third has outlines.
fn tiles(x: f64, y: f64) -> [u8; 3] {
    let odd = ((x * 24.) as i32 + (y * 15.) as i32) % 2 == 0;
    if odd { [150, 130, 110] } else { [90, 80, 70] }
}

fn compare(dir: &Path, a: &str, b: &str) -> Value {
    let (reply, code) = theo(dir, &["concept", a, b, "-o", "sheet.png"]);
    assert_eq!((code, &reply["ok"]), (0, &json!(true)), "{reply}");
    reply
}

#[test]
fn names_light_colour_frame_and_empty_regions() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    let size = [480, 300];
    paint(&d.join("a.png"), size, tiles);
    // The same picture at another resolution is no difference.
    paint(&d.join("big.png"), [960, 600], tiles);
    let same = compare(d, "a.png", "big.png");
    assert_eq!(same["issues"], json!([]), "{same}");
    assert_eq!(same["concept"], same["built"]);
    assert!(same.get("regions").is_none() && same.get("frame").is_none());

    paint(&d.join("dark.png"), size, |x, y| tiles(x, y).map(|c| c / 3));
    let dark = compare(d, "a.png", "dark.png");
    let issues = dark["issues"].as_array().unwrap();
    assert!(
        issues.contains(&json!("darker")) && issues.contains(&json!("flat")),
        "{dark}"
    );
    let reverse = compare(d, "dark.png", "a.png");
    assert!(
        reverse["issues"]
            .as_array()
            .unwrap()
            .contains(&json!("brighter"))
    );

    paint(&d.join("cold.png"), size, |x, y| {
        let [r, g, b] = tiles(x, y);
        [b, g, r]
    });
    assert_eq!(compare(d, "a.png", "cold.png")["issues"], json!(["cooler"]));

    // One missing thing at the lower right, everything else unchanged.
    paint(&d.join("hole.png"), size, |x, y| {
        if x > 0.66 && y > 0.66 {
            [120, 105, 90]
        } else {
            tiles(x, y)
        }
    });
    let hole = compare(d, "a.png", "hole.png");
    assert_eq!(hole["issues"], json!(["regions"]));
    assert_eq!(
        hole["regions"],
        json!([{"at":"bottom right","detail":"missing"}])
    );
    let extra = compare(d, "hole.png", "a.png");
    assert_eq!(
        extra["regions"],
        json!([{"at":"bottom right","detail":"too_much"}])
    );

    // A square concept is compared by its middle and names a fitting frame.
    paint(&d.join("square.png"), [600, 600], |x, y| {
        tiles(x, 0.1875 + 0.625 * (y - 0.1875) / 0.625)
    });
    let square = compare(d, "square.png", "a.png");
    assert_eq!(square["issues"][0], "frame");
    assert_eq!(square["frame"]["size"], json!([480, 480]));

    let sheet = Picture::read(&fs::read(d.join("sheet.png")).unwrap()).unwrap();
    assert_eq!(sheet.size, [2 * 760 + 24, 2 * 475 + 24]);
}

#[test]
fn bad_inputs_leave_everything_in_place() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    paint(&d.join("a.png"), [40, 30], tiles);
    paint(&d.join("line.png"), [900, 1], tiles);
    fs::write(d.join("notes.txt"), "no picture").unwrap();
    let before = fs::read(d.join("a.png")).unwrap();
    for (a, b, out) in [
        ("missing.png", "a.png", "x.png"),
        ("a.png", "notes.txt", "x.png"),
        ("a.png", "a.png", "a.png"),
        ("a.png", "a.png", "./a.png"),
    ] {
        let (reply, code) = theo(d, &["concept", a, b, "-o", out]);
        assert!(code != 0 && reply["err"] == "concept", "{reply}");
        assert!(!d.join("x.png").exists());
    }
    assert_eq!(fs::read(d.join("a.png")).unwrap(), before);
    compare(d, "line.png", "a.png");
}

#[test]
fn a_review_compares_its_main_view() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    fs::write(
        d.join("yard.ths"),
        "world Yard\ncamera 3,-5,2 0,0,.5\nstudio size=240,135 samples=2\n\
         light from=-3,-4,5 power=4\nmat Stone b0a090\nmodel Post at=0,0,0\n\
         box Stone 0,0,.5 1,1,1\nend\n",
    )
    .unwrap();
    let review = |out: &str, concept: &str| {
        theo(
            d,
            &[
                "script",
                "yard.ths",
                "-o",
                out,
                "--review",
                "--brief",
                "--concept",
                concept,
            ],
        )
    };
    paint(&d.join("sky.png"), [320, 180], |_, y| {
        [40, 60, (200. - 90. * y) as u8]
    });
    let (reply, code) = review("one", "sky.png");
    assert_eq!(code, 0, "{reply}");
    assert_eq!(reply["concept"]["file"], "concept.png");
    assert!(!reply["concept"]["issues"].as_array().unwrap().is_empty());
    assert!(reply["review"].get("concept").is_none());
    let read =
        |f: &str| -> Value { serde_json::from_slice(&fs::read(d.join(f)).unwrap()).unwrap() };
    assert_eq!(read("one/review.json")["concept"], reply["concept"]);
    assert_eq!(read("one/review.short.json")["concept"], reply["concept"]);
    assert!(d.join("one/concept.png").is_file());

    // Its own main view fits. The view itself stays the same either way.
    let (reply, _) = review("two", "one/world.png");
    assert_eq!(reply["concept"]["issues"], json!([]));
    let view = |f: &str| fs::read(d.join(f)).unwrap();
    assert!(view("one/world.png") == view("two/world.png"));

    let (reply, code) = review("three", "missing.png");
    assert!(code != 0 && reply["err"] == "concept", "{reply}");
    assert!(!d.join("three").exists());
}
