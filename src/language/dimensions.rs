//! Affine hints for the first proposal. This limited algebra only describes
//! how changing a binding may move a plane. No tessellation, evaluation of
//! user scripts, or acceptance decisions. Fall back on measured samples when
//! a relation is not represented. The real compiler remains authoritative.
use super::{
    signatures,
    syntax::{Expr, ExprKind, Program},
    types::Value,
};
use std::collections::BTreeMap;

const N: usize = 16;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Form {
    k: f64,
    pub d: [f64; N],
}

impl Form {
    fn constant(x: f64) -> Self {
        Self {
            k: x,
            ..Self::default()
        }
    }
    fn fixed(&self) -> bool {
        self.d == [0.; N]
    }
    fn times(self, scale: f64) -> Self {
        Self {
            k: self.k * scale,
            d: self.d.map(|v| v * scale),
        }
    }
    fn plus(self, b: Self) -> Self {
        Self {
            k: self.k + b.k,
            d: std::array::from_fn(|i| self.d[i] + b.d[i]),
        }
    }
    fn pure(&self, i: usize) -> bool {
        self.k == 0.
            && self.d[i] != 0.
            && self.d.iter().enumerate().all(|(j, &d)| j == i || d == 0.)
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Dimensions {
    pub size: [Form; 3],
    pub center: [Form; 3],
}
impl Dimensions {
    /// A volume scales with the product of the three extents for boxes,
    /// spheres and cylinders at fixed topology. Used as an estimate only.
    pub fn power(&self, j: usize) -> Option<usize> {
        let mut exponent = 0;
        for f in &self.size {
            if f.pure(j) {
                exponent += 1;
            } else if f.d[j] != 0. {
                return None;
            }
        }
        (exponent != 0).then_some(exponent)
    }
}

#[derive(Clone)]
enum Hint {
    Num(Form),
    Vector(Box<[Form; 3]>),
    Shape(Box<Dimensions>),
}
use Hint::*;
impl Hint {
    fn num(self) -> Option<Form> {
        if let Num(f) = self { Some(f) } else { None }
    }
    fn vector(self) -> Option<[Form; 3]> {
        if let Vector(v) = self { Some(*v) } else { None }
    }
    fn shape(self) -> Option<Box<Dimensions>> {
        if let Shape(s) = self { Some(s) } else { None }
    }
    fn translate(self, v: [Form; 3]) -> Option<Self> {
        let mut s = self.shape()?;
        s.center = std::array::from_fn(|i| s.center[i].plus(v[i]));
        Some(Shape(s))
    }
}
type Env<'s> = BTreeMap<&'s str, Hint>;

fn hint(e: &Expr<'_>, env: &Env<'_>) -> Option<Hint> {
    use ExprKind::*;
    let num = |expr: &Expr<'_>| hint(expr, env)?.num();
    let value = match &e.kind {
        Number(raw, unit) => {
            let Value::Num(x, _) = Value::literal(e.span, raw, unit).ok()? else {
                return None;
            };
            Num(Form::constant(x))
        }
        Name(id) => env.get(id)?.clone(),
        Unary(op, x) => Num(num(x)?.times(if *op == '-' { -1. } else { 1. })),
        Binary('@', a, b) => hint(a, env)?.translate(hint(b, env)?.vector()?)?,
        Binary(op, a, b) => {
            let (x, y) = (num(a)?, num(b)?);
            Num(match op {
                '+' => x.plus(y),
                '-' => x.plus(y.times(-1.)),
                '*' if x.fixed() => y.times(x.k),
                '*' if y.fixed() => x.times(y.k),
                '/' if y.fixed() && y.k != 0. => x.times(y.k.recip()),
                _ => return None,
            })
        }
        Array(v) if v.len() == 3 => Vector(Box::new([num(&v[0])?, num(&v[1])?, num(&v[2])?])),
        Array(_) => return None,
        Call(name, args) => {
            let sig = signatures::lookup(name, e.span).ok()?;
            let a = sig.bind(args, e.span).ok()?;
            let n = |i: usize, default: Form| a[i].map_or(Some(default), num);
            let one = Form::constant(1.);
            let zero = [Form::default(); 3];
            let size = match sig.name {
                "box" => {
                    let w = n(0, one)?;
                    [w, n(1, w)?, n(2, w)?]
                }
                "cylinder" => {
                    let d = n(0, one)?.times(2.);
                    [d, d, n(1, Form::constant(2.))?]
                }
                "sphere" | "icosphere" => [n(0, one)?.times(2.); 3],
                "x" | "y" | "z" => {
                    let mut v = zero;
                    v[match sig.name {
                        "x" => 0,
                        "y" => 1,
                        _ => 2,
                    }] = num(a[0]?)?;
                    return Some(Vector(Box::new(v)));
                }
                "move" | "instance" => {
                    let v = match a[1] {
                        Some(x) => hint(x, env)?.vector()?,
                        None => zero,
                    };
                    return hint(a[0]?, env)?.translate(v);
                }
                _ => return None,
            };
            Shape(Box::new(Dimensions { size, center: zero }))
        }
    };
    Some(value)
}

#[derive(Debug, Default)]
pub(crate) struct Hints {
    named: BTreeMap<String, Box<Dimensions>>,
    whole: Option<Box<Dimensions>>,
}
impl Hints {
    pub fn get(&self, part: Option<&str>) -> Option<&Dimensions> {
        match part {
            Some(id) => self.named.get(id).map(Box::as_ref),
            None => self.whole.as_deref(),
        }
    }
    pub(super) fn collect(program: &Program<'_>, edits: &BTreeMap<&str, u16>) -> Self {
        let mut env = Env::new();
        for (name, _, expr) in &program.bindings {
            if let Some(bit) = edits.get(name) {
                let mut f = Form::default();
                f.d[bit.trailing_zeros() as usize] = 1.;
                env.insert(*name, Num(f));
            } else if let Some(value) = hint(expr, &env) {
                env.insert(*name, value);
            }
        }
        let mut out = Self::default();
        if let ExprKind::Call("parts", args) = &program.result.kind {
            for arg in args {
                if let (Some((id, _)), Some(Shape(s))) = (arg.label, hint(&arg.expr, &env)) {
                    out.named.insert(id.to_owned(), s);
                }
            }
            if args.len() == 1 {
                out.whole = out.named.values().next().cloned();
            }
        } else if let Some(Shape(s)) = hint(&program.result, &env) {
            out.whole = Some(s);
        }
        out
    }
}
