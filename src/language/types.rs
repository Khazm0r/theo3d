//! Arithmetic and dimensional checks. Only parameter slots allow bare
//! lengths (metres) and angles (degrees). Arithmetic does not erase units.
use super::Span;
use crate::{
    diagnostic::{Diagnostic, Result},
    model::real,
};
use serde_json::json;
use theo_geom::Vec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Unit {
    Scalar,
    Length,
    Angle,
}
use Unit::*;

impl Unit {
    pub fn name(self) -> &'static str {
        match self {
            Scalar => "scalar",
            Length => "length",
            Angle => "angle",
        }
    }
    fn vector(self) -> &'static str {
        match self {
            Scalar => "vector",
            Length => "length vector",
            Angle => "angle vector",
        }
    }
    fn accepts(self, source: Self) -> bool {
        source == self || source == Scalar
    }
}

#[derive(Clone, Debug)]
pub(super) enum Value {
    Num(f64, Unit),
    Vector(Vec3, Unit),
    Body(usize),
    List(Vec<(Option<String>, usize)>),
}
use Value::*;

pub(super) fn type_error(span: Span, expected: &str, found: &str) -> Diagnostic {
    span.annotate(Diagnostic::new(
        "type",
        json!({"need":expected,"got":found}),
        format!("expected {expected}, found {found}"),
    ))
}
fn arithmetic(span: Span, reason: &str) -> Diagnostic {
    span.annotate(Diagnostic::new("arithmetic", json!({"why":reason}), reason))
}
fn checked(span: Span, value: f64, nonzero: bool) -> Result<f64> {
    if !value.is_finite() {
        return Err(arithmetic(span, "overflow"));
    }
    if value == 0. && nonzero {
        return Err(arithmetic(span, "underflow"));
    }
    Ok(value)
}
impl Value {
    pub fn literal(span: Span, raw: &str, unit: &str) -> Result<Self> {
        let v = real(raw).ok_or_else(|| span.error("representable number"))?;
        let (x, u) = match unit {
            "" => (v, Scalar),
            "m" => (v, Length),
            "cm" => (v / 100., Length),
            "mm" => (v / 1000., Length),
            "deg" | "°" => (v, Angle),
            "rad" => (v.to_degrees(), Angle),
            _ => {
                return Err(span.annotate(Diagnostic::new(
                    "unit",
                    json!({"got":unit,"need":"mm cm m deg rad °"}),
                    "unknown unit",
                )));
            }
        };
        Ok(Num(checked(span, x, v != 0.)?, u))
    }
    pub fn label(&self) -> &'static str {
        match self {
            Num(_, u) => u.name(),
            Vector(_, u) => u.vector(),
            Body(_) => "body",
            List(_) => "list",
        }
    }
    pub fn number(&self, want: Unit, s: Span) -> Result<f64> {
        match self {
            Num(v, u) if want.accepts(*u) => Ok(*v),
            _ => Err(type_error(s, want.name(), self.label())),
        }
    }
    pub fn vector(&self, want: Unit, s: Span) -> Result<Vec3> {
        match self {
            Vector(v, u) if want.accepts(*u) => Ok(*v),
            _ => Err(type_error(s, want.vector(), self.label())),
        }
    }
    pub fn unsigned(&self, s: Span) -> Result<u32> {
        let n = self.number(Scalar, s)?;
        if n.fract() != 0. || !(0. ..=f64::from(u32::MAX)).contains(&n) {
            return Err(s.annotate(Diagnostic::new(
                "integer",
                json!({"got":n,"need":"u32"}),
                "expected a nonnegative integer",
            )));
        }
        Ok(n as u32)
    }
    pub fn body(&self, s: Span) -> Result<usize> {
        if let Body(i) = self {
            Ok(*i)
        } else {
            Err(type_error(s, "body", self.label()))
        }
    }
    pub fn bodies(&self, s: Span) -> Result<Vec<usize>> {
        if let List(parts) = self {
            Ok(parts.iter().map(|(_, i)| *i).collect())
        } else {
            Err(type_error(s, "body list", self.label()))
        }
    }
    pub fn unary(self, span: Span, op: char) -> Result<Self> {
        let sign = if op == '-' { -1. } else { 1. };
        match self {
            Num(n, u) => Ok(Num(n * sign, u)),
            Vector(v, u) => Ok(Vector(v * sign, u)),
            _ => Err(type_error(span, "number or vector", self.label())),
        }
    }
    pub fn binary(&self, op: char, r: &Self, s: Span) -> Result<Self> {
        let error = || {
            type_error(
                s,
                "compatible operands",
                &format!("{} {op} {}", self.label(), r.label()),
            )
        };
        let combine = |u: Unit, v: Unit| match (op, u, v) {
            ('+' | '-', a, b) if a == b => Ok(a),
            ('*', Scalar, u) | ('*' | '/', u, Scalar) => Ok(u),
            ('/', a, b) if a == b => Ok(Scalar),
            _ => Err(error()),
        };
        let eval = |a: f64, b: f64| match op {
            '+' => checked(s, a + b, false),
            '-' => checked(s, a - b, false),
            '*' => checked(s, a * b, a != 0. && b != 0.),
            '/' if b == 0. => Err(arithmetic(s, "division by zero")),
            '/' => checked(s, a / b, a != 0.),
            _ => Err(error()),
        };
        let vector = |a: Vec3, b: Vec3| {
            Ok::<Vec3, Diagnostic>(Vec3::new(eval(a.x, b.x)?, eval(a.y, b.y)?, eval(a.z, b.z)?))
        };
        match (self, r) {
            (&Num(a, u), &Num(b, v)) => {
                let unit = combine(u, v)?;
                Ok(Num(eval(a, b)?, unit))
            }
            (&Vector(a, u), &Vector(b, v)) if matches!(op, '+' | '-') => {
                let unit = combine(u, v)?;
                Ok(Vector(vector(a, b)?, unit))
            }
            (&Num(a, u), &Vector(b, v)) if op == '*' => {
                let unit = combine(u, v)?;
                Ok(Vector(vector(Vec3::splat(a), b)?, unit))
            }
            (&Vector(a, u), &Num(b, v)) if matches!(op, '*' | '/') => {
                let unit = combine(u, v)?;
                Ok(Vector(vector(a, Vec3::splat(b))?, unit))
            }
            _ => Err(error()),
        }
    }

    pub fn triple(values: &[(Self, Span)], span: Span) -> Result<Self> {
        if values.len() != 3 {
            return Err(span.error("three vector components or a body list"));
        }
        let mut unit = None;
        let mut v = Vec3::ZERO;
        for (i, (value, s)) in values.iter().enumerate() {
            let Num(number, u) = value else {
                return Err(type_error(*s, "number", value.label()));
            };
            if *number != 0. || *u != Scalar {
                let expected = *unit.get_or_insert(*u);
                if expected != *u {
                    return Err(type_error(*s, expected.name(), u.name()));
                }
            }
            v[i] = *number;
        }
        Ok(Vector(v, unit.unwrap_or(Scalar)))
    }
}
