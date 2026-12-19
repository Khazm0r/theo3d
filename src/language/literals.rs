//! Locate top-level, ungrouped numeric bindings with the v3 parser. No
//! text search, interpolation, or compilation of replacement expressions.
use super::{
    MAX_BYTES,
    syntax::{self, ExprKind},
};
use crate::diagnostic::{Diagnostic, Result};
use crate::model;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug)]
pub(crate) struct Literal {
    pub at: usize,
    pub end: usize,
    pub sign_gap: String,
    pub unit: String,
    pub value: f64,
    pub line: usize,
    pub col: usize,
}

pub(crate) fn literals<'a>(
    text: &str,
    names: impl Iterator<Item = &'a str>,
) -> Result<BTreeMap<String, Literal>> {
    if text.len() > MAX_BYTES {
        return Err(Diagnostic::limit("v3 bytes", MAX_BYTES));
    }
    let names = names.collect::<BTreeSet<_>>();
    let mut found = BTreeMap::new();
    for (name, span, expr) in syntax::parse(text)?.bindings {
        if !names.contains(name) {
            continue;
        }
        if found.contains_key(name) {
            return Err(span.annotate(Diagnostic::new(
                "edit",
                json!({"name":name}),
                "ambiguous binding",
            )));
        }
        let fail = || {
            expr.span.annotate(Diagnostic::new(
                "edit",
                json!({"name":name}),
                "edit needs one plain, optionally signed number with its original unit",
            ))
        };
        let at = expr.span.at;
        let (num, negative, gap) = match &expr.kind {
            ExprKind::Unary(sign, body) if text[at..].starts_with(*sign) => {
                (body.as_ref(), *sign == '-', &text[at + 1..body.span.at])
            }
            _ => (&expr, false, ""),
        };
        let ExprKind::Number(raw, unit) = num.kind else {
            return Err(fail());
        };
        if num.span.end - num.span.at != raw.len() + unit.len() || !gap.trim().is_empty() {
            return Err(fail());
        }
        let x = model::real(raw).ok_or_else(fail)?;
        found.insert(
            name.to_owned(),
            Literal {
                at,
                end: num.span.end - unit.len(),
                sign_gap: gap.to_owned(),
                unit: unit.to_owned(),
                value: if negative { -x } else { x },
                line: expr.span.line,
                col: expr.span.col,
            },
        );
    }
    for name in names {
        if !found.contains_key(name) {
            return Err(Diagnostic::new(
                "edit",
                json!({"name":name}),
                "missing top-level numeric binding",
            ));
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_spans_and_no_implicit_expression_edits() {
        let s = "# w=6\nv3;let äußer=−1mm;w=- 3.5e0cm;z=w*2;b(z)".replace('−', "-");
        let p = literals(&s, ["w", "äußer"].into_iter()).unwrap();
        assert_eq!(p["w"].value, -3.5);
        assert_eq!(&s[p["w"].at..p["w"].end], "- 3.5e0");
        assert_eq!(p["w"].unit, "cm");
        assert_eq!(p["äußer"].value, -1.);
        assert!(literals(&s, ["z"].into_iter()).is_err());
        for v in ["(1)", "-(2mm)", "--1", "1+0", "1e-999", "1;w=1"] {
            assert!(
                literals(&format!("v3;w={v};b(w)"), ["w"].into_iter()).is_err(),
                "{v}"
            );
        }
    }
}
