//! Small, deterministic projection of the two-view report for agent context.
//! Never change the render or infer a pass from the absence of warnings.
use crate::{Diagnostic, Result};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;

fn invalid() -> Diagnostic {
    Diagnostic::new(
        "review",
        json!({}),
        "expected a complete Theo review.json v1 with two views",
    )
}
fn issues(v: &Value) -> Result<&Value> {
    if !v.as_array().is_some_and(|a| a.iter().all(Value::is_string)) {
        return Err(invalid());
    }
    Ok(v)
}

pub(crate) fn summarize(r: &Value) -> Result<Value> {
    if r["kind"] != "review" || r["v"] != 1 {
        return Err(invalid());
    }
    let views = r["views"]
        .as_array()
        .filter(|v| v.len() == 2)
        .ok_or_else(invalid)?;
    let warnings = issues(&r["issues"])?;
    let status = if warnings.as_array().unwrap().is_empty() {
        "inspect"
    } else {
        "attention"
    };
    if r["status"] != status {
        return Err(invalid());
    }
    let mut result = json!({"issues":warnings,"status":status,"views":["world.png","angle.png"]});
    if let Some(device) = views[0]["renderer"]["device"].as_str() {
        result["renderer"] = json!(device)
    }
    let mut distinct = BTreeMap::new();
    let mut coarse = BTreeMap::new();
    let mut focus = vec![];
    for (view, file) in views.iter().zip(["world.png", "angle.png"]) {
        if view["file"] != file {
            return Err(invalid());
        }
        let flags = issues(&view["issues"])?;
        if flags
            .as_array()
            .unwrap()
            .iter()
            .any(|f| !warnings.as_array().unwrap().contains(f))
        {
            return Err(invalid());
        }
        if !flags.as_array().unwrap().is_empty() {
            result["by_view"][file] = flags.clone()
        }
        let visible = &view["visibility"];
        for p in visible["prominent"].as_array().ok_or_else(invalid)? {
            let name = p["model"].as_str().ok_or_else(invalid)?;
            distinct.insert(name, p["triangles_per_copy"].as_u64().ok_or_else(invalid)?);
        }
        // Older reviews do not identify the exact models behind a warning.
        // Leave that detail out rather than guessing from the top six.
        if let Some(marked) = visible.get("coarse") {
            for (name, t) in marked.as_object().ok_or_else(invalid)? {
                coarse.insert(name, t.as_u64().ok_or_else(invalid)?);
            }
        }
        if let Some(n) = visible["focus_coverage"].as_f64() {
            focus.push((n * 1000.).round() / 10.)
        }
    }
    if let Some(hints) = r.get("hints") {
        if !hints.is_array() {
            return Err(invalid());
        }
        result["hints"] = hints.clone();
    }
    for key in ["plan", "concept"] {
        if let Some(part) = r.get(key) {
            if !part.is_object() {
                return Err(invalid());
            }
            result[key] = part.clone();
        }
    }
    result["triangles"] = json!(distinct);
    if !coarse.is_empty() {
        result["coarse"] = json!(coarse)
    }
    if let Some(name) = r["focus"].as_str() {
        if focus.len() != 2 {
            return Err(invalid());
        }
        result["focus"] = json!(name);
        result["focus_pct"] = json!(focus);
    }
    Ok(result)
}
pub(crate) fn read(file: &Path) -> Result<(Value, u8)> {
    let path = if file.is_dir() {
        file.join("review.json")
    } else {
        file.to_owned()
    };
    let raw = crate::read_source(None, Some(&path))?;
    let value = serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|_| invalid())?;
    Ok((summarize(&value)?, 0))
}
pub(super) fn sample() -> Value {
    let view = |name: &str| json!({"file":name,"issues":[],"visibility":{"prominent":[{"model":"Post","triangles_per_copy":240}]}});
    json!({"kind":"review","v":1,"status":"inspect","issues":[],"views":[view("world.png"),view("angle.png")]})
}
pub(crate) fn probe() -> Result<()> {
    if summarize(&sample())?["triangles"]["Post"] != 240 {
        return Err(invalid());
    }
    Ok(())
}
