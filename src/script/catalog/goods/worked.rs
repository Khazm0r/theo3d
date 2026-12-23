//! Styles that use the patterns of worked materials. Single things keep their
//! colours and get the pattern that fits their old one.

/// Settings of a material of its own, in the newer patterns.
pub(super) fn worked(style: &str, settings: &str) -> String {
    if !["temple", "desert"].contains(&style) {
        return settings.to_owned();
    }
    let json = |key: &str| {
        let rest = settings.split_once(&format!("\"{key}\":"))?.1;
        Some(rest.split([',', '}']).next()?.trim_matches('"'))
    };
    if settings.starts_with('{') {
        // Fur has the same pattern as old wood, but much finer.
        let fine = json("scale").and_then(|v| v.parse().ok()).unwrap_or(0.);
        if json("pattern") != Some("bark") || fine > 20. {
            return settings.to_owned();
        }
        let axis = settings.split_once("\"axis\":").map_or("[0,0,1]", |s| {
            &s.1[..s.1.find(']').map_or(s.1.len(), |i| i + 1)]
        });
        let (color, smooth) = (json("color").unwrap_or("7b4e33"), json("smooth"));
        return grain(color, smooth.unwrap_or("30"), axis);
    }
    let word = |key: &str| {
        let mut all = settings.split(' ');
        all.find_map(|w| w.strip_prefix(key)?.strip_prefix('='))
    };
    let color = settings.split(' ').next().unwrap_or("");
    let rough = word("rough").unwrap_or("0.5");
    let level: f64 = rough.parse().unwrap_or(0.5);
    let pattern = match word("detail") {
        // A coarse weave flickers on pale linen seen from afar.
        Some("fabric") => "weave contrast=.12".into(),
        Some("oxide") if word("metal").is_some() => "metal bump=.2 edges=.3".into(),
        Some("oxide") => format!("plain rough={rough}"),
        // A glaze, burnt clay, polished stone.
        Some("stone") if level < 0.3 => format!("marble contrast=.2 rough={rough}"),
        Some("stone") if level > 0.6 => "plaster dirt=.2".into(),
        Some("stone") => format!("marble contrast=.3 rough={rough}"),
        _ => return settings.to_owned(),
    };
    let smooth = word("smooth").map_or(String::new(), |s| format!(" smooth={s}"));
    format!("{color} detail={pattern}{smooth}")
}
fn grain(color: &str, smooth: &str, axis: &str) -> String {
    format!(
        "{{\"color\":\"{color}\",\"roughness\":0.62,\"smooth\":{smooth},\"detail\":{{\"pattern\":\"wood\",\"axis\":{axis}}}}}"
    )
}

#[cfg(test)]
mod tests {
    use super::worked;

    #[test]
    fn old_patterns_become_worked_ones_in_two_styles() {
        let cloth = "a5352c detail=fabric frequency=42 rough=.93 smooth=62";
        assert_eq!(worked("castle", cloth), cloth);
        assert_eq!(
            worked("desert", cloth),
            "a5352c detail=weave contrast=.12 smooth=62"
        );
        let wood = r#"{"color":"6b4027","smooth":30,"detail":{"pattern":"bark","scale":4,"axis":[0,1,0]}}"#;
        let new = worked("temple", wood);
        assert!(new.contains("\"wood\",\"axis\":[0,1,0]") && new.contains("6b4027"));
        let fur = wood.replace("\"scale\":4", "\"scale\":60");
        assert_eq!(worked("temple", &fur), fur);
    }
}
