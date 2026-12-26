//! The exchange format is a versioned subset of TheoScript. Entries contain
//! one model or asset each. No ambient scene material lookup or nested imports.
use super::{BTreeMap, Diagnostic, Result, Unit, Value, error, head, ident, num, seed};
use std::fmt::Write;

const MAX_PARAMETERS: usize = 32;
pub(in crate::script) fn parameter(
    params: &mut BTreeMap<String, String>,
    tail: &str,
) -> Result<()> {
    let (key, value) = head(tail);
    ident(key)?;
    numeric(value)?;
    if params.len() >= MAX_PARAMETERS {
        return Err(Diagnostic::limit("model_params", MAX_PARAMETERS));
    }
    if params.insert(key.to_owned(), value.to_owned()).is_some() {
        return Err(error(format!("duplicate parameter {key}")));
    }
    Ok(())
}

fn numeric(s: &str) -> Result<()> {
    if s.len() > 48
        || !s
            .bytes()
            .all(|b| b.is_ascii_digit() || b"+-.Ee".contains(&b))
    {
        return Err(error("parameters need a single finite number"));
    }
    num(s).map(|_| ())
}

/// Only numeric atoms may be substituted, including individual vector
/// components. A parameter cannot supply a command, name or option.
pub(in crate::script) fn substitute(
    line: &str,
    params: &BTreeMap<String, String>,
) -> Result<String> {
    if !line.contains('$') {
        return Ok(line.to_owned());
    }
    let mut result = String::new();
    let mut rest = line;
    while let Some((before, after)) = rest.split_once('$') {
        if !before.ends_with([' ', '\t', '=', ',', '|', '@']) {
            return Err(error("use $name as a whole numeric value"));
        }
        let end = after
            .find([' ', '\t', ',', '|', '@'])
            .unwrap_or(after.len());
        let key = ident(&after[..end])?;
        let value = params
            .get(key)
            .ok_or_else(|| error(format!("unknown parameter {key}")))?;
        result.push_str(before);
        result.push_str(value);
        rest = &after[end..];
        if result.len() + rest.len() > 131072 {
            return Err(Diagnostic::limit("line_bytes", 131072));
        }
    }
    result.push_str(rest);
    Ok(result)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Entry {
    asset: Option<String>,
    options: BTreeMap<String, String>,
    pub params: BTreeMap<String, String>,
    pub materials: BTreeMap<String, String>,
    shapes: Vec<String>,
    /// Of the shapes and parameters. Options are always kept in metres.
    pub unit: Unit,
}

pub(super) const PLACEMENT: [&str; 5] = ["at", "yaw", "scale", "spacing", "snap"];
const OPTIONS: [&str; 6] = ["seed", "variants", "colliders", "atlas", "bake", "lod"];

fn option(token: &str) -> Result<(&str, &str)> {
    token
        .split_once('=')
        .filter(|(k, v)| !k.is_empty() && !v.is_empty() && !v.contains('='))
        .ok_or_else(|| error(format!("expected option=value, got {:.48}", token)))
}

impl Entry {
    pub fn from_header(
        cmd: &str,
        tail: &str,
        world_seed: u32,
        unit: Unit,
        capture: bool,
    ) -> Result<(String, Self)> {
        let mut words = tail.split_ascii_whitespace();
        let name = ident(words.next().ok_or_else(|| error("expected model name"))?)?;
        let mut entry = Self::default();
        if cmd == "model" {
            entry.unit = unit;
        }
        for token in words {
            if cmd == "asset" && !token.contains('=') && entry.asset.is_none() {
                entry.asset = Some(ident(token)?.to_owned());
                continue;
            }
            let (k, v) = option(token)?;
            if PLACEMENT.contains(&k) && capture {
                continue;
            }
            if k == "palette" && v == "local" && cmd == "model" && capture {
                continue;
            }
            if k == "unit" && cmd == "model" {
                entry.unit = Unit::parse(v)?;
                continue;
            }
            let recipe_option = cmd == "asset"
                && matches!(
                    k,
                    "span"
                        | "height"
                        | "thickness"
                        | "tiers"
                        | "snow"
                        | "branches"
                        | "autumn"
                        | "moss"
                        | "size"
                        | "blades"
                        | "flowers"
                        | "season"
                        | "detail"
                        | "form"
                        | "color"
                );
            if !(OPTIONS.contains(&k) || recipe_option)
                || entry.options.insert(k.into(), unit.metric(k, v)?).is_some()
            {
                return Err(error(format!(
                    "unknown or duplicate library option {:.48}",
                    k
                )));
            }
        }
        if cmd == "asset" && entry.asset.is_none() {
            return Err(error("expected asset kind"));
        }
        entry
            .options
            .entry("seed".into())
            .or_insert_with(|| seed(name, world_seed).to_string());
        entry.variants()?;
        Ok((name.into(), entry))
    }
    pub fn asset(&self) -> bool {
        self.asset.is_some()
    }
    pub fn variants(&self) -> Result<usize> {
        self.options
            .get("variants")
            .map_or(Ok(1), |s| super::count(s, 16))
    }
    pub fn line(&mut self, line: &str) -> Result<()> {
        let (cmd, tail) = head(line);
        match cmd {
            "param" if self.shapes.is_empty() => parameter(&mut self.params, tail),
            "mat" | "material" if self.shapes.is_empty() => {
                let (name, value) = head(tail);
                ident(name)?;
                if value.is_empty() || self.materials.insert(name.into(), line.into()).is_some() {
                    return Err(error(format!("empty or duplicate local material {name}")));
                }
                Ok(())
            }
            "box" | "orb" | "ico" | "cylinder" | "cone" | "hoop" | "beam" | "tube" | "lathe"
            | "loft" | "part" | "arcade" | "stairs" | "paving" | "roof" | "bridge" | "wall"
            | "root" | "fir" | "crown" | "fern" | "branch" | "ivy" | "brook" | "fall"
            | "boulder" | "bell" | "rope" | "banner" | "lantern" | "leaf" | "spray" | "cloth"
            | "robe" | "cavern" | "gorge" | "ridge" | "pool" | "bed" | "cascade" | "reeds"
            | "glow" | "usable" | "cut" | "barrier" => {
                if self.shapes.len() >= theo_io::MAX_PARTS * 64 {
                    return Err(Diagnostic::limit("shape_lines", theo_io::MAX_PARTS * 64));
                }
                self.shapes.push(line.to_owned());
                Ok(())
            }
            _ => Err(error(format!("unexpected library instruction {:.48}", cmd))),
        }
    }
    pub fn capture_palette(&mut self, materials: BTreeMap<String, Value>) {
        self.materials = materials
            .into_iter()
            .map(|(name, v)| {
                let declaration = format!("material {name} {v}");
                (name, declaration)
            })
            .collect()
    }
    pub fn complete(&self) -> Result<()> {
        if !self.asset() && self.shapes.is_empty() {
            return Err(error("library model needs geometry"));
        }
        Ok(())
    }
    fn color(&mut self, name: &str, hex: &str) -> Result<()> {
        if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(error("use color.NAME=RRGGBB"));
        }
        let line = self
            .materials
            .get_mut(ident(name)?)
            .ok_or_else(|| error(format!("unknown local material {name}")))?;
        let (cmd, tail) = head(line);
        let (_, v) = head(tail);
        if cmd == "mat" {
            *line = format!("mat {name} {hex} {}", head(v).1);
        } else {
            let mut value: Value =
                serde_json::from_str(v).map_err(|_| error("invalid local material"))?;
            if !value.is_object() {
                return Err(error("expected material object"));
            }
            value["color"] = Value::from(hex);
            *line = format!("material {name} {value}");
        }
        Ok(())
    }
    /// In a library the local palette is implicit. Expanded, independent
    /// scripts state it explicitly so even same-named paints stay separate.
    pub fn write(&self, name: &str, standalone: bool, out: &mut String) -> Result<()> {
        self.complete()?;
        ident(name)?;
        if let Some(kind) = &self.asset {
            write!(out, "asset {name} {kind}").unwrap();
        } else {
            write!(out, "model {name}").unwrap();
            if standalone {
                out.push_str(" palette=local")
            }
            if self.unit != Unit::Metre {
                out.push_str(" unit=cm")
            }
        }
        for (k, v) in &self.options {
            write!(out, " {k}={v}").unwrap()
        }
        out.push('\n');
        if !self.asset() {
            for (k, v) in &self.params {
                writeln!(out, "  param {k} {v}").unwrap()
            }
            for s in self.materials.values().chain(&self.shapes) {
                writeln!(out, "  {s}").unwrap();
            }
            out.push_str("end\n");
        }
        if out.len() > crate::MAX_BYTES {
            return Err(Diagnostic::limit("library_bytes", crate::MAX_BYTES));
        }
        Ok(())
    }
    /// Options of the `use` line follow the unit of the scene, parameters
    /// the unit of the stored model.
    pub fn instantiate(&self, name: &str, args: &str, unit: Unit, out: &mut String) -> Result<()> {
        let mut entry = self.clone();
        let mut id = name;
        let mut seen = std::collections::BTreeSet::new();
        for token in args.split_ascii_whitespace() {
            let (k, v) = option(token)?;
            if !seen.insert(k) {
                return Err(error(format!("duplicate library option {:.48}", k)));
            }
            if k == "as" {
                id = ident(v)?
            } else if let Some(key) = k.strip_prefix("p.") {
                let dest = entry
                    .params
                    .get_mut(ident(key)?)
                    .ok_or_else(|| error(format!("unknown parameter {key}")))?;
                numeric(v)?;
                *dest = v.to_owned()
            } else if let Some(key) = k.strip_prefix("color.") {
                entry.color(key, v)?
            } else if PLACEMENT.contains(&k)
                || OPTIONS.contains(&k)
                || entry.options.contains_key(k)
            {
                entry.options.insert(k.into(), unit.metric(k, v)?);
            } else {
                return Err(error(format!("unknown library option {:.48}", k)));
            }
        }
        if unit == Unit::Metre {
            return entry.write(id, true, out);
        }
        let mut block = String::new();
        entry.write(id, true, &mut block)?;
        write!(out, "unit m\n{block}unit cm\n").unwrap();
        Ok(())
    }
}
