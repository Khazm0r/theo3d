//! A flat, ordered wire graph. Numbers are decoded from their original text
//! so 1e-900 cannot silently become a zero dimension or erase a transform.
use super::migration::Recipe;
use super::{
    Graph, MAX_NODES, Site,
    graph::{Op, Output, Step},
};
use crate::model::{Bevel, MAX_OPS};
use crate::{
    diagnostic::{Diagnostic, Result},
    document::invalid,
    model::real,
};
use serde::{
    Deserialize, Deserializer,
    de::{Error, SeqAccess, Visitor},
};
use serde_json::{Value, json, value::RawValue as Raw};
use std::cell::Cell;
use theo_geom::{BooleanOp::*, Primitive::*, Transform::*, Vec3};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Wire<'a> {
    v: u32,
    #[serde(borrow)]
    nodes: &'a Raw,
    #[serde(borrow)]
    result: &'a Raw,
}

fn need(expected: &str) -> Diagnostic {
    Diagnostic::new(
        "graph",
        json!({"need":expected}),
        format!("expected {expected}"),
    )
}
// Even an 8 MiB request can contain millions of tiny elements. Stop at
// the first excess entry instead of collecting the entire Vec first.
fn array<'a>(raw: &'a Raw, limit: usize, what: &'static str) -> Result<Vec<&'a Raw>> {
    struct Bounded<'b>(usize, &'b Cell<bool>);
    impl<'de> Visitor<'de> for Bounded<'_> {
        type Value = Vec<&'de Raw>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("array")
        }
        fn visit_seq<A: SeqAccess<'de>>(
            self,
            mut seq: A,
        ) -> std::result::Result<Self::Value, A::Error> {
            let mut entries = Vec::new();
            while let Some(item) = seq.next_element()? {
                if entries.len() >= self.0 {
                    self.1.set(true);
                    return Err(A::Error::custom("array too long"));
                }
                entries.push(item);
            }
            Ok(entries)
        }
    }
    let excess = Cell::new(false);
    serde_json::Deserializer::from_str(raw.get())
        .deserialize_seq(Bounded(limit, &excess))
        .map_err(|_| {
            if excess.get() {
                Diagnostic::limit(what, limit)
            } else {
                need("array")
            }
        })
}
fn id(raw: &Raw) -> Result<usize> {
    raw.get().parse().map_err(|_| need("node index"))
}
fn number(raw: &Raw) -> Result<f64> {
    real(raw.get()).ok_or_else(|| need("representable number"))
}
fn count(raw: &Raw) -> Result<u32> {
    raw.get().parse().map_err(|_| need("unsigned integer"))
}
fn string(raw: &Raw) -> Result<String> {
    serde_json::from_str(raw.get()).map_err(|_| need("string"))
}
fn vector(x: &Raw, y: &Raw, z: &Raw) -> Result<Vec3> {
    Ok(Vec3::new(number(x)?, number(y)?, number(z)?))
}

fn recipe(shape: &Raw, ops: &Raw) -> Result<Op> {
    let Op::Shape(shape) = decode_op(shape, false)? else {
        return Err(need("primitive in prepare"));
    };
    let mut recipe = Recipe {
        shape,
        splits: vec![],
        bevel: None,
        ops: vec![],
    };
    let commands = array(ops, MAX_OPS, "ops")?;
    for command in commands {
        let fields = array(command, 4, "prepare fields")?;
        let (op, args) = fields
            .split_first()
            .ok_or_else(|| need("prepare operation"))?;
        let local = recipe.bevel.is_none() && recipe.ops.is_empty();
        match (string(op)?.as_str(), args) {
            ("split", [a, b]) if local => recipe.splits.push([count(a)?, count(b)?]),
            ("bevel", [a, b, w]) if local => {
                recipe.bevel = Some(Bevel(count(a)?, count(b)?, number(w)?))
            }
            ("move", [x, y, z]) => recipe.ops.push(Translate(vector(x, y, z)?)),
            ("scale", [x, y, z]) => recipe.ops.push(Scale(vector(x, y, z)?)),
            ("rotate", [x, y, z]) => recipe.ops.push(Rotate(vector(x, y, z)?)),
            _ => return Err(need("splits, optional bevel, then transforms")),
        }
    }
    Ok(Op::Prepare(Box::new(recipe)))
}

fn decode_op(raw: &Raw, allow_prepare: bool) -> Result<Op> {
    let values = array(raw, 6, "node fields")?;
    let (name, args) = values.split_first().ok_or_else(|| need("nonempty node"))?;
    let name = string(name)?;
    let op = match (name.as_str(), args) {
        ("box", [x, y, z]) => Op::Shape(Cuboid {
            size: vector(x, y, z)?,
        }),
        ("cylinder", [r, h, n]) => Op::Shape(Cylinder {
            radius: number(r)?,
            height: number(h)?,
            segments: count(n)?,
        }),
        ("cone", [r, h, t, n]) => Op::Shape(Cone {
            radius: number(r)?,
            height: number(h)?,
            top: number(t)?,
            segments: count(n)?,
        }),
        ("sphere", [r, n, m]) => Op::Shape(Sphere {
            radius: number(r)?,
            segments: count(n)?,
            rings: count(m)?,
        }),
        ("icosphere", [r, m]) => Op::Shape(Icosphere {
            radius: number(r)?,
            level: count(m)?,
        }),
        ("capsule", [r, h, n, m]) => Op::Shape(Capsule {
            radius: number(r)?,
            height: number(h)?,
            segments: count(n)?,
            rings: count(m)?,
        }),
        ("pipe", [r, t, h, n]) => Op::Shape(Pipe {
            outer: number(r)?,
            inner: number(t)?,
            height: number(h)?,
            segments: count(n)?,
        }),
        ("torus", [r, t, n, m]) => Op::Shape(Torus {
            major: number(r)?,
            minor: number(t)?,
            segments: count(n)?,
            rings: count(m)?,
        }),
        ("prepare", [shape, ops]) if allow_prepare => recipe(shape, ops)?,
        ("bevel", [i, a, b, w]) => Op::Bevel(id(i)?, count(a)?, count(b)?, number(w)?),
        ("move", [i, x, y, z]) => Op::Affine(id(i)?, Translate(vector(x, y, z)?)),
        ("rotate", [i, x, y, z]) => Op::Affine(id(i)?, Rotate(vector(x, y, z)?)),
        ("scale", [i, x, y, z]) => Op::Affine(id(i)?, Scale(vector(x, y, z)?)),
        ("split", [i, a, b]) => Op::Split(id(i)?, count(a)?, count(b)?),
        ("chamfer", [i, a, b, u, v]) => {
            Op::Chamfer(id(i)?, count(a)?, count(b)?, number(u)?, number(v)?)
        }
        ("union", [a, b]) => Op::Boolean(Union, id(a)?, id(b)?),
        ("intersection", [a, b]) => Op::Boolean(Intersection, id(a)?, id(b)?),
        ("difference", [a, b]) => Op::Boolean(Difference, id(a)?, id(b)?),
        _ => {
            return Err(need("known operation with exact arity")
                .detail("op", name.chars().take(64).collect::<String>()));
        }
    };
    Ok(op)
}

fn output(raw: &Raw) -> Result<Output> {
    if !raw.get().starts_with('[') {
        return Ok(Output::Body(id(raw)?));
    }
    let mut parts = Vec::new();
    let entries = array(raw, theo_io::MAX_PARTS, "parts")?;
    for (i, p) in entries.into_iter().enumerate() {
        if p.get().starts_with('[') {
            let pair = array(p, 2, "part fields")?;
            let [name, index] = pair.as_slice() else {
                return Err(need("[name,index]"));
            };
            parts.push((string(name)?, id(index)?));
        } else {
            parts.push((format!("p{i}"), id(p)?));
        }
    }
    Ok(Output::Parts(parts))
}
pub(super) fn decode(input: &str) -> Result<Graph> {
    if !input.trim_start().starts_with('{') {
        return Err(need("v3 object"));
    }
    let mut de = serde_json::Deserializer::from_str(input);
    let doc: Wire<'_> = serde_path_to_error::deserialize(&mut de)
        .map_err(|e| invalid(&e.path().to_string(), e.inner()))?;
    de.end().map_err(|e| invalid(".", &e))?;
    if doc.v != 3 {
        return Err(need("v=3"));
    }
    let nodes = array(doc.nodes, MAX_NODES, "nodes").map_err(|e| e.detail("path", "nodes"))?;
    let mut steps = Vec::with_capacity(nodes.len());
    for (i, node) in nodes.into_iter().enumerate() {
        let site = Site::Node(i);
        steps.push(Step {
            op: decode_op(node, true).map_err(|d| site.at(d))?,
            site,
        });
    }
    let end = Site::Result;
    Ok(Graph {
        steps,
        output: output(doc.result).map_err(|d| end.at(d))?,
        end,
    })
}

// Preserve the exact float (including negative zero) while omitting redundant
// .0 on small integers. The wire reader still distinguishes counts and reals.
pub(super) fn encode_op(op: &Op) -> Value {
    let mut node = match *op {
        Op::Prepare(ref recipe) => {
            let mut edits = Vec::new();
            for &[a, b] in &recipe.splits {
                edits.push(json!(["split", a, b]));
            }
            if let Some(Bevel(a, b, w)) = recipe.bevel {
                edits.push(json!(["bevel", a, b, w]));
            }
            for &t in &recipe.ops {
                let mut node = encode_op(&Op::Affine(0, t));
                node.as_array_mut().unwrap().remove(1);
                edits.push(node);
            }
            json!(["prepare", encode_op(&Op::Shape(recipe.shape)), edits])
        }
        Op::Bevel(i, a, b, w) => json!(["bevel", i, a, b, w]),
        Op::Shape(shape) => match shape {
            Cuboid { size: v } => json!(["box", v.x, v.y, v.z]),
            Cylinder {
                radius,
                height,
                segments,
            } => json!(["cylinder", radius, height, segments]),
            Cone {
                radius,
                height,
                top,
                segments,
            } => json!(["cone", radius, height, top, segments]),
            Sphere {
                radius,
                segments,
                rings,
            } => json!(["sphere", radius, segments, rings]),
            Icosphere { radius, level } => json!(["icosphere", radius, level]),
            Capsule {
                radius,
                height,
                segments,
                rings,
            } => json!(["capsule", radius, height, segments, rings]),
            Pipe {
                outer,
                inner,
                height,
                segments,
            } => json!(["pipe", outer, inner, height, segments]),
            Torus {
                major,
                minor,
                segments,
                rings,
            } => json!(["torus", major, minor, segments, rings]),
        },
        Op::Affine(i, t) => match t {
            Translate(v) => json!(["move", i, v.x, v.y, v.z]),
            Rotate(v) => json!(["rotate", i, v.x, v.y, v.z]),
            Scale(v) => json!(["scale", i, v.x, v.y, v.z]),
        },
        Op::Split(i, a, b) => json!(["split", i, a, b]),
        Op::Chamfer(i, a, b, u, v) => json!(["chamfer", i, a, b, u, v]),
        Op::Boolean(kind, i, j) => {
            let name = match kind {
                Union => "union",
                Intersection => "intersection",
                Difference => "difference",
            };
            json!([name, i, j])
        }
    };
    for v in node.as_array_mut().unwrap() {
        if let Some(n) = v.as_f64() {
            if n.to_bits() != (-0f64).to_bits() && n.fract() == 0. && n.abs() <= (1u64 << 53) as f64
            {
                *v = json!(n as i64);
            }
        }
    }
    node
}

pub(super) fn encode(graph: &Graph) -> Value {
    let nodes = graph
        .steps
        .iter()
        .map(|s| encode_op(&s.op))
        .collect::<Vec<_>>();
    let result = match &graph.output {
        Output::Body(i) => json!(i),
        Output::Parts(parts) => Value::Array(
            parts
                .iter()
                .enumerate()
                .map(|(i, (name, index))| {
                    if name == &format!("p{i}") {
                        json!(index)
                    } else {
                        json!([name, index])
                    }
                })
                .collect(),
        ),
    };
    json!({"v":3,"nodes":nodes,"result":result})
}
