//! Name resolution, arithmetic and bounded unrolling. Geometry is deferred
//! until *all* source statements and graph references have been checked.
use super::{
    Graph, MAX_EVALUATIONS, MAX_NODES, Site, Span,
    graph::{Op, Output, Step},
    signatures::{self, Signature},
    syntax::{Argument, Expr, ExprKind, Program},
    types::{Unit::*, Value, Value::*, type_error},
};
use crate::diagnostic::{Diagnostic, Result};
use serde_json::json;
use std::collections::BTreeMap;
use theo_geom::{
    BooleanOp::{self, *},
    Primitive::{self, *},
    Transform::*,
    Vec3,
};
use theo_io::MAX_PARTS;

#[derive(Default)]
struct Compiler<'a> {
    names: BTreeMap<&'a str, Value>,
    steps: Vec<Step>,
    work: usize,
}

pub(super) fn program(input: Program<'_>) -> Result<Graph> {
    let mut c = Compiler::default();
    for (name, at, e) in input.bindings {
        c.available(name, at)?;
        let value = c.eval(&e)?;
        c.names.insert(name, value);
    }
    let end = input.result.span;
    let output = match c.eval(&input.result)? {
        Body(i) => Output::Body(i),
        List(items) => Output::Parts(
            items
                .into_iter()
                .enumerate()
                .map(|(i, (key, id))| (key.unwrap_or_else(|| format!("p{i}")), id))
                .collect(),
        ),
        other => return Err(type_error(end, "body or list", other.label())),
    };
    Ok(Graph {
        steps: c.steps,
        output,
        end: Site::Text(end),
    })
}

fn count(value: &Value, s: Span) -> Result<usize> {
    let n = value.unsigned(s)? as usize;
    if !(1..=MAX_PARTS).contains(&n) {
        return Err(s.annotate(Diagnostic::new(
            "count",
            json!({"min":1,"max":MAX_PARTS,"got":n}),
            "invalid instance count",
        )));
    }
    Ok(n)
}

fn list(items: Vec<usize>) -> Value {
    List(items.into_iter().map(|i| (None, i)).collect())
}

impl<'a> Compiler<'a> {
    fn available(&self, name: &str, s: Span) -> Result<()> {
        if matches!(name, "let" | "v3") || self.names.contains_key(name) {
            return Err(s.annotate(Diagnostic::new(
                "binding",
                json!({"name":name}),
                "reserved or already defined name",
            )));
        }
        Ok(())
    }
    fn charge(&mut self, n: usize, s: Span) -> Result<()> {
        self.work += n;
        if self.work > MAX_EVALUATIONS {
            return Err(s.annotate(Diagnostic::limit("expression work", MAX_EVALUATIONS)));
        }
        Ok(())
    }
    fn push(&mut self, op: Op, span: Span) -> Result<usize> {
        let i = self.steps.len();
        if i >= MAX_NODES {
            return Err(span.annotate(Diagnostic::limit("nodes", MAX_NODES)));
        }
        self.steps.push(Step {
            op,
            site: Site::Text(span),
        });
        Ok(i)
    }
    fn node(&mut self, op: Op, span: Span) -> Result<Value> {
        self.push(op, span).map(Body)
    }

    fn eval(&mut self, e: &Expr<'a>) -> Result<Value> {
        use ExprKind::*;
        let s = e.span;
        self.charge(1, s)?;
        match &e.kind {
            Number(raw, u) => Value::literal(s, raw, u),
            Name(n) => {
                let value = self
                    .names
                    .get(n)
                    .ok_or_else(|| {
                        s.annotate(Diagnostic::new(
                            "undefined",
                            json!({"name":n}),
                            format!("undefined name {n}"),
                        ))
                    })?
                    .clone();
                if let List(v) = &value {
                    self.charge(v.len(), s)?;
                }
                Ok(value)
            }
            Unary(op, v) => self.eval(v)?.unary(s, *op),
            Binary(op, l, r) => {
                let lhs = self.eval(l)?;
                let rhs = self.eval(r)?;
                if *op == '@' {
                    return self.node(
                        Op::Affine(lhs.body(l.span)?, Translate(rhs.vector(Length, r.span)?)),
                        s,
                    );
                }
                if let Body(a) = lhs {
                    let kind = match op {
                        '+' => Union,
                        '-' => Difference,
                        '&' => Intersection,
                        _ => return Err(type_error(s, "+ - & @", "body arithmetic")),
                    };
                    return self.fold(kind, a, tools(&rhs, r.span)?, s);
                }
                lhs.binary(*op, &rhs, s)
            }
            Array(items) => self.array(items, s),
            Call(name, args) => self.call(name, args, s),
        }
    }

    fn array(&mut self, items: &[Expr<'a>], s: Span) -> Result<Value> {
        if items.is_empty() {
            return Err(s.error("nonempty list or vector"));
        }
        let mut values = Vec::with_capacity(items.len());
        for item in items {
            values.push((self.eval(item)?, item.span));
        }
        if matches!(values[0].0, Body(_) | List(_)) {
            let mut out = Vec::new();
            for (v, at) in values {
                extend(&mut out, v, at)?;
            }
            self.charge(out.len(), s)?;
            return Ok(List(out));
        }
        Value::triple(&values, s)
    }
    fn repeat(&mut self, slots: &[Option<&Expr<'a>>], s: Span) -> Result<Value> {
        let [Some(index), Some(total), Some(expr)] = slots else {
            return Err(s.error("repeat(index,count,body)"));
        };
        let ExprKind::Name(name) = index.kind else {
            return Err(index.span.error("index name"));
        };
        self.available(name, index.span)?;
        let n = count(&self.eval(total)?, total.span)?;
        let mut out = vec![];
        for i in 0..n {
            self.names.insert(name, Num(i as f64, Scalar));
            let value = self.eval(expr)?;
            self.names.remove(name);
            extend(&mut out, value, expr.span)?;
        }
        self.charge(out.len(), s)?;
        Ok(List(out))
    }

    fn parts(&mut self, args: &[Argument<'a>], s: Span) -> Result<Value> {
        if args.is_empty() {
            return Err(s.error("named bodies"));
        }
        let mut items = Vec::new();
        for arg in args {
            let (name, _) = arg.label.ok_or_else(|| arg.expr.span.error("name=body"))?;
            items.push((
                Some(name.to_owned()),
                self.eval(&arg.expr)?.body(arg.expr.span)?,
            ));
        }
        Ok(List(items))
    }
    fn call(&mut self, name: &str, args: &[Argument<'a>], s: Span) -> Result<Value> {
        if name == "parts" {
            return self.parts(args, s);
        }
        let signature = signatures::lookup(name, s)?;
        let slots = signature.bind(args, s)?;
        if signature.name == "repeat" {
            return self.repeat(&slots, s);
        }
        let mut values = Args(vec![]);
        for (expr, param) in slots.into_iter().zip(&signature.params) {
            let item = match expr {
                Some(e) => (self.eval(e)?, e.span),
                None => values.default_for(signature, param.default.unwrap(), s)?,
            };
            values.0.push(item);
        }
        self.apply(signature.name, &values, s)
    }
    fn fold(&mut self, op: BooleanOp, mut a: usize, others: Vec<usize>, s: Span) -> Result<Value> {
        for b in others {
            a = self.push(Op::Boolean(op, a, b), s)?;
        }
        Ok(Body(a))
    }

    fn apply(&mut self, name: &str, args: &Args, s: Span) -> Result<Value> {
        let a = |i: usize| &args.0[i].0;
        let pos = |i: usize| args.0[i].1;
        let body = || a(0).body(pos(0));
        match name {
            "x" | "y" | "z" => {
                let &Num(n, u) = a(0) else {
                    return Err(type_error(pos(0), "number", a(0).label()));
                };
                let mut v = Vec3::ZERO;
                let axis = match name {
                    "x" => 0,
                    "y" => 1,
                    _ => 2,
                };
                v[axis] = n;
                Ok(Vector(v, u))
            }
            "move" | "instance" | "rotate" | "scale" => {
                let t = match name {
                    "move" | "instance" => Translate(a(1).vector(Length, pos(1))?),
                    "rotate" => Rotate(if matches!(a(1), Num(..)) {
                        Vec3::Z * a(1).number(Angle, pos(1))?
                    } else {
                        a(1).vector(Angle, pos(1))?
                    }),
                    _ => Scale(if matches!(a(1), Num(..)) {
                        Vec3::splat(a(1).number(Scalar, pos(1))?)
                    } else {
                        a(1).vector(Scalar, pos(1))?
                    }),
                };
                self.node(Op::Affine(body()?, t), s)
            }
            "chamfer" => self.node(
                Op::Chamfer(
                    body()?,
                    args.uint(1)?,
                    args.uint(2)?,
                    args.length(3)?,
                    args.length(4)?,
                ),
                s,
            ),
            "split" => self.node(Op::Split(body()?, args.uint(1)?, args.uint(2)?), s),
            "union" | "intersection" => {
                let mut items = a(0).bodies(pos(0))?.into_iter();
                let first = items
                    .next()
                    .ok_or_else(|| pos(0).error("nonempty body list"))?;
                self.fold(
                    if name == "union" { Union } else { Intersection },
                    first,
                    items.collect(),
                    s,
                )
            }
            "difference" => self.fold(Difference, body()?, tools(a(1), pos(1))?, s),
            "pick" => {
                let items = a(0).bodies(pos(0))?;
                let i = args.uint(1)? as usize;
                items.get(i).copied().map(Body).ok_or_else(|| {
                    pos(1).annotate(Diagnostic::new(
                        "index",
                        json!({"index":i,"length":items.len()}),
                        "list index out of bounds",
                    ))
                })
            }
            "row" | "ring" => {
                let root = body()?;
                let n = count(a(1), pos(1))?;
                let step = if name == "row" {
                    Some(a(2).vector(Length, pos(2))?)
                } else {
                    None
                };
                self.charge(n, s)?;
                let mut result = vec![root];
                for i in 1..n {
                    let t = match step {
                        Some(v) => Translate(v * i as f64),
                        None => Rotate(Vec3::Z * (360. * i as f64 / n as f64)),
                    };
                    result.push(self.push(Op::Affine(root, t), s)?);
                }
                Ok(list(result))
            }
            _ => self.node(Op::Shape(args.primitive(name, s)?), s),
        }
    }
}

fn tools(v: &Value, s: Span) -> Result<Vec<usize>> {
    match v {
        Body(i) => Ok(vec![*i]),
        List(_) => v.bodies(s),
        _ => Err(type_error(s, "body or list", v.label())),
    }
}

fn extend(out: &mut Vec<(Option<String>, usize)>, v: Value, s: Span) -> Result<()> {
    match v {
        Body(i) => out.push((None, i)),
        List(items) => out.extend(items),
        _ => return Err(type_error(s, "body or list", v.label())),
    }
    if out.len() > MAX_PARTS {
        return Err(s.annotate(Diagnostic::limit("items", MAX_PARTS)));
    }
    Ok(())
}

struct Args(Vec<(Value, Span)>);
impl Args {
    fn default_for(&self, signature: &Signature, key: &str, s: Span) -> Result<(Value, Span)> {
        if key == "origin" {
            return Ok((Vector(Vec3::ZERO, Length), s));
        }
        if let Some(i) = signature.params.iter().position(|p| p.key == key) {
            return self
                .0
                .get(i)
                .cloned()
                .ok_or_else(|| s.error("earlier default parameter"));
        }
        Ok((Value::literal(s, key, "")?, s))
    }
    fn length(&self, i: usize) -> Result<f64> {
        self.0[i].0.number(Length, self.0[i].1)
    }
    fn uint(&self, i: usize) -> Result<u32> {
        self.0[i].0.unsigned(self.0[i].1)
    }
    fn primitive(&self, name: &str, s: Span) -> Result<Primitive> {
        let l = |i| self.length(i);
        let n = |i| self.uint(i);
        Ok(match name {
            "box" => Cuboid {
                size: Vec3::new(l(0)?, l(1)?, l(2)?),
            },
            "cylinder" => Cylinder {
                radius: l(0)?,
                height: l(1)?,
                segments: n(2)?,
            },
            "cone" => Cone {
                radius: l(0)?,
                height: l(1)?,
                top: l(2)?,
                segments: n(3)?,
            },
            "sphere" => Sphere {
                radius: l(0)?,
                segments: n(1)?,
                rings: n(2)?,
            },
            "icosphere" => Icosphere {
                radius: l(0)?,
                level: n(1)?,
            },
            "capsule" => Capsule {
                radius: l(0)?,
                height: l(1)?,
                segments: n(2)?,
                rings: n(3)?,
            },
            "pipe" => Pipe {
                outer: l(0)?,
                inner: l(1)?,
                height: l(2)?,
                segments: n(3)?,
            },
            "torus" => Torus {
                major: l(0)?,
                minor: l(1)?,
                segments: n(2)?,
                rings: n(3)?,
            },
            _ => return Err(s.error("primitive")),
        })
    }
}
