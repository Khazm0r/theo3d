//! Theo's surface patterns for Godot. One shader serves all materials and
//! computes them from the position on the model, without any texture.
use super::{Job, Model, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use theo_render::{Color, FinishPattern};

/// Only what the materials use, because Godot compiles it during the start.
fn shader(details: &Value) -> String {
    let mut parts = BTreeSet::new();
    let mut craft = theo_render::CRAFT.to_string();
    let mut used: BTreeSet<u64> = details
        .as_object()
        .unwrap()
        .values()
        .filter_map(|v| v["look"].as_u64())
        .collect();
    if details
        .as_object()
        .unwrap()
        .values()
        .any(|v| v.get("age").is_some())
    {
        // The noise of the traces.
        used.insert(0);
    }
    for v in details.as_object().unwrap().values() {
        for key in ["deposit", "grain", "weather", "age", "sway"] {
            if v.get(key).is_some() {
                parts.insert(key.to_uppercase());
            }
        }
    }
    for k in used.iter().filter(|k| **k > 0) {
        parts.insert(if *k < 10 {
            format!("LOOK_{k}")
        } else {
            "WORKED".into()
        });
    }
    // A block at the outer level belongs to the patterns its first line names.
    let mut at = 0;
    while let Some(i) = craft[at..].find("\n    if (kind == ") {
        let start = at + i + 1;
        let end = start + craft[start..].find("\n    }\n").unwrap() + 7;
        let head = craft[start..end].lines().next().unwrap();
        let mut names = head.split("kind == ").skip(1).filter_map(|s| {
            let n = s.find(|c: char| !c.is_ascii_digit())?;
            s[..n].parse::<u64>().ok()
        });
        if names.any(|k| used.contains(&k)) {
            at = end - 1;
        } else {
            craft.replace_range(start..end, "");
            at = start - 1;
        }
    }
    let layers = (0..9).rfind(|i| craft.contains(&format!("(i == {i})")));
    let craft = craft.replace("i < 9;", &format!("i < {};", layers.unwrap_or(0) + 1));
    let mut text = include_str!("surface.gdshader").to_string();
    if !parts.contains("SWAY") {
        // Scenes without plants keep the shader they always had.
        while let Some(start) = text.find("#ifdef SWAY\n") {
            let end = start + text[start..].find("#endif\n").unwrap() + 7;
            text.replace_range(start..end, "");
        }
    }
    let parts: String = parts.iter().map(|p| format!("#define {p}\n")).collect();
    text.replace("//PARTS\n", &parts)
        .replace("//CRAFT\n", &craft)
}
fn linear(c: &Color) -> Option<[f64; 3]> {
    let v = c.read("tint").ok()?;
    Some([v.x, v.y, v.z].map(|v| (v * 1e6).round() / 1e6))
}

/// Shader values per material name, for materials without a baked atlas.
/// Values equal to the defaults of the shader are left out.
pub(super) fn details(job: &Job, models: &[Model]) -> Option<Value> {
    let mut all = BTreeMap::new();
    let list: Vec<_> = (job.prototypes.iter())
        .filter(|p| p.atlas.is_none())
        .collect();
    // Only a grown plant knows its materials.
    let grown = theo_geom::try_parts(
        list.iter(),
        usize::MAX,
        |_| 1,
        |_, p| Ok::<_, std::convert::Infallible>(p.recipe.as_ref().and_then(|r| r.finish())),
    );
    let Ok(grown) = grown;
    for (p, grown) in list.into_iter().zip(grown) {
        let look = p.look.as_ref().or(grown.as_ref());
        for m in look.iter().flat_map(|l| &l.materials) {
            let (Some(name), Some(d)) = (&m.name, &m.detail) else {
                continue;
            };
            if d.pattern == FinishPattern::Current || m.transmission.is_some() {
                continue;
            }
            let marks = d.age.is_some() || d.pattern.pieces();
            let mut v = json!({"look":d.pattern as u32 + 1,
                "pattern":[d.scale,d.bump,d.contrast,d.variation]});
            let mut set = |key: &str, value: Value| v[key] = value;
            match u8::from(m.texture.is_some()) + 2 * u8::from(marks) {
                0 => {}
                n => set("channels", json!(n)),
            }
            if grown.is_some() && name.starts_with("Sway") {
                set("sway", json!(1));
                if name.contains("Leaf") || name.contains("Petal") {
                    let needle = name.contains("Needle");
                    set("through", json!(if needle { 0.4 } else { 0.6 }));
                }
            }
            if d.seed != 0 {
                set("number", json!(d.seed as i32));
            }
            let [x, y, z] = d.axis;
            let upright = [x, y, z] == [0., 0., 1.];
            if upright && matches!(d.pattern, FinishPattern::Wood | FinishPattern::Metal) {
                set("axis", json!([0, 0, 0]));
            } else if !upright {
                let n = (x * x + y * y + z * z).sqrt();
                set("axis", json!([x / n, y / n, z / n]));
            }
            if d.grain > 0. {
                set("grain", json!(d.grain));
            }
            if let Some(c) = d.tint.as_ref().and_then(linear) {
                set("tint", json!(c));
            } else if d.pattern.worked() {
                set("tint", json!(d.pattern.second().map(|v| -v)));
            }
            if let Some(o) = &d.deposit {
                let [r, g, b] = linear(&o.color)?;
                set("deposit_color", json!([r, g, b, o.scale]));
                set("deposit", json!([o.coverage, o.roughness, o.slope, o.bump]));
            }
            if let Some(w) = d.weather {
                let wet = w.waterline.map_or(0., |_| w.wetness);
                let line = w.waterline.unwrap_or(0.);
                set("weather", json!([line, w.fade, wet, w.wear]));
            }
            if let Some(a) = d.age {
                let [edges, dirt, streaks, rust, dust, cracks] = a.values();
                set("age", json!([edges, dirt, streaks, rust]));
                set("age_more", json!([dust, cracks]));
            }
            all.insert(name.clone(), v);
        }
    }
    // The generated ground of a scene.
    if models.iter().any(|m| m.terrain.is_some()) {
        let ground = json!({"look":1,"pattern":[0.9, 0.12, 0.55, 0.1]});
        all.entry("Meadow".into()).or_insert(ground);
    }
    (!all.is_empty()).then(|| json!(all))
}

pub(super) fn resource(scene: &mut String, details: &Value) {
    writeln!(
        scene,
        "\n[sub_resource type=\"Shader\" id=\"Surface\"]\ncode = {}",
        json!(shader(details))
    )
    .unwrap();
}
