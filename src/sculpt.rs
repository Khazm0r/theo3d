//! Offline sculpt workspace. The browser only authors v1 instructions.
//! The native evaluator replays and validates these before any model export.
use crate::{Diagnostic, Result, language};
use serde_json::{Value, json};
use std::io::Write;
use std::path::{Path, PathBuf};
use theo_io::Scene;

pub(crate) const EDITOR_TRIANGLES: usize = 131_072;
const START: &str = r#"{"v":1,"parts":[{"id":"Stone","shape":{"icosphere":{"radius":1,"level":3}},"ops":[{"scale":[1,0.86,0.67]}]}]}"#;

#[derive(Debug, clap::Args)]
pub(crate) struct Args {
    /// Program to edit. Omit both input arguments to start with a rounded stone.
    #[arg(conflicts_with = "file")]
    program: Option<String>,
    /// Read a program or JSON document, or - for stdin.
    #[arg(short, long)]
    file: Option<PathBuf>,
    /// Name of the editable part. The other parts are kept in the saved document.
    #[arg(long)]
    part: Option<String>,
    /// Uniform subdivision before editing. By default reuse prior settings or aim for 5k faces.
    #[arg(long)]
    subdivide: Option<u32>,
    /// Blend triangular smoothing into each refinement step, from 0 to 1.
    #[arg(long)]
    relax: Option<f64>,
    /// Write a self-contained HTML brush workspace. No network or running server required.
    #[arg(short, long)]
    out: PathBuf,
}

fn error(message: &str) -> Diagnostic {
    Diagnostic::new("sculpt", json!({}), message)
}

fn scene(text: &str) -> Result<Scene> {
    let s = crate::build_with_limit(text, None, None)?
        .0
        .scene
        .ok_or(theo_io::ExportError::EmptyResult)?;
    s.check_boundary()?;
    if (0..s.parts().len()).any(|i| s.role(i).is_some_and(|r| r.cavity)) {
        return Err(error(
            "keep signed cavities in the source model, edit the original operand separately",
        ));
    }
    Ok(s)
}

fn payload(data: &Value) -> Result<String> {
    // Escape the HTML script terminator even for future extensions to v1.
    let text = data.to_string().replace('<', "\\u003c");
    if text.len() > crate::MAX_BYTES {
        return Err(Diagnostic::limit("editor_source_bytes", crate::MAX_BYTES));
    }
    Ok(text)
}

fn mesh(s: &theo_geom::Solid) -> Value {
    let m = s.mesh();
    json!({"vertices":m.vertices.iter().map(|p|p.to_array()).collect::<Vec<_>>(),"triangles":m.triangles})
}

pub(crate) fn run(args: &Args) -> Result<(Value, u8)> {
    if !args
        .out
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("html"))
    {
        return Err(error("choose an .html file for the brush workspace"));
    }
    let input = if args.program.is_none() && args.file.is_none() {
        START.to_owned()
    } else {
        crate::read_source(args.program.as_deref(), args.file.as_deref())?
    };
    let checked = scene(&input)?;
    let index = match &args.part {
        Some(id) => checked
            .parts()
            .iter()
            .position(|p| p.id == *id)
            .ok_or_else(|| error("unknown part").detail("id", id.clone()))?,
        None => 0,
    };
    let source = if matches!(language::detect(&input)?, language::Input::Document) {
        let v =
            serde_json::from_str::<Value>(&input).map_err(|e| crate::document::invalid(".", &e))?;
        (v.get("boolean").is_none()
            && v["parts"].as_array().is_some_and(|parts| {
                parts.len() == checked.parts().len()
                    && parts
                        .iter()
                        .zip(checked.parts())
                        .all(|(p, q)| p["id"] == q.id)
            }))
        .then_some(v)
    } else {
        None
    };
    let original = source.is_some();
    let mut doc = if let Some(v) = source {
        v
    } else {
        // Compact programs, graphs and boolean results have no editable v1
        // part record. Freeze the evaluated, validated solids once.
        if checked.size().triangles > EDITOR_TRIANGLES {
            return Err(Diagnostic::limit("editor_triangles", EDITOR_TRIANGLES));
        }
        let parts: Vec<_> = checked
            .parts()
            .iter()
            .map(|p| json!({"id":p.id,"shape":{"mesh":mesh(&p.solid)}}))
            .collect();
        json!({"v":1,"parts":parts})
    };
    let id = checked.parts()[index].id.clone();
    let previous = doc["parts"][index]
        .as_object_mut()
        .unwrap()
        .remove("sculpt");
    let plain = payload(&doc)?;
    let base = if previous.is_some() {
        scene(&plain)?
    } else {
        checked
    };
    let low = base.parts()[index].solid.metrics().size;
    let mut auto = 0;
    while low.triangles * 4usize.pow(auto) < 5000 {
        auto += 1;
    }
    let level = args.subdivide.unwrap_or_else(|| {
        previous
            .as_ref()
            .map_or(auto, |v| v["subdivide"].as_u64().unwrap_or(0) as u32)
    });
    let relax = args.relax.unwrap_or_else(|| {
        previous
            .as_ref()
            .and_then(|v| v["relax"].as_f64())
            .unwrap_or(0.)
    });
    if level > 8 || !(0.0..=1.0).contains(&relax) || level == 0 && relax > 0. {
        return Err(error(
            "expected subdivide 0..8 and relax 0..1 only with subdivision",
        ));
    }
    if low.triangles.saturating_mul(4usize.pow(level)) > EDITOR_TRIANGLES {
        return Err(Diagnostic::limit("editor_triangles", EDITOR_TRIANGLES));
    }
    let strokes = previous
        .as_ref()
        .and_then(|v| v.get("strokes"))
        .cloned()
        .unwrap_or_else(|| json!([]));
    let n = strokes.as_array().unwrap().len();
    let mut seed = doc.clone();
    if level > 0 {
        seed["parts"][index]["sculpt"] = json!({"subdivide":level,"relax":relax});
    }
    let plain_mesh = if level > 0 {
        scene(&payload(&seed)?)?
    } else {
        base
    };
    let part = &plain_mesh.parts()[index];
    let size = part.solid.metrics().size;
    let mut other_work = 0;
    for (i, p) in plain_mesh.parts().iter().enumerate() {
        if i == index {
            continue;
        }
        if let Some(ss) = doc["parts"][i]["sculpt"]["strokes"].as_array() {
            for s in ss {
                other_work += p.solid.metrics().size.triangles
                    * (1 + s["path"].as_array().unwrap().len()
                        * (1 + usize::from(s.get("mirror").is_some())));
            }
        }
    }
    if n > 0 {
        seed["parts"][index]["sculpt"] = json!({"subdivide":level,"relax":relax,"strokes":strokes});
        scene(&payload(&seed)?)?;
    }
    let data = json!({"base":doc,"part":index,"mesh":mesh(&part.solid),"strokes":strokes,
        "maxWork":theo_geom::MAX_SCULPT_WORK.saturating_sub(other_work),"maxBytes":crate::MAX_BYTES,
        "level":level,"relax":relax,"version":env!("CARGO_PKG_VERSION")})
    .to_string()
    .replace('<', "\\u003c");
    let (a, b) = include_str!("sculpt/index.html")
        .split_once("<!--THEO-->")
        .unwrap();
    let parent = args
        .out
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut tmp = tempfile::Builder::new()
        .prefix(".theo-")
        .tempfile_in(parent)?;
    write!(
        tmp,
        "{a}{data}{b}\n<script>\n{}\n{}\n{}\n</script></body></html>\n",
        include_str!("sculpt/brush.js"),
        include_str!("sculpt/editor.js"),
        include_str!("sculpt/render.js")
    )?;
    tmp.flush()?;
    tmp.persist(&args.out).map_err(|e| e.error)?;
    Ok((
        json!({"v":1,"ok":true,"kind":"sculpt","part":id,"subdivide":level,"relax":relax,"triangles":size.triangles,"base_triangles":low.triangles,"strokes":n,"preserved_v1":original}),
        0,
    ))
}
