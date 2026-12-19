//! Index-ordered, immutable operations. A reference can only go backwards.
//! This also bounds recursion independently of graph length (there is none).
use super::cache::{Cache, Pending};
use super::{MAX_BOOLEANS, MAX_NODES, Site};
use crate::diagnostic::{Diagnostic, Result};
use crate::model::{Build, SetStats};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use theo_geom::{
    BooleanOp, BooleanResult, Contact, MAX_TRIANGLES, MAX_VERTICES, Primitive, ResultKind, Size,
    Solid, Transform,
};
use theo_io::{MAX_PARTS, Part, Scene, valid_id};

// Additional limits for live graph data and cumulative work. Per-CSG work,
// per-mesh size and self-intersection limits in theo-geom still apply.
const MAX_LIVE: usize = 2_000_000;
const MAX_WORK: usize = 8_000_000;

#[derive(Debug)]
pub(super) enum Op {
    Shape(Primitive),
    Prepare(Box<super::migration::Recipe>),
    Bevel(usize, u32, u32, f64),
    Affine(usize, Transform),
    Split(usize, u32, u32),
    Chamfer(usize, u32, u32, f64, f64),
    Boolean(BooleanOp, usize, usize),
}

impl Op {
    pub(super) fn inputs(&self) -> impl Iterator<Item = usize> {
        match *self {
            Self::Shape(_) | Self::Prepare(_) => [None, None],
            Self::Affine(i, _) | Self::Split(i, ..) | Self::Chamfer(i, ..) | Self::Bevel(i, ..) => {
                [Some(i), None]
            }
            Self::Boolean(_, i, j) => [Some(i), Some(j)],
        }
        .into_iter()
        .flatten()
    }

    pub(super) fn validate(&self, vertices: Option<usize>) -> Result<Size> {
        let edge = |a: u32, b: u32| {
            let end = vertices.unwrap_or(MAX_VERTICES);
            if a == b || a as usize >= end || b as usize >= end {
                return Err(Diagnostic::new(
                    "edge",
                    json!({"edge":[a,b],"max_exclusive":end}),
                    "expected two different, existing vertex indices",
                ));
            }
            Ok(())
        };
        match *self {
            Self::Prepare(ref recipe) => recipe.check(),
            Self::Bevel(i, a, b, w) => Self::Chamfer(i, a, b, w, w).validate(vertices),
            Self::Shape(p) => p.size().map_err(Diagnostic::construction),
            Self::Affine(_, op) => {
                let (Transform::Translate(v) | Transform::Rotate(v) | Transform::Scale(v)) = op;
                if !v.is_finite()
                    || (matches!(op, Transform::Scale(_)) && v.to_array().contains(&0.))
                {
                    return Err(Diagnostic::new(
                        "transform",
                        json!({"need":"finite, nonzero scale"}),
                        "invalid transform",
                    ));
                }
                Ok(Size::default())
            }
            Self::Split(_, a, b) => {
                edge(a, b)?;
                Ok(Size {
                    vertices: 1,
                    triangles: 2,
                })
            }
            Self::Chamfer(_, a, b, u, v) => {
                edge(a, b)?;
                for (width, field) in [(u, "first"), (v, "second")] {
                    if !(width.is_finite() && width > 0.) {
                        return Err(Diagnostic::new(
                            "bevel_width",
                            json!({"edge":[a,b],"why":field,"need":">0"}),
                            "invalid setback",
                        ));
                    }
                }
                Ok(Size {
                    vertices: 2,
                    triangles: 4,
                })
            }
            Self::Boolean(..) => Ok(Size::default()),
        }
    }
}

#[derive(Debug)]
pub(super) struct Step {
    pub op: Op,
    pub site: Site,
}

#[derive(Clone, Debug)]
pub(super) enum Output {
    Body(usize),
    Parts(Vec<(String, usize)>),
}

impl Output {
    fn roots(&self) -> Vec<usize> {
        match self {
            Self::Body(i) => vec![*i],
            Self::Parts(v) => v.iter().map(|(_, i)| *i).collect(),
        }
    }
}

pub(super) struct Graph {
    pub steps: Vec<Step>,
    pub output: Output,
    pub end: Site,
}

pub(crate) struct Plan {
    graph: Graph,
    uses: Vec<usize>,
    limit: usize,
}

fn budget(limit: usize, need: usize, stage: &str) -> Diagnostic {
    Diagnostic::new(
        "budget",
        json!({"max":limit,"need":need,"stage":stage}),
        "triangle budget exceeded",
    )
}

fn add(a: Size, b: Size) -> Size {
    Size {
        triangles: a.triangles.saturating_add(b.triangles),
        vertices: a.vertices.saturating_add(b.vertices),
    }
}

fn check_size(size: Size, limit: usize, stage: &str) -> Result<()> {
    size.check().map_err(Diagnostic::construction)?;
    if size.triangles > limit {
        return Err(budget(limit, size.triangles, stage));
    }
    Ok(())
}

impl Graph {
    pub fn check(self, budget: Option<usize>) -> Result<Plan> {
        let limit = budget.unwrap_or(MAX_TRIANGLES).min(MAX_TRIANGLES);
        let len = self.steps.len();
        if len > MAX_NODES {
            return Err(Diagnostic::limit("nodes", MAX_NODES));
        }
        let mut counts: Vec<Size> = Vec::with_capacity(len);
        let mut known: Vec<bool> = Vec::with_capacity(len);
        let mut sets = 0usize;
        for (i, Step { op, site }) in self.steps.iter().enumerate() {
            for j in op.inputs() {
                if j >= i {
                    return Err(site.at(Diagnostic::new(
                        "reference",
                        json!({"before":i,"got":j}),
                        "expected an earlier node",
                    )));
                }
            }
            // Counts stay exact until the first set operation. Beyond it,
            // keep charging expanded input size, deferring vertex bounds to
            // the actual validated boundary.
            let exact = !matches!(op, Op::Boolean(..)) && op.inputs().all(|j| known[j]);
            let vertices = op
                .inputs()
                .next()
                .filter(|_| exact)
                .map(|j| counts[j].vertices);
            let mut size = op
                .validate(vertices)
                .map_err(|d| site.at(d.detail("stage", "plan").detail("node", i)))?;
            for j in op.inputs() {
                size = add(size, counts[j]);
            }
            known.push(exact);
            if matches!(op, Op::Boolean(..)) {
                sets += 1;
                if sets > MAX_BOOLEANS {
                    return Err(site.at(Diagnostic::limit("booleans", MAX_BOOLEANS)));
                }
            }
            counts.push(size);
        }
        let end = self.end;
        if let Output::Parts(parts) = &self.output {
            if parts.is_empty() || parts.len() > MAX_PARTS {
                return Err(end.at(Diagnostic::limit("parts", MAX_PARTS)));
            }
            let mut names = BTreeSet::new();
            for (p, (name, _)) in parts.iter().enumerate() {
                if !valid_id(name) {
                    return Err(end.at(Diagnostic::new(
                        "id",
                        json!({"part":p}),
                        "invalid part name",
                    )));
                }
                if !names.insert(name) {
                    return Err(end.at(Diagnostic::new(
                        "duplicate_id",
                        json!({"part":p}),
                        "duplicate part name",
                    )));
                }
            }
        }
        let mut uses = vec![0usize; len];
        let mut total = Size::default();
        for root in self.output.roots() {
            if root >= len {
                return Err(end.at(Diagnostic::new(
                    "reference",
                    json!({"before":len,"got":root}),
                    "unknown output node",
                )));
            }
            uses[root] += 1;
            // Expand input cost per instance, even when a mesh is shared.
            total = add(total, counts[root]);
            check_size(total, limit, "input").map_err(|d| end.at(d))?;
        }
        // Unused definitions are type checked above, but never tessellated.
        for (i, step) in self.steps.iter().enumerate().rev() {
            if uses[i] != 0 {
                for j in step.op.inputs() {
                    uses[j] += 1;
                }
            }
        }
        // Lower bound on the same ledger as Eval::charge. Unknown sizes
        // contribute zero here and are charged at runtime.
        let mut work = 0usize;
        for (i, step) in self.steps.iter().enumerate() {
            if uses[i] == 0 {
                continue;
            }
            for j in step.op.inputs().chain(std::iter::once(i)) {
                if known[j] {
                    work = work.saturating_add(counts[j].triangles);
                    if work > MAX_WORK {
                        return Err(step.site.at(Diagnostic::limit(
                            "graph triangle work",
                            MAX_WORK,
                        )
                        .detail("stage", "plan")
                        .detail("node", i)));
                    }
                }
            }
        }
        Ok(Plan {
            graph: self,
            uses,
            limit,
        })
    }
}

#[derive(Clone)]
pub(super) struct Body {
    pub set: BooleanResult,
    last: Option<(BooleanOp, Contact)>,
}
impl Body {
    fn from_solid(s: Solid) -> Self {
        Self {
            set: s.into(),
            last: None,
        }
    }
    fn into_single(self) -> Result<Solid> {
        if self.set.kind() != ResultKind::Single {
            return Err(Diagnostic::new(
                "single",
                json!({"need":"one solid"}),
                "expected one solid without cavities",
            ));
        }
        Ok(self
            .set
            .into_components()
            .pop()
            .unwrap()
            .into_shells()
            .0
            .into_solid())
    }
    fn finish(self) -> Result<Build> {
        if let Some((op, contact)) = self.last {
            let set = self.set;
            let stats = SetStats {
                op,
                contact,
                kind: set.kind(),
                components: set.components().len(),
                area: set.area(),
                exterior: set.exterior_area(),
                volume: set.volume(),
            };
            let scene = if stats.kind == ResultKind::Empty {
                None
            } else {
                Some(Scene::from_boolean(set)?)
            };
            Ok(Build {
                scene,
                set: Some(stats),
                repairs: vec![],
            })
        } else {
            parts(vec![Part {
                id: "p0".to_owned(),
                solid: self.into_single()?,
            }])
        }
    }
}
fn parts(output: Vec<Part>) -> Result<Build> {
    Ok(Build {
        scene: Some(Scene::new(output)?),
        set: None,
        repairs: vec![],
    })
}

struct Eval {
    uses: Vec<usize>,
    values: Vec<Option<Body>>,
    live: usize,
    work: usize,
    limit: usize,
}

impl Eval {
    fn get(&self, i: usize) -> &Body {
        self.values[i].as_ref().unwrap()
    }
    fn release(&mut self, i: usize) -> Option<Body> {
        self.uses[i] -= 1;
        if self.uses[i] != 0 {
            return None;
        }
        let v = self.values[i].take().unwrap();
        self.live -= v.set.size().triangles;
        Some(v)
    }
    fn take(&mut self, i: usize) -> Body {
        self.release(i).unwrap_or_else(|| self.get(i).clone())
    }
    fn charge(&mut self, n: usize) -> Result<()> {
        self.work += n;
        if self.work > MAX_WORK {
            return Err(Diagnostic::limit("graph triangle work", MAX_WORK));
        }
        Ok(())
    }
    fn run(&mut self, index: usize, op: Op) -> Result<Body> {
        let geom = Diagnostic::construction;
        match op {
            Op::Prepare(recipe) => Ok(Body::from_solid(recipe.build(index)?)),
            Op::Shape(shape) => Ok(Body::from_solid(
                shape.mesh().and_then(|m| m.validate()).map_err(geom)?,
            )),
            Op::Affine(i, t) => {
                let Body { set, last } = self.take(i);
                Ok(Body {
                    set: set.transformed(&[t]).map_err(geom)?,
                    last,
                })
            }
            Op::Boolean(kind, i, j) => {
                let set = self
                    .get(i)
                    .set
                    .boolean(kind, &self.get(j).set)
                    .map_err(geom)?;
                self.release(i);
                self.release(j);
                Ok(Body {
                    last: Some((kind, set.contact())),
                    set,
                })
            }
            Op::Split(i, a, b) | Op::Chamfer(i, a, b, ..) | Op::Bevel(i, a, b, _) => {
                let value = self.take(i);
                let last = value.last;
                let input = value.into_single()?;
                let output = if let Op::Chamfer(_, _, _, u, v) = op {
                    input.chamfer(a, b, u, v).map_err(geom)?
                } else if let Op::Bevel(_, _, _, w) = op {
                    input.bevel(a, b, w).map_err(geom)?
                } else {
                    let mut edit = input.into_edit();
                    edit.split_between(a, b).map_err(geom)?;
                    edit.commit().map_err(geom)?
                };
                Ok(Body {
                    set: output.into(),
                    last,
                })
            }
        }
    }

    fn step(&mut self, i: usize, op: Op, prepared: Option<Body>) -> Result<()> {
        for j in op.inputs() {
            self.charge(self.get(j).set.size().triangles)?;
        }
        // Even a hit pays the same logical input, work and output costs.
        let body = if let Some(value) = prepared {
            for j in op.inputs() {
                self.release(j);
            }
            value
        } else {
            self.run(i, op)?
        };
        let size = body.set.size();
        check_size(size, self.limit, "node")?;
        self.charge(size.triangles)?;
        self.live += size.triangles;
        if self.live > MAX_LIVE {
            return Err(Diagnostic::limit("live triangles", MAX_LIVE));
        }
        self.values[i] = Some(body);
        Ok(())
    }

    /// Adjacent placements of the same prototype can be checked in parallel.
    /// Only expand a batch when the entire batch already fits both ledgers.
    /// Keep reference counts, memo entries and diagnostics in graph order.
    fn placements(
        &mut self,
        start: usize,
        rest: &[Step],
        memo: &mut Option<Pending<'_>>,
    ) -> Result<usize> {
        let Op::Affine(parent, _) = rest[0].op else {
            return Ok(0);
        };
        if self.uses[start] == 0 || rest.len() < 2 {
            return Ok(0);
        }
        let count = rest
            .iter()
            .zip(&self.uses[start..])
            .take_while(|(step, uses)| {
                **uses != 0 && matches!(step.op,Op::Affine(j,_) if j==parent)
            })
            .count();
        if count < 2 {
            return Ok(0);
        }
        let source = self.get(parent);
        let size = source.set.size().triangles;
        let total = count.saturating_mul(size);
        if total < 1536 || total > MAX_LIVE - self.live || total > (MAX_WORK - self.work) / 2 {
            return Ok(0);
        }
        let group = &rest[..count];
        let hits: Vec<_> = group
            .iter()
            .map(|s| memo.as_mut().and_then(|m| m.lookup(&s.op)))
            .collect();
        let missing: Vec<_> = (0..count).filter(|&i| hits[i].is_none()).collect();
        let load = size * missing.len();
        let bodies = theo_geom::try_parts(
            missing.into_iter(),
            load,
            |_| size,
            |_, i| {
                let Op::Affine(_, t) = group[i].op else {
                    unreachable!()
                };
                let set = source.set.clone().transformed(&[t]).map_err(|e| {
                    group[i]
                        .site
                        .at(Diagnostic::construction(e).detail("node", start + i))
                })?;
                Ok::<_, Diagnostic>(Body {
                    set,
                    last: source.last,
                })
            },
        )?;
        let mut built = bodies.into_iter();
        for (i, hit) in hits.into_iter().enumerate() {
            let Op::Affine(_, t) = group[i].op else {
                unreachable!()
            };
            let body = hit
                .as_deref()
                .cloned()
                .or_else(|| built.next())
                .expect("one result per placement");
            let j = start + i;
            self.step(j, Op::Affine(parent, t), Some(body))
                .map_err(|d| group[i].site.at(d.detail("node", j)))?;
            if let Some(m) = memo {
                m.retain(j, self.get(j), hit);
            }
        }
        Ok(count)
    }
    fn finish(mut self, output: Output) -> Result<Build> {
        match output {
            Output::Body(i) => self.take(i).finish(),
            Output::Parts(items) => {
                let mut total = Size::default();
                let mut result = Vec::with_capacity(items.len());
                for (p, (id, i)) in items.into_iter().enumerate() {
                    total = add(total, self.get(i).set.size());
                    check_size(total, self.limit, "result")?;
                    let solid = self
                        .take(i)
                        .into_single()
                        .map_err(|d| d.detail("part", p))?;
                    result.push(Part { id, solid });
                }
                parts(result)
            }
        }
    }
}

impl Plan {
    pub fn json(&self) -> Value {
        super::json::encode(&self.graph)
    }
    pub fn evaluate(self) -> Result<Build> {
        Ok(self.execute(None)?.0)
    }

    pub fn cached(self, previous: &Cache) -> Result<(Build, Option<Cache>)> {
        self.execute(Some(previous))
    }

    fn execute(self, previous: Option<&Cache>) -> Result<(Build, Option<Cache>)> {
        let mut memo = previous.map(Pending::new);
        let Graph { steps, output, end } = self.graph;
        let mut state = Eval {
            values: vec![None; steps.len()],
            uses: self.uses,
            work: 0,
            live: 0,
            limit: self.limit,
        };
        let total = steps.len();
        let mut steps = steps.into_iter();
        while !steps.as_slice().is_empty() {
            let i = total - steps.len();
            let count = state.placements(i, steps.as_slice(), &mut memo)?;
            if count != 0 {
                steps.nth(count - 1);
                continue;
            }
            let Step { site, op } = steps.next().unwrap();
            let cached = memo.as_mut().and_then(|m| m.lookup(&op));
            if state.uses[i] != 0 {
                state
                    .step(i, op, cached.as_deref().cloned())
                    .map_err(|d| site.at(d.detail("node", i)))?;
                if let Some(m) = &mut memo {
                    m.retain(i, state.get(i), cached);
                }
            }
        }
        let model = state.finish(output).map_err(|d| end.at(d))?;
        Ok((model, memo.map(|m| m.next)))
    }
}
