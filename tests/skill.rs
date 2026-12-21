//! Run the actual examples from the packaged Markdown without a shell.
use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

const SKILL: &str = include_str!("../skills/theo/SKILL.md");
const GUIDE: &str = include_str!("../skills/theo/references/agent.md");

fn setup() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let dst = dir.path().join("examples/agent");
    fs::create_dir_all(&dst).unwrap();
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/agent");
    for e in fs::read_dir(src).unwrap() {
        let e = e.unwrap();
        fs::copy(e.path(), dst.join(e.file_name())).unwrap();
    }
    dir
}

fn execute(dir: &Path, line: &str, stdin: &str, status: i32) -> String {
    let mut args = vec![];
    for (i, piece) in line.strip_prefix("theo ").unwrap().split('\'').enumerate() {
        if i % 2 == 0 {
            args.extend(piece.split_whitespace());
        } else {
            args.push(piece);
        }
    }
    let mut child = Command::new(env!("CARGO_BIN_EXE_theo"))
        .args(&args)
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(
        out.status.code(),
        Some(status),
        "{line} {text} {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.stderr.is_empty() && !text.is_empty(), "{line}");
    text
}

#[test]
fn skill_commands_and_modelling_fragments() {
    let tmp = setup();
    let d = tmp.path();
    let code = SKILL.split('`').skip(1).step_by(2).collect::<Vec<_>>();
    let lines = code
        .iter()
        .filter(|s| s.starts_with("theo "))
        .collect::<Vec<_>>();
    assert_eq!(lines.len(), 14);
    for line in lines {
        if *line == "theo -i" {
            let reply = execute(d, line, "hub:b2\n^b2=>b3\n?hub.v\n", 0);
            let last: Value = serde_json::from_str(reply.lines().last().unwrap()).unwrap();
            assert_eq!(last, 27.);
        } else {
            let s = execute(d, line, "", 0);
            if *line == "theo info --check" {
                let info: Value = serde_json::from_str(&s).unwrap();
                assert_eq!(info["check"]["ok"], true);
                assert_eq!(info["contracts"]["script"], 1);
                assert_eq!(info["check"]["script"], true);
            } else if *line == "theo spec areas" {
                assert!(s.contains("prefab"));
                assert!(s.contains("--review"));
                assert!(s.contains("--godot-stage"));
            } else if *line == "theo spec script" {
                assert!(s.contains("AREA.ths"));
                assert!(s.contains("--godot-only"));
            } else if *line == "theo spec script nature" {
                assert!(s.contains("impact=auto"));
                assert!(s.contains("bake=auto"));
                assert!(s.contains("--draft"));
            } else if *line == "theo spec generate game atlas world" {
                for topic in ["generate", "game", "atlas", "world"] {
                    assert!(s.lines().any(|row| row.split_once(' ').unwrap().0 == topic));
                }
            } else if line.starts_with("theo agent") {
                let j: Value = serde_json::from_str(&s).unwrap();
                assert_eq!(j["ok"], true);
                assert_eq!(j["values"], json!({"l":-16.,"rr":16.}));
            }
        }
    }
    for model in [
        "!3@x2!2@y4",
        "~x",
        "b/0 1",
        "b2;c.5 4;-",
        "b2%0 1 .25",
        *code.iter().find(|s| s.starts_with("v3;d=")).unwrap(),
    ] {
        assert!(code.contains(&model));
        let p = match model {
            "~x" => "b@x2~x",
            "!3@x2!2@y4" => "b!3@x2!2@y4",
            _ => model,
        };
        let got = execute(d, &format!("theo '{p}' -m t"), "", 0);
        assert!(got.trim().parse::<usize>().unwrap() > 0);
    }
    assert!(fs::read(d.join("rad.glb")).unwrap().starts_with(b"glTF"));
    assert!(
        fs::read(d.join("rohr.png"))
            .unwrap()
            .starts_with(b"\x89PNG")
    );
}
#[test]
fn agent_guide_from_job_to_evidence_and_styled_glb() {
    let tmp = setup();
    let d = tmp.path();
    let examples = GUIDE
        .lines()
        .filter(|l| l.starts_with("{\"v\":"))
        .collect::<Vec<_>>();
    assert_eq!(examples.len(), 2);
    fs::write(d.join("probe.json"), examples[0]).unwrap();
    let out = execute(d, "theo agent - --source", examples[1], 0);
    let visual: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(visual["got"], json!([18., 24.]));
    let commands = GUIDE
        .lines()
        .filter(|l| l.starts_with("theo "))
        .collect::<Vec<_>>();
    assert_eq!(commands.len(), 7);
    let mut replies = vec![];
    for (line, status) in commands.into_iter().zip([4, 0, 0, 4, 4, 0, 0]) {
        let s = execute(d, line, "", status);
        if line.starts_with("theo agent ") {
            replies.push(serde_json::from_str::<Value>(&s).unwrap());
        }
    }
    assert_eq!(replies[0]["open"][0]["got"], 0.004);
    assert_eq!(replies[1]["source"], "v3;w=12mm;b(w)");
    assert_eq!(replies[2]["values"], json!({"l":-16.,"rr":16.}));
    assert!(
        replies[2]["trace"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["result"] == "regression")
    );
    assert_eq!(replies[3]["values"], json!({"w":9.}));
    assert!(
        fs::read_to_string(d.join("teil.theo"))
            .unwrap()
            .contains("w=9mm")
    );
    assert_eq!(replies[4]["stop"], "paused");
    assert_eq!(replies[4]["used"]["trials"], 2);
    assert_eq!(
        replies[5]["values"],
        json!({"hub":0.,"achsX":55.,"laenge":137.,"dachZ":148.,"hals":30.})
    );
    assert_eq!(replies[5]["got"][4], 40.);
    assert_eq!(replies[5]["used"]["changes"], 5);
    assert_eq!(replies[5]["got"][9], 239.);
    assert_eq!(
        fs::read(d.join("lok.theo")).unwrap(),
        fs::read(d.join("pruefung/best.theo")).unwrap()
    );
    for name in ["lok.glb", "wuerfel.glb"] {
        assert!(fs::read(d.join(name)).unwrap().starts_with(b"glTF"));
    }
    let report: Value =
        serde_json::from_slice(&fs::read(d.join("pruefung/report.json")).unwrap()).unwrap();
    assert_eq!(report["trace"], replies[5]["trace"]);
    for tag in ["input", "best"] {
        for view in ["front", "top"] {
            for pass in ["id", "beauty"] {
                let p = d.join(format!("pruefung/{tag}-{view}-{pass}.png"));
                assert!(fs::read(p).unwrap().starts_with(b"\x89PNG"));
            }
        }
    }
}

#[test]
fn theoscript_guide_builds_its_gate_and_real_examples() {
    let dir = setup();
    let d = dir.path();
    let guide = include_str!("../skills/theo/references/theoscript.md");
    let gate = guide
        .split("```")
        .nth(1)
        .unwrap()
        .split_once('\n')
        .unwrap()
        .1;
    fs::write(d.join("Tor.ths"), gate).unwrap();
    let checked = execute(d, "theo script Tor.ths --check", "", 0);
    let value: Value = serde_json::from_str(&checked).unwrap();
    assert_eq!(value["area"], "Tor");
    assert_eq!(value["instances"], 1);
    let readme = include_str!("../docs/theoscript.md");
    let mut verified = 0;
    for block in readme.split("```").skip(1).step_by(2) {
        if let Some(("text", content)) = block.split_once('\n') {
            if content.starts_with("world ") {
                let v: Value =
                    serde_json::from_str(&execute(d, "theo script - --check", content, 0)).unwrap();
                assert_eq!(v["ok"], true);
                if v["area"] == "Allee" {
                    assert!(readme.contains(&v.to_string()));
                }
                verified += 1;
            }
        }
    }
    assert_eq!(verified, 2);
}
