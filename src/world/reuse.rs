//! Retain only the last successful script revision. Compare canonical source
//! bytes, including material and bake options. A name alone is not a cache key.
use super::{Catalog, Diagnostic, Job, Model, Result};
use crate::game::prototype::{EXPANDED, PAYLOAD, STORED};
use serde_json::Value;
use std::collections::BTreeSet;

pub(crate) struct Built {
    keys: Vec<String>,
    pub(super) models: Vec<Model>,
    pub(super) catalog: Catalog,
    pub(super) reused: usize,
    /// Far models of its houses.
    pub(super) far: std::sync::OnceLock<super::far::Kept>,
}

impl Built {
    /// What these models are made of, if the scene stays open for edits.
    pub(super) fn recipes(&self, models: &BTreeSet<usize>) -> Option<Vec<(usize, String)>> {
        let recipe = |i: &usize| Some((*i, self.keys.get(*i)?.clone()));
        models.iter().map(recipe).collect()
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
                far: Default::default(),
            });
        }
        let mut catalog = Catalog::default();
        let mut models = Vec::with_capacity(counts.len());
        let mut reused = 0;
        while models.len() < job.prototypes.len() {
            let i = models.len();
            let count = counts[i];
            if let Some(old) = reuse(i) {
                let mut m = old.models[i].clone();
                catalog.expanded += m.levels[0].triangles as u64 * count as u64;
                if catalog.expanded > EXPANDED {
                    return Err(Diagnostic::limit("expanded_triangles", EXPANDED as usize));
                }
                for level in &mut m.levels {
                    let (key, used) = catalog
                        .library
                        .share_level(&old.catalog.library, level.mesh)
                        .ok_or_else(|| {
                            Diagnostic::new("cache", Value::Null, "missing level in prior revision")
                        })?;
                    level.mesh = key;
                    catalog.bytes += used;
                    catalog.triangles += level.triangles;
                    if catalog.bytes > PAYLOAD {
                        return Err(Diagnostic::limit("world_mesh_bytes", PAYLOAD));
                    }
                    if catalog.triangles > STORED {
                        return Err(Diagnostic::limit("world_triangles", STORED));
                    }
                }
                models.push(m);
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
            far: Default::default(),
        })
    }
}
