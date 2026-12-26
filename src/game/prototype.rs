//! The same reference masks and progressive schedule as `game`, with a
//! joined output per material and a hard limit on the complete library.
mod shells;
use super::{Args, Diagnostic, Format, Look, Result, collision, levels, quality};
use crate::{
    generate::Recipe,
    model::{self, Program},
};
use serde::Deserialize;
use serde_json::{Value, json};
use theo_geom::Bounds;
use theo_geom::MAX_TRIANGLES;
use theo_render::{AtlasOptions, GameMaterials, Library};

pub(crate) use shells::Course;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Bake {
    #[serde(default)]
    surface: bool,
    #[serde(default, deserialize_with = "crate::document::provided")]
    high: Option<Box<serde_json::value::RawValue>>,
    #[serde(default, deserialize_with = "crate::document::provided")]
    cage: Option<f64>,
    #[serde(default, deserialize_with = "crate::document::provided")]
    max_miss: Option<f64>,
}

/// Triangles of all models of a world. One model keeps the limit of a part.
pub(crate) const STORED: usize = 8_000_000;
pub(crate) const PAYLOAD: usize = 640 * 1024 * 1024;
pub(crate) const EXPANDED: u64 = 1_000_000_000;

#[derive(Default, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Prototype {
    pub id: String,
    #[serde(default, deserialize_with = "crate::document::value::optional_object")]
    pub recipe: Option<Recipe>,
    #[serde(default, deserialize_with = "crate::document::provided")]
    pub program: Option<String>,
    #[serde(default, deserialize_with = "crate::document::provided")]
    pub model: Option<Box<serde_json::value::RawValue>>,
    #[serde(default, deserialize_with = "crate::document::value::optional_object")]
    pub look: Option<Look>,
    #[serde(default, deserialize_with = "crate::document::value::bounded::<_,_,7>")]
    pub lod: Vec<usize>,
    #[serde(default, deserialize_with = "crate::document::value::bounded::<_,_,7>")]
    pub distances: Vec<f64>,
    #[serde(default)]
    pub colliders: usize,
    /// Collide as one slope that rises along +Y.
    #[serde(default)]
    pub ramp: bool,
    /// The slope winds around the origin and narrows towards it.
    #[serde(default)]
    pub wind: bool,
    /// Collide with the convex hull of each group of parts, not its box.
    #[serde(default)]
    pub hull: bool,
    /// Collision boxes with their own places, instead of `colliders`.
    #[serde(
        default,
        deserialize_with = "crate::document::value::bounded::<_,_,64>"
    )]
    pub boxes: Vec<Hull>,
    /// Levels with a geometry of their own, instead of `lod`.
    #[serde(default, deserialize_with = "crate::document::value::bounded::<_,_,3>")]
    pub far: Vec<Coarse>,
    #[serde(default, deserialize_with = "crate::document::provided")]
    pub texture_size: Option<u32>,
    #[serde(default, deserialize_with = "crate::document::provided")]
    pub atlas: Option<u32>,
    #[serde(default, deserialize_with = "crate::document::value::optional_object")]
    pub bake_normals: Option<Bake>,
    #[serde(
        default,
        deserialize_with = "crate::document::value::bounded::<_,_,256>"
    )]
    pub keep: Vec<String>,
    #[serde(
        default,
        deserialize_with = "crate::document::value::bounded::<_,_,256>"
    )]
    pub border: Vec<String>,
    /// Lights at every placed copy.
    #[serde(
        default,
        deserialize_with = "crate::document::value::bounded::<_, _, 8>"
    )]
    pub glow: Vec<crate::world::lamps::Glow>,
    /// Simple models with their materials that replace this one from a
    /// distance on. Only the generators of the ground make them.
    #[serde(skip)]
    pub simple: Vec<(f64, Box<serde_json::value::RawValue>, Look)>,
    /// Stones of a way instead of a model, by distance.
    #[serde(skip)]
    pub courses: Vec<Course>,
    /// Nothing is drawn beyond this distance.
    #[serde(skip)]
    pub until: Option<f32>,
    /// What moves, burns or carries somebody at every placed copy.
    #[serde(
        default,
        deserialize_with = "crate::document::value::bounded::<_, _, 17>"
    )]
    pub usable: Vec<crate::world::usable::Usage>,
}
/// A collision box that may rise along X.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Hull {
    lo: [f64; 3],
    hi: [f64; 3],
    #[serde(default)]
    slope: f64,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Coarse {
    distance: f64,
    model: Box<serde_json::value::RawValue>,
    look: Look,
}
#[derive(Clone)]
pub(crate) struct Level {
    pub mesh: usize,
    pub triangles: usize,
    pub distance: f32,
    pub report: Value,
}
#[derive(Clone)]
pub(crate) struct Model {
    pub levels: Vec<Level>,
    pub bounds: Bounds,
    pub parts: usize,
    pub boxes: Vec<collision::BoxGroup>,
    pub ramp: bool,
    pub wind: bool,
    pub hull: bool,
    pub terrain: Option<collision::HeightField>,
    /// Separate solids at full detail, before they are joined by material.
    pub source: std::sync::Arc<theo_io::Scene>,
    pub hints: crate::hints::Memory,
}
/// Full geometry of a prototype without its surfaces and levels. `used` are
/// the triangles measured before, a world stores no more than `STORED`.
pub(crate) fn solid(text: &str, used: usize) -> Result<theo_io::Scene> {
    let left = STORED.saturating_sub(used);
    if left == 0 {
        return Err(Diagnostic::limit("world_triangles", STORED));
    }
    let proto: Prototype = crate::generate::parse_job(text)?;
    let scene = if let Some(recipe) = &proto.recipe {
        recipe.generate()?.scene()?
    } else {
        let text = proto
            .program
            .as_deref()
            .or_else(|| proto.model.as_deref().map(|m| m.get()))
            .ok_or_else(|| super::invalid("prototypes", "choose a recipe, model or program"))?;
        // Parts that a cut removes later do not count towards the world.
        let built = crate::build_with_limit(text, Some(MAX_TRIANGLES), None)?.0;
        built.scene.ok_or(theo_io::ExportError::EmptyResult)?
    };
    if scene.size().triangles > left {
        return Err(Diagnostic::limit("world_triangles", STORED));
    }
    Ok(scene)
}
/// Name of a level by the numbers of its model and itself.
pub(crate) fn mesh_name(model: usize, level: usize) -> String {
    format!("P{model:03}L{level}")
}
#[derive(Default)]
pub(crate) struct Catalog {
    pub library: Library,
    pub triangles: usize,
    pub expanded: u64,
    pub bytes: usize,
}
type Batch = Vec<(usize, Program)>;

impl Catalog {
    fn independent(p: &Prototype) -> bool {
        p.recipe.is_none()
            && p.courses.is_empty()
            && p.lod.is_empty()
            && !p.bake_normals.as_ref().is_some_and(|b| b.high.is_some())
            && p.texture_size.is_none()
    }
    /// Inexpensive input sizes let us preflight independent single-level
    /// models together. Limit the *combined* temporary storage of a parallel
    /// batch. Large water and vegetation libraries can use several ordered
    /// batches. Generated recipes, simplification and booleans keep the
    /// incremental path and its exact first diagnostic.
    fn planned(&self, protos: &[Prototype], counts: &[usize]) -> Option<Vec<Batch>> {
        const TRIANGLES: usize = 400_000;
        const TEXELS: u64 = 4_194_304;
        if protos.len() < 2 {
            return None;
        }
        // The documents alone, all at the same time.
        let read = |_, p: &Prototype| {
            let read = || {
                if !Self::independent(p) {
                    return None;
                }
                let text = p
                    .program
                    .as_deref()
                    .or_else(|| p.model.as_deref().map(|m| m.get()))?;
                let program = match crate::language::detect(text).ok()? {
                    crate::language::Input::Document => crate::document::parse(text).ok()?,
                    crate::language::Input::Compact(code) => crate::compact::parse(code).ok()?,
                    _ => return None,
                };
                if program.combine.is_some() {
                    return None;
                }
                let n = model::preflight(&program.parts, MAX_TRIANGLES).ok()?;
                Some((program, n))
            };
            read().ok_or(())
        };
        let size = |p: &Prototype| p.model.as_deref().map_or(1, |m| m.get().len());
        let work = protos.iter().map(size).sum();
        let programs = theo_geom::try_parts(protos.iter(), work, |p| size(p), read).ok()?;
        let (mut tris, mut expanded) = (self.triangles, self.expanded);
        let mut batches = Vec::new();
        let mut jobs = Batch::new();
        let mut batch_tris = 0;
        let mut batch_texels = 0;
        let mut batch_atlas = 0;
        for ((p, &copies), (program, n)) in protos.iter().zip(counts).zip(programs) {
            tris += n;
            expanded += (n as u64) * (copies as u64);
            let mut texels = 0u64;
            if let Some(look) = &p.look {
                for t in look.materials.iter().filter_map(|m| m.texture.as_ref()) {
                    texels = texels.checked_add(u64::from(t.size).pow(2))?;
                }
            }
            if tris > STORED || n > TRIANGLES || texels > TEXELS || expanded > EXPANDED {
                return None;
            }
            // Atlas jobs hold sites, projected pixels and image data.
            // Limit aggregate transient charts to a single 2048² atlas.
            let pixels = u64::from(p.atlas.unwrap_or_default()).pow(2);
            if pixels > TEXELS {
                return None;
            }
            if batch_tris + n > TRIANGLES
                || batch_texels + texels > TEXELS
                || batch_atlas + pixels > TEXELS
            {
                batches.push(std::mem::take(&mut jobs));
                batch_tris = 0;
                batch_texels = 0;
                batch_atlas = 0;
            }
            batch_atlas += pixels;
            batch_tris += n;
            batch_texels += texels;
            jobs.push((n + (texels / 16 + pixels / 4) as usize, program));
        }
        batches.push(jobs);
        Some(batches)
    }

    pub fn build(protos: &[Prototype], counts: &[usize]) -> Result<(Self, Vec<Model>)> {
        let mut catalog = Self::default();
        let mut models = Vec::with_capacity(protos.len());
        catalog.extend(&mut models, protos, counts, protos.len())?;
        Ok((catalog, models))
    }

    /// Keep independent runs parallel even in mixed scenes. A terrain tile
    /// at the end used to serialize every preceding baked model. Re-evaluate
    /// the remaining budgets at each boundary, including retained models.
    pub(crate) fn extend(
        &mut self,
        models: &mut Vec<Model>,
        protos: &[Prototype],
        counts: &[usize],
        until: usize,
    ) -> Result<()> {
        while models.len() < until {
            let start = models.len();
            let tiles = protos[start..until]
                .iter()
                .take_while(|p| p.recipe.is_some() || !p.courses.is_empty())
                .count();
            if tiles > 1 {
                self.recipes(models, protos, counts, start + tiles)?;
                continue;
            }
            let parallel = Self::independent(&protos[start]);
            let len = protos[start..until]
                .iter()
                .take_while(|p| Self::independent(p) == parallel)
                .count();
            let end = start + len;
            let plan = if parallel {
                self.planned(&protos[start..end], &counts[start..end])
            } else {
                None
            };
            self.append_run(models, &protos[..end], &counts[..end], plan)?;
        }
        Ok(())
    }

    /// Recipes, for example all tiles of a terrain, in waves of some per
    /// worker, so that memory and the first error stay as in a single row.
    fn recipes(
        &mut self,
        models: &mut Vec<Model>,
        protos: &[Prototype],
        counts: &[usize],
        until: usize,
    ) -> Result<()> {
        while models.len() < until {
            let from = models.len();
            let to = until.min(from + 4 * theo_geom::worker_budget());
            let made = theo_geom::try_parts(
                from..to,
                usize::MAX,
                |_| 1,
                |_, i| {
                    let mut local = Self::default();
                    let model = local.add(&protos[i], i, counts[i], None);
                    Ok::<_, Diagnostic>((model, local))
                },
            )?;
            for ((model, chunk), i) in made.into_iter().zip(from..) {
                let over = |e: Diagnostic| e.detail("prototype", protos[i].id.clone());
                self.commit(models, model.map_err(over)?, chunk)
                    .map_err(over)?;
            }
        }
        Ok(())
    }
    fn commit(&mut self, models: &mut Vec<Model>, mut m: Model, chunk: Self) -> Result<()> {
        self.bytes += chunk.bytes;
        self.triangles += chunk.triangles;
        self.expanded += chunk.expanded;
        if self.expanded > EXPANDED {
            return Err(Diagnostic::limit("expanded_triangles", EXPANDED as usize));
        }
        if self.triangles > STORED {
            return Err(Diagnostic::limit("world_triangles", STORED));
        }
        if self.bytes > PAYLOAD {
            return Err(Diagnostic::limit("world_mesh_bytes", PAYLOAD));
        }
        let base = self.library.append(chunk.library);
        for l in &mut m.levels {
            l.mesh += base;
        }
        models.push(m);
        Ok(())
    }

    fn append_run(
        &mut self,
        models: &mut Vec<Model>,
        protos: &[Prototype],
        counts: &[usize],
        plan: Option<Vec<Batch>>,
    ) -> Result<()> {
        if let Some(batches) = plan {
            for jobs in batches {
                let offset = models.len();
                let cost: usize = jobs.iter().map(|p| p.0).sum();
                let workers = theo_geom::worker_budget();
                let chunks = theo_geom::try_parts(
                    jobs.into_iter(),
                    cost,
                    |x| x.0,
                    |index, (units, program)| {
                        let i = offset + index;
                        let p = &protos[i];
                        let mut local = Self::default();
                        // Resolve per-model errors in order with the accumulated
                        // payload limit, including across batch boundaries.
                        let model = local
                            .add(
                                p,
                                i,
                                counts[i],
                                Some((program, (units * workers / cost.max(1)).max(1))),
                            )
                            .map_err(|e| e.detail("prototype", p.id.clone()));
                        Ok::<_, Diagnostic>((model, local))
                    },
                )?;
                for (result, chunk) in chunks {
                    let id = &protos[models.len()].id;
                    self.commit(models, result?, chunk)
                        .map_err(|e| e.detail("prototype", id.clone()))?;
                }
            }
        } else {
            for (i, p) in protos.iter().enumerate().skip(models.len()) {
                models.push(
                    self.add(p, i, counts[i], None)
                        .map_err(|e| e.detail("prototype", p.id.clone()))?,
                );
            }
        }
        Ok(())
    }

    pub(crate) fn add(
        &mut self,
        proto: &Prototype,
        index: usize,
        copies: usize,
        prepared: Option<(Program, usize)>,
    ) -> Result<Model> {
        if !proto.courses.is_empty() {
            return self.courses(&proto.courses, index, copies);
        }
        let generated = proto.recipe.as_ref().map(Recipe::generate).transpose()?;
        let row_budget = prepared.as_ref().map(|(_, n)| *n);
        let own = match &proto.recipe {
            Some(recipe) if proto.lod.is_empty() => recipe.far()?,
            Some(recipe) if recipe.near().is_some() => {
                let why = "a plant has its own forms for the distance, leave lod out";
                return Err(super::invalid("lod", why));
            }
            _ => vec![],
        };
        let source = if let Some((program, _)) = prepared {
            model::evaluate(program, Some(MAX_TRIANGLES))?
                .scene
                .ok_or(theo_io::ExportError::EmptyResult)?
        } else if let Some(g) = &generated {
            g.scene()?
        } else {
            let text = proto
                .program
                .as_deref()
                .or_else(|| proto.model.as_deref().map(|m| m.get()))
                .unwrap();
            let cap = (STORED - self.triangles)
                .min(MAX_TRIANGLES)
                .min((EXPANDED - self.expanded) as usize / copies);
            if cap == 0 {
                return Err(Diagnostic::limit("world_triangles", STORED));
            }
            crate::build_with_limit(text, Some(cap), None)?
                .0
                .scene
                .ok_or(theo_io::ExportError::EmptyResult)?
        };
        let full = source.size().triangles;
        self.expanded += (full as u64) * (copies as u64);
        if self.expanded > EXPANDED {
            return Err(Diagnostic::limit("expanded_triangles", EXPANDED as usize));
        }
        if self.triangles + full > STORED {
            return Err(Diagnostic::limit("world_triangles", STORED));
        }
        let mut args = Args {
            lod: proto.lod.clone(),
            distances: proto.distances.clone(),
            colliders: proto.colliders,
            keep: proto.keep.clone(),
            border: proto.border.clone(),
            max_volume: 0.06,
            max_loss: 0.08,
            resolution: 192,
            max_color_error: 0.1,
            ..Default::default()
        };
        if let Some(g) = &generated {
            for id in &g.border {
                if !args.border.contains(id) {
                    args.border.push(id.clone());
                }
            }
        }
        let distances = args.validate(&source)?;
        let bounds = source.bounds();
        if bounds.min.abs().max(bounds.max.abs()).max_element() > 1_000_000. {
            return Err(super::invalid(
                "bounds",
                "local coordinates must fit within +/- 1000000 metres",
            ));
        }
        source.check_output(Format::Glb)?;
        let mut look = if let Some(look) = &proto.look {
            look.clone()
        } else if let Some(g) = &generated {
            Look::parse(&g.look)?
        } else {
            Look::default()
        };
        // Keep per-model image workers proportional to this job. Valid
        // explicit lower limits remain in force, invalid ones are diagnosed.
        if let Some(limit) = row_budget.filter(|_| proto.atlas.is_some()) {
            if look
                .threads
                .is_none_or(|n| (1..=theo_render::MAX_WORKERS).contains(&n))
            {
                look.threads = Some(look.threads.unwrap_or(limit).min(limit));
            }
        }
        let atlas = proto.atlas.map(|size| AtlasOptions { size, padding: 2 });
        let materials = GameMaterials::new(&source, &look, atlas, proto.texture_size)?;
        let materials = if let Some(b) = &proto.bake_normals {
            super::with_bake(
                materials,
                &source,
                b.high.as_deref().map(|v| v.get()),
                b.cage,
                b.max_miss,
            )?
        } else {
            materials
        };
        let reference = (!args.lod.is_empty())
            .then(|| quality::Reference::new(&source, args.resolution))
            .transpose()?;
        let mut schedule = reference
            .as_ref()
            .map(|r| levels::Schedule::new(&source, &args, r))
            .transpose()?;
        let mut list = vec![];
        let mut current = source.clone();
        let caps = std::iter::once(full).chain(args.lod.iter().copied());
        for (i, (cap, d)) in caps.zip(std::iter::once(0.).chain(distances)).enumerate() {
            if i > 0 {
                current = schedule.as_mut().unwrap().level(cap, &current)?;
            }
            let n = current.size().triangles;
            if self.triangles + n > STORED {
                return Err(Diagnostic::limit("world_triangles", STORED));
            }
            let loss = if i == 0 {
                0.
            } else {
                reference.as_ref().unwrap().compare(Some(&current))?.0
            };
            let drift = source
                .parts()
                .iter()
                .zip(current.parts())
                .map(|(a, b)| (b.solid.metrics().volume / a.solid.metrics().volume - 1.).abs())
                .fold(0., f64::max);
            let mesh = if proto.bake_normals.as_ref().is_some_and(|b| b.surface) {
                materials.join_surface(&current)?
            } else {
                materials.join(&current)?
            };
            self.bytes += mesh.payload();
            if self.bytes > PAYLOAD {
                return Err(Diagnostic::limit("world_mesh_bytes", PAYLOAD));
            }
            let mut report = mesh.report();
            let rmse = report["color_rmse"].as_f64().unwrap();
            if let Some(b) = &proto.bake_normals {
                let miss = report["normal_map"]["miss_rate"].as_f64().unwrap();
                let limit = b.max_miss.unwrap_or(super::MAX_MISS);
                if miss > limit {
                    let mut e = Diagnostic::new(
                        "quality",
                        json!({"level":i,"miss_rate":miss,"max_miss":limit,"written":false}),
                        "normal projection missed too many texels",
                    );
                    e.status = 4;
                    return Err(e);
                }
            }
            if n > cap
                || loss > args.max_loss
                || drift > args.max_volume
                || rmse > args.max_color_error
            {
                let mut e = Diagnostic::new(
                    "quality",
                    json!({"level":i,"cap":cap,"triangles":n,"worst_loss":loss,"max_volume_change":drift,"color_rmse":rmse,"written":false}),
                    "prototype missed an asset quality target",
                );
                e.status = 4;
                return Err(e);
            }
            let name = mesh_name(index, i);
            report["name"] = json!(name);
            report["cap"] = json!(cap);
            report["distance"] = json!(d as f32);
            report["worst_loss"] = json!(loss);
            report["max_volume_change"] = json!(drift);
            self.triangles += n;
            list.push(Level {
                mesh: self.library.insert(name, mesh),
                distance: d as f32,
                triangles: n,
                report,
            });
        }
        for (d, model, look) in &proto.simple {
            let scene = crate::build_with_limit(model.get(), Some(MAX_TRIANGLES), None)?.0;
            let scene = scene.scene.ok_or(theo_io::ExportError::EmptyResult)?;
            let n = scene.size().triangles;
            if self.triangles + n > STORED {
                return Err(Diagnostic::limit("world_triangles", STORED));
            }
            let mesh = GameMaterials::new(&scene, look, None, None)?.join(&scene)?;
            self.bytes += mesh.payload();
            if self.bytes > PAYLOAD {
                return Err(Diagnostic::limit("world_mesh_bytes", PAYLOAD));
            }
            let name = format!("P{index:03}L{}", list.len());
            let mut report = mesh.report();
            report["name"] = json!(name);
            report["cap"] = json!(n);
            report["distance"] = json!(*d as f32);
            self.triangles += n;
            list.push(Level {
                mesh: self.library.insert(name, mesh),
                distance: *d as f32,
                triangles: n,
                report,
            });
        }
        for (i, far) in own.iter().enumerate() {
            let i = i + 1;
            let n = far.scene.size().triangles;
            self.triangles += n;
            if self.triangles > STORED {
                return Err(Diagnostic::limit("world_triangles", STORED));
            }
            far.scene.check_output(Format::Glb)?;
            let materials = GameMaterials::new(&far.scene, &far.look, None, None)?;
            let mesh = materials.join(&far.scene)?;
            self.bytes += mesh.payload();
            if self.bytes > PAYLOAD {
                return Err(Diagnostic::limit("world_mesh_bytes", PAYLOAD));
            }
            let mut report = mesh.report();
            let name = format!("P{index:03}L{i}");
            report["name"] = json!(name);
            report["distance"] = json!(far.distance as f32);
            report["own_form"] = json!(true);
            list.push(Level {
                mesh: self.library.insert(name, mesh),
                distance: far.distance as f32,
                triangles: n,
                report,
            });
        }
        let terrain = generated
            .as_ref()
            .and_then(|g| g.terrain_cells)
            .filter(|_| args.colliders > 0)
            .map(|cells| {
                if let Some(field) = generated.as_ref().and_then(|g| g.field.clone()) {
                    return field;
                }
                collision::HeightField::from_terrain(&source, cells)
                    .on(generated.as_ref().and_then(|g| g.floor.as_ref()))
            });
        let far = list.last().map_or(0., |l| f64::from(l.distance));
        self.coarse(proto, index, far, &mut list)?;
        let trunk = generated.as_ref().and_then(|g| g.trunk);
        let mut boxes = match trunk.filter(|_| args.colliders > 0) {
            Some(trunk) => collision::trunk(trunk),
            None => collision::groups(
                &source,
                if terrain.is_some() { 0 } else { args.colliders },
                generated.as_ref().and_then(|g| g.opening()),
            )?,
        };
        for h in &proto.boxes {
            let [lo, hi] = [h.lo, h.hi].map(theo_geom::Vec3::from_array);
            if !(lo.cmplt(hi).all() && lo.abs().max(hi.abs()).max_element() <= 1e6)
                || h.slope.abs() > 10.
            {
                return Err(super::invalid("boxes", "expected lo below hi and a slope"));
            }
            boxes.push(collision::BoxGroup::slanted(lo, hi, h.slope));
        }
        Ok(Model {
            levels: list,
            bounds,
            parts: source.parts().len(),
            boxes,
            ramp: proto.ramp,
            wind: proto.wind,
            hull: proto.hull,
            terrain,
            source: std::sync::Arc::new(source),
            hints: crate::hints::Memory::default(),
        })
    }
    /// Levels that a model draws itself.
    fn coarse(
        &mut self,
        proto: &Prototype,
        index: usize,
        mut last: f64,
        list: &mut Vec<Level>,
    ) -> Result<()> {
        for far in &proto.far {
            if !(far.distance > last && far.distance <= 1e6) {
                return Err(super::invalid("far", "expected increasing distances"));
            }
            last = far.distance;
            let built = crate::build_with_limit(far.model.get(), Some(MAX_TRIANGLES), None)?.0;
            let scene = built.scene.ok_or(theo_io::ExportError::EmptyResult)?;
            let triangles = scene.size().triangles;
            let materials = GameMaterials::new(&scene, &far.look, None, None)?;
            let mesh = materials.join(&scene)?;
            self.triangles += triangles;
            self.bytes += mesh.payload();
            if self.triangles > STORED {
                return Err(Diagnostic::limit("world_triangles", STORED));
            }
            if self.bytes > PAYLOAD {
                return Err(Diagnostic::limit("world_mesh_bytes", PAYLOAD));
            }
            let name = format!("P{index:03}L{}", list.len());
            let mut report = mesh.report();
            report["name"] = json!(name);
            report["distance"] = json!(far.distance as f32);
            report["own_form"] = json!(true);
            list.push(Level {
                mesh: self.library.insert(name, mesh),
                distance: far.distance as f32,
                triangles,
                report,
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn large_library_keeps_each_window_inside_the_parallel_budget() {
        let template = r#"{"id":"stone","model":{"v":1,"parts":[{"id":"rock","shape":{"icosphere":{"radius":1,"level":6}}}]}}"#;
        let models: Vec<Prototype> = (0..98)
            .map(|_| serde_json::from_str(template).unwrap())
            .collect();
        let plan = Catalog::default().planned(&models[..9], &[1; 9]).unwrap();
        assert_eq!(plan.iter().map(Vec::len).collect::<Vec<_>>(), [4, 4, 1]);
        assert!(
            plan.iter()
                .all(|b| b.iter().map(|p| p.0).sum::<usize>() <= 400_000)
        );
        assert!(Catalog::default().planned(&models, &[1; 98]).is_none());
        assert!(
            Catalog::default()
                .planned(&models[..8], &[2001; 8])
                .is_none()
        );
    }

    #[test]
    fn ordered_batches_preserve_global_mesh_ids_payload_and_placement_counts() {
        let models: Vec<_> = (0..7)
            .map(|i| Prototype {
                id: format!("post{i}"),
                program: Some(format!("post:b{}", i + 1)),
                atlas: Some(64),
                bake_normals: Some(Bake {
                    surface: true,
                    high: None,
                    cage: None,
                    max_miss: None,
                }),
                ..Default::default()
            })
            .collect();
        let counts = [2, 4, 1, 1, 3, 7, 5];
        let mut one = Catalog::default()
            .planned(&models, &counts)
            .unwrap()
            .pop()
            .unwrap();
        let last = one.split_off(5);
        let middle = one.split_off(3);
        let (mut a, mut b) = (Catalog::default(), Catalog::default());
        let (mut compiled, mut serial) = (vec![], vec![]);
        a.append_run(
            &mut compiled,
            &models,
            &counts,
            Some(vec![one, middle, last]),
        )
        .unwrap();
        b.append_run(&mut serial, &models, &counts, None).unwrap();
        assert_eq!(
            (a.triangles, a.bytes, a.expanded),
            (b.triangles, b.bytes, b.expanded)
        );
        assert_eq!(a.expanded, counts.iter().sum::<usize>() as u64 * 12);
        for (i, (x, y)) in compiled.iter().zip(serial).enumerate() {
            assert_eq!(x.levels[0].mesh, i);
            assert_eq!(x.levels[0].report, y.levels[0].report);
        }
        let bytes = |catalog: Catalog| {
            let mut glb = vec![];
            catalog.library.write_prototypes(&mut glb).unwrap();
            glb
        };
        assert_eq!(bytes(a), bytes(b));
    }
}
