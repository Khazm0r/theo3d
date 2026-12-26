//! Retain only the last successful script revision. Compare canonical source
//! bytes, including material and bake options. A name alone is not a cache key.
use super::{Catalog, Diagnostic, Job, Model, Result};
use super::{check::Known, far::Kept};
use crate::game::prototype::{EXPANDED, PAYLOAD, STORED, mesh_name};
use crate::keep::Keep;
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};

pub(crate) struct Built {
    keys: Vec<String>,
    pub(super) models: Vec<Model>,
    pub(super) catalog: Catalog,
    pub(super) reused: usize,
    /// Tiles of the ground and what lies on them, by all that they show.
    lands: HashMap<u128, usize>,
    /// Marks of all things on the ground.
    pub(super) stamps: std::sync::OnceLock<super::ground::Stamps>,
    /// Far models of its houses.
    pub(super) far: std::sync::OnceLock<Kept>,
    /// Answers of its check.
    pub(super) known: std::sync::OnceLock<Known>,
}

/// What another start of the program has left of this scene.
#[derive(Default)]
pub(crate) struct Past {
    pub(super) known: Option<Known>,
    pub(super) far: Option<Kept>,
}
impl Past {
    pub fn things(&self) -> usize {
        self.known.as_ref().map_or(0, Known::len)
    }
}
impl Keep for Past {
    fn write(&self, out: &mut Vec<u8>) {
        self.known.write(out);
        self.far.write(out);
    }
    fn read(from: &mut &[u8]) -> Option<Self> {
        Some(Self {
            known: Keep::read(from)?,
            far: Keep::read(from)?,
        })
    }
}

impl Built {
    /// The same of this revision. A check draws no far models and leaves those
    /// from before.
    pub fn past(self, before: Past) -> Past {
        Past {
            known: self.known.into_inner().or(before.known),
            far: self.far.into_inner().or(before.far),
        }
    }
    /// What these models are made of, if the scene stays open for edits.
    pub(super) fn recipes(&self, models: &BTreeSet<usize>) -> Option<Vec<(usize, u128)>> {
        let recipe = |i: &usize| {
            let mut print = theo_geom::Print::default();
            print.text(self.keys.get(*i)?);
            Some((*i, print.finish()))
        };
        models.iter().map(recipe).collect()
    }
    /// A model of this revision for the next one, where it has the number `to`.
    fn share(&self, catalog: &mut Catalog, i: usize, to: usize, count: usize) -> Result<Model> {
        let mut m = self.models[i].clone();
        catalog.expanded += m.levels[0].triangles as u64 * count as u64;
        if catalog.expanded > EXPANDED {
            return Err(Diagnostic::limit("expanded_triangles", EXPANDED as usize));
        }
        for (k, level) in m.levels.iter_mut().enumerate() {
            let (key, used) = catalog
                .library
                .share_level(&self.catalog.library, level.mesh, Some(mesh_name(to, k)))
                .ok_or_else(|| {
                    Diagnostic::new("cache", Value::Null, "missing level in prior revision")
                })?;
            level.mesh = key;
            if i != to && !level.report["name"].is_null() {
                level.report["name"] = mesh_name(to, k).into();
            }
            catalog.bytes += used;
            catalog.triangles += level.triangles;
            if catalog.bytes > PAYLOAD {
                return Err(Diagnostic::limit("world_mesh_bytes", PAYLOAD));
            }
            if catalog.triangles > STORED {
                return Err(Diagnostic::limit("world_triangles", STORED));
            }
        }
        Ok(m)
    }
    /// Append the ground and what lies on it. `prints` hold all that these
    /// models show, equal ones of the last revision stay. Without one a model
    /// is made anew.
    pub(super) fn extend(
        &mut self,
        job: &Job,
        counts: &[usize],
        prints: &[Option<u128>],
        prev: Option<&Self>,
    ) -> Result<()> {
        let first = self.models.len();
        let end = job.prototypes.len();
        let old = |i: usize| Some((prev?, *prev?.lands.get(prints.get(i - first)?.as_ref()?)?));
        while self.models.len() < end {
            let i = self.models.len();
            if let Some((prev, k)) = old(i) {
                let model = prev.share(&mut self.catalog, k, i, counts[i])?;
                self.models.push(model);
            } else {
                let next = (i + 1..end).find(|j| old(*j).is_some()).unwrap_or(end);
                (self.catalog).extend(&mut self.models, &job.prototypes, counts, next)?;
            }
        }
        let known = prints.iter().zip(first..);
        self.lands = known.filter_map(|(p, i)| Some(((*p)?, i))).collect();
        Ok(())
    }
    pub(super) fn build(
        job: &Job,
        counts: &[usize],
        keys: Vec<String>,
        prev: Option<&Self>,
    ) -> Result<Self> {
        let reuse =
            |i: usize| prev.filter(|p| keys.get(i).is_some_and(|k| p.keys.get(i) == Some(k)));
        if !(0..keys.len()).any(|i| reuse(i).is_some()) {
            let (catalog, models) = Catalog::build(&job.prototypes, counts)?;
            return Ok(Self {
                keys,
                catalog,
                models,
                reused: 0,
                lands: HashMap::new(),
                stamps: Default::default(),
                far: Default::default(),
                known: Default::default(),
            });
        }
        let mut catalog = Catalog::default();
        let mut models = Vec::with_capacity(counts.len());
        let mut reused = 0;
        while models.len() < job.prototypes.len() {
            let i = models.len();
            let count = counts[i];
            if let Some(old) = reuse(i) {
                models.push(old.share(&mut catalog, i, i, count)?);
                reused += 1;
            } else {
                let end = (i + 1..job.prototypes.len())
                    .find(|&j| reuse(j).is_some())
                    .unwrap_or(job.prototypes.len());
                catalog.extend(&mut models, &job.prototypes, counts, end)?;
            }
        }
        Ok(Self {
            keys,
            catalog,
            models,
            reused,
            lands: HashMap::new(),
            stamps: Default::default(),
            far: Default::default(),
            known: Default::default(),
        })
    }
}
