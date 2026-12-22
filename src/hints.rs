//! Find small modelling slips: parts that hang in the air, neighbours that
//! narrowly miss, ivy beside its wall and roots that cut through a stone.
//! These are hints for the author. They never fail a build or move a part.
use crate::script::build::Origin;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use theo_geom::{Bounds, Gap, Shape, Strand, Vec3};
use theo_io::Scene;

/// A gap that takes up less than a pixel of a picture 1000 pixels wide is
/// not worth a message. It also absorbs rounding and coarse round shapes.
const PIXELS: f64 = 1000.;
/// Shafts and gears of a single object need some clearance.
const CLEARANCE: f64 = 250.;
/// Entries per answer.
const SHOWN: usize = 12;

fn extent(b: Bounds) -> f64 {
    (b.max - b.min).max_element()
}
pub(crate) fn touch(whole: Bounds) -> f64 {
    extent(whole) / PIXELS
}

/// A connected group of parts without support.
pub(crate) struct Loose {
    pub parts: Vec<usize>,
    pub gap: Gap,
    /// Stands on the ground, but stops just short of its neighbour.
    pub grounded: bool,
}

/// Everything that only depends on the model itself, not on its placement.
pub(crate) struct Local {
    /// None if the parts overlap too much for the bounded search.
    pub loose: Option<Vec<Loose>>,
    /// Part index of every stem and what it meets.
    pub stems: Vec<(usize, Strand)>,
}

/// The last answer for a model. An interactive edit usually changes one of
/// many models, or only its position.
#[derive(Clone, Default)]
pub(crate) struct Memory(Arc<Mutex<Option<Known>>>);
struct Known {
    sources: Vec<Arc<Scene>>,
    origins: Vec<Origin>,
    local: Arc<Local>,
}
impl Memory {
    /// `origins` must not depend on the position of the model in its script.
    pub fn get(
        &self,
        sources: Vec<Arc<Scene>>,
        origins: Vec<Origin>,
        make: impl FnOnce() -> Local,
    ) -> Arc<Local> {
        let mut last = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(k) = last.as_ref().filter(|k| {
            k.origins == origins
                && k.sources.len() == sources.len()
                && k.sources
                    .iter()
                    .zip(&sources)
                    .all(|(a, b)| Arc::ptr_eq(a, b))
        }) {
            return k.local.clone();
        }
        let local = Arc::new(make());
        *last = Some(Known {
            sources,
            origins,
            local: local.clone(),
        });
        local
    }
}

/// Groups that are close enough to something else to look like a mistake.
/// Distant pieces are left alone, they usually float on purpose. `same`
/// tells if two parts repeat the same command, like planks with joints.
pub(crate) fn loose(
    shapes: &[Shape<'_>],
    whole: Bounds,
    touch: f64,
    same: impl Fn(usize, usize) -> bool,
) -> Option<Vec<Loose>> {
    if shapes.len() < 2 {
        return Some(vec![]);
    }
    let size = extent(whole);
    let list = theo_geom::clusters(shapes, touch, |b| (0.25 * extent(b)).max(0.03 * size))?;
    // Some models sink their posts below their ground plane.
    let ground = whole.min.z.max(0.) + size / 200.;
    let owner = |part: usize| {
        list.iter()
            .position(|c| c.parts.binary_search(&part).is_ok())
            .expect("every part has a cluster")
    };
    let mut found = vec![];
    for (i, c) in list.iter().enumerate() {
        let Some(gap) = c.gap.filter(|g| !same(g.part, g.other)) else {
            continue;
        };
        let grounded = c.bounds.min.z <= ground;
        let other = &list[owner(gap.other)];
        let mutual = other.gap.is_some_and(|g| c.parts.contains(&g.other));
        if grounded {
            // Neighbours on the ground may well stand apart. Only a slit
            // that is tiny for the smaller one is suspicious.
            let small = extent(c.bounds).min(extent(other.bounds));
            if gap.distance() * 32. > small || mutual && other.bounds.min.z > ground {
                continue;
            }
        }
        // Both sides of one gap describe the same problem.
        let level = grounded == (other.bounds.min.z <= ground);
        if mutual && level && owner(gap.other) < i {
            continue;
        }
        found.push(Loose {
            parts: c.parts.clone(),
            gap,
            grounded,
        });
    }
    Some(found)
}

/// Coordinates in the author's length unit, to a tenth of a millimetre.
pub(crate) fn vector(p: Vec3, unit: f64) -> [f64; 3] {
    let digits = 10_000. * unit;
    p.to_array()
        .map(|x| (x / unit * digits).round() / digits + 0.)
}

/// Parts of a single object. A boolean result has no separate parts.
pub(crate) fn object(scene: &Scene) -> Report {
    let parts = scene.parts();
    let shapes: Vec<_> = parts
        .iter()
        .enumerate()
        .map(|(unit, p)| Shape {
            mesh: p.solid.mesh(),
            bounds: p.solid.metrics().bounds,
            unit,
        })
        .collect();
    // There is no larger scene to look at, so a crowded object stays silent.
    let whole = scene.bounds();
    let touch = extent(whole) / CLEARANCE;
    let list = loose(&shapes, whole, touch, |_, _| false).unwrap_or_default();
    Report {
        entries: list
            .iter()
            .map(|l| {
                json!({"part":parts[l.gap.part].id,"near":parts[l.gap.other].id,
                    "why":"gap","gap":l.gap.offset.to_array().map(|x| (x * 1e6).round() / 1e6 + 0.)})
            })
            .collect(),
        skipped: vec![],
    }
}

/// Short list for a receipt.
#[derive(Default)]
pub(crate) struct Report {
    pub entries: Vec<Value>,
    /// Models with too much overlapping detail for the bounded search.
    pub skipped: Vec<String>,
}
impl Report {
    pub fn add(&self, receipt: &mut Value) {
        if !self.entries.is_empty() {
            receipt["hints"] = json!(self.entries[..self.entries.len().min(SHOWN)]);
        }
        if self.entries.len() > SHOWN {
            receipt["hints_total"] = json!(self.entries.len());
        }
        if !self.skipped.is_empty() {
            receipt["hints_unchecked"] = json!(self.skipped);
        }
    }
}
