//! `style Frost from=castle ...`: an own style on top of a built-in one. The
//! built-in style still draws the shapes. While it does, `Skin` renames its
//! materials, so both styles can stand in one scene.
use super::super::{goods, pieces, spaces};
use super::*;
use crate::script::compile::basic_material;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Styles by the name a script uses for them, `Frost` or `kit:Frost`.
pub(in crate::script) type Styles = BTreeMap<String, Arc<Own>>;

/// What a material belongs to. The name is part of the material name.
#[derive(Clone, Copy, PartialEq)]
pub(in crate::script::catalog) enum Group {
    Hall,
    Good,
    Cave,
}
const GROUPS: [Group; 3] = [Group::Hall, Group::Good, Group::Cave];
impl Group {
    fn name(self) -> &'static str {
        ["", "Good", "Cave"][self as usize]
    }
}

const OPTIONS: [&str; 15] = [
    "from", "rock", "tint", "shade", "palette", "arch", "roof", "windows", "columns", "glass",
    "aisles", "bay", "wall", "lamp", "goods",
];
/// Options of a `hall` line that a style may preset.
const PRESETS: [&str; 5] = ["arch", "roof", "windows", "columns", "glass"];
const MAX_MATERIALS: usize = 64;

#[derive(Debug)]
pub(in crate::script) struct Own {
    /// As written, with lengths in metres. This is what a library stores.
    options: BTreeMap<String, String>,
    mats: BTreeMap<String, String>,
    hall: &'static str,
    rock: &'static str,
    /// `from=` names a style of caves, so short roles mean the cave as well.
    cave: bool,
    aisles: Option<f64>,
    bay: Option<f64>,
    wall: Option<f64>,
    lamp: Option<(String, f64)>,
    tint: Option<([f64; 3], f64)>,
    shade: f64,
    palette: Vec<[f64; 3]>,
    /// Brightness of the leading material per group and kind.
    leads: [[Option<f64>; 4]; 3],
}
impl PartialEq for Own {
    fn eq(&self, other: &Self) -> bool {
        self.options == other.options && self.mats == other.mats
    }
}

/// `use kit:Frost [as=Night] [tint=...]`: the name and the style.
pub(in crate::script) fn import(key: &str, args: &str, style: &Own) -> Result<(String, Own)> {
    let mut name = key.rsplit(':').next().unwrap_or(key);
    let mut rest = vec![];
    for token in args.split_ascii_whitespace() {
        match token.strip_prefix("as=") {
            Some(id) => name = id,
            None => rest.push(token),
        }
    }
    Ok((title(name)?.to_owned(), style.vary(&rest.join(" "))?))
}

/// One `style` with its materials, before it is read. Lines count from 0.
pub(in crate::script) struct Block<'a> {
    pub first: usize,
    pub last: usize,
    tail: &'a str,
    mats: Vec<(usize, &'a str)>,
    unit: Unit,
}

/// All styles of a script or library. Without materials no `end` is needed.
pub(in crate::script) fn scan(text: &str) -> Result<Vec<Block<'_>>> {
    let mut blocks = vec![];
    let mut inside = false;
    let mut unit = Unit::default();
    let mut lines = text.lines().enumerate().peekable();
    while let Some((i, raw)) = lines.next() {
        let (cmd, tail) = head(raw);
        match cmd {
            "model" => inside = true,
            "end" => inside = false,
            // The main pass reports a wrong unit with its line.
            "unit" if !inside => unit = Unit::parse(tail).unwrap_or(unit),
            "style" if !inside => {
                let mut block = Block {
                    first: i,
                    last: i,
                    tail,
                    mats: vec![],
                    unit,
                };
                while let Some(&(k, raw)) = lines.peek() {
                    let (cmd, _) = head(raw);
                    match cmd {
                        "" => {}
                        "mat" | "material" => block.mats.push((k, raw)),
                        "end" => block.last = k,
                        _ => break,
                    }
                    lines.next();
                    if cmd == "end" {
                        break;
                    }
                }
                if block.last == i && !block.mats.is_empty() {
                    return Err(error(
                        "close the materials of a style with end, or put mat lines of the scene above the style",
                    )
                    .detail("line", i + 1));
                }
                blocks.push(block);
            }
            _ => {}
        }
    }
    Ok(blocks)
}

/// Built-in names, first of halls, then of caves and canyons.
pub(in crate::script) fn builtin() -> [Vec<String>; 2] {
    let halls = STYLES.iter().map(|s| s.name.to_owned());
    let rocks = STRATA.iter().map(|s| s.name.to_ascii_lowercase());
    [
        std::iter::once("stone".into()).chain(halls).collect(),
        std::iter::once("rock".into()).chain(rocks).collect(),
    ]
}
pub(in crate::script) fn known(name: &str) -> bool {
    builtin().iter().flatten().any(|s| s == name)
}

/// A name without `_`, which separates it from its library and its roles.
pub(in crate::script) fn title(name: &str) -> Result<&str> {
    if name.len() > 24 || name.contains('_') || ident(name).is_err() {
        return Err(error(
            "name a style with 1..24 letters, digits or -, such as style Frost from=castle",
        ));
    }
    if known(&name.to_ascii_lowercase()) {
        return Err(error(format!(
            "{name} is built in, name the style differently, such as style My{name} from={}",
            name.to_ascii_lowercase()
        )));
    }
    Ok(name)
}

impl Block<'_> {
    pub fn read(&self) -> Result<(String, Own)> {
        let (name, tail) = head(self.tail);
        let own = title(name).and_then(|_| Own::new(options(tail)?, &self.mats, self.unit));
        let own = own.map_err(|e| lined(e, self.first))?;
        Ok((name.to_owned(), own))
    }
}
fn lined(e: Diagnostic, line: usize) -> Diagnostic {
    if e.field("line").is_null() {
        e.detail("line", line + 1)
    } else {
        e
    }
}
fn options(tail: &str) -> Result<BTreeMap<String, String>> {
    let mut all = BTreeMap::new();
    for token in tail.split_ascii_whitespace() {
        let (k, v) = token.split_once('=').unwrap_or((token, ""));
        if v.is_empty() || !OPTIONS.contains(&k) {
            let why = format!("unknown style option {k:.48}, use {}=", OPTIONS.join("=, "));
            return Err(error(why).detail("option", k));
        }
        if all.insert(k.to_owned(), v.to_owned()).is_some() {
            return Err(error(format!("duplicate style option {k}")).detail("option", k));
        }
    }
    Ok(all)
}

// Colours are mixed as light. Hexadecimal digits hide the last bits, so
// every platform writes the same file.
fn light(hex: &str) -> Result<[f64; 3]> {
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(error(format!("use a colour RRGGBB instead of {hex:.24}")));
    }
    let n = u32::from_str_radix(hex, 16).unwrap_or(0);
    Ok([16, 8, 0].map(|k| {
        let c = f64::from(n >> k & 255) / 255.;
        if c <= 0.04045 {
            c / 12.92
        } else {
            libm::pow((c + 0.055) / 1.055, 2.4)
        }
    }))
}
fn hex(c: [f64; 3]) -> String {
    c.map(|x| {
        let x = x.clamp(0., 1.);
        let s = if x <= 0.0031308 {
            12.92 * x
        } else {
            1.055 * libm::pow(x, 1. / 2.4) - 0.055
        };
        format!("{:02x}", (s * 255.).round() as u8)
    })
    .concat()
}
fn bright(c: [f64; 3]) -> f64 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}
/// The hue of `to` at a given brightness.
fn hue(to: [f64; 3], level: f64) -> [f64; 3] {
    let k = level / bright(to).max(1e-4);
    to.map(|x| x * k)
}
fn color(v: &Value) -> [f64; 3] {
    v.as_str()
        .and_then(|s| light(s).ok())
        .unwrap_or([0.2, 0.2, 0.2])
}
fn glows(v: &Value) -> bool {
    v["emission"]
        .as_array()
        .is_some_and(|e| e.iter().any(|x| x.as_f64() != Some(0.)))
}
fn glow(v: &mut Value, to: [f64; 3]) {
    let old: Vec<_> = v["emission"].as_array().map_or(vec![], |e| {
        e.iter().map(|x| x.as_f64().unwrap_or(0.)).collect()
    });
    if let [r, g, b] = old[..] {
        let new = hue(to, bright([r, g, b])).map(|x| (x * 1e4).round() / 1e4);
        v["emission"] = json!(new);
    }
}

/// Kind of a material in `palette=`: walls, wood, cloth and paint, metal.
fn kind(role: &str, v: &Value) -> usize {
    let pattern = v["detail"]["pattern"].as_str().unwrap_or("");
    let accent = [
        "Cloth", "Red", "Blue", "Accent", "Paint", "Tile", "Inlay", "Coffer", "Leaf", "Clay",
    ];
    if role == "Gold" || v["metal"].as_f64().unwrap_or(0.) >= 0.45 {
        3
    } else if accent.iter().any(|a| role.ends_with(a)) || matches!(pattern, "fabric" | "weave") {
        2
    } else if matches!(pattern, "bark" | "wood" | "planks") && role != "Column" {
        1
    } else {
        0
    }
}

/// The settings of a `mat` or `material` line, without its name.
fn value(line: &str, unit: Unit) -> Result<Value> {
    let (cmd, tail) = head(line);
    let raw = head(tail).1;
    if cmd == "material" {
        return serde_json::from_str(raw)
            .ok()
            .filter(Value::is_object)
            .ok_or_else(|| error("expected a JSON object behind material ROLE"));
    }
    let mut w = Words::parse(raw, unit)?;
    let v = basic_material(&mut w)?;
    w.finish()?;
    Ok(v)
}

/// A `mat` line of a style changes what it names and keeps the rest.
fn patch(base: &Value, line: &str) -> Result<Value> {
    let (cmd, tail) = head(line);
    if cmd == "material" {
        return value(line, Unit::Metre);
    }
    let raw = head(tail).1;
    let mut keys = BTreeSet::new();
    let mut colored = false;
    for token in raw.split_ascii_whitespace() {
        match token.split_once('=') {
            Some((k, _)) => drop(keys.insert(k)),
            None => colored = true,
        }
    }
    let mut full = String::from("mat _ ");
    if !colored {
        full += base["color"].as_str().unwrap_or("808080");
        full.push(' ');
    }
    full += raw;
    let pattern = base["detail"]["pattern"].as_str();
    if let Some(p) = pattern.filter(|_| !keys.contains("detail")) {
        full += &format!(" detail={p}");
    }
    let new = value(&full, Unit::Metre)?;
    let mut v = base.clone();
    v["color"] = new["color"].clone();
    let text = new["color"].as_str().unwrap_or("");
    let c = light(text).map_err(|e| e.detail("option", "color"))?;
    for (key, field) in [
        ("rough", "roughness"),
        ("metal", "metal"),
        ("smooth", "smooth"),
        ("texture", "texture"),
    ] {
        if keys.contains(key) {
            v[field] = new[field].clone();
        }
    }
    let kept = new["detail"]["pattern"].as_str() == pattern;
    if !kept {
        let axis = base["detail"]["axis"].clone();
        v["detail"] = new["detail"].clone();
        if !axis.is_null() && new["detail"]["pattern"] == "bark" {
            v["detail"]["axis"] = axis;
        }
    } else if !new["detail"].is_null() {
        let (old, new) = (&mut v["detail"], &new["detail"]);
        for (key, field) in [
            ("frequency", "scale"),
            ("bump", "bump"),
            ("contrast", "contrast"),
            ("variation", "variation"),
            ("moss", "deposit"),
        ] {
            if keys.contains(key) {
                old[field] = new[field].clone();
            }
        }
        if let Some(weather) = new["weather"].as_object() {
            for (k, x) in weather {
                old["weather"][k] = x.clone();
            }
        }
    }
    if keys.contains("glow") {
        v["emission"] = new["emission"].clone();
    } else if colored && glows(&v) {
        glow(&mut v, c);
    }
    Ok(v)
}

/// Roles of a style with the lines of its materials.
fn table(group: Group, hall: &str, rock: &str) -> Vec<(String, String)> {
    let lines = |text: &str, prefix: &str| -> Vec<(String, String)> {
        text.lines()
            .filter_map(|line| {
                let name = head(head(line).1).0;
                Some((name.strip_prefix(prefix)?.to_owned(), line.to_owned()))
            })
            .collect()
    };
    let shared = |text: &str, names: &[&str]| -> Vec<(String, String)> {
        let mut all = lines(text, "Th");
        all.retain(|(role, _)| names.contains(&role.as_str()));
        all
    };
    match group {
        Group::Hall => {
            let mut all = match STYLES.iter().find(|s| s.name == hall) {
                Some(s) => {
                    let mut all = lines(s.materials, s.prefix);
                    all.extend(lines(s.hooks.materials, s.prefix));
                    all
                }
                None => {
                    let names = ["Wall", "Floor", "Trim", "HouseBoard", "HouseBeam"];
                    let mut all = shared(spaces::MATERIALS, &names);
                    all.extend(shared(pieces::MATERIALS, &["Slate"]));
                    all.extend(lines(stone::STYLE.materials, stone::STYLE.prefix));
                    all
                }
            };
            all.extend(shared(pieces::MATERIALS, &["Glass"]));
            all
        }
        Group::Good => goods::look(hall),
        Group::Cave => match STRATA.iter().find(|s| s.name.eq_ignore_ascii_case(rock)) {
            Some(s) => lines(s.materials, &format!("Th{}", s.name)),
            None => {
                let all = shared(spaces::MATERIALS, &["Rock", "Soil"]);
                let line = |k: usize| all[k].1.clone();
                [("Rock", 0), ("Floor", 1), ("Stone", 0)]
                    .map(|(role, k)| (role.to_owned(), line(k)))
                    .into()
            }
        },
    }
}

impl Own {
    fn new(
        mut options: BTreeMap<String, String>,
        lines: &[(usize, &str)],
        unit: Unit,
    ) -> Result<Self> {
        let [halls, rocks] = builtin();
        let find = |all: &[String], key: &str, name: &str| -> Result<&'static str> {
            if !all.iter().any(|s| s == name) {
                let why = format!("use {key}={}", all.join(", "));
                return Err(error(why).detail("option", key));
            }
            let mut names = STYLES.iter().map(|s| s.name).chain(LOWER);
            Ok(names.find(|s| *s == name).unwrap_or("stone"))
        };
        let from = options.get("from").map_or("stone", String::as_str);
        let cave = rocks.iter().any(|s| s == from);
        let all = [halls.clone(), rocks.clone()].concat();
        let base = find(&all, "from", from)?;
        let (hall, mut rock) = if cave {
            ("stone", base)
        } else {
            (base, "rock")
        };
        if let Some(name) = options.get("rock") {
            if cave {
                let why = "from= already names the rock, use from=castle rock=ice for both";
                return Err(error(why).detail("option", "rock"));
            }
            rock = find(&rocks, "rock", name)?;
        }
        // The library keeps metres, whatever unit the scene has.
        for key in ["aisles", "wall"] {
            if let Some(v) = options.get_mut(key) {
                *v = unit
                    .metric("size", v)
                    .map_err(|e| e.detail("option", key))?;
            }
        }
        let number = |key: &str, lo: f64, hi: f64| -> Result<Option<f64>> {
            let v = options.get(key).map(|s| num(s)).transpose();
            let v = v.and_then(|v| v.map(|x| range(x, lo, hi)).transpose());
            v.map_err(|e| e.detail("option", key))
        };
        let (aisles, bay, wall) = (
            number("aisles", 3., 200.)?,
            number("bay", 0.1, 1.)?,
            number("wall", 0.15, 4.)?,
        );
        if hall == "stone" && (aisles.is_some() || bay.is_some()) {
            let key = if bay.is_some() { "bay" } else { "aisles" };
            let why = "the stone hall has no columns by itself, use columns=4 or another from=";
            return Err(error(why).detail("option", key));
        }
        number("columns", 0., 40.)?;
        let one = |key: &str, all: &[&str]| -> Result<()> {
            match options.get(key) {
                Some(v) if !all.contains(&v.as_str()) => {
                    Err(error(format!("use {key}={}", all.join(", "))).detail("option", key))
                }
                _ => Ok(()),
            }
        };
        one("arch", &ARCHES)?;
        one("windows", &WINDOWS)?;
        one("glass", &["true", "false"])?;
        one("goods", &["base", "own"])?;
        if hall == "stone" {
            one("roof", &["beams", "vault", "flat", "open"])?;
        } else {
            one("roof", &ROOFS)?;
        }
        // A colour with an optional number behind a comma.
        let tone = |key: &str, usual: f64, lo: f64, hi: f64| -> Result<Option<(String, f64)>> {
            let Some(s) = options.get(key) else {
                return Ok(None);
            };
            let (c, n) = s.split_once(',').unwrap_or((s, ""));
            let n = if n.is_empty() {
                Ok(usual)
            } else {
                num(n).and_then(|x| range(x, lo, hi))
            };
            light(c)
                .and(n)
                .map(|n| Some((c.to_owned(), n)))
                .map_err(|e| e.detail("option", key))
        };
        let lamp = tone("lamp", 1., 0., 4.)?;
        let tint = tone("tint", 0.6, 0., 1.)?;
        let tint = tint.map(|(c, n)| Ok::<_, Diagnostic>((light(&c)?, n)));
        let palette: Vec<_> = match options.get("palette") {
            None => vec![],
            Some(s) => s
                .split(',')
                .map(light)
                .collect::<Result<_>>()
                .map_err(|e| e.detail("option", "palette"))?,
        };
        if palette.len() > 4 {
            let why = "use palette=WALLS,WOOD,CLOTH,METAL with one to four colours";
            return Err(error(why).detail("option", "palette"));
        }
        let mut own = Self {
            hall,
            rock,
            cave,
            aisles,
            bay,
            wall,
            lamp,
            tint: tint.transpose()?,
            shade: number("shade", 0.1, 3.)?.unwrap_or(1.),
            palette,
            leads: [[None; 4]; 3],
            options,
            mats: BTreeMap::new(),
        };
        own.leads(lines, unit)?;
        Ok(own)
    }

    /// Read the materials and check each one on the base it changes.
    fn leads(&mut self, lines: &[(usize, &str)], unit: Unit) -> Result<()> {
        let mut all: Vec<_> = GROUPS
            .iter()
            .flat_map(|g| {
                let table = table(*g, self.hall, self.rock);
                table.into_iter().map(|(role, line)| (*g, role, line))
            })
            .collect();
        for (group, role, line) in &all {
            let v = value(line, Unit::Metre)?;
            let lead = &mut self.leads[*group as usize][kind(role, &v)];
            if lead.is_none() && !glows(&v) {
                *lead = Some(bright(color(&v["color"])));
            }
        }
        if lines.len() > MAX_MATERIALS {
            return Err(Diagnostic::limit("style_materials", MAX_MATERIALS));
        }
        let mut more = false;
        for (i, raw) in lines {
            let mut check = || -> Result<()> {
                let line = raw.split('#').next().unwrap_or("").trim();
                let (cmd, tail) = head(line);
                let (role, settings) = head(tail);
                ident(role)?;
                if settings.is_empty() || settings.len() > 8192 {
                    return Err(error(
                        "expected settings of up to 8192 bytes, such as mat Wall 9fb2bd rough=.7",
                    ));
                }
                let mut text = format!("{cmd} {role}");
                for token in settings.split_ascii_whitespace() {
                    // The waterline is the only length of a material.
                    match token.strip_prefix("wet=").filter(|_| cmd == "mat") {
                        Some(v) => {
                            let [a, b] = unit.list(v)?;
                            text += &format!(" wet={a},{b}");
                        }
                        None => text += &format!(" {token}"),
                    }
                }
                if self.mats.insert(role.to_owned(), text).is_some() {
                    return Err(error(format!("duplicate material {role} in this style")));
                }
                let uses = |own: &Self, all: &[(Group, String, String)]| -> Result<bool> {
                    let mut found = false;
                    for (group, name, base) in all {
                        if own.given(*group, name).is_some_and(|(key, _)| key == role) {
                            found = true;
                            let mut v = own.paint(*group, name, base)?;
                            v["name"] = json!("Style");
                            theo_render::Look::parse(&json!({"materials":[v]}).to_string())?;
                        }
                    }
                    Ok(found)
                };
                if uses(self, &all)? {
                    return Ok(());
                }
                // Single things have materials of their own, such as a glaze.
                if !more {
                    more = true;
                    let extra = goods::extras(self.hall);
                    all.extend(extra.into_iter().map(|(role, s)| (Group::Good, role, s)));
                }
                if uses(self, &all)? {
                    return Ok(());
                }
                Err(error(format!(
                    "unknown role {role}, use {}. Furniture: {}. Caves: {}",
                    self.roles(Group::Hall).join(", "),
                    self.roles(Group::Good).join(", "),
                    self.roles(Group::Cave).join(", ")
                )))
            };
            check().map_err(|e| lined(e, *i))?;
        }
        Ok(())
    }

    /// Names a `mat` line of this style may use for one group.
    fn roles(&self, group: Group) -> Vec<String> {
        let table = table(group, self.hall, self.rock);
        let name = |role: String| {
            if group == Group::Cave && !self.cave && role != "Rock" {
                format!("Cave{role}")
            } else {
                role
            }
        };
        table.into_iter().map(|(role, _)| name(role)).collect()
    }

    /// The line for a role: `CaveFloor` before `Floor`. In a style of a hall
    /// `Floor` leaves the ground of a cave alone.
    fn given(&self, group: Group, role: &str) -> Option<(&str, &str)> {
        let find = |role: &str| {
            let full = self.mats.get_key_value(&format!("{}{role}", group.name()));
            let short = group != Group::Cave || self.cave || role == "Rock";
            full.or_else(|| self.mats.get_key_value(role).filter(|_| short))
        };
        let own = find(role);
        // The same wood with its grain along X.
        let own = own.or_else(|| {
            (group == Group::Good && role == "Board")
                .then(|| find("Wood"))
                .flatten()
        });
        own.map(|(k, v)| (k.as_str(), v.as_str()))
    }

    /// The finished material of a role, from the line of the built-in style.
    fn paint(&self, group: Group, role: &str, line: &str) -> Result<Value> {
        let mut v = value(line, Unit::Metre)?;
        if glows(&v) && role != "Glass" {
            // Fire takes the colour of the lamps. Lava stays lava.
            if let Some((c, _)) = self.lamp.as_ref().filter(|_| group != Group::Cave) {
                let c = light(c)?;
                v["color"] = json!(hex(hue(c, bright(color(&v["color"])))));
                glow(&mut v, c);
            }
        } else {
            self.mix(group, role, &mut v);
        }
        match self.given(group, role) {
            Some((_, line)) => patch(&v, line),
            None if group == Group::Good && !glows(&v) => self.follow(role, line, v),
            None => Ok(v),
        }
    }
    /// Single things have shades of `Wood` or `Cloth` of their own, such as a
    /// blanket. They follow when the style gives that role another colour.
    fn follow(&self, role: &str, line: &str, mut v: Value) -> Result<Value> {
        let all = table(Group::Good, self.hall, self.rock);
        if all.iter().any(|(name, _)| name == role) {
            return Ok(v);
        }
        let old = value(line, Unit::Metre)?;
        let c = color(&old["color"]);
        for (name, base) in &all {
            let Some((_, line)) = self.given(Group::Good, name) else {
                continue;
            };
            let base = value(base, Unit::Metre)?;
            let b = color(&base["color"]);
            let dot: f64 = (0..3).map(|i| b[i] * c[i]).sum();
            let size = |c: [f64; 3]| c.iter().map(|x| x * x).sum::<f64>().sqrt();
            let alike = dot > 0.99 * size(b) * size(c);
            if alike && kind(name, &base) == kind(role, &old) {
                let new = color(&patch(&base, line)?["color"]);
                let k = (bright(c) / bright(b).max(1e-3)).clamp(0.3, 3.);
                v["color"] = json!(hex(new.map(|x| x * k)));
                break;
            }
        }
        Ok(v)
    }
    fn mix(&self, group: Group, role: &str, v: &mut Value) {
        let kind = kind(role, v);
        // Window panes keep their colour, a tint still reaches them.
        let target = self.palette.get(kind).filter(|_| role != "Glass").copied();
        let lead = self.leads[group as usize][kind].unwrap_or(0.2);
        let mix = |c: [f64; 3], main: bool| {
            let mut c = c;
            if let Some(p) = target.filter(|_| main) {
                // Trim stays lighter than the wall, a floor darker.
                let k = libm::pow((bright(c) / lead.max(1e-3)).clamp(0.2, 3.), 0.8);
                c = hue(p, (bright(p) * k).min(0.86));
            }
            if let Some((t, n)) = self.tint {
                let h = hue(t, bright(c));
                c = std::array::from_fn(|i| c[i] + (h[i] - c[i]) * n);
            }
            c.map(|x| x * self.shade)
        };
        if target.is_none() && self.tint.is_none() && self.shade == 1. {
            return;
        }
        v["color"] = json!(hex(mix(color(&v["color"]), true)));
        if v["texture"]["other"].is_string() {
            v["texture"]["other"] = json!(hex(mix(color(&v["texture"]["other"]), true)));
        }
        if v["detail"]["deposit"]["color"].is_string() {
            let c = color(&v["detail"]["deposit"]["color"]);
            v["detail"]["deposit"]["color"] = json!(hex(mix(c, false)));
        }
    }

    /// The built-in style of its halls.
    pub fn hall(&self) -> &'static str {
        self.hall
    }
    /// Set the built-in style and the defaults of a line. Its own options win.
    pub fn fill<'a>(&'a self, cmd: &str, w: &mut Words<'a>) {
        w.pop("style");
        let cave = matches!(cmd, "cave" | "canyon");
        w.usual("style", if cave { self.rock } else { self.hall });
        if cmd == "hall" {
            for key in PRESETS {
                if let Some(v) = self.options.get(key) {
                    w.usual(key, v);
                }
            }
        }
    }

    /// `use kit:Frost as=Night tint=...` changes a stored style.
    pub fn vary(&self, args: &str) -> Result<Self> {
        let mut all = self.options.clone();
        let new = options(args)?;
        if new.contains_key("from") {
            all.remove("rock");
        }
        all.extend(new);
        let lines: Vec<_> = self.mats.values().map(|s| (0, s.as_str())).collect();
        Self::new(all, &lines, Unit::Metre)
    }

    pub fn write(&self, name: &str, out: &mut String) -> Result<()> {
        out.push_str(&format!("style {}", title(name)?));
        for key in OPTIONS {
            if let Some(v) = self.options.get(key) {
                out.push_str(&format!(" {key}={v}"));
            }
        }
        out.push('\n');
        if !self.mats.is_empty() {
            for line in self.mats.values() {
                out.push_str(&format!("  {line}\n"));
            }
            out.push_str("end\n");
        }
        Ok(())
    }

    /// Defaults in one line, or every role with its colour as well.
    pub fn describe(&self, details: bool) -> Result<Value> {
        let s = STYLES.iter().find(|s| s.name == self.hall);
        let usual = |key: &str| match (self.options.get(key), key, s) {
            (Some(v), ..) => v.clone(),
            (None, "arch", s) => s.map_or("round", |s| s.arch).into(),
            (None, "roof", s) => s.map_or("beams", |s| s.roof).into(),
            (None, _, s) => s.map_or("tall", |s| s.windows).into(),
        };
        let rock = STRATA
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(self.rock));
        let lamp = if self.cave {
            rock.map_or("ffd9ad", |s| s.lamp)
        } else {
            s.map_or("ffdcb0", |s| s.lamp.0)
        };
        let lamp = self.options.get("lamp").map_or(lamp, String::as_str);
        let mut text = String::new();
        if !self.cave {
            for key in ["arch", "roof", "windows"] {
                text += &format!("{key}={} ", usual(key));
            }
            if let Some(s) = s {
                text += &format!(
                    "aisles={} bay={} ",
                    self.aisles.unwrap_or(s.columns),
                    self.bay.unwrap_or(s.bay)
                );
            }
            let [share, lo, hi] = s.map_or([0.03, 0.35, 1.4], |s| s.thick);
            text += &match self.wall {
                Some(t) => format!("wall={t} "),
                None => format!("wall={}%:{lo}..{hi} ", neat(100. * share)),
            };
        }
        text += &format!("lamp={lamp}");
        let groups: &[Group] = if self.cave { &GROUPS[2..] } else { &GROUPS };
        if !details {
            return Ok(json!(format!(
                "{text} | {}",
                self.roles(groups[0]).join(" ")
            )));
        }
        let mut v = json!({"from":if self.cave{self.rock}else{self.hall},"defaults":text});
        for group in groups {
            let key = ["hall", "furniture", "cave"][*group as usize];
            let mut all = table(*group, self.hall, self.rock);
            if *group == Group::Good {
                all.extend(goods::extras(self.hall));
            }
            v[key] = json!({});
            // Materials of single things follow without another name.
            let mut names = self.roles(*group);
            names.extend(all.iter().skip(names.len()).map(|(role, _)| role.clone()));
            for ((role, line), name) in all.iter().zip(names) {
                v[key][name] = self.paint(*group, role, line)?["color"].clone();
            }
        }
        Ok(v)
    }
    /// The built-in style that draws the halls.
    pub(super) fn base(&self) -> &'static str {
        self.hall
    }
    pub(super) fn fit(&self, style: &Style) -> (f64, f64, [f64; 3]) {
        (
            self.bay.unwrap_or(style.bay),
            self.aisles.unwrap_or(style.columns),
            self.wall.map_or(style.thick, |t| [t; 3]),
        )
    }
    /// The built-in style, if its furniture stays as it is.
    pub fn furniture(&self) -> Option<&'static str> {
        let base = self.options.get("goods").is_some_and(|s| s == "base");
        base.then_some(self.hall)
    }
    /// Whether it is a style of caves, whose halls are plain stone.
    pub fn rocky(&self) -> bool {
        self.cave
    }
    /// Every material for a sheet: a label and the line that makes it.
    pub fn swatches(&self) -> Result<Vec<(String, String)>> {
        let mut rows = vec![];
        for group in GROUPS {
            let names = self.roles(group);
            for ((role, line), label) in table(group, self.hall, self.rock).iter().zip(names) {
                let mut v = self.paint(group, role, line)?;
                // Round and close by, and no lamp for its neighbours.
                v["smooth"] = json!(80);
                if glows(&v) && role != "Glass" {
                    let c = color(&v["color"]);
                    v["emission"] = json!([0.7, 0.7, 0.7]);
                    glow(&mut v, c);
                }
                rows.push((label, v.to_string()));
            }
        }
        Ok(rows)
    }
}
/// The names of `STRATA` in a script, and `rock` for the usual one.
const LOWER: [&str; 9] = [
    "rock",
    "ice",
    "lava",
    "moss",
    "sandstone",
    "limestone",
    "dune",
    "crystal",
    "abyss",
];

/// An own style at work, for one instruction of the script.
pub(in crate::script::catalog) struct Skin {
    own: Arc<Own>,
    /// First part of its material names, `Frost` or `kit_Frost`.
    name: String,
    stem: String,
    group: Group,
    names: BTreeMap<String, String>,
}

/// The own style of this name. A mistake gets the list of all names.
pub(super) fn chosen<'a>(styles: &'a Styles, name: &str) -> Result<Option<&'a Arc<Own>>> {
    if let Some(own) = styles.get(name) {
        return Ok(Some(own));
    }
    // `Castle` gets the usual list of names, not advice on own styles.
    if known(&name.to_ascii_lowercase()) || name.is_empty() {
        return Ok(None);
    }
    let named = name.contains(':') || name.bytes().any(|b| b.is_ascii_uppercase());
    if !named && styles.is_empty() {
        return Ok(None);
    }
    let all: Vec<_> = styles.keys().map(String::as_str).collect();
    let more = if all.is_empty() {
        String::new()
    } else {
        format!(", or use {}", all.join(", "))
    };
    Err(error(format!(
            "unknown style {name:.97}, define it with style NAME from=castle or supply --library FILE.thlib{more}"
        ))
        .detail("option", "style"))
}

impl Skin {
    /// The style as the script names it.
    pub fn name(&self) -> &str {
        &self.name
    }
}
impl Area {
    /// The own style meant by a line, if it is one.
    pub(in crate::script::catalog) fn chosen(&self, name: &str) -> Result<Option<Arc<Own>>> {
        chosen(&self.styles, name).map(|o| o.cloned())
    }
    /// From here on the materials of the built-in style get own names.
    pub(in crate::script::catalog) fn wear(
        &mut self,
        name: &str,
        own: Option<Arc<Own>>,
        cmd: &str,
    ) -> Result<()> {
        self.skin = None;
        let Some(own) = own else {
            return Ok(());
        };
        let stem = name.replace(':', "_");
        if stem.len() > 32 {
            return Err(error("use a shorter prefix for this library").detail("option", "style"));
        }
        let plain = own.hall == "stone";
        self.skin = Some(Skin {
            own,
            name: name.to_owned(),
            stem,
            group: match cmd {
                "hall" => Group::Hall,
                "cave" | "canyon" => Group::Cave,
                _ => Group::Good,
            },
            names: BTreeMap::new(),
        });
        if cmd == "hall" {
            let all = table(Group::Hall, "stone", "rock");
            for (role, line) in all {
                if plain || role == "Glass" {
                    self.dye(Group::Hall, "Th", &format!("Th{role}"), &line)?;
                }
            }
        }
        Ok(())
    }
    /// Look of the furniture and `true` when an own style stands behind it.
    pub(in crate::script::catalog) fn base<'a>(&'a self, style: &'a str) -> &'a str {
        self.skin.as_ref().map_or(style, |s| s.own.hall)
    }
    /// Define the own version of a built-in material. False without a style.
    pub(in crate::script::catalog) fn dye(
        &mut self,
        group: Group,
        prefix: &str,
        name: &str,
        line: &str,
    ) -> Result<bool> {
        let Some(skin) = &mut self.skin else {
            return Ok(false);
        };
        let role = name.strip_prefix(prefix).unwrap_or(name);
        let new = format!("{}_{}{role}", skin.stem, group.name());
        skin.names.insert(name.to_owned(), new.clone());
        let own = skin.own.clone();
        if !self.overrides.contains(&new) && self.made.insert(format!("{new} own")) {
            let v = own.paint(group, role, line)?;
            self.emit(&format!("material {new} {v}"))?;
        }
        Ok(true)
    }
    pub(super) fn dyed(&mut self, prefix: &str, lines: &str) -> Result<bool> {
        let Some(group) = self.skin.as_ref().map(|s| s.group) else {
            return Ok(false);
        };
        for line in lines.lines() {
            self.dye(group, prefix, head(head(line).1).0, line)?;
        }
        Ok(true)
    }
    /// Caves and canyons on plain rock look alike in an own style.
    pub(super) fn plain_rock(&mut self, usual: &str) -> Result<String> {
        if self.skin.is_none() {
            return Ok(usual.to_owned());
        }
        let all = table(Group::Cave, "stone", "rock");
        for (role, line) in &all {
            self.dye(Group::Cave, "ThPlain", &format!("ThPlain{role}"), line)?;
        }
        Ok("ThPlainRock/ThPlainFloor/ThPlainStone".into())
    }
    /// Bay length and columns as in the style, then the wall thickness.
    pub(super) fn fit(&self, style: &Style) -> (f64, f64, [f64; 3]) {
        let own = self.skin.as_ref().map(|s| &s.own);
        own.map_or((style.bay, style.columns, style.thick), |o| o.fit(style))
    }
    pub(in crate::script::catalog) fn thick(&self, usual: f64) -> f64 {
        let own = self.skin.as_ref().and_then(|s| s.own.wall);
        own.unwrap_or(usual)
    }
    /// Colour and power of the lamps.
    pub(in crate::script::catalog) fn lamp(&self, color: &str, gain: f64) -> (String, f64) {
        let own = self.skin.as_ref().and_then(|s| s.own.lamp.as_ref());
        let Some((own, n)) = own else {
            return (color.to_owned(), gain);
        };
        // Another colour alone makes a room neither brighter nor darker.
        let level = |c: &str| light(c).map_or(1., bright).max(0.02);
        (own.clone(), gain * n * (level(color) / level(own)).min(2.))
    }
    /// Put the own names of materials into generated shapes.
    pub(in crate::script::catalog) fn renamed(&self, text: &str) -> Option<String> {
        let skin = self.skin.as_ref()?;
        let mut out = String::with_capacity(text.len());
        for line in text.lines() {
            if matches!(head(line).0, "mat" | "material" | "light") {
                out += line;
            } else {
                for word in line.split_inclusive([' ', '/', '=']) {
                    let name = word.trim_end_matches([' ', '/', '=']);
                    match skin.names.get(name) {
                        Some(new) => {
                            out += new;
                            out += &word[name.len()..];
                        }
                        None => out += word,
                    }
                }
            }
            out.push('\n');
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shades_of_a_role_follow_it_and_others_stay() {
        let text = "style My from=castle\n mat Cloth 2c4a66\nend";
        let own = scan(text).unwrap()[0].read().unwrap().1;
        let get = |color: &str| {
            let line = format!("mat BedBlanket {color} detail=fabric");
            own.paint(Group::Good, "BedBlanket", &line).unwrap()["color"].clone()
        };
        // The cloth of a castle, a lighter shade of it, and plain linen.
        assert_eq!(get("7d1f22"), "2c4a66");
        let light = color(&get("a02a2e"));
        assert!(light[2] > color(&json!("2c4a66"))[2] && light[2] > light[0]);
        assert_eq!(get("d9cba8"), "d9cba8");
    }
}
