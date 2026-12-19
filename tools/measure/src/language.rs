//! Fixed scripts, actual CLI requests and separate Blender geometry probes.
//! No hidden setup functions are available to any benchmark fragment.
use crate::{
    Case, Result,
    tokens::{self, count, payload},
    verify,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Task {
    id: String,
    group: String,
    task: String,
    short: String,
    named: String,
    graph: Value,
    blender: String,
    fault: [String; 3],
}

fn tasks() -> Result<Vec<Task>> {
    Ok(serde_json::from_str(include_str!("../language.json"))?)
}
pub fn surfaces(exe: &Path) -> Result<Value> {
    let cases = tasks()?
        .into_iter()
        .map(|t| Case {
            id: t.id,
            group: t.group,
            task: t.task,
            theo: t.short,
            expanded: Some(t.named),
            bob: String::new(),
            blender: t.blender,
        })
        .collect::<Vec<_>>();
    verify::verify(&cases, exe)
}

fn plan(exe: &Path, p: &str) -> Result<Value> {
    let result = Command::new(exe).args(["--plan", p]).output()?;
    if !result.status.success() || !result.stderr.is_empty() {
        return Err(format!("Plan failure: {p} {result:?}").into());
    }
    Ok(serde_json::from_slice(&result.stdout)?)
}

fn pct(n: u64, denom: u64) -> f64 {
    (10000. * (1. - n as f64 / denom as f64)).round() / 100.
}

pub fn evaluate(exe: &Path) -> Result<Value> {
    let exe = exe.canonicalize()?;
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("x.glb");
    let mut child = Command::new(&exe)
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

    let mut rows = vec![];
    for t in tasks()? {
        let graph = t.graph.to_string();
        let [good, bad, err] = &t.fault;
        let failed = t.short.replacen(good, bad, 1);
        let edit = format!("^{bad}=>{good}");
        if t.short.matches(good).count() != 1 || failed.matches(bad).count() != 1 {
            return Err(format!("ambiguous mutation: {}", t.id).into());
        }
        let mut reference = None;
        for program in [&t.short, &t.named, &graph] {
            if plan(&exe, program)? != t.graph {
                return Err(format!("{}: graph differs, {program}", t.id).into());
            }
            let response = request(program)?;
            let tris = response
                .parse::<usize>()
                .map_err(|_| format!("{}: {response}", t.id))?;
            let data = fs::read(&path)?;
            if tris == 0 || !data.starts_with(b"glTF") {
                return Err(format!("{}: missing GLB", t.id).into());
            }
            if let Some((expected, bytes)) = &reference {
                if expected != &response || bytes != &data {
                    return Err(format!("{}: exported bytes or counts differ", t.id).into());
                }
            } else {
                reference = Some((response, data));
            }
        }
        let (ok, bytes) = reference.ok_or("no reference result")?;
        let message = request(&failed)?;
        let diagnostic: Value = serde_json::from_str(&message)?;
        if diagnostic["err"] != *err || fs::read(&path)? != bytes || request("?t")? != ok {
            return Err(format!("{}: wrong rejection or lost result: {diagnostic}", t.id).into());
        }
        if request(&edit)? != ok || fs::read(&path)? != bytes {
            return Err(format!("{}: one edit was insufficient", t.id).into());
        }
        let full = request("?")?;
        let small = request("?t")?;
        if small != ok {
            return Err("bad readback".into());
        }
        let task = count(&format!("Export x.glb. {}", t.task));
        let answer = count(&ok);
        let good_total = task + payload(&t.short) + answer;
        let retry = task + payload(&failed) + count(&message) + payload(&edit) + answer;
        rows.push(json!({
            "id":t.id,"group":t.group,"triangles":ok.parse::<usize>()?,"glb_bytes":bytes.len(),
            "short":count(&t.short),"named":count(&t.named),"graph":count(&graph),
            "blender":count(&format!("{}{}",tokens::HEADER,t.blender)),
            "blender_fragment":count(&t.blender),
            "task":task,"request":payload(&t.short),"success":answer,"invalid_request":payload(&failed),
            "diagnostic":diagnostic,"error":count(&message),"edit":payload(&edit),
            "first_try":good_total,"one_retry":retry,
            "full_query":payload("?")+count(&full),"selected_query":payload("?t")+count(&small),
        }));
    }
    drop(send);
    if !child.wait()?.success() {
        return Err("stream failed".into());
    }
    let mut groups = json!({});
    for group in ["development", "control", "all"] {
        let selected = rows
            .iter()
            .filter(|r| group == "all" || r["group"] == group)
            .collect::<Vec<_>>();
        let mut totals = json!({"tasks":selected.len()});
        for key in [
            "short",
            "named",
            "graph",
            "blender",
            "blender_fragment",
            "task",
            "request",
            "success",
            "invalid_request",
            "error",
            "edit",
            "first_try",
            "one_retry",
            "full_query",
            "selected_query",
        ] {
            totals[key] = json!(
                selected
                    .iter()
                    .map(|r| r[key].as_u64().unwrap())
                    .sum::<u64>()
            );
        }
        for base in ["blender", "blender_fragment", "named", "graph"] {
            totals[format!("less_vs_{base}_pct")] = json!(pct(
                totals["short"].as_u64().unwrap(),
                totals[base].as_u64().unwrap()
            ));
        }
        groups[group] = totals;
    }
    let n = rows.len();
    Ok(json!({
        "encoding":"o200k_base",
        "scope":"Fixed, authored programs. Script tokens exclude wrappers. Blender includes import and clean scene, fragment also reported. Session costs include task, JSON stdin and actual replies, excluding startup, probes and model reasoning. One scripted error per task. No live agent trial.",
        "start":count(&json!({"argv":["theo","-i","-o","x.glb"]}).to_string()),
        "matched_plans":3*n,"exports":3*n,"same_glb":n,"expected_rejections":n,"preserved":n,"one_edit_recoveries":n,
        "groups":groups,"cases":rows,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent_language_tasks_have_unique_reversible_mutations() {
        let cases = tasks().unwrap();
        assert_eq!(cases.len(), 24);
        let mut ids = std::collections::BTreeSet::new();
        for group in ["development", "control"] {
            assert_eq!(cases.iter().filter(|t| t.group == group).count(), 12);
        }
        for t in cases {
            let [good, bad, code] = &t.fault;
            assert!(ids.insert(t.id));
            assert_ne!(good, bad);
            assert!(!code.is_empty());
            assert!(t.short.starts_with("v3;") && t.named.starts_with("v3;"));
            assert_eq!(t.graph["v"], 3);
            assert_eq!(t.short.matches(good).count(), 1);
            let broken = t.short.replace(good, bad);
            assert_eq!(broken.matches(bad).count(), 1);
            assert_eq!(broken.replace(bad, good), t.short);
        }
    }
}
