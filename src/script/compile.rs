use super::{
    build::{Body, Nature, Origin, point},
    error,
    words::*,
};
use crate::{Diagnostic, Result};
use serde_json::value::{RawValue, to_raw_value};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use theo_geom::Vec3;
mod ahead;
mod crumble;
mod distribution;
pub(in crate::script) mod field;
mod glow;
pub(in crate::script) mod ground;
pub(super) mod hill;
pub(super) mod land;
mod lighting;
mod marks;
pub(super) mod plot;
mod relation;
mod site;
mod stand;
mod usable;
mod water;
pub(super) use distribution::wooded;
use distribution::{Layout, Placement};

pub(super) struct Compiled {
    pub animation: Option<Value>,
    pub plan: Option<crate::world::plan::Plan>,
    pub zones: Vec<crate::world::Zone>,
    pub name: String,
    pub world: String,
    pub keys: Vec<String>,
    pub studio: Option<String>,
    pub tags: crate::world::lamps::Tags,
    pub locations: Locations,
    pub templates: Templates,
    /// What the check of a finished scene reads.
    pub check: crate::world::check::Facts,
    /// Lines that found less room than they asked for, and why.
    pub fewer: Vec<Value>,
}
// Cache the lowering separately from tessellation. Moving an object or
// changing the camera does not require regenerating all procedural geometry.
#[derive(Clone, Default)]
pub(super) struct Templates(
    BTreeMap<String, Arc<Template>>,
    relation::Outlines,
    Vec<Arc<crumble::Past>>,
    Vec<Arc<field::Asked>>,
);

impl Templates {
    pub(super) fn palette(&self, id: &str, variants: usize) -> BTreeMap<String, Value> {
        let mut result = BTreeMap::new();
        for name in variant_names(id, variants) {
            if let Some(t) = self.0.get(&name) {
                for (key, material) in &t.materials {
                    let mut value = material.clone();
                    value.as_object_mut().unwrap().remove("name");
                    result.insert(key.clone(), value);
                }
            }
        }
        result
    }
}

struct Template {
    input: GroupInput,
    materials: BTreeMap<String, Value>,
    fragments: Vec<Fragment>,
}

impl Template {
    /// Whether the model would look the same with these lines and materials.
    fn fits(&self, input: &GroupInput, materials: &BTreeMap<String, Value>) -> bool {
        let same = |(m, value): (&String, &Value)| materials.get(m) == Some(value);
        self.input == *input && self.materials.iter().all(same)
    }
}

struct Fragment {
    name: String,
    data: Arc<RawValue>,
    /// Lines are relative to the model header.
    offsets: Vec<Origin>,
}

#[derive(Clone, PartialEq)]
struct GroupInput {
    seed: u32,
    unit: Unit,
    options: Value,
    lines: Vec<(usize, String)>,
}
/// Where a compiled prototype comes from, in prototype order.
#[derive(Clone)]
pub(crate) struct Located {
    pub id: String,
    pub line: usize,
    /// Metres per length unit of its shapes.
    pub unit: f64,
    pub parts: Vec<Origin>,
    /// Further parts of the previous prototype, split off above 256.
    pub continued: bool,
    /// Of a generated asset. The parts of a model have their own.
    pub nature: Nature,
}
impl Located {
    /// Generated assets have no part of their own in the script.
    fn whole(id: &str, line: usize, nature: Nature) -> Self {
        Self {
            id: id.to_owned(),
            line,
            unit: 1.,
            parts: vec![],
            continued: false,
            nature,
        }
    }
}
#[derive(Default)]
pub(crate) struct Locations {
    pub models: Vec<Located>,
    studio: BTreeMap<String, usize>,
}
impl Locations {
    pub fn explain(&self, err: Diagnostic, embedded: bool) -> Diagnostic {
        let proto = err.field("prototype");
        let from_path = err
            .field("path")
            .as_str()
            .and_then(|s| s.strip_prefix("prototypes["))
            .and_then(|s| s.split_once(']'))
            .and_then(|(i, _)| i.parse::<usize>().ok());
        let index = proto
            .as_u64()
            .map(|n| n as usize)
            .or(from_path)
            .or_else(|| {
                self.models.iter().position(|m| {
                    Some(m.id.as_str()) == proto.as_str().or(err.field("id").as_str())
                })
            });
        if let Some(model) = index.and_then(|i| self.models.get(i)) {
            let source = err
                .field("part")
                .as_u64()
                .and_then(|p| model.parts.get(p as usize))
                .map_or(model.line, |o| o.line);
            err.detail("model", model.id.clone()).detail("line", source)
        } else if embedded {
            let path = err
                .field("path")
                .as_str()
                .or_else(|| err.field("resource").as_str())
                .or_else(|| err.field("field").as_str())
                .unwrap_or_default();
            let path = path.strip_prefix("look.").unwrap_or(path);
            let field = path.split('.').next().unwrap_or(path);
            let line = self
                .studio
                .get(field)
                .or_else(|| self.studio.get(field.split('[').next()?));
            if let Some(&n) = line {
                err.detail("line", n)
            } else {
                err
            }
        } else {
            err
        }
    }
}
fn object(raw: &str) -> Result<Value> {
    let obj: Value =
        serde_json::from_str(raw).map_err(|e| error(format!("expected JSON object: {e}")))?;
    if !obj.is_object() {
        return Err(error("expected a JSON object"));
    }
    Ok(obj)
}
fn split(s: &str) -> (&str, &str) {
    s.split_once(char::is_whitespace)
        .map_or((s, ""), |(a, b)| (a, b.trim()))
}
pub(super) fn to_seed(v: &str) -> Result<u32> {
    v.parse()
        .map_err(|_| error("expected unsigned 32-bit seed"))
}

#[derive(Default)]
struct State {
    animation: super::anima::Animation,
    plan: Option<crate::world::plan::Plan>,
    zones: Vec<crate::world::Zone>,
    draft: bool,
    unit: Unit,
    name: String,
    seed: u32,
    job: Value,
    studio: Value,
    tags: crate::world::lamps::Tags,
    glows: Vec<Value>,
    prototypes: Vec<Arc<RawValue>>,
    previous: Templates,
    templates: Templates,
    cache: bool,
    /// Models are only collected.
    queue: Option<ahead::Queue>,
    aliases: BTreeMap<String, Vec<String>>,
    families: BTreeMap<String, Vec<String>>,
    locations: Locations,
    known: crate::world::check::fit::Known,
    marks: crate::world::marks::Order,
    materials: BTreeMap<String, Value>,
    custom_materials: BTreeSet<String>,
    layout: Layout,
    /// Hills of the ground with their lines.
    hills: Vec<(usize, crate::generate::hills::Hill)>,
    current: Option<Group>,
    repeats: Vec<relation::Repeat>,
    beds: Vec<field::Bed>,
    /// Names of plants with real leaves.
    grown: Vec<String>,
    crumbles: Vec<crumble::Crumble>,
    prototype_bytes: usize,
    shape_bytes: usize,
}
struct Group {
    params: BTreeMap<String, String>,
    outer: Option<Palette>,
    variants: usize,
    id: String,
    line: usize,
    input: GroupInput,
}
type Palette = (BTreeMap<String, Value>, BTreeSet<String>);
fn variant_names(id: &str, n: usize) -> Vec<String> {
    (0..n)
        .map(|i| {
            if i == 0 {
                id.to_owned()
            } else {
                format!("{id}__v{}", i + 1)
            }
        })
        .collect()
}
fn variation(seed: u32, k: usize) -> u32 {
    seed.wrapping_add((k as u32).wrapping_mul(0x9e3779b9))
}
fn options(w: &mut Words<'_>) -> Result<Value> {
    let mut prop = json!({});
    if let Some(n) = w.pop("colliders") {
        prop["colliders"] = json!(count(n, 256)?);
    }
    // One slope over the whole model instead of boxes, for stairs.
    let ramp = w.pop("ramp");
    let wind = ramp == Some("wind");
    if let Some(v) = ramp.filter(|_| !wind) {
        w.usual("ramp", v);
    }
    if wind || w.flag("ramp")? {
        if prop.get("colliders").is_none() {
            return Err(error("ramp=true needs colliders=1").detail("option", "ramp"));
        }
        prop["ramp"] = json!(true);
        if wind {
            prop["wind"] = json!(true);
        }
    }
    if w.flag("hull")? {
        if prop.get("colliders").is_none() || prop.get("ramp").is_some() {
            return Err(error("hull=true needs colliders=N and no ramp=").detail("option", "hull"));
        }
        prop["hull"] = json!(true);
    }
    if let Some(n) = w.pop("atlas") {
        let side = count(n, 2048)?;
        if side < 32 || !side.is_power_of_two() {
            return Err(error("atlas must be a power of two in 32..2048"));
        }
        prop["atlas"] = json!(side);
    }
    match w.pop("bake") {
        Some("auto") => {
            // Lowered to normal v1 atlas + bake controls per prototype.
            // No hidden look edits or lower geometry levels in the export.
            prop["bake_normals"] = json!({"surface":true});
            if prop.get("atlas").is_none() {
                prop["atlas"] = json!(512);
            }
        }
        Some("true" | "1") => prop["bake_normals"] = json!({}),
        Some("0" | "false") | None => {}
        _ => return Err(error("use bake=auto, true or false")),
    }
    let unit = w.unit;
    if let Some(spec) = w.pop("lod") {
        let mut caps = vec![];
        let mut distances = vec![];
        for pair in spec.split(',') {
            let (n, d) = pair
                .split_once('@')
                .ok_or_else(|| error("use lod=800@10,480@20"))?;
            caps.push(count(n, 1_000_000)?);
            distances.push(positive(unit.len(d)?)?);
        }
        prop["lod"] = json!(caps);
        prop["distances"] = json!(distances);
    }
    Ok(prop)
}
pub(super) const ASSETS: [&str; 11] = [
    "pine", "oak", "grass", "rock", "house", "wall", "window", "gate", "corner", "tower", "roof",
];
fn recipe(kind: &str, w: &mut Words<'_>) -> Result<Value> {
    Ok(match kind {
        "pine" => {
            json!({"pine":{"height":w.size_len("height",6.)?,"tiers":w.n("tiers",6,9)?,"snow":w.flag("snow")?}})
        }
        "oak" => {
            json!({"oak":{"height":w.size_len("height",5.)?,"branches":w.n("branches",8,14)?,"autumn":w.flag("autumn")?}})
        }
        "grass" => {
            json!({"grass":{"height":w.size_len("height",0.45)?,"blades":w.n("blades",18,96)?,"flowers":w.flag("flowers")?}})
        }
        "rock" => json!({"rock":{"size":w.size_len("size",1.4)?,"moss":w.flag("moss")?}}),
        "house" | "wall" | "window" | "gate" | "corner" | "tower" | "roof" => {
            let span = w.size_len("span", 4.)?;
            json!({"building":{"module":kind,"span":span,"height":w.size_len("height",span*0.8)?,"thickness":w.size_len("thickness",span*0.1)?}})
        }
        _ => match field::recipe(kind, w)? {
            Some(plant) => plant,
            None => {
                return Err(error(format!(
                    "unknown asset kind (use pine, oak, grass, rock, house, wall, window, gate, corner, tower, roof or a plant: {})",
                    field::names()
                )));
            }
        },
    })
}
pub(super) fn basic_material(w: &mut Words<'_>) -> Result<Value> {
    if let Some(cover) = w.pop("ground") {
        return ground::finish(cover, w);
    }
    let color = w.next("RRGGBB")?;
    let detail = w.pop("detail");
    let pattern = detail.map(super::finish::pattern).transpose()?;
    let [cells, bump, contrast, variation, rough, metal] = pattern.unwrap_or_default().defaults();
    let mut v = json!({"color":color,"roughness":w.limited("rough",rough,0.,1.)?,"metal":w.limited("metal",metal,0.,1.)?,
        "smooth":w.limited("smooth",40.,0.,180.)?});
    if let Some(pat) = w.pop("texture") {
        v["texture"] = json!({"pattern":pat,"other":w.next("second RRGGBB")?,"size":w.n("texels",64,2048)?,
            "scale":number_list::<2>(w.pop("scale").unwrap_or("2,2"))?,"seed":to_seed(w.pop("seed").unwrap_or("1"))?});
    }
    if let Some(pat) = detail {
        v["detail"] = json!({"pattern":pat,"scale":w.size("frequency",cells)?,"bump":w.opt("bump",bump)?,"contrast":w.opt("contrast",contrast)?,
            "variation":w.opt("variation",variation)?});
        super::finish::options(w, &mut v["detail"])?;
    }
    let wet = w.pop("wet");
    let wear = w.pop("wear");
    let moss = w.pop("moss");
    if wet.is_some() || wear.is_some() || moss.is_some() {
        if v.get("detail").is_none() {
            v["detail"] = json!({"pattern":"stone"});
        }
        if let Some(s) = wet {
            let [level, fade] = w.unit.list(s)?;
            v["detail"]["weather"] = json!({"waterline":level,"fade":fade});
        }
        if let Some(s) = wear {
            v["detail"]["weather"]["wear"] = json!(num(s)?);
        }
        if let Some(s) = moss {
            let (col, amt) = s.split_once(',').unwrap_or(("59612a", s));
            v["detail"]["deposit"] = json!({"color":col,"coverage":num(amt)?,"slope":0.76,"roughness":0.92,"bump":0.14,"scale":1.63});
        }
    }
    super::finish::age(w, pattern, &mut v)?;
    if let Some(glow) = w.pop("glow") {
        v["emission"] = json!(number_list::<3>(glow)?);
    }
    Ok(v)
}
impl State {
    fn material(&mut self, id: &str, mut mat: Value) -> Result<()> {
        ident(id)?;
        if mat.get("parts").is_some() || mat.get("name").is_some() {
            return Err(error(
                "material name and selectors are assigned by the compiler",
            ));
        }
        if mat.to_string().len() > 8192 {
            return Err(Diagnostic::limit("material_bytes", 8192));
        }
        mat["name"] = json!(id);
        theo_render::Look::parse(&json!({"materials":[mat]}).to_string())?;
        if !self.custom_materials.insert(id.into()) {
            return Err(error(format!("duplicate material {id}")));
        }
        self.materials.insert(id.to_owned(), mat);
        if self.materials.len() > 256 {
            return Err(Diagnostic::limit("materials", 256));
        }
        Ok(())
    }
    fn register(&mut self, proto: Value, from: Located) -> Result<()> {
        let data = raw(proto, &from.id)?;
        self.push(data, from)
    }
    fn push(&mut self, data: Arc<RawValue>, from: Located) -> Result<()> {
        if self.prototypes.len() >= crate::world::MAX_PROTOTYPES {
            return Err(Diagnostic::limit(
                "prototypes",
                crate::world::MAX_PROTOTYPES,
            ));
        }
        if self.locations.models.iter().any(|m| m.id == from.id) {
            return Err(error(format!("duplicate model {}", from.id)));
        }
        self.prototype_bytes += data.get().len();
        if self.prototype_bytes > crate::MAX_EXPANDED {
            return Err(Diagnostic::limit("expanded_bytes", crate::MAX_EXPANDED));
        }
        self.prototypes.push(data);
        self.locations.models.push(from);
        Ok(())
    }
    fn close(&mut self) -> Result<()> {
        let group = self
            .current
            .take()
            .ok_or_else(|| error("end without model"))?;
        let Group {
            id,
            line,
            input,
            variants,
            outer,
            ..
        } = group;
        if let Some(body) = stand::Body::model(&input.lines, input.unit) {
            self.layout.bodies.insert(id.clone(), body);
        }
        if self.queue.is_some() {
            let names = variant_names(&id, variants);
            for (k, name) in names.into_iter().enumerate() {
                let mut varying = input.clone();
                varying.seed = variation(input.seed, k);
                self.later(name, line, varying, outer.is_some());
            }
        } else if variants == 1 {
            self.lower(id, line, input)?;
        } else {
            let names = variant_names(&id, variants);
            for (k, name) in names.iter().enumerate() {
                let mut varying = input.clone();
                varying.seed = variation(input.seed, k);
                self.lower(name.clone(), line, varying)?;
            }
            self.families.insert(id, names);
        }
        if let Some((materials, custom)) = outer {
            self.materials = materials;
            self.custom_materials = custom;
        }
        Ok(())
    }
    fn lower(&mut self, id: String, line: usize, input: GroupInput) -> Result<()> {
        let old = self.previous.0.remove(&id);
        if let Some(template) = old.filter(|t| t.fits(&input, &self.materials)) {
            let mut names = vec![];
            for f in &template.fragments {
                let parts = f.offsets.iter().map(|o| Origin {
                    line: o.line + line,
                    ..*o
                });
                self.push(
                    f.data.clone(),
                    Located {
                        id: f.name.clone(),
                        line,
                        unit: input.unit.metres(),
                        parts: parts.collect(),
                        continued: !names.is_empty(),
                        nature: Nature::Built,
                    },
                )?;
                names.push(f.name.clone());
            }
            self.aliases.insert(id.clone(), names);
            self.templates.0.insert(id, template);
            return Ok(());
        }
        let made = draw(&id, line, &input, &self.materials, self.cache)?;
        let mut names = vec![];
        for (data, from) in &made.parts {
            names.push(from.id.clone());
            self.push(data.clone(), from.clone())?;
        }
        if self.cache {
            let template = made.template(line, input);
            self.templates.0.insert(id.clone(), template);
        }
        self.aliases.insert(id, names);
        Ok(())
    }
    fn instruction(&mut self, s: &str, line: usize) -> Result<()> {
        self.layout.line = line;
        let (cmd, tail) = split(s);
        if self.current.is_some() {
            if cmd == "end" && tail.is_empty() {
                return self.close();
            }
            if matches!(cmd, "mat" | "material") && self.current.as_ref().unwrap().outer.is_some() {
                if !self.current.as_ref().unwrap().input.lines.is_empty() {
                    return Err(error("put local materials before shapes"));
                }
                let (name, raw) = split(tail);
                if cmd == "material" {
                    return self.material(name, object(raw)?);
                }
                let mut w = Words::parse(raw, self.current.as_ref().unwrap().input.unit)?;
                let value = basic_material(&mut w)?;
                w.finish()?;
                return self.material(name, value);
            }
            if cmd == "repeat" {
                return Err(error(
                    "repeat belongs outside model blocks, use repeat=N by=V on a shape",
                ));
            }
            let group = self.current.as_mut().unwrap();
            if cmd == "param" {
                if !group.input.lines.is_empty() {
                    return Err(error("put numeric params before shapes"));
                }
                return super::library::parameter(&mut group.params, tail);
            }
            if group.input.lines.len() >= theo_io::MAX_PARTS * 64 {
                return Err(Diagnostic::limit("shape_lines", theo_io::MAX_PARTS * 64));
            }
            let shape = if cmd == "part" {
                s.to_owned()
            } else {
                super::library::substitute(s, &group.params)?
            };
            self.shape_bytes += shape.len();
            if self.shape_bytes > crate::MAX_EXPANDED {
                return Err(Diagnostic::limit("shape_bytes", crate::MAX_EXPANDED));
            }
            group.input.lines.push((line - group.line, shape));
            return Ok(());
        }
        if self.name.is_empty() && cmd != "world" {
            return Err(error("the first instruction must be world NAME"));
        }
        if cmd == "end" && tail.is_empty() {
            let block = self.repeats.pop();
            let block = block.ok_or_else(|| error("end without model or repeat"))?;
            return self.copies(&block).map_err(|e| {
                // The block is the cause, not its last line.
                if e.field("line").is_null() {
                    e.detail("line", block.line)
                } else {
                    e
                }
            });
        }
        // Said once in a block these would look as if they were repeated.
        if !self.repeats.is_empty()
            && matches!(
                cmd,
                "camera"
                    | "studio"
                    | "light"
                    | "glow"
                    | "shaft"
                    | "bounce"
                    | "ground"
                    | "path"
                    | "hill"
                    | "clear"
                    | "plan"
                    | "gauge"
                    | "site"
                    | "fits"
                    | "marks"
                    | "mark"
                    | "actor"
                    | "walk"
                    | "cast"
                    | "duel"
                    | "anima"
                    | "field"
            )
        {
            return Err(error(format!(
                "repeat copies placements only, move {cmd} outside"
            )));
        }
        match cmd {
            // Read before all placements, see water::find.
            "dig" | "plot" | "hill" => return Ok(()),
            "crumble" => return self.crumble(tail),
            "avoid" => {
                let mut w = Words::parse(tail, self.unit)?;
                ground::strip(&mut w)?;
                return w.finish();
            }
            // Applies to the lines below. Generated blocks switch to metres
            // and back, so an unpacked script remains complete on its own.
            "unit" => {
                self.unit = Unit::parse(tail)?;
                return Ok(());
            }
            "actor" | "walk" | "cast" | "duel" | "anima" => {
                return self.animation.instruction(cmd, tail, line, self.unit);
            }
            "material" => {
                let (name, raw) = split(tail);
                return self.material(name, object(raw)?);
            }
            "studio" => {
                let Value::Object(data) = lighting::settings(cmd, tail, self.unit)? else {
                    unreachable!()
                };
                for (k, v) in data {
                    if self.studio.get(&k).is_some() {
                        return Err(error(format!("duplicate studio setting {k}")));
                    }
                    self.locations.studio.insert(k.clone(), line);
                    self.studio[k] = v;
                }
                return Ok(());
            }
            "light" | "shaft" => {
                let mut value = if cmd == "shaft" {
                    if self.studio.get("atmosphere").is_none() {
                        self.studio["atmosphere"] = json!({"density":0.008,"steps":8});
                        self.locations.studio.insert("atmosphere".into(), line);
                    }
                    lighting::shaft(tail, self.unit)?
                } else {
                    lighting::settings(cmd, tail, self.unit)?
                };
                if self.studio.get("lights").is_none() {
                    self.studio["lights"] = json!([]);
                }
                let lights = self.studio["lights"]
                    .as_array_mut()
                    .ok_or_else(|| error("lights must be an array"))?;
                if lights.len() >= theo_render::MAX_LIGHTS {
                    return Err(error(format!(
                        "at most {} light lines, give a model a glow line instead so that every copy lights up",
                        theo_render::MAX_LIGHTS
                    )));
                }
                // A shaft stands for the sun behind a window or a canopy.
                if let Some(tag) = glow::tag(&mut value, cmd == "light")? {
                    self.tags.insert(lights.len(), tag);
                }
                self.locations
                    .studio
                    .insert(format!("lights[{}]", lights.len()), line);
                self.locations.studio.insert("lights".into(), line);
                lights.push(value);
                return Ok(());
            }
            "glow" => {
                let light = glow::glow(tail, self.unit)?;
                self.glows.push(light);
                return Ok(());
            }
            "proto" | "program" => {
                let (name, raw) = split(tail);
                ident(name)?;
                let prop = if cmd == "program" {
                    json!({"program":raw})
                } else {
                    object(raw)?
                };
                if prop.get("id").is_some() {
                    return Err(error("supply the name before the prototype"));
                }
                self.register(prop, Located::whole(name, line, Nature::Built))?;
                self.aliases.insert(name.into(), vec![name.into()]);
                return Ok(());
            }
            "ground" if tail.starts_with('{') => {
                if self.job.get("ground").is_some() {
                    return Err(error("duplicate ground"));
                }
                self.job["ground"] = object(tail)?;
                self.settle();
                return Ok(());
            }
            _ => {}
        }
        let mut w = Words::parse(tail, self.unit)?;
        match cmd {
            "world" => {
                if !self.name.is_empty() {
                    return Err(error("duplicate world"));
                }
                self.name = w.name()?.to_owned();
                self.seed = to_seed(w.pop("seed").unwrap_or("1"))?;
                self.job = json!({"v":1,"seed":self.seed,"chunk":w.size("chunk",32.)?,"far":w.size("far",1000.)?,"view":[0,-10,5]});
                if let Some(at) = w.pop("origin") {
                    self.job["origin"] = json!(w.unit.list::<2>(at)?);
                }
                self.studio = json!({});
            }
            "bounce" => {
                if self.studio.get("bounces").is_some() || self.studio.get("indirect").is_some() {
                    return Err(error(
                        "bounce sets bounces and indirect, define them only once",
                    ));
                }
                let (depth, options) = lighting::indirect(&mut w)?;
                self.locations.studio.insert("bounces".into(), line);
                self.locations.studio.insert("indirect".into(), line);
                self.studio["bounces"] = json!(depth);
                self.studio["indirect"] = options;
            }
            "camera" => {
                if self.studio.get("camera").is_some() {
                    return Err(error("duplicate camera"));
                }
                self.job["view"] = json!(point(w.point()?));
                self.locations.studio.insert("camera".into(), line);
                self.studio["camera"] =
                    json!({"target":point(w.point()?),"fov":w.limited("fov",45.,1.,160.)?});
            }
            "ground" => {
                if self.job.get("ground").is_some() {
                    return Err(error("duplicate ground"));
                }
                self.job["ground"] = ground::settings(&mut w)?;
                self.settle();
            }
            "path" => ground::wear(&mut self.job, &mut w)?,
            "field" => self.field(&mut w, line, tail)?,
            "mat" => {
                let key = w.name()?;
                self.material(key, basic_material(&mut w)?)?;
            }
            "asset" | "model" => {
                let id = w.name()?;
                let sd = w.pop("seed").map_or(Ok(seed(id, self.seed)), to_seed)?;
                let variants = w.n("variants", 1, 16)?;
                let mut opt = options(&mut w)?;
                if self.draft && opt["bake_normals"]["surface"] == true {
                    let settings = opt.as_object_mut().unwrap();
                    settings.remove("bake_normals");
                    settings.remove("atlas");
                }
                if let Some(at) = w.pop("at") {
                    let at = w.unit.place(at)?;
                    self.meant(&mut w)?;
                    self.layout.put(Placement::new(id, at, &mut w)?)?;
                }
                if cmd == "model" {
                    // The shapes may use their own unit. Library models do.
                    let unit = w.pop("unit").map_or(Ok(self.unit), Unit::parse)?;
                    let outer = match w.pop("palette") {
                        None => None,
                        Some("local") => Some((
                            std::mem::replace(&mut self.materials, default_materials()),
                            std::mem::take(&mut self.custom_materials),
                        )),
                        _ => return Err(error("use palette=local for model-scoped materials")),
                    };
                    self.current = Some(Group {
                        params: BTreeMap::new(),
                        outer,
                        variants,
                        id: id.to_owned(),
                        line,
                        input: GroupInput {
                            options: opt,
                            seed: sd,
                            unit,
                            lines: Vec::new(),
                        },
                    });
                } else {
                    let kind = w.next("asset kind")?;
                    if let Some(kind) = ASSETS.iter().find(|a| **a == kind) {
                        self.known.things.insert(id.to_owned(), kind);
                    }
                    let make = recipe(kind, &mut w)?;
                    let nature = match kind {
                        "pine" | "oak" | "grass" => Nature::Soft,
                        "rock" => Nature::Stone,
                        _ if make.get("plant").is_some() => Nature::Soft,
                        _ => Nature::Built,
                    };
                    let names = variant_names(id, variants);
                    for (k, name) in names.iter().enumerate() {
                        opt["recipe"] = json!({"v":1,"seed":variation(sd,k),"make":make});
                        self.register(opt.clone(), Located::whole(name, line, nature))?;
                        self.aliases.insert(name.clone(), vec![name.clone()]);
                    }
                    if let Some(plant) = make.get("plant") {
                        self.grown.push(id.into());
                        let tall = plant["height"].as_f64().unwrap_or(0.);
                        if let Some(body) = stand::Body::plant(kind, tall) {
                            self.layout.bodies.insert(id.into(), body);
                        }
                    }
                    if variants > 1 {
                        self.families.insert(id.into(), names);
                    }
                }
            }
            "plan" => {
                if self.plan.is_some() {
                    return Err(error("duplicate plan"));
                }
                self.plan = Some(super::plan::room(&mut w, line)?);
            }
            "site" => self.site(&mut w, line)?,
            "fits" => self.fits(&mut w)?,
            "marks" => self.marks(&mut w, line)?,
            "mark" => self.mark(&mut w, line)?,
            // Rooms of a building for games and checks.
            "zone" => {
                let zone = crate::world::Zone {
                    group: w.name()?.to_owned(),
                    name: w.name()?.to_owned(),
                    at: w.place()?,
                    size: w.point()?,
                    yaw: w.opt("yaw", 0.)?,
                    sides: match w.pop("sides") {
                        Some(s) => {
                            let n = count(s, 64)?;
                            if n < 8 || n % 4 != 0 {
                                return Err(error("use sides= 8, 12, 16 or more for a zone"));
                            }
                            Some(n)
                        }
                        None => None,
                    },
                    line,
                };
                if self
                    .zones
                    .iter()
                    .any(|z| z.group == zone.group && z.name == zone.name)
                {
                    return Err(error(format!(
                        "duplicate zone {} {}",
                        zone.group, zone.name
                    )));
                }
                self.zones.push(zone);
            }
            "gauge" => {
                let plan = self.plan.as_mut();
                let plan = plan.ok_or_else(|| error("put gauge below the plan line"))?;
                super::plan::gauge(plan, &mut w, line)?;
            }
            "put" | "row" | "grid" | "ring" | "trail" | "scatter" | "move" | "clear" => {
                self.place(cmd, &mut w)?;
            }
            "repeat" => self.repeat(&mut w, line)?,
            _ => {
                return Err(error(format!(
                    "unknown instruction {:.48}. Use theo spec script",
                    cmd
                )));
            }
        }
        w.finish()
    }
}

/// A lowered model that is not part of the scene yet.
struct Drawn {
    parts: Vec<(Arc<RawValue>, Located)>,
    materials: BTreeMap<String, Value>,
}
impl Drawn {
    fn template(self, line: usize, input: GroupInput) -> Arc<Template> {
        let fragments = self.parts.into_iter().map(|(data, model)| Fragment {
            name: model.id,
            data,
            offsets: model
                .parts
                .iter()
                .map(|o| Origin {
                    line: o.line - line,
                    ..*o
                })
                .collect(),
        });
        Arc::new(Template {
            input,
            fragments: fragments.collect(),
            materials: self.materials,
        })
    }
}
fn raw(mut proto: Value, id: &str) -> Result<Arc<RawValue>> {
    proto["id"] = json!(id);
    let data = to_raw_value(&proto).map_err(|e| error(e.to_string()))?;
    Ok(Arc::from(data))
}
/// Lower the lines of a model. Its materials are only listed for a template.
fn draw(
    id: &str,
    line: usize,
    input: &GroupInput,
    materials: &BTreeMap<String, Value>,
    cache: bool,
) -> Result<Drawn> {
    let mut body = Body::new(input.seed);
    let mut glows = vec![];
    let mut sections = usable::Sections::default();
    for (offset, s) in &input.lines {
        let (cmd, tail) = split(s);
        if cmd == "usable" {
            sections
                .line(id, tail, input.unit, body.parts.len())
                .map_err(|e| e.detail("line", line + offset))?;
            if !matches!(split(tail).0, "sit" | "lie") {
                body.from = body.parts.len();
            }
            continue;
        }
        if cmd == "glow" {
            let light =
                glow::glow(tail, input.unit).map_err(|e| e.detail("line", line + offset))?;
            if glows.len() == 8 {
                return Err(error("at most 8 glow lines per model, merge close ones")
                    .detail("line", line + offset));
            }
            glows.push(light);
            continue;
        }
        body.add(cmd, tail, line + offset, materials, input.unit)
            .map_err(|e| e.detail("line", line + offset))?;
    }
    let opt = &input.options;
    let mut dependencies = BTreeMap::new();
    // Keep the entire palette for future seeds, including choices that a
    // small sample never picked. Only named dependencies travel with it.
    if cache {
        for (_, line) in &input.lines {
            let (cmd, tail) = split(line);
            if matches!(cmd, "glow" | "usable") {
                continue;
            }
            if cmd == "part" {
                // Its material is recorded from the built part below. JSON
                // strings are not palette references or parameter syntax.
                continue;
            }
            let mut args = Words::parse(tail, input.unit)?;
            let primary = args.next("a material")?;
            let extras = [
                "trim", "glass", "litter", "moss", "grain", "stem", "snow", "foam", "bank",
                "clapper", "filigree",
            ];
            let choices =
                std::iter::once(primary).chain(extras.into_iter().filter_map(|k| args.pop(k)));
            for key in choices.flat_map(|palette| palette.split('/')) {
                if let Some(material) = materials.get(key) {
                    dependencies
                        .entry(key.to_owned())
                        .or_insert_with(|| material.clone());
                }
            }
        }
    }
    if body.parts.is_empty() {
        return Err(error("model needs geometry"));
    }
    let mut made: Vec<(Arc<RawValue>, Located)> = vec![];
    let auto = opt
        .get("bake_normals")
        .and_then(|b| b.get("surface"))
        .and_then(Value::as_bool)
        == Some(true);
    let splittable = auto
        && opt
            .as_object()
            .unwrap()
            .keys()
            .all(|k| matches!(k.as_str(), "atlas" | "bake_normals"));
    let extra = std::mem::take(&mut body.extra);
    let (sections, mut points) = sections.sort(body.parts)?;
    if sections.iter().any(|s| s.parts.len() > theo_io::MAX_PARTS)
        && !opt.as_object().unwrap().is_empty()
        && !splittable
    {
        return Err(error(
            "split models with per-model options into groups of at most 256 parts",
        ));
    }
    // Boxes and coarser levels of a barrier belong to its fixed parts.
    let mut more = extras(&extra, materials)?;
    let several = sections
        .first()
        .is_some_and(|s| s.parts.len() > theo_io::MAX_PARTS);
    if several && !more.is_empty() {
        return Err(error(
            "a model with a barrier takes at most 256 parts, use one model for each",
        ));
    }
    for section in sections {
        let mut iter = section.parts.into_iter().peekable();
        while iter.peek().is_some() {
            let name = if made.is_empty() {
                id.to_owned()
            } else {
                format!("{id}__{}", made.len() + 1)
            };
            let mut parts = vec![];
            let mut lines = vec![];
            let mut used: BTreeMap<String, Vec<Value>> = BTreeMap::new();
            for part in iter.by_ref().take(theo_io::MAX_PARTS) {
                let mut item = part.value;
                item["id"] = json!(format!("{}-{}", part.mat, parts.len()));
                used.entry(part.mat).or_default().push(item["id"].clone());
                parts.push(item);
                lines.push(part.origin);
            }
            let mut look = vec![];
            for (m, selectors) in used {
                let mut value = materials
                    .get(&m)
                    .cloned()
                    .ok_or_else(|| error(format!("unknown material {m}")))?;
                // Explicit part names prevent a selector for A also matching A-B.
                if cache {
                    dependencies.entry(m).or_insert_with(|| value.clone());
                }
                value["parts"] = Value::Array(selectors);
                look.push(value);
            }
            let mut proto = opt.clone();
            if let Some(n) = section.colliders {
                // A ramp or the boxes of a frame are not those of a door.
                proto.as_object_mut().unwrap().remove("ramp");
                proto["colliders"] = json!(n);
            } else if section.usage.is_some() {
                let settings = proto.as_object_mut().unwrap();
                settings.remove("ramp");
                settings.remove("colliders");
            }
            if !glows.is_empty() {
                proto["glow"] = Value::Array(std::mem::take(&mut glows));
            }
            for (key, value) in std::mem::take(&mut more) {
                proto[key] = value;
            }
            let mut usage = std::mem::take(&mut points);
            usage.extend(section.usage.clone());
            if !usage.is_empty() {
                proto["usable"] = json!(usage);
            }
            proto["model"] = json!({"v":1});
            proto["model"]["parts"] = Value::Array(parts);
            proto["look"] = json!({});
            proto["look"]["materials"] = Value::Array(look);
            let from = Located {
                id: name,
                line,
                unit: input.unit.metres(),
                parts: lines,
                continued: !made.is_empty(),
                nature: Nature::Built,
            };
            made.push((raw(proto, &from.id)?, from));
        }
    }
    Ok(Drawn {
        parts: made,
        materials: dependencies,
    })
}

/// Collision boxes and coarser levels of a model, as fields of its prototype.
fn extras(
    extra: &super::build::barrier::Extra,
    materials: &BTreeMap<String, Value>,
) -> Result<Vec<(&'static str, Value)>> {
    let mut all = vec![];
    if !extra.hulls.is_empty() {
        let boxes = extra.hulls.iter().map(|h| {
            let mut v = json!({"lo":point(h.lo),"hi":point(h.hi)});
            if h.slope != 0. {
                v["slope"] = json!(h.slope);
            }
            v
        });
        all.push(("boxes", boxes.collect()));
    }
    let mut far = vec![];
    for (distance, parts) in &extra.far {
        let mut list = vec![];
        let mut used: BTreeMap<&str, Vec<Value>> = BTreeMap::new();
        for (i, part) in parts.iter().enumerate() {
            let mut item = part.value.clone();
            item["id"] = json!(format!("{}-{i}", part.mat));
            used.entry(&part.mat).or_default().push(item["id"].clone());
            list.push(item);
        }
        let mut look = vec![];
        for (m, parts) in used {
            let known = materials.get(m).cloned();
            let mut value = known.ok_or_else(|| error(format!("unknown material {m}")))?;
            value["parts"] = Value::Array(parts);
            look.push(value);
        }
        if !list.is_empty() {
            far.push(
                json!({"distance":distance,"model":{"v":1,"parts":list},"look":{"materials":look}}),
            );
        }
    }
    if !far.is_empty() {
        all.push(("far", Value::Array(far)));
    }
    Ok(all)
}

fn default_materials() -> BTreeMap<String, Value> {
    let mut defaults = BTreeMap::new();
    for (name, color) in [
        ("Stone", "967f6d"),
        ("Bronze", "875533"),
        ("Copper", "35867d"),
        ("Gold", "ca9451"),
        ("Bark", "4b3023"),
        ("Moss", "697038"),
        ("Leaf", "a25119"),
        ("Iron", "353444"),
        ("Water", "386674"),
        ("Foam", "dae1dc"),
        ("Linen", "8c2c27"),
    ] {
        let metal = matches!(name, "Gold" | "Copper" | "Bronze" | "Iron");
        defaults.insert(name.into(),json!({"name":name,"color":color,"roughness":if metal {0.4}else{0.78},"metal":if metal {0.68}else{0.0},"smooth":45}));
    }
    defaults
}

pub(super) fn compile(
    source: &super::catalog::Source<'_>,
    cache: bool,
    previous: Option<&Templates>,
    draft: bool,
) -> Result<Compiled> {
    let mut scene = State {
        draft,
        cache,
        previous: previous.cloned().unwrap_or_default(),
        known: source.known.clone(),
        ..State::default()
    };
    // What this run has lowered before is closer than the last revision.
    scene.previous.0.extend(source.made.0.clone());
    scene.previous.1.extend(source.made.1.clone());
    scene.previous.2.splice(0..0, source.made.2.iter().cloned());
    scene.previous.3.splice(0..0, source.made.3.iter().cloned());
    scene.draw_ahead(source);
    scene.materials = default_materials();
    scene.layout.water = water::find(source)?;
    scene.layout.land = land::find(source);
    scene.hills = hill::find(source)?;
    if let Some(land) = &mut scene.layout.land {
        land.hills = scene.hills.iter().map(|h| h.1.clone()).collect();
    }
    scene.known.steep = hill::steep(&scene.hills);
    scene.layout.ways = ground::ways(source);
    scene.layout.plots = plot::find(source)?;
    scene.layout.fields = field::find(source);
    scene.layout.fences = stand::fences(source);
    for (index, s) in source
        .text
        .trim_start_matches('\u{feff}')
        .lines()
        .enumerate()
    {
        let s = s.trim();
        // The Anima JSON parser handles its own trailing comments. A '#'
        // inside a JSON string can designate a colour or part of a path.
        let s = if s.starts_with("anima") && split(s).0 == "anima" {
            s
        } else {
            s.split('#').next().unwrap_or("").trim_end()
        };
        if s.is_empty() {
            continue;
        }
        let line = source.line(index);
        if s.len() > 131072 {
            return Err(Diagnostic::limit("line_bytes", 131072).detail("line", line));
        }
        scene.instruction(s, line).map_err(|e| {
            if e.field("line").is_null() {
                e.detail("line", line)
            } else {
                e
            }
        })?;
    }
    if let Some(g) = scene.current {
        return Err(error("missing end for model").detail("line", g.line));
    }
    if let Some(r) = scene.repeats.last() {
        return Err(error("missing end for repeat").detail("line", r.line));
    }
    if scene.name.is_empty() {
        return Err(error("expected world NAME").detail("line", 1));
    }
    scene.fitting()?;
    if !scene.layout.water.is_empty() {
        scene.job["water"] = json!(scene.layout.water);
    }
    scene.plough()?;
    scene.thin();
    scene.prune();
    let ruins = scene.decay()?;
    if !scene.glows.is_empty() {
        scene.job["glow"] = Value::Array(std::mem::take(&mut scene.glows));
    }
    let studio = (!scene.studio.as_object().unwrap().is_empty()).then(|| scene.studio.to_string());
    let keys = if cache {
        scene
            .prototypes
            .iter()
            .map(|data| data.get().to_owned())
            .collect()
    } else {
        vec![]
    };
    let digs = scene.layout.water.0.iter().zip(water::lines(source));
    let shores = digs.map(|(w, line)| crate::world::check::route::Shore::new(line, w));
    let shores = shores.collect();
    let ways = scene.layout.ways.iter().filter(|w| w.path);
    let ways = ways.map(ground::Way::course).collect();
    scene.layout.roll()?;
    let fewer = std::mem::take(&mut scene.layout.fewer);
    let (place, lines) = scene
        .layout
        .expand(&scene.aliases, &scene.families, scene.seed)?;
    scene.job["place"] = Value::Array(place);
    #[derive(serde::Serialize)]
    #[serde(untagged)]
    enum Field<'a> {
        Header(&'a Value),
        Prototypes(Vec<&'a RawValue>),
    }
    let mut fields = scene
        .job
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.as_str(), Field::Header(v)))
        .collect::<BTreeMap<_, _>>();
    fields.insert(
        "prototypes",
        Field::Prototypes(scene.prototypes.iter().map(AsRef::as_ref).collect()),
    );
    let world = serde_json::to_string(&fields).map_err(|e| error(e.to_string()))?;
    if world.len() > crate::MAX_EXPANDED {
        return Err(Diagnostic::limit("expanded_bytes", crate::MAX_EXPANDED));
    }
    Ok(Compiled {
        animation: scene.animation.lower()?,
        plan: scene.plan,
        zones: scene.zones,
        name: scene.name,
        world,
        keys,
        studio,
        tags: scene.tags,
        locations: scene.locations,
        templates: scene.templates,
        check: crate::world::check::Facts {
            lines,
            ways,
            unit: scene.unit.metres(),
            spaces: source.spaces.clone(),
            frames: source.frames.clone(),
            // For work on the catalog. An author cannot change its shapes.
            all: std::env::var_os("THEO_CHECK_ALL").is_some(),
            route: false,
            shores,
            known: scene.known,
            marks: scene.marks,
            ruins,
        },
        fewer,
    })
}
