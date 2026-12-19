//! Conservative data flow for v3 parameters. Never evaluate an expression
//! here. A direct named output can be narrowed to the values used to build
//! it. For generated outputs and picture goals retain the complete scene,
//! since even an unrelated object could obscure another one.
use super::{
    Span, signatures,
    syntax::{self, Expr, ExprKind},
};
use crate::diagnostic::Result;
use std::collections::{BTreeMap, BTreeSet};

type Mask = u16;

#[derive(Default, Debug)]
pub(crate) struct Influence {
    pub hints: super::dimensions::Hints,
    scene: Mask,
    parts: BTreeMap<String, Mask>,
    sites: Vec<(Span, Mask)>,
    masks: BTreeMap<(usize, usize), Mask>,
    fields: BTreeMap<(usize, usize), BTreeMap<&'static str, Mask>>,
}

impl Influence {
    pub fn parse<'a>(source: &str, names: impl Iterator<Item = &'a str>) -> Result<Self> {
        let mut map = Self::default();
        let edits = names
            .enumerate()
            .map(|(i, name)| (name, 1_u16 << i))
            .collect::<BTreeMap<_, _>>();
        if edits.is_empty() {
            return Ok(map);
        }
        let program = syntax::parse(source)?;
        map.hints = super::dimensions::Hints::collect(&program, &edits);
        let mut env = BTreeMap::new();
        let mut aliases = BTreeMap::new();
        for (name, _, expr) in &program.bindings {
            let from = map.record(expr, &env);
            let mask = edits.get(name).copied().unwrap_or(from);
            env.insert(*name, mask);
            aliases.insert(*name, expr);
            if mask != from {
                map.sites.push((expr.span, mask));
            }
        }
        map.scene = map.record(&program.result, &env);
        // Follow only list concatenation and plain aliases. Never guess a
        // label across an operator that might transform or reorder a list.
        let mut seen = BTreeSet::new();
        let mut pending = vec![&program.result];
        while let Some(expr) = pending.pop() {
            match &expr.kind {
                ExprKind::Array(items) => pending.extend(items),
                ExprKind::Name(n) if seen.insert(*n) => {
                    if let Some(e) = aliases.get(n) {
                        pending.push(e);
                    }
                }
                ExprKind::Call("parts", args) => {
                    for arg in args {
                        if let Some((id, _)) = arg.label {
                            let s = arg.expr.span;
                            let mask = map.masks.get(&(s.at, s.end)).copied().unwrap_or(map.scene);
                            *map.parts.entry(id.to_owned()).or_default() |= mask;
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(map)
    }
    fn record(&mut self, e: &Expr<'_>, env: &BTreeMap<&str, Mask>) -> Mask {
        use ExprKind::*;
        let m = match &e.kind {
            Number(..) => 0,
            Name(n) => env.get(n).copied().unwrap_or(0),
            Unary(_, e) => self.record(e, env),
            Binary(_, a, b) => self.record(a, env) | self.record(b, env),
            Call(name, args) => {
                let sig = signatures::lookup(name, e.span).ok();
                let mut m = 0;
                for (i, arg) in args.iter().enumerate() {
                    let bits = self.record(&arg.expr, env);
                    m |= bits;
                    if let Some(param) = sig.and_then(|s| match arg.label {
                        Some((key, _)) => s.params.iter().find(|p| p.key == key),
                        None => s.params.get(i),
                    }) {
                        self.fields
                            .entry((e.span.at, e.span.end))
                            .or_default()
                            .insert(param.key, bits);
                    }
                }
                m
            }
            Array(items) => items.iter().fold(0, |bits, e| bits | self.record(e, env)),
        };
        self.sites.push((e.span, m));
        self.masks.insert((e.span.at, e.span.end), m);
        m
    }
    pub fn affects(&self, part: Option<&str>, i: usize) -> bool {
        let mask = part
            .and_then(|id| self.parts.get(id))
            .copied()
            .unwrap_or(self.scene);
        mask & (1 << i) != 0
    }
    pub fn near(&self, at: usize, end: usize, field: Option<&str>, i: usize) -> bool {
        if let Some(m) = field.and_then(|k| self.fields.get(&(at, end))?.get(k)) {
            return *m & (1 << i) != 0;
        }
        // Postorder puts the smallest enclosing expression first.
        self.sites
            .iter()
            .find(|(s, m)| *m != 0 && s.at <= at && s.end >= end)
            .is_some_and(|(_, m)| *m & (1 << i) != 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn follows_aliases_without_treating_comments_or_labels_as_variables() {
        let src = "v3;w=1;h=2;d=3;t=w*h;bob=b(t);b1=parts(d=bob,L=b(h));[b1,parts(R=b(1))] # d";
        let a = Influence::parse(src, ["w", "h", "d"].into_iter()).unwrap();
        for (id, m) in [
            (Some("d"), 3),
            (Some("L"), 2),
            (Some("R"), 0),
            (None, 3),
            (Some("p2"), 3),
        ] {
            for i in 0..3 {
                assert_eq!(a.affects(id, i), m & (1 << i) != 0);
            }
        }
        let at = src.find("b(h)").unwrap();
        assert!(a.near(at, at + 4, None, 1));
        assert!(!a.near(at, at + 4, None, 0));
    }
}
