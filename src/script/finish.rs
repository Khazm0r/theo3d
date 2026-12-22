//! Patterns of worked materials and traces of use on a `mat` line.
use super::words::{Words, num, range};
use super::{Result, error};
use serde_json::{Value, json};
use theo_render::{AgeSpec, FinishPattern};

pub(super) const PATTERNS: &str = "wood, planks, tiles, blocks, hewn, plaster, marble, granite, concrete, metal, weave, plain, stone, bark, oxide, ripples, fabric, current, root, moss or foliage";

pub(super) fn pattern(name: &str) -> Result<FinishPattern> {
    serde_json::from_value(json!(name)).map_err(|_| {
        error(format!("unknown pattern {name:.24}, use {PATTERNS}")).detail("option", "detail")
    })
}

/// Direction, second colour, micro relief and seed of a pattern.
pub(super) fn options(w: &mut Words<'_>, detail: &mut Value) -> Result<()> {
    if let Some(axis) = w.pop("axis") {
        detail["axis"] = match axis {
            "x" => json!([1, 0, 0]),
            "y" => json!([0, 1, 0]),
            // Length two, as the plain default follows each body.
            "z" => json!([0, 0, 2]),
            _ => {
                return Err(error("use axis=x, y or z, the direction of the grain")
                    .detail("option", "axis"));
            }
        };
    }
    if let Some(tint) = w.pop("tint") {
        detail["tint"] = json!(tint);
    }
    if let Some(grain) = w.pop("grain") {
        detail["grain"] =
            json!(range(num(grain)?, 0., 1.).map_err(|e| e.detail("option", "grain"))?);
    }
    if let Some(seed) = w.pop("seed") {
        detail["seed"] = json!(super::compile::to_seed(seed)?);
    }
    Ok(())
}

/// `age=.5` sets everything that suits the material, single words refine it.
pub(super) fn age(
    w: &mut Words<'_>,
    pattern: Option<FinishPattern>,
    mat: &mut Value,
) -> Result<()> {
    use FinishPattern::*;
    let all = match w.pop("age") {
        Some(v) => Some(range(num(v)?, 0., 1.).map_err(|e| e.detail("option", "age"))?),
        None => None,
    };
    let mineral = matches!(
        pattern,
        Some(Stone | Tiles | Blocks | Hewn | Plaster | Marble | Concrete)
    );
    let metal = mat["metal"].as_f64().unwrap_or(0.) >= 0.4;
    let soft = matches!(pattern, Some(Weave | Fabric));
    let share = [
        if soft { 0.3 } else { 1. },
        1.,
        if soft { 0.3 } else { 0.7 },
        if metal { 0.6 } else { 0. },
        0.6,
        if mineral { 0.5 } else { 0. },
    ];
    let mut out = serde_json::Map::new();
    for (name, share) in AgeSpec::NAMES.into_iter().zip(share) {
        let v = match (w.pop(name), all) {
            (Some(s), _) => range(num(s)?, 0., 1.).map_err(|e| e.detail("option", name))?,
            (None, Some(a)) => (a * share * 1000.).round() / 1000.,
            _ => 0.,
        };
        if v > 0. {
            out.insert(name.into(), json!(v));
        }
    }
    if out.is_empty() {
        return Ok(());
    }
    if mat.get("detail").is_none() {
        let [scale, bump, contrast, variation, ..] = Plain.defaults();
        mat["detail"] = json!({"pattern":"plain","scale":scale,"bump":bump,"contrast":contrast,"variation":variation});
    }
    mat["detail"]["age"] = Value::Object(out);
    Ok(())
}
