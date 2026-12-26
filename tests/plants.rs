//! Plants of the catalog and fields, from the script to the finished scene.
use serde_json::Value;
use std::io::Write;
use std::process::{Command, Stdio};

fn theo(args: &[&str], script: &str, expect: i32) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_theo"))
        .args(["script", "-"])
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    input.write_all(script.as_bytes()).unwrap();
    drop(input);
    let out = child.wait_with_output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    let short: String = text.chars().take(400).collect();
    assert_eq!(out.status.code(), Some(expect), "{short}");
    text
}
fn json(args: &[&str], script: &str) -> Value {
    serde_json::from_str(&theo(args, script, 0)).unwrap()
}
fn places<'a>(world: &'a Value, id: &'a str) -> impl Iterator<Item = &'a Value> {
    let all = world["place"].as_array().unwrap().iter();
    all.filter(move |p| p["id"].as_str().unwrap().starts_with(id))
}

#[test]
fn plants_appear_by_name() {
    // One copy is enough, unused variants stay away.
    let text = "world A\nput bush 2,3\nput fern 0,0\nput palm 9,0\n";
    let world = json(&["--expand"], text);
    let all = world["prototypes"].as_array().unwrap();
    assert_eq!(all.len(), 3);
    let palm = all
        .iter()
        .find(|p| p["id"].as_str().unwrap().starts_with("palm"));
    assert_eq!(palm.unwrap()["colliders"], 1);
    let bush = all
        .iter()
        .find(|p| p["id"].as_str().unwrap().starts_with("bush"));
    assert!(bush.unwrap().get("colliders").is_none());
    let info = json(&["--check"], text);
    assert!(info.get("hints").is_none(), "{info}");

    let text = "world A\nscatter bush 12 -9,-9,9,9 spacing=1\n";
    let world = json(&["--expand"], text);
    assert_eq!(world["prototypes"].as_array().unwrap().len(), 4);
    assert_eq!(world, json(&["--expand"], text));
}

#[test]
fn season_quality_and_own_models() {
    let of = |text: &str| json(&["--expand"], text)["prototypes"][0]["recipe"]["make"].clone();
    let plant = of("world A\nground season=autumn cover=meadow\nput bush 2,3 snap=true\n");
    assert_eq!(plant["plant"]["season"], "autumn");
    let plant = of("world A\nquality blockout\nput bush 2,3\n");
    assert_eq!(plant["plant"]["detail"], 0.4);
    let plant = of("world A\nasset bush flower form=poppy color=aa2030\nput bush 2,3\n");
    assert_eq!(plant["plant"]["form"], "poppy");
    let own = "world A\nmodel fern\nbox Moss 0,0,.2 1,1,.4\nend\nput fern 0,0\n";
    let world = json(&["--expand"], own);
    assert!(world["prototypes"][0]["model"].is_object());

    let bad = theo(
        &["--check"],
        "world A\nasset A bush form=red\nput A 0,0\n",
        2,
    );
    assert!(bad.contains("no other forms"), "{bad}");
    let bad = theo(
        &["--check"],
        "world A\nasset A bush lod=100@5\nput A 0,0\n",
        2,
    );
    assert!(bad.contains("leave lod out"), "{bad}");
}

#[test]
fn a_field_follows_the_ground() {
    let text = "world A seed=5\nground cover=meadow size=40 cells=20 relief=4\n\
        field 1,2 20,30 crop=cabbage yaw=20\nscatter birch 30 -19,-19,19,19 snap=true\n";
    let world = json(&["--expand"], text);
    let soil: Vec<_> = world["prototypes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["id"].as_str().unwrap().starts_with("ThField"))
        .collect();
    assert!(soil.len() > 3);
    // Neighbouring pieces share their seam, on slopes as well.
    let heights = |p: &Value| -> Vec<f64> {
        let at = places(&world, p["id"].as_str().unwrap()).next().unwrap();
        let base = at["at"][2].as_f64().unwrap();
        let all = p["recipe"]["make"]["furrows"]["heights"].as_array();
        all.unwrap()
            .iter()
            .map(|h| h.as_f64().unwrap() + base)
            .collect()
    };
    let columns = 2 * soil[0]["recipe"]["make"]["furrows"]["rows"]
        .as_u64()
        .unwrap() as usize
        + 1;
    let (a, b) = (heights(soil[0]), heights(soil[1]));
    for (x, y) in a[a.len() - columns..].iter().zip(&b[..columns]) {
        assert!((x - y).abs() < 0.003, "{x} {y}");
    }
    let spread = |h: &[f64]| {
        h.iter().copied().fold(f64::MIN, f64::max) - h.iter().copied().fold(f64::MAX, f64::min)
    };
    assert!(soil.iter().any(|p| spread(&heights(p)) > 0.2));

    let (s, c) = 20f64.to_radians().sin_cos();
    let local = |p: &Value| {
        let [x, y] = [0, 1].map(|i| p["at"][i].as_f64().unwrap() - [1., 2.][i]);
        [x * c + y * s, y * c - x * s]
    };
    assert!(places(&world, "cabbage").count() > 1000);
    for p in places(&world, "cabbage") {
        let [x, y] = local(p);
        assert!(x.abs() < 10. && y.abs() < 15. && p["snap"] == true);
    }
    // Trees keep out.
    assert_eq!(places(&world, "birch").count(), 30);
    for p in places(&world, "birch") {
        let [x, y] = local(p);
        assert!(x.abs() > 10. || y.abs() > 15.);
    }
    let info = json(&["--check"], text);
    assert!(info.get("hints").is_none(), "{info}");
}

/// The soil runs down into the ground at both ends of a row.
#[test]
fn plants_at_the_end_of_a_row_stand_on_the_soil() {
    for (crop, ridge) in [
        ("wheat", 0.05),
        ("cabbage", 0.13),
        ("corn", 0.11),
        ("vines", 0.08),
        ("flowers", 0.1),
        ("carrots", 0.13),
        ("pumpkins", 0.12),
        ("tomatoes", 0.13),
    ] {
        let id = match crop {
            "vines" => "vine",
            "tomatoes" => "tomato",
            c => c.strip_suffix('s').unwrap_or(c),
        };
        for more in ["", " furrows=false"] {
            let text = format!("world A\nfield 0,0 8,9 crop={crop}{more}\n");
            let world = json(&["--expand"], &text);
            let mut ends = 0;
            for p in places(&world, id) {
                let [y, z] = [1, 2].map(|i| p["at"][i].as_f64().unwrap());
                // Twelve steps of 0.75 m, the last one is the slope.
                let share = ((4.5 - y.abs()) / 0.75).min(1.);
                let soil = -0.05 + share * (ridge + 0.035 + 0.05);
                let soil = if more.is_empty() { soil } else { 0. };
                assert!(
                    (-0.02..=0.).contains(&(z - soil)),
                    "{crop}{more} {y}: {z} {soil}"
                );
                ends += usize::from(share < 1.);
            }
            assert!(ends > 0 || ["vines", "pumpkins"].contains(&crop), "{crop}");
        }
    }
}

#[test]
fn crops_and_mistakes() {
    for crop in ["corn", "vines", "flowers", "pumpkins", "fern"] {
        let text = format!("world A\nfield 0,0 6,6 crop={crop}\n");
        assert!(json(&["--check"], &text).get("hints").is_none(), "{crop}");
    }
    let own = "world A\nmodel Post\nbox Bark 0,0,.5 .1,.1,1\nend\nfield 0,0 6,6 crop=Post rows=2\n";
    let world = json(&["--expand"], own);
    assert_eq!(places(&world, "Post").count(), 21);
    let bad = theo(&["--check"], "world A\nfield 0,0 6,6 crop=rice\n", 2);
    assert!(bad.contains("unknown crop rice"), "{bad}");
    let far = "world A\nground size=10 grid=2,2\nfield 0,0 90,6 crop=corn\n";
    let bad = theo(&["--check"], far, 2);
    assert!(bad.contains("line\":3"), "{bad}");
}

#[test]
fn forests_of_modelled_trees() {
    for tree in ["spruce", "scots_pine", "oak_tree", "beech", "linden"] {
        let text = format!("world A\nput {tree} 0,0\n");
        let world = json(&["--expand"], &text);
        assert_eq!(places(&world, tree).count(), 1, "{tree}");
    }
    let forest = |cover: &str| {
        let text = format!("world A seed=5\nlandscape 120,120 cover={cover}\n");
        assert!(json(&["--check"], &text).get("hints").is_none(), "{cover}");
        json(&["--expand"], &text)
    };
    let mixed = forest("mixed");
    for tree in ["ThSpruce", "ThBeech"] {
        assert!(places(&mixed, tree).count() > 5, "{tree}");
    }
    assert_eq!(places(&mixed, "ThTree").count(), 0);
    let dark = forest("spruce");
    assert!(places(&dark, "ThSpruce").count() > 20);
    assert_eq!(places(&dark, "ThBeech").count(), 0);
    forest("pines");
    forest("leafy");
    let bad = theo(&["--check"], "world A\nlandscape 90,90 cover=jungle\n", 2);
    assert!(bad.contains("mixed"), "{bad}");
}
