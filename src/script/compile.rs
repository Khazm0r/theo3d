use super::{
    build::{Body, point},
    error,
    words::*,
};
use crate::{Diagnostic, Result};
use serde_json::value::{RawValue, to_raw_value};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use theo_geom::Vec3;
mod distribution;
mod lighting;
use distribution::{Layout, Placement};

pub(super) struct Compiled {
    pub name: String,
    pub world: String,
    pub keys: Vec<String>,
    pub studio: Option<String>,
    pub locations: Locations,
    pub templates: Templates,
}
// Cache the lowering separately from tessellation. Moving an object or
// changing the camera does not require regenerating all procedural geometry.
#[derive(Clone, Default)]
pub(super) struct Templates(BTreeMap<String, Arc<Template>>);

struct Template {
    input: GroupInput,
    materials: BTreeMap<String, Value>,
    fragments: Vec<Fragment>,
}

struct Fragment {
    name: String,
    data: Arc<RawValue>,
    offsets: Vec<usize>,
}

#[derive(Clone, PartialEq)]
struct GroupInput {
    seed: u32,
    options: Value,
    lines: Vec<(usize, String)>,
}
#[derive(Default)]
pub(super) struct Locations {
    models: Vec<(String, usize, Vec<usize>)>,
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
                self.models.iter().position(|(id, _, _)| {
                    Some(id.as_str()) == proto.as_str().or(err.field("id").as_str())
                })
            });
        if let Some((id, line, parts)) = index.and_then(|i| self.models.get(i)) {
            let source = err
                .field("part")
                .as_u64()
                .and_then(|p| parts.get(p as usize))
                .unwrap_or(line);
            err.detail("model", id.clone()).detail("line", *source)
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
fn to_seed(v: &str) -> Result<u32> {
    v.parse()
        .map_err(|_| error("expected unsigned 32-bit seed"))
}

#[derive(Default)]
struct State {
    draft: bool,
    name: String,
    seed: u32,
    job: Value,
    studio: Value,
    prototypes: Vec<Arc<RawValue>>,
    previous: Templates,
    templates: Templates,
    cache: bool,
    aliases: BTreeMap<String, Vec<String>>,
    families: BTreeMap<String, Vec<String>>,
    locations: Locations,
    materials: BTreeMap<String, Value>,
    custom_materials: BTreeSet<String>,
    layout: Layout,
    current: Option<Group>,
    prototype_bytes: usize,
}
struct Group {
    variants: usize,
    id: String,
    line: usize,
    input: GroupInput,
}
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
    if let Some(spec) = w.pop("lod") {
        let mut caps = vec![];
        let mut distances = vec![];
        for pair in spec.split(',') {
            let (n, d) = pair
                .split_once('@')
                .ok_or_else(|| error("use lod=800@10,480@20"))?;
            caps.push(count(n, 1_000_000)?);
            distances.push(positive(num(d)?)?);
        }
        prop["lod"] = json!(caps);
        prop["distances"] = json!(distances);
    }
    Ok(prop)
}
fn recipe(kind: &str, w: &mut Words<'_>) -> Result<Value> {
    Ok(match kind {
        "pine" => {
            json!({"pine":{"height":w.size("height",6.)?,"tiers":w.n("tiers",6,9)?,"snow":w.flag("snow")?}})
        }
        "oak" => {
            json!({"oak":{"height":w.size("height",5.)?,"branches":w.n("branches",8,14)?,"autumn":w.flag("autumn")?}})
        }
        "grass" => {
            json!({"grass":{"height":w.size("height",0.45)?,"blades":w.n("blades",18,96)?,"flowers":w.flag("flowers")?}})
        }
        "rock" => json!({"rock":{"size":w.size("size",1.4)?,"moss":w.flag("moss")?}}),
        "house" | "wall" | "window" | "gate" | "corner" | "tower" | "roof" => {
            let span = w.size("span", 4.)?;
            json!({"building":{"module":kind,"span":span,"height":w.size("height",span*0.8)?,"thickness":w.size("thickness",span*0.1)?}})
        }
        _ => {
            return Err(error(
                "unknown asset kind (use pine, oak, grass, rock, house, wall, window, gate, corner, tower or roof)",
            ));
        }
    })
}
fn basic_material(w: &mut Words<'_>) -> Result<Value> {
    let color = w.next("RRGGBB")?;
    let mut v = json!({"color":color,"roughness":w.limited("rough",0.75,0.,1.)?,"metal":w.limited("metal",0.,0.,1.)?,
        "smooth":w.limited("smooth",40.,0.,180.)?});
    if let Some(pat) = w.pop("texture") {
        v["texture"] = json!({"pattern":pat,"other":w.next("second RRGGBB")?,"size":w.n("texels",64,2048)?,
            "scale":number_list::<2>(w.pop("scale").unwrap_or("2,2"))?,"seed":to_seed(w.pop("seed").unwrap_or("1"))?});
    }
    if let Some(pat) = w.pop("detail") {
        v["detail"] = json!({"pattern":pat,"scale":w.size("frequency",4.)?,"bump":w.opt("bump",0.04)?,"contrast":w.opt("contrast",0.25)?,
            "variation":w.opt("variation",0.2)?});
    }
    let wet = w.pop("wet");
    let wear = w.pop("wear");
    let moss = w.pop("moss");
    if wet.is_some() || wear.is_some() || moss.is_some() {
        if v.get("detail").is_none() {
            v["detail"] = json!({"pattern":"stone"});
        }
        if let Some(s) = wet {
            let [level, fade] = number_list::<2>(s)?;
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
    fn register(
        &mut self,
        id: &str,
        mut proto: Value,
        line: usize,
        parts: Vec<usize>,
    ) -> Result<()> {
        proto["id"] = json!(id);
        let data = to_raw_value(&proto).map_err(|e| error(e.to_string()))?;
        self.push(id, Arc::from(data), line, parts)
    }
    fn push(
        &mut self,
        id: &str,
        data: Arc<RawValue>,
        line: usize,
        parts: Vec<usize>,
    ) -> Result<()> {
        if self.prototypes.len() >= crate::world::MAX_PROTOTYPES {
            return Err(Diagnostic::limit(
                "prototypes",
                crate::world::MAX_PROTOTYPES,
            ));
        }
        if self.locations.models.iter().any(|(n, _, _)| n == id) {
            return Err(error(format!("duplicate model {id}")));
        }
        self.prototype_bytes += data.get().len();
        if self.prototype_bytes > crate::MAX_BYTES {
            return Err(Diagnostic::limit("expanded_bytes", crate::MAX_BYTES));
        }
        self.prototypes.push(data);
        self.locations.models.push((id.to_owned(), line, parts));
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
        } = group;
        if variants == 1 {
            return self.lower(id, line, input);
        }
        let names = variant_names(&id, variants);
        for (k, name) in names.iter().enumerate() {
            let mut varying = input.clone();
            varying.seed = variation(input.seed, k);
            self.lower(name.clone(), line, varying)?;
        }
        self.families.insert(id, names);
        Ok(())
    }
    fn lower(&mut self, id: String, line: usize, input: GroupInput) -> Result<()> {
        if let Some(template) = self.previous.0.remove(&id).filter(|t| {
            t.input == input
                && t.materials
                    .iter()
                    .all(|(m, value)| self.materials.get(m) == Some(value))
        }) {
            let mut names = vec![];
            for f in &template.fragments {
                self.push(
                    &f.name,
                    f.data.clone(),
                    line,
                    f.offsets.iter().map(|offset| offset + line).collect(),
                )?;
                names.push(f.name.clone());
            }
            self.aliases.insert(id.clone(), names);
            self.templates.0.insert(id, template);
            return Ok(());
        }
        let mut body = Body::new(input.seed);
        for (offset, s) in &input.lines {
            let (cmd, tail) = split(s);
            body.add(cmd, tail, line + offset, &self.materials)
                .map_err(|e| e.detail("line", line + offset))?;
        }
        let opt = &input.options;
        let mut dependencies = BTreeMap::new();
        let start = self.prototypes.len();
        if body.parts.is_empty() {
            return Err(error("model needs geometry"));
        }
        let mut fragments = vec![];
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
        if body.parts.len() > theo_io::MAX_PARTS
            && !opt.as_object().unwrap().is_empty()
            && !splittable
        {
            return Err(error(
                "split models with per-model options into groups of at most 256 parts",
            ));
        }
        let mut iter = body.parts.into_iter().peekable();
        while iter.peek().is_some() {
            let name = if fragments.is_empty() {
                id.clone()
            } else {
                format!("{id}__{}", fragments.len() + 1)
            };
            let mut parts = vec![];
            let mut lines = vec![];
            let mut used: BTreeMap<String, Vec<Value>> = BTreeMap::new();
            for part in iter.by_ref().take(theo_io::MAX_PARTS) {
                let mut item = part.value;
                item["id"] = json!(format!("{}-{}", part.mat, parts.len()));
                used.entry(part.mat).or_default().push(item["id"].clone());
                parts.push(item);
                lines.push(part.line);
            }
            let mut materials = vec![];
            for (m, selectors) in used {
                let mut value = self
                    .materials
                    .get(&m)
                    .cloned()
                    .ok_or_else(|| error(format!("unknown material {m}")))?;
                // Explicit part names prevent a selector for A also matching A-B.
                if self.cache {
                    dependencies.entry(m).or_insert_with(|| value.clone());
                }
                value["parts"] = Value::Array(selectors);
                materials.push(value);
            }
            let mut proto = opt.clone();
            proto["model"] = json!({"v":1});
            proto["model"]["parts"] = Value::Array(parts);
            proto["look"] = json!({});
            proto["look"]["materials"] = Value::Array(materials);
            self.register(&name, proto, line, lines)?;
            fragments.push(name);
        }
        if self.cache {
            let entries = self.prototypes[start..]
                .iter()
                .zip(&self.locations.models[start..])
                .map(|(data, (name, _, lines))| Fragment {
                    name: name.clone(),
                    data: data.clone(),
                    offsets: lines.iter().map(|n| n - line).collect(),
                })
                .collect();
            self.templates.0.insert(
                id.clone(),
                Arc::new(Template {
                    input,
                    materials: dependencies,
                    fragments: entries,
                }),
            );
        }
        self.aliases.insert(id, fragments);
        Ok(())
    }
    fn instruction(&mut self, s: &str, line: usize) -> Result<()> {
        let (cmd, tail) = split(s);
        if self.current.is_some() {
            if cmd == "end" && tail.is_empty() {
                return self.close();
            }
            let group = self.current.as_mut().unwrap();
            if group.input.lines.len() >= theo_io::MAX_PARTS * 64 {
                return Err(Diagnostic::limit("shape_lines", theo_io::MAX_PARTS * 64));
            }
            group.input.lines.push((line - group.line, s.to_owned()));
            return Ok(());
        }
        if self.name.is_empty() && cmd != "world" {
            return Err(error("the first instruction must be world NAME"));
        }
        match cmd {
            "material" => {
                let (name, raw) = split(tail);
                return self.material(name, object(raw)?);
            }
            "studio" => {
                let Value::Object(data) = object(tail)? else {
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
                let value = if cmd == "shaft" {
                    if self.studio.get("atmosphere").is_none() {
                        self.studio["atmosphere"] = json!({"density":0.008,"steps":8});
                        self.locations.studio.insert("atmosphere".into(), line);
                    }
                    lighting::shaft(tail)?
                } else {
                    object(tail)?
                };
                if self.studio.get("lights").is_none() {
                    self.studio["lights"] = json!([]);
                }
                let lights = self.studio["lights"]
                    .as_array_mut()
                    .ok_or_else(|| error("lights must be an array"))?;
                self.locations
                    .studio
                    .insert(format!("lights[{}]", lights.len()), line);
                self.locations.studio.insert("lights".into(), line);
                lights.push(value);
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
                self.register(name, prop, line, vec![])?;
                self.aliases.insert(name.into(), vec![name.into()]);
                return Ok(());
            }
            "ground" if tail.starts_with('{') => {
                if self.job.get("ground").is_some() {
                    return Err(error("duplicate ground"));
                }
                self.job["ground"] = object(tail)?;
                return Ok(());
            }
            _ => {}
        }
        let mut w = Words::parse(tail)?;
        match cmd {
            "world" => {
                if !self.name.is_empty() {
                    return Err(error("duplicate world"));
                }
                self.name = w.name()?.to_owned();
                self.seed = to_seed(w.pop("seed").unwrap_or("1"))?;
                self.job = json!({"v":1,"seed":self.seed,"chunk":w.size("chunk",32.)?,"far":w.size("far",1000.)?,"view":[0,-10,5]});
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
                let pair = |s: &str| -> Result<[i32; 2]> {
                    let (a, b) = s
                        .split_once(',')
                        .ok_or_else(|| error("use two tile indices x,y"))?;
                    let v = |p: &str| {
                        p.parse::<i32>()
                            .ok()
                            .filter(|i| (-2048..=2048).contains(i))
                            .ok_or_else(|| error("invalid grid index"))
                    };
                    Ok([v(a)?, v(b)?])
                };
                self.job["ground"] = json!({"first":pair(w.pop("first").unwrap_or("-1,-1"))?,"grid":pair(w.pop("grid").unwrap_or("2,2"))?,
                "size":w.size("size",24.)?,"cells":w.n("cells",24,128)?,"base":w.size("base",0.5)?,
                "plaza":w.opt("plaza",0.)?,"relief":w.opt("relief",1.)?,"collision":w.flag("collision")?});
            }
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
                    self.layout.put(Placement::new(id, xyz(at)?, &mut w)?)?;
                }
                if cmd == "model" {
                    self.current = Some(Group {
                        variants,
                        id: id.to_owned(),
                        line,
                        input: GroupInput {
                            options: opt,
                            seed: sd,
                            lines: Vec::new(),
                        },
                    });
                } else {
                    let kind = w.next("asset kind")?;
                    let make = recipe(kind, &mut w)?;
                    let names = variant_names(id, variants);
                    for (k, name) in names.iter().enumerate() {
                        opt["recipe"] = json!({"v":1,"seed":variation(sd,k),"make":make});
                        self.register(name, opt.clone(), line, vec![])?;
                        self.aliases.insert(name.clone(), vec![name.clone()]);
                    }
                    if variants > 1 {
                        self.families.insert(id.into(), names);
                    }
                }
            }
            "put" | "row" | "trail" | "scatter" | "move" | "clear" => {
                if cmd != "clear" {
                    let id = w.clone().name()?;
                    if !self.aliases.contains_key(id) {
                        return Err(error(format!("define model {id} before using it")));
                    }
                }
                self.layout.command(cmd, &mut w, self.seed)?;
            }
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
        ..State::default()
    };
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
        scene.materials.insert(name.into(),json!({"name":name,"color":color,"roughness":if metal {0.4}else{0.78},"metal":if metal {0.68}else{0.0},"smooth":45}));
    }
    for (index, s) in source
        .text
        .trim_start_matches('\u{feff}')
        .lines()
        .enumerate()
    {
        let s = s.split('#').next().unwrap_or("").trim();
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
    if scene.name.is_empty() {
        return Err(error("expected world NAME").detail("line", 1));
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
    scene.job["place"] = Value::Array(scene.layout.expand(
        &scene.aliases,
        &scene.families,
        scene.seed,
    )?);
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
    if world.len() > crate::MAX_BYTES {
        return Err(Diagnostic::limit("expanded_bytes", crate::MAX_BYTES));
    }
    Ok(Compiled {
        name: scene.name,
        world,
        keys,
        studio,
        locations: scene.locations,
        templates: scene.templates,
    })
}
