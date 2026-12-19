//! Merge independent progressive schedules in increasing weighted error.
//! An unsuccessful trial reduces the available prefix for that part. Spend
//! the remaining budget elsewhere instead of publishing an invalid mesh.
use super::{Args, quality::Reference};
use crate::{Diagnostic, Result};
use serde_json::{Value, json};
use theo_geom::{Reduction, Solid, try_parts};
use theo_io::{Format, Scene, check_part_f32};

struct PartPlan<'a> {
    edits: Reduction<'a>,
    used: usize,
    limit: usize,
    reason: Option<String>,
}

struct Trial {
    chosen: usize,
    solid: Solid,
    rejected: Option<String>,
}

fn drift(original: &Solid, solid: &Solid) -> f64 {
    (solid.metrics().volume / original.metrics().volume - 1.).abs()
}

impl PartPlan<'_> {
    fn candidate(&self, n: usize, max_volume: f64) -> std::result::Result<Solid, String> {
        let (solid, _) = self.edits.fitted(n).map_err(|e| e.to_string())?;
        if n > 0 {
            if drift(self.edits.original(), &solid) > max_volume {
                return Err("part_volume".into());
            }
            check_part_f32(&solid)?;
        }
        Ok(solid)
    }
    fn trial(&self, requested: usize, max_volume: f64, previous: &Solid) -> Trial {
        // Validity is not necessarily monotonic. Only keep an actually checked
        // prefix. The search is conservative and does not claim optimality.
        let mut high = requested;
        let mut low = self.used;
        let mut solid = None;
        let mut rejected = None;
        for _ in 0..21 {
            let n = if rejected.is_none() {
                high
            } else {
                (low + high) / 2
            };
            if n == low {
                break;
            }
            match self.candidate(n, max_volume) {
                Ok(s) => {
                    low = n;
                    solid = Some(s);
                    if rejected.is_none() {
                        break;
                    }
                }
                Err(reason) => {
                    high = n;
                    if rejected.is_none() {
                        rejected = Some(reason);
                    }
                }
            }
        }
        Trial {
            chosen: low,
            solid: solid.unwrap_or_else(|| previous.clone()),
            rejected,
        }
    }
}

pub(super) struct Schedule<'a> {
    plans: Vec<PartPlan<'a>>,
    // The tiebreaker is first step number, then the part id in input order.
    order: Vec<(u64, usize, usize, usize)>,
    max_volume: f64,
    source: &'a Scene,
}

fn signed_volume(scene: &Scene) -> f64 {
    scene
        .parts()
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let v = p.solid.metrics().volume;
            if scene.role(i).is_some_and(|r| r.cavity) {
                -v
            } else {
                v
            }
        })
        .sum()
}

impl<'a> Schedule<'a> {
    pub fn new(source: &'a Scene, args: &Args, reference: &Reference) -> Result<Self> {
        let tris = source.size().triangles;
        let count = (tris - args.lod.last().copied().unwrap_or(tris)).div_ceil(2);
        let plans = try_parts(
            source.parts().iter(),
            tris,
            |p| p.solid.metrics().size.triangles,
            |_, p| {
                let edits = p.solid.reduction(
                    if args.keep.contains(&p.id) { 0 } else { count },
                    args.border.contains(&p.id),
                );
                let limit = edits.costs().len();
                Ok::<_, Diagnostic>(PartPlan {
                    edits,
                    limit,
                    used: 0,
                    reason: None,
                })
            },
        )?;
        let mut order = Vec::new();
        let scale = (source.bounds().max - source.bounds().min).length_squared();
        for (i, p) in plans.iter().enumerate() {
            let w = reference.weight(i);
            let stride = p.edits.column_width();
            let costs = p.edits.costs().collect::<Vec<_>>();
            for (batch, chunk) in costs.chunks(stride).enumerate() {
                let cost = (chunk.last().unwrap() * w / scale * 1e16).round() as u64;
                for offset in 0..chunk.len() {
                    order.push((cost, batch * stride, i, batch * stride + offset));
                }
            }
        }
        order.sort_unstable();
        Ok(Self {
            plans,
            order,
            source,
            max_volume: args.max_volume,
        })
    }

    pub fn level(&mut self, cap: usize, previous: &Scene) -> Result<Scene> {
        let source = self.source;
        let mut cuts: Vec<usize> = self.plans.iter().map(|p| p.used).collect();
        let mut current = previous.clone();
        let mut remaining = current.size().triangles.saturating_sub(cap).div_ceil(2);
        for _ in 0..12 {
            if remaining == 0 {
                break;
            }
            let mut scheduled = 0;
            for &(_, _, i, step) in &self.order {
                if step == cuts[i] && step < self.plans[i].limit {
                    cuts[i] += 1;
                    scheduled += 1;
                    if scheduled == remaining {
                        break;
                    }
                }
            }
            if scheduled == 0 {
                break;
            }
            let trials = try_parts(
                self.plans.iter(),
                source.size().triangles,
                |p| p.edits.original().metrics().size.triangles,
                |i, p| {
                    Ok::<_, Diagnostic>(if cuts[i] == p.used {
                        Trial {
                            chosen: p.used,
                            solid: current.parts()[i].solid.clone(),
                            rejected: None,
                        }
                    } else {
                        p.trial(cuts[i], self.max_volume, &current.parts()[i].solid)
                    })
                },
            )?;
            let mut solids = Vec::with_capacity(trials.len());
            for (i, trial) in trials.into_iter().enumerate() {
                cuts[i] = trial.chosen;
                if let Some(reason) = trial.rejected {
                    self.plans[i].limit = trial.chosen;
                    self.plans[i].reason = Some(reason);
                }
                solids.push(trial.solid);
            }
            let checked = source.detail(solids).and_then(|next| {
                if source.role(0).is_some() && source.parts().len() > 1 {
                    next.check_output(Format::Glb)?;
                    if (signed_volume(&next) / signed_volume(source) - 1.).abs() > self.max_volume {
                        return Err(theo_io::ExportError::Precision {
                            part: 0,
                            reason: "signed volume".into(),
                        });
                    }
                }
                Ok(next)
            });
            match checked {
                Ok(scene) => {
                    current = scene;
                    for (i, &n) in cuts.iter().enumerate() {
                        self.plans[i].used = n;
                    }
                    remaining = current.size().triangles.saturating_sub(cap).div_ceil(2);
                }
                Err(e) => {
                    // A change can violate a relationship even if each part
                    // is valid alone. Keep the last complete, valid level.
                    for (p, n) in self.plans.iter_mut().zip(&cuts) {
                        if p.used != *n {
                            p.reason = Some(e.to_string());
                            p.limit = p.used;
                        }
                    }
                    break;
                }
            }
        }
        Ok(current)
    }
    pub fn blocked(&self) -> Vec<Value> {
        self.plans.iter().enumerate().filter_map(|(i,p)|p.reason.as_ref().map(|reason|{
            json!({"part":self.source.parts()[i].id,"why":reason,"retained":p.edits.original().metrics().size.triangles-2*p.used})
        })).collect()
    }
}
