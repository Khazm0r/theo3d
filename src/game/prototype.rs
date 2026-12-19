//! The same reference masks and progressive schedule as `game`, with a
//! joined output per material and a hard limit on the complete library.
use super::{Args, Diagnostic, Format, Look, Result, collision, levels, quality};
use crate::{
    generate::Recipe,
    model::{self, Program},
};
use serde::Deserialize;
use serde_json::{Value, json};
use theo_geom::Bounds;
use theo_render::{AtlasOptions, GameMaterials, Library};

pub(crate) const STORED: usize = 1_000_000;
pub(crate) const PAYLOAD: usize = 160 * 1024 * 1024;
pub(crate) const EXPANDED: u64 = 100_000_000;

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
    #[serde(default, deserialize_with = "crate::document::provided")]
    pub texture_size: Option<u32>,
    #[serde(default, deserialize_with = "crate::document::provided")]
    pub atlas: Option<u32>,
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
}
pub(crate) struct Level {
    pub mesh: usize,
    pub triangles: usize,
    pub distance: f32,
    pub report: Value,
}
pub(crate) struct Model {
    pub levels: Vec<Level>,
    pub bounds: Bounds,
    pub parts: usize,
    pub boxes: Vec<collision::BoxGroup>,
    pub terrain: Option<collision::HeightField>,
}
#[derive(Default)]
pub(crate) struct Catalog {
    pub library: Library,
    pub triangles: usize,
    pub expanded: u64,
    pub bytes: usize,
}
impl Catalog {
    /// Inexpensive input sizes let us preflight independent single-level
    /// models together. Limit the *combined* temporary storage of a parallel
    /// batch. Generated recipes, simplification, booleans and larger inputs
    /// keep the incremental path and its exact first diagnostic.
    fn planned(protos: &[Prototype], counts: &[usize]) -> Option<Vec<(usize, Program)>> {
        if protos.len() < 2 {
            return None;
        }
        let (mut tris, mut expanded, mut texels) = (0usize, 0u64, 0u64);
        let mut jobs = Vec::with_capacity(protos.len());
        for (p, &copies) in protos.iter().zip(counts) {
            if p.recipe.is_some()
                || !p.lod.is_empty()
                || p.atlas.is_some()
                || p.texture_size.is_some()
            {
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
            let n = model::preflight(&program.parts, STORED).ok()?;
            tris += n;
            expanded += (n as u64) * (copies as u64);
            let before = texels;
            if let Some(look) = &p.look {
                for t in look.materials.iter().filter_map(|m| m.texture.as_ref()) {
                    texels = texels.checked_add(u64::from(t.size).pow(2))?;
                }
            }
            if tris > 400_000 || texels > 4_194_304 || expanded > EXPANDED {
                return None;
            }
            jobs.push((n + ((texels - before) / 16) as usize, program));
        }
        Some(jobs)
    }

    pub fn build(protos: &[Prototype], counts: &[usize]) -> Result<(Self, Vec<Model>)> {
        let mut catalog = Self::default();
        let mut models = Vec::with_capacity(protos.len());
        if let Some(jobs) = Self::planned(protos, counts) {
            let cost = jobs.iter().map(|p| p.0).sum();
            let chunks = theo_geom::try_parts(
                jobs.into_iter(),
                cost,
                |x| x.0,
                |i, (_, program)| {
                    let p = &protos[i];
                    let mut local = Self::default();
                    let model = local
                        .add(p, i, counts[i], Some(program))
                        .map_err(|e| e.detail("prototype", p.id.clone()))?;
                    Ok::<_, Diagnostic>((model, local))
                },
            )?;
            for (i, (mut m, chunk)) in chunks.into_iter().enumerate() {
                catalog.bytes += chunk.bytes;
                if catalog.bytes > PAYLOAD {
                    return Err(Diagnostic::limit("world_mesh_bytes", PAYLOAD)
                        .detail("prototype", protos[i].id.clone()));
                }
                catalog.triangles += chunk.triangles;
                catalog.expanded += chunk.expanded;
                debug_assert!(catalog.triangles <= STORED && catalog.expanded <= EXPANDED);
                let base = catalog.library.append(chunk.library);
                for l in &mut m.levels {
                    l.mesh += base;
                }
                models.push(m);
            }
        } else {
            for (i, p) in protos.iter().enumerate() {
                models.push(
                    catalog
                        .add(p, i, counts[i], None)
                        .map_err(|e| e.detail("prototype", p.id.clone()))?,
                );
            }
        }
        Ok((catalog, models))
    }

    fn add(
        &mut self,
        proto: &Prototype,
        index: usize,
        copies: usize,
        prepared: Option<Program>,
    ) -> Result<Model> {
        let generated = proto.recipe.as_ref().map(Recipe::generate).transpose()?;
        let source = if let Some(program) = prepared {
            model::evaluate(program, Some(STORED))?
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
            let cap = (STORED - self.triangles).min((EXPANDED - self.expanded) as usize / copies);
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
        let look = if let Some(look) = &proto.look {
            look.clone()
        } else if let Some(g) = &generated {
            Look::parse(&g.look)?
        } else {
            Look::default()
        };
        let atlas = proto.atlas.map(|size| AtlasOptions { size, padding: 2 });
        let materials = GameMaterials::new(&source, &look, atlas, proto.texture_size)?;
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
            let mesh = materials.join(&current)?;
            self.bytes += mesh.payload();
            if self.bytes > PAYLOAD {
                return Err(Diagnostic::limit("world_mesh_bytes", PAYLOAD));
            }
            let mut report = mesh.report();
            let rmse = report["color_rmse"].as_f64().unwrap();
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
            let name = format!("P{index:03}L{i}");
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
        let terrain = generated
            .as_ref()
            .and_then(|g| g.terrain_cells)
            .filter(|_| args.colliders > 0)
            .map(|cells| collision::HeightField::from_terrain(&source, cells));
        let boxes = collision::groups(
            &source,
            if terrain.is_some() { 0 } else { args.colliders },
            generated.as_ref().and_then(|g| g.opening()),
        )?;
        Ok(Model {
            levels: list,
            bounds,
            parts: source.parts().len(),
            boxes,
            terrain,
        })
    }
}
