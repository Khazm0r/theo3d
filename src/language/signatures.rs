//! The editable "theo spec fn" lines are the source of truth for aliases,
//! argument names, order, required slots and defaults. They are embedded at
//! build time and never loaded from a path supplied in a modeling request.
use super::{
    Span,
    syntax::{Argument, Expr},
};
use crate::diagnostic::{Diagnostic, Result};
use serde_json::json;
use std::sync::OnceLock;

pub(crate) const SPEC: &str = include_str!("functions.txt");

pub(super) struct Param {
    pub key: &'static str,
    pub default: Option<&'static str>,
}

pub(super) struct Signature {
    pub name: &'static str,
    names: &'static str,
    pub params: Vec<Param>,
}
pub(super) fn all() -> &'static [Signature] {
    static TABLE: OnceLock<Vec<Signature>> = OnceLock::new();
    TABLE.get_or_init(|| {
        SPEC.lines()
            .filter(|l| !l.trim().is_empty())
            .map(|line| {
                let mut words = line.split_ascii_whitespace();
                assert_eq!(words.next(), Some("fn"));
                let names = words.next().unwrap();
                let name = names.split('|').next().unwrap();
                let params = words
                    .map(|s| {
                        let (key, default) =
                            s.split_once('=').map_or((s, None), |(k, d)| (k, Some(d)));
                        Param { key, default }
                    })
                    .collect();
                Signature {
                    name,
                    names,
                    params,
                }
            })
            .collect()
    })
}

pub(super) fn lookup(name: &str, span: Span) -> Result<&'static Signature> {
    all()
        .iter()
        .find(|f| f.names.split('|').any(|alias| alias == name))
        .ok_or_else(|| {
            span.annotate(Diagnostic::new(
                "function",
                json!({"name":name,"try":"theo spec fn"}),
                "unknown function",
            ))
        })
}

impl Signature {
    pub fn bind<'a, 's>(
        &self,
        args: &'s [Argument<'a>],
        span: Span,
    ) -> Result<Vec<Option<&'s Expr<'a>>>> {
        let error = |s: Span, why: &str, key: &str| {
            s.annotate(Diagnostic::new(
                "argument",
                json!({"fn":self.name,"why":why,"arg":key}),
                format!("{}: {why} argument {key}", self.name),
            ))
        };
        let mut slots = vec![None; self.params.len()];
        let mut named = false;
        for (i, arg) in args.iter().enumerate() {
            let (j, at) = if let Some((key, s)) = arg.label {
                named = true;
                let found = self
                    .params
                    .iter()
                    .position(|p| p.key == key)
                    .ok_or_else(|| error(s, "unknown", key))?;
                (found, s)
            } else {
                if named {
                    return Err(error(
                        arg.expr.span,
                        "positional after named",
                        &i.to_string(),
                    ));
                }
                if i >= slots.len() {
                    return Err(error(arg.expr.span, "extra", &i.to_string()));
                }
                (i, arg.expr.span)
            };
            if slots[j].replace(&arg.expr).is_some() {
                return Err(error(at, "duplicate", self.params[j].key));
            }
        }
        for (input, param) in slots.iter().zip(&self.params) {
            if input.is_none() && param.default.is_none() {
                return Err(error(span, "missing", param.key));
            }
        }
        Ok(slots)
    }
}
