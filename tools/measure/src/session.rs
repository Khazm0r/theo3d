//! Replay a persistent Theo process. Count actual replies and a specified
//! compact JSON envelope. These are controlled tool transcripts, not model bills.
use crate::tokens::{count, measure, payload};
use crate::{Case, Result};
use serde_json::{Value, json};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};

pub fn replay(cases: &[Case], theo: &Path) -> Result<Value> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("x.glb");
    let reference = dir.path().join("reference.glb");
    let mut child = Command::new(theo.canonicalize()?)
        .current_dir(dir.path())
        .args(["-i", "-o", "x.glb"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut send = child.stdin.take().ok_or("stdin")?;
    let mut read = BufReader::new(child.stdout.take().ok_or("stdout")?);
    let mut request = |s: &str| -> Result<String> {
        writeln!(send, "{s}")?;
        send.flush()?;
        let mut line = String::new();
        if read.read_line(&mut line)? == 0 {
            return Err("unexpected EOF".into());
        }
        Ok(line.trim_end().to_owned())
    };

    let baseline = measure(cases);
    let start = count(&json!({"argv":["theo","-i","-o","x.glb"]}).to_string());
    let mut first_try = start;
    let mut one_retry = start;
    let mut full_cost = 0;
    let mut selected_cost = 0;
    let mut rows = vec![];
    for (i, c) in cases.iter().enumerate() {
        let single = Command::new(theo)
            .arg(&c.theo)
            .arg("-o")
            .arg(&reference)
            .output()?;
        if !single.status.success() {
            return Err(format!("{} single request failed", c.id).into());
        }
        let expect = fs::read(&reference)?;
        let ok = request(&c.theo)?;
        let tri: usize = ok.parse()?;
        if tri == 0 || fs::read(&file)? != expect {
            return Err("session export differs from standalone".into());
        }
        let bad = format!("{}?", c.theo);
        let err = request(&bad)?;
        let diagnostic: Value = serde_json::from_str(&err)?;
        if diagnostic["err"] != "syntax" || fs::read(&file)? != expect {
            return Err("unreported error or output changed on invalid request".into());
        }
        let edit = "^?=>";
        let fixed = request(edit)?;
        if fixed != ok || fs::read(&file)? != expect {
            return Err("repaired result differs".into());
        }
        // Independent, optional readback. Exclude these probes from both
        // build scenarios, which already include the export result.
        let all = request("?")?;
        let full: Value = serde_json::from_str(&all)?;
        let part = &full["parts"][0];
        let key = format!("?{}.v", part["id"].as_str().ok_or("missing id")?);
        let selected = request(&key)?;
        if serde_json::from_str::<Value>(&selected)? != part["volume"] {
            return Err("different selected volume".into());
        }
        full_cost += payload("?") + count(&all);
        selected_cost += payload(&key) + count(&selected);
        let task = baseline["cases"][i]["theo"]["task"].as_u64().unwrap() as usize;
        let good = task + payload(&c.theo) + count(&ok);
        let retry = task + payload(&bad) + count(&err) + payload(edit) + count(&fixed);
        first_try += good;
        one_retry += retry;
        rows.push(
            json!({"id":c.id,"task":task,"request":payload(&c.theo),"success":count(&ok),
            "invalid_request":payload(&bad),"error":count(&err),"edit":payload(edit),
            "actual_error":diagnostic,"triangles":tri,"first_try":good,"one_retry":retry}),
        );
    }
    drop(send);
    if !child.wait()?.success() {
        return Err("session exited with error".into());
    }
    let against = |name: &str, n: usize| {
        let total = baseline["groups"]["all"][name]["blender"].as_u64().unwrap();
        json!({"stream":n,"standalone_blender":total,
            "less_pct":(10000.*(1.-n as f64/total as f64)).round()/100.})
    };
    Ok(json!({
        "method":"One stream start per scenario, task once per case. Count JSON stdin requests including escaped LF and actual reply lines without LF. Blender uses the standalone normalized reference, not a persistent service.",
        "volume_query":{"note":"Separate first-part volume readback, query and actual reply only, assuming the id is known.","full":full_cost,"selected":selected_cost},
        "start":start,"first_try":against("first_try",first_try),
        "one_retry":against("one_retry",one_retry),"cases":rows
    }))
}
