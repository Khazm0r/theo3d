//! Both input forms produce independent parts and an optional final set operation.
use crate::diagnostic::{Diagnostic, Result};
use serde_json::json;
use std::collections::BTreeSet;
use theo_geom::{BooleanOp, Contact, ResultKind};
use theo_geom::{MAX_TRIANGLES, Mesh, Primitive, RepairLog, RepairOptions, Size, Solid, Transform};
use theo_io::{ExportError, MAX_PARTS, Part, Scene, valid_id};

pub const MAX_OPS: usize = 128;

/// Both syntaxes use the same decimal-to-binary conversion. A tiny nonzero
/// literal must not silently change a cone into a point or erase a transform.
pub fn real(raw: &str) -> Option<f64> {
    let value = raw.parse::<f64>().ok()?;
    if !value.is_finite() {
        return None;
    }
    let nonzero = || {
        raw.bytes()
            .take_while(|b| !matches!(b, b'e' | b'E'))
            .any(|b| matches!(b, b'1'..=b'9'))
    };
    (value != 0. || !nonzero()).then_some(value)
}

#[derive(Debug)]
pub enum Source {
    Builtin(Primitive),
    Profile(theo_geom::Profile),
    Raw(Mesh, RepairOptions),
    /// Separate shells for drawing, without further edits.
    Swarm(Mesh, RepairOptions),
}

#[derive(Debug)]
pub struct Plan {
    pub id: String,
    pub source: Source,
    pub splits: Vec<[u32; 2]>,
    pub bevel: Option<Bevel>,
    pub ops: Vec<Transform>,
    pub sculpt: Option<theo_geom::Sculpt>,
}

#[derive(Debug, Clone, Copy)]
pub struct Bevel(pub u32, pub u32, pub f64);

#[derive(Debug, Clone, Copy)]
pub struct Combine {
    pub op: BooleanOp,
    pub bevel: Option<Bevel>,
}

pub struct Program {
    pub parts: Vec<Plan>,
    pub combine: Option<Combine>,
    /// Meters per input length unit, also used to report the width bound.
    pub unit: f64,
}

#[derive(Clone, Copy)]
pub struct SetStats {
    pub op: BooleanOp,
    pub kind: ResultKind,
    pub contact: Contact,
    pub components: usize,
    pub area: f64,
    pub exterior: f64,
    pub volume: f64,
}

pub struct Build {
    pub scene: Option<Scene>,
    pub set: Option<SetStats>,
    pub repairs: Vec<(usize, RepairLog)>,
}

/// Reserve the entire scene budget before tessellating any of its parts.
pub(crate) fn preflight(plans: &[Plan], budget: usize) -> Result<usize> {
    if plans.is_empty() || plans.len() > MAX_PARTS {
        return Err(ExportError::PartCount.into());
    }
    let mut ids = BTreeSet::new();
    let mut sum = Size::default();
    let mut sculpt_work = 0usize;
    for (part, p) in plans.iter().enumerate() {
        if !valid_id(&p.id) {
            return Err(ExportError::InvalidName { part }.into());
        }
        if !ids.insert(&p.id) {
            return Err(ExportError::DuplicateName { part }.into());
        }
        let bevel = usize::from(p.bevel.is_some());
        if p.ops.len() + p.splits.len() + bevel > MAX_OPS {
            return Err(Diagnostic::limit("ops", MAX_OPS));
        }
        let size = match &p.source {
            Source::Builtin(shape) => shape.size(),
            Source::Profile(profile) => profile.size(),
            Source::Raw(mesh, _) | Source::Swarm(mesh, _) => mesh.size().check(),
        }
        .map_err(|e| Diagnostic::geometry(part, e))?;
        // Budget the worst case before repair. Never rely on a dropped face.
        let mut size = Size {
            vertices: size.vertices + p.splits.len() + 2 * bevel,
            triangles: size.triangles + 2 * p.splits.len() + 4 * bevel,
        };
        if let Some(s) = &p.sculpt {
            let (refined, work) = s.budget(size).map_err(|e| Diagnostic::geometry(part, e))?;
            size = refined;
            sculpt_work += work;
            if sculpt_work > theo_geom::MAX_SCULPT_WORK {
                return Err(Diagnostic::limit("sculpt_work", theo_geom::MAX_SCULPT_WORK));
            }
        }
        sum.vertices += size.vertices;
        sum.triangles += size.triangles;
        sum.check().map_err(|e| Diagnostic::geometry(part, e))?;
        if sum.triangles > budget {
            return Err(Diagnostic::new(
                "budget",
                json!({"part":part,"max":budget,"need":sum.triangles}),
                "triangle budget exceeded",
            ));
        }
    }
    Ok(sum.triangles)
}

fn plain_swarm(part: usize) -> Diagnostic {
    Diagnostic::new(
        "swarm",
        json!({"part":part}),
        "a swarm of shells takes move, rotate and scale only",
    )
}

pub(crate) fn make_solid(
    part: usize,
    source: Source,
    splits: &[[u32; 2]],
    bevel: Option<Bevel>,
    ops: &[Transform],
    repairs: &mut Vec<(usize, RepairLog)>,
) -> Result<Solid> {
    let fail = |e| Diagnostic::geometry(part, e);
    let (mesh, options) = match source {
        Source::Swarm(mesh, options) => {
            if options != RepairOptions::default() || !splits.is_empty() || bevel.is_some() {
                return Err(plain_swarm(part));
            }
            let moved = mesh.transformed(ops);
            return moved.and_then(Mesh::validate_swarm).map_err(fail);
        }
        Source::Builtin(shape) => (shape.mesh().map_err(fail)?, RepairOptions::default()),
        Source::Raw(mesh, options) => (mesh, options),
        Source::Profile(profile) => (profile.mesh().map_err(fail)?, RepairOptions::default()),
    };
    if options == RepairOptions::default() && splits.is_empty() && bevel.is_none() {
        return mesh.transformed(ops).and_then(Mesh::validate).map_err(fail);
    }
    let mut solid = if options != RepairOptions::default() {
        let (fixed, log) = mesh.repair(options).map_err(fail)?;
        repairs.push((part, log));
        fixed
    } else {
        mesh.validate().map_err(fail)?
    };
    if !splits.is_empty() {
        let mut edit = solid.into_edit();
        for (i, &[a, b]) in splits.iter().enumerate() {
            edit.split_between(a, b)
                .map_err(|e| Diagnostic::split(part, i, e))?;
        }
        solid = edit.commit().map_err(fail)?;
    }
    if let Some(Bevel(a, b, w)) = bevel {
        solid = solid.bevel(a, b, w).map_err(fail)?;
    }
    if ops.is_empty() {
        return Ok(solid);
    }
    solid
        .into_mesh()
        .transformed(ops)
        .and_then(Mesh::validate)
        .map_err(fail)
}

pub fn evaluate(program: Program, budget: Option<usize>) -> Result<Build> {
    let Program {
        parts: plans,
        combine,
        unit,
    } = program;
    let limit = budget.unwrap_or(MAX_TRIANGLES);
    if combine.is_some() && plans.len() != 2 {
        return Err(Diagnostic::new(
            "operands",
            json!({"need":2,"got":plans.len()}),
            "provide exactly two solids",
        ));
    }
    let single = |p: &Plan| {
        !matches!(p.source, Source::Swarm(..)) || combine.is_none() && p.sculpt.is_none()
    };
    if let Some(part) = plans.iter().position(|p| !single(p)) {
        return Err(plain_swarm(part));
    }
    let triangles = preflight(&plans, limit)?;
    let mut parts = Vec::with_capacity(plans.len());
    let mut repairs = Vec::new();
    let rows = theo_geom::try_parts(
        plans.into_iter(),
        triangles,
        |p| match &p.source {
            Source::Builtin(shape) => shape.size().expect("preflighted").triangles,
            Source::Raw(mesh, _) | Source::Swarm(mesh, _) => mesh.size().triangles,
            Source::Profile(profile) => profile.size().expect("preflighted").triangles,
        },
        |part, p| {
            let mut logs = vec![];
            let solid = make_solid(part, p.source, &p.splits, p.bevel, &p.ops, &mut logs)
                .map_err(|d| d.input_units(unit))?;
            let solid = if let Some(s) = &p.sculpt {
                s.apply(solid).map_err(|e| Diagnostic::geometry(part, e))?
            } else {
                solid
            };
            Ok::<_, Diagnostic>((Part { id: p.id, solid }, logs))
        },
    )?;
    for (part, logs) in rows {
        parts.push(part);
        repairs.extend(logs);
    }
    let Some(Combine { op, bevel }) = combine else {
        return Ok(Build {
            scene: Some(Scene::new(parts)?),
            repairs,
            set: None,
        });
    };
    let result = parts[0]
        .solid
        .boolean(op, &parts[1].solid)
        .map_err(Diagnostic::construction)?;
    let mut stats = SetStats {
        op,
        kind: result.kind(),
        contact: result.contact(),
        components: result.components().len(),
        area: result.area(),
        exterior: result.exterior_area(),
        volume: result.volume(),
    };
    let needed = result
        .shells()
        .map(|(_, s)| s.solid().metrics().size.triangles)
        .sum::<usize>()
        + 4 * usize::from(bevel.is_some());
    if needed > limit {
        return Err(Diagnostic::new(
            "budget",
            json!({"max":limit,"need":needed,"stage":"result"}),
            "result exceeds triangle budget",
        ));
    }
    let scene = if let Some(Bevel(a, b, w)) = bevel {
        if stats.kind != ResultKind::Single {
            return Err(Diagnostic::new(
                "bevel_result",
                json!({"need":"single"}),
                "bevel needs one shell",
            ));
        }
        let solid = result.components()[0]
            .outer()
            .solid()
            .bevel(a, b, w * unit)
            .map_err(|e| Diagnostic::construction(e).input_units(unit))?;
        stats.volume = solid.metrics().volume;
        stats.area = solid.metrics().area;
        stats.exterior = stats.area;
        Some(Scene::single_component(solid)?)
    } else if stats.kind == ResultKind::Empty {
        None
    } else {
        Some(Scene::from_boolean(result)?)
    };
    Ok(Build {
        scene,
        set: Some(stats),
        repairs,
    })
}
