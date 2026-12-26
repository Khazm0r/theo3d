//! `hill` raises or sinks the ground, and what is written later follows it.
use serde_json::Value;
use std::{
    io::Write,
    process::{Command, Stdio},
};

fn run(args: &[&str], text: &str, ok: bool) -> String {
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
fn scene(seed: u32, body: &str) -> String {
    format!("world Hill seed={seed}\nquality blockout\n{body}\n")
}
fn unpack(text: &str) -> String {
    run(&["script", "-", "--unpack"], text, true)
}
fn check(text: &str) -> Value {
    let out = run(&["script", "-", "--check", "--draft"], text, true);
    serde_json::from_str(&out).unwrap()
}
fn sound(text: &str) {
    let result = check(text);
    assert!(result.get("hints").is_none(), "{text}\n{result}");
}
/// The message of a mistake in the hill, which is always line 4.
fn fails(land: &str, hill: &str, words: &str) {
    let text = scene(5, &format!("{land}\n{hill}"));
    let out = run(&["script", "-", "--check", "--draft"], &text, false);
    let line = text.lines().position(|l| l.starts_with("hill")).unwrap() + 1;
    let e: Value = serde_json::from_str(&out).unwrap();
    assert!(e["message"].as_str().unwrap().contains(words), "{out}");
    assert_eq!(e["line"], line, "{out}");
}
fn option(text: &str, start: &str, key: &str) -> f64 {
    let line = text.lines().find(|l| l.starts_with(start)).expect(start);
    let word = line.split(' ').find_map(|w| w.strip_prefix(key));
    word.expect(key).parse().unwrap()
}

const LAND: &str = "landscape 300,300 relief=6 edge=open ground=meadow";

#[test]
fn a_castle_stands_on_a_hill_of_every_landscape() {
    std::thread::scope(|s| {
        for (seed, land, at) in [
            (1, LAND, [0, 20]),
            (2, "landscape 320,320 relief=9 ground=meadow", [10, 0]),
            (3, "landscape 340,340 kind=desert", [-10, 20]),
            (4, "landscape 340,340 kind=swamp", [0, 30]),
            (5, "landscape 460,460 kind=coast", [0, -90]),
            (
                6,
                "ground first=-4,-4 grid=8,8 size=40 cells=20 relief=7 cover=meadow",
                [0, 0],
            ),
        ] {
            s.spawn(move || {
                let [x, y] = at;
                let place = |a: i32, b: i32| format!("{},{}", x + a, y + b);
                let text = scene(
                    seed,
                    &format!(
                        "{land}\nhill {} height=13 top=80,70 slope=.4\n\
                         building Keep style=castle at={}\nroom Hall 14,18,6\nend\n\
                         tower Watch 7,5 floors=2 at={}\n\
                         dungeon Crypt rooms=6 seed={seed} at={}\n\
                         barrier {} {} {} {} close=true kind=town style=castle gate={}\n\
                         path {} {} to=Keep",
                        place(0, 0),
                        place(0, 8),
                        place(-22, 4),
                        place(20, -6),
                        place(-31, -26),
                        place(31, -26),
                        place(31, 27),
                        place(-31, 27),
                        place(0, -26),
                        place(4, -100),
                        place(0, -28)
                    ),
                );
                let plain = unpack(&text);
                let top = option(&plain, "hill ", "level=");
                for name in ["Keep", "Watch", "Crypt"] {
                    let level = option(&plain, &format!("plot {name} "), "level=");
                    assert!((level - top).abs() < 0.02, "{name}: {level} on {top}");
                }
                sound(&text);
                // The finished lines give the same ground once more.
                assert_eq!(option(&unpack(&plain), "hill ", "level="), top);
            });
        }
    });
}

#[test]
fn hills_stand_on_each_other_and_hollows_sink() {
    for seed in [1, 8, 21] {
        let text = scene(
            seed,
            &format!(
                "{LAND}\nhill 0,0 height=8 top=100,80\nhill 16,10 height=7 top=26,24 slope=.5\n\
                 hill -36,8 height=-3 top=14,12 slope=.5\n\
                 building Den at=16,10\nroom Hall 8,9,4\nroom Cellar 6,6,3 under=Hall\nend\n\
                 building Pit at=-36,8\nroom Hall 6,6,3\nend\n\
                 path 16,-90 to=Den"
            ),
        );
        let plain = unpack(&text);
        let levels: Vec<f64> = plain
            .lines()
            .filter(|l| l.starts_with("hill "))
            .map(|l| option(l, "hill ", "level="))
            .collect();
        assert!((levels[1] - levels[0] - 7.).abs() < 1e-6, "{levels:?}");
        assert!((levels[2] - levels[0] + 3.).abs() < 0.3, "{levels:?}");
        assert!((option(&plain, "plot Den ", "level=") - levels[1]).abs() < 0.02);
        assert!((option(&plain, "plot Pit ", "level=") - levels[2]).abs() < 0.02);
        sound(&text);
    }
}

#[test]
fn centimetres_and_metres_give_the_same_hill() {
    let small = scene(
        3,
        &format!("{LAND}\nunit cm\nhill 6000,-5000 height=900 top=4000,3000 yaw=30"),
    );
    let line = |text: &str| {
        let text = unpack(text);
        let line = text.lines().find(|l| l.starts_with("hill ")).unwrap();
        line.to_owned()
    };
    let one = line(&small);
    assert_eq!(
        one,
        line(&scene(
            3,
            &format!("{LAND}\nhill 60,-50 height=9 top=40,30 yaw=30")
        ))
    );
    assert_ne!(
        one,
        line(&scene(
            4,
            &format!("{LAND}\nhill 60,-50 height=9 top=40,30 yaw=30")
        ))
    );
}

#[test]
fn a_hill_that_does_not_fit_says_why() {
    fails(LAND, "hill 140,0 height=5 top=40,40", "beyond the ground");
    fails(
        LAND,
        "hill 100,0 height=20 top=40,40",
        "sides of the hill need",
    );
    fails("# nothing", "hill 0,0", "above the hill");
    fails(LAND, "hill 0,0 height=.1", "at least");
    fails(LAND, "hill 0,0 slope=9", "0.05..3");
    fails(LAND, "hill 0,0 height=3 level=3", "not both");
    let lake = format!("{LAND}\nlake 40,30 at=40,0");
    fails(
        &lake,
        "hill 0,0 height=8 top=40,40",
        "reaches into the lake",
    );
    let house = format!("{LAND}\nbuilding Den at=30,0\nroom Hall 6,6,3\nend");
    fails(&house, "hill 0,0 height=8 top=40,40", "ground of Den");
    // A hollow would cut into rooms that a hill only covers.
    let vault = format!("{LAND}\ndungeon Deep rooms=8 seed=2 at=0,-40");
    fails(&vault, "hill 0,-20 height=-5 top=30,30", "ground of Deep");
    let hall = format!("{LAND}\nhall 12,16,5 at=0,20");
    fails(&hall, "hill 0,0 height=6 top=30,30", "ground of a hall");
    let coast = "landscape 460,460 kind=coast";
    fails(
        coast,
        "hill 0,120 height=9 top=40,40",
        "reaches into the sea",
    );
    fails(
        "landscape 340,340 kind=swamp",
        "hill 0,0 height=-4 top=20,20",
        "below the water",
    );
}

#[test]
fn a_pond_lies_on_a_hill_at_its_height() {
    let land = format!("{LAND}\nhill 0,0 level=12 top=60,60");
    let text = |z: &str| scene(2, &format!("{land}\npond 12,10 at=5,5{z}"));
    let out = run(&["script", "-", "--check", "--draft"], &text(""), false);
    assert!(out.contains("use at=5,5,12"), "{out}");
    sound(&text(",12"));
}

#[test]
fn a_hill_too_steep_to_climb_is_a_hint() {
    let text = |slope: &str| {
        scene(
            2,
            &format!("{LAND}\nhill 0,0 height=9 top=40,40 slope={slope}"),
        )
    };
    sound(&text(".6"));
    let result = check(&text("1.4"));
    assert_eq!(result["hints"][0]["why"], "steep", "{result}");
    assert_eq!(result["hints"][0]["line"], 4, "{result}");
}
