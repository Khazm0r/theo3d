//! Lower v1 assemblies into explicit v3 nodes. Preserve the old evaluation
//! order: split edits share one editor, the right-angle bevel is local, and
//! the affine transforms compose before touching the vertices. Rewriting the
//! latter as separate moves could change both f64 rounding and topology.
use super::{
    Graph, Site,
    graph::{Op, Output, Step},
};
use crate::{
    diagnostic::{Diagnostic, Result},
    model::{self, Bevel, Program, Source},
};
use serde_json::json;
use theo_geom::{MAX_TRIANGLES, Primitive, Size, Solid, Transform};

#[derive(Debug)]
pub(super) struct Recipe {
    pub shape: Primitive,
    pub splits: Vec<[u32; 2]>,
    pub bevel: Option<Bevel>,
    pub ops: Vec<Transform>,
}
impl Recipe {
    pub fn check(&self) -> Result<Size> {
        let edits = self.splits.len() + usize::from(self.bevel.is_some());
        if edits + self.ops.len() > model::MAX_OPS {
            return Err(Diagnostic::limit("ops", model::MAX_OPS));
        }
        let mut size = self.shape.size().map_err(Diagnostic::construction)?;
        for &[a, b] in &self.splits {
            Op::Split(0, a, b).validate(Some(size.vertices))?;
            size.vertices += 1;
            size.triangles += 2;
        }
        if let Some(Bevel(a, b, w)) = self.bevel {
            Op::Bevel(0, a, b, w).validate(Some(size.vertices))?;
            size.vertices += 2;
            size.triangles += 4;
        }
        for &t in &self.ops {
            Op::Affine(0, t).validate(None)?;
        }
        size.check().map_err(Diagnostic::construction)
    }
    pub fn build(self, index: usize) -> Result<Solid> {
        model::make_solid(
            index,
            Source::Builtin(self.shape),
            &self.splits,
            self.bevel,
            &self.ops,
            &mut Vec::new(),
        )
    }
}

pub(super) fn lower(p: Program, limit: Option<usize>) -> Result<Graph> {
    if p.combine.is_some() && p.parts.len() != 2 {
        return Err(Diagnostic::new(
            "operands",
            json!({"need":2,"got":p.parts.len()}),
            "provide exactly two solids",
        ));
    }
    model::preflight(&p.parts, limit.unwrap_or(MAX_TRIANGLES))?;
    let mut steps = Vec::new();
    let mut names = Vec::new();
    for (i, part) in p.parts.into_iter().enumerate() {
        if part.sculpt.is_some() {
            return Err(Diagnostic::new(
                "raw_plan",
                json!({"part":i,"need":"json_v1","field":"sculpt"}),
                "keep sculpt strokes in JSON v1",
            ));
        }
        let Source::Builtin(shape) = part.source else {
            return Err(Diagnostic::new(
                "raw_plan",
                json!({"part":i,"need":"primitive"}),
                "keep raw meshes, profiles and repair logs in JSON v1",
            ));
        };
        let op = if part.splits.is_empty() && part.bevel.is_none() && part.ops.is_empty() {
            Op::Shape(shape)
        } else {
            Op::Prepare(Box::new(Recipe {
                shape,
                splits: part.splits,
                bevel: part.bevel,
                ops: part.ops,
            }))
        };
        steps.push(Step {
            op,
            site: Site::Node(i),
        });
        names.push((part.id, i));
    }
    let output = if let Some(combine) = p.combine {
        steps.push(Step {
            op: Op::Boolean(combine.op, 0, 1),
            site: Site::Node(2),
        });
        if let Some(Bevel(a, b, w)) = combine.bevel {
            steps.push(Step {
                op: Op::Bevel(2, a, b, w * p.unit),
                site: Site::Node(3),
            });
        }
        Output::Body(steps.len() - 1)
    } else {
        Output::Parts(names)
    };
    Ok(Graph {
        steps,
        output,
        end: Site::Result,
    })
}
