//! Static counts and controlled transcript costs, deliberately separate from
//! engine timing. No tokenizer vocabulary is shipped with Theo.
use crate::{Case, Result};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;
use tiktoken_rs::o200k_base_singleton;

pub const HEADER: &str = "import bpy\nbpy.ops.wm.read_factory_settings(use_empty=True)\n";
const EXPORT: &str = "\nbpy.ops.export_scene.gltf(filepath='x.glb')";
const OK: &str = r#"{"ok":true}"#;

pub fn count(s: &str) -> usize {
    o200k_base_singleton().count_ordinary(s)
}

pub fn size(s: &str) -> Value {
    json!({"bytes":s.len(),"tokens":count(s)})
}

/// One-off costs. Do not silently add an asymmetric reference cost to
/// a comparison for which we don't have comparable onboarding transcripts.
pub fn context(bin: &Path) -> Result<Value> {
    let repair = include_str!("../../../examples/reparatur.json");
    let response = |args: &[&str]| -> Result<Value> {
        let out = Command::new(bin).args(args).output()?;
        if !out.status.success() {
            return Err(format!("theo {args:?} failed").into());
        }
        Ok(size(std::str::from_utf8(&out.stdout)?))
    };
    let mut modeling = vec![];
    for (program, metric, expected_status) in [
        ("b2;b2@x1;+", "v", 0),
        ("b2;b2@x2;&", "kind", 0),
        ("b2;b1 1 4;-", "g", 0),
        ("b2;b;-", "v", 0),
        ("b2;c.5 4;-", "t", 0),
        ("b2%0 1 .25", "v", 0),
        ("b2%0 2 .25", "v", 2),
        ("b2%0 1 2", "v", 2),
    ] {
        let out = Command::new(bin).args([program, "-m", metric]).output()?;
        if out.status.code() != Some(expected_status) {
            return Err(format!("unexpected status for {program}").into());
        }
        let reply = std::str::from_utf8(&out.stdout)?;
        modeling.push(json!({"program":program,"metric":metric,"status":expected_status,
            "input":size(program),"response":size(reply),"reply":serde_json::from_str::<Value>(reply)?}));
    }
    Ok(json!({
        "method":"o200k_base, exact bytes including trailing LF for files and responses. Script counts exclude LF, shell, flags and metric selectors.",
        "csg":response(&["spec","csg"])?,
        "bevel":response(&["spec","bevel"])?,
        "modeling":modeling,
        "spec":response(&["spec"])?,
        "box":response(&["spec","b"])?,
        "wheel":response(&["spec","wheel"])?,
        "operations":response(&["spec","ops"])?,
        "split":response(&["spec","split"])?,
        "repair":response(&["spec","repair"])?,
        "split_script":size("b/0 1"),
        "split_result":response(&["b/0 1","-m","t"])?,
        "repair_result":response(&[repair])?,
        "repair_count":response(&[repair,"-m","fix"])?,
        "repair_details":response(&[repair,"-s"])?,
        "help":response(&["--help"])?,
        "skill":size(include_str!("../../../skills/theo/SKILL.md")),
        "language":size(include_str!("../../../skills/theo/references/sprache.md")),
        "protocol":size(include_str!("../../../skills/theo/references/protokoll.md")),
        "wagon_with_comments":size(include_str!("../../../examples/handwagen.theo")),
        "wagon_short_file":size(include_str!("../../../examples/handwagen-kurz.theo")),
    }))
}

pub fn payload(s: &str) -> usize {
    count(&json!({"stdin":format!("{s}\n")}).to_string())
}

#[derive(Clone, Copy, Serialize)]
struct Counts {
    fragment_bytes: usize,
    script_bytes: usize,
    fragment: usize,
    script: usize,
    call: usize,
    failed_call: usize,
    error: usize,
    success: usize,
    task: usize,
    first_try: usize,
    one_retry: usize,
    shared_first: usize,
    shared_retry: usize,
}

fn columns(body: &str, script: &str, task: usize, invocation: impl Fn(&str) -> Value) -> Counts {
    let call = count(&invocation(script).to_string());
    let failed_call = count(&invocation(&format!("{script}?")).to_string());
    // Contract of the same hypothetical wrapper for all three engines.
    let diagnostic = |s: &str| count(&json!({"err":"syntax","at":s.len()}).to_string());
    let error = diagnostic(script);
    let success = count(OK);
    let first_try = task + call + success;
    // Sensitivity analysis. Give all three systems an equal, already-loaded
    // wrapper for setup, export and a literal single-occurrence edit.
    let shared_first = task + payload(body) + success;
    let shared_retry =
        task + payload(&format!("{body}?")) + diagnostic(body) + payload("^?=>") + success;
    Counts {
        fragment_bytes: body.len(),
        script_bytes: script.len(),
        fragment: count(body),
        script: count(script),
        task,
        call,
        failed_call,
        error,
        success,
        first_try,
        one_retry: first_try + failed_call + error,
        shared_first,
        shared_retry,
    }
}

fn row(c: &Case) -> Value {
    let task = count(&format!("Export x.glb. {}", c.task));
    let native = |program: &str| {
        columns(
            program,
            program,
            task,
            |s| json!({"argv":["theo",s,"-o","x.glb"]}),
        )
    };
    let expanded = native(c.expanded.as_ref().unwrap_or(&c.theo));
    let theo = native(&c.theo);
    let bob = columns(
        &c.bob,
        &c.bob,
        task,
        |s| json!({"argv":["bob","eval","--scene","--out","x.glb","-"],"stdin":s}),
    );
    let export = if c.blender.contains("modifiers.new") {
        EXPORT.replace("'x.glb')", "'x.glb',export_apply=True)")
    } else {
        EXPORT.to_owned()
    };
    let blender = columns(
        &c.blender,
        &format!("{HEADER}{}", c.blender),
        task,
        |s| json!({"argv":["blender","-b","--factory-startup","--python-expr",format!("{s}{export}")]}),
    );
    json!({"id":c.id,"group":c.group,"theo":theo,"expanded":expanded,"bob":bob,"blender":blender})
}

pub fn measure(cases: &[Case]) -> Value {
    let rows: Vec<_> = cases.iter().map(row).collect();
    let mut groups = json!({});
    let kinds = cases
        .iter()
        .map(|c| c.group.as_str())
        .collect::<BTreeSet<_>>();
    for group in kinds.into_iter().chain(["all"]) {
        let mut totals = json!({});
        for column in [
            "fragment_bytes",
            "script_bytes",
            "fragment",
            "script",
            "first_try",
            "one_retry",
            "shared_first",
            "shared_retry",
        ] {
            let sum = |engine: &str| {
                rows.iter()
                    .filter(|r| group == "all" || r["group"] == group)
                    .map(|r| r[engine][column].as_u64().unwrap())
                    .sum::<u64>()
            };
            let (k, b, py) = (sum("theo"), sum("bob"), sum("blender"));
            let pct = |other: u64| (10000. * (1. - k as f64 / other as f64)).round() / 100.;
            totals[column] = json!({"theo":k,"expanded":sum("expanded"),"bob":b,"blender":py,
                "less_vs_blender_pct":pct(py),"less_vs_bob_pct":pct(b)});
        }
        groups[group] = totals;
    }
    json!({
        "tokenizer":"tiktoken-rs 0.12.1 / o200k_base / ordinary",
        "scope":"Static scripts. Modeled JSON tool transcripts with one common task and normalized replies. No measured model usage.",
        "shared":"Hypothetical preloaded wrapper per engine. Body only, identical stdin envelope, scene reset, export and literal edits for all systems. Excludes startup and helper code.",
        "geometry":"Separate verification required. Bob scripts have not been executed.",
        "groups":groups,"cases":rows
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn published_tokenizer_examples_and_accounting() {
        assert_eq!(count("antidisestablishmentarianism"), 6);
        assert_eq!(count("お誕生日おめでとう"), 8);
        assert_eq!(count("2 + 2 = 4"), 7);
        assert_eq!(size("b\n"), json!({"bytes":2,"tokens":2}));
        let c = columns("b", "b", 10, |s| json!({"source":s}));
        assert_eq!(c.script, 1);
        assert_eq!(c.success, 5);
        assert_eq!(c.first_try, 10 + c.call + c.success);
        assert_eq!(c.one_retry, c.first_try + c.failed_call + c.error);
        assert_eq!(c.shared_first, 10 + payload("b") + 5);
        assert_eq!(
            c.shared_retry,
            10 + payload("b?") + c.error + payload("^?=>") + 5
        );
    }
}
