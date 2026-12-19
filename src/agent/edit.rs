//! Edits use integer grid indices. Write the decimal represented by that
//! index, never a repeated floating-point addition to the last draft.
use crate::diagnostic::{Diagnostic, Result};
use crate::document::value::Real;
use crate::language::{self, Literal};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub type Position = Vec<u32>;
pub type Rules = BTreeMap<String, [Real; 3]>;

#[derive(Debug)]
pub struct Knob {
    pub name: String,
    pub site: Literal,
    pub start: u32,
    pub last: u32,
    base: i128,
    stride: i128,
    digits: usize,
}

fn decimals(x: f64) -> usize {
    x.to_string()
        .split_once('.')
        .map_or(0, |(_, tail)| tail.len())
}

impl Knob {
    fn new(name: String, site: Literal, grid: [f64; 3]) -> Result<Self> {
        let [lo, hi, step] = grid;
        let nums = [lo, hi, step, site.value];
        let digits = nums.into_iter().map(decimals).max().unwrap();
        let bad = || {
            Diagnostic::new(
                "grid",
                json!({"name":name,"at":site.at,"line":site.line,"col":site.col}),
                "expected aligned [low,high,step], including current value, 1..1000000 intervals, at most 12 decimal places",
            )
        };
        if digits > 12
            || lo >= hi
            || step <= 0.
            || nums.iter().any(|x| !x.is_finite() || x.abs() > 1e9)
            || step <= lo.abs().max(hi.abs()) * f64::EPSILON
        {
            return Err(bad());
        }
        let scaled = |x: f64| -> Result<i128> {
            format!("{x:.digits$}")
                .replace('.', "")
                .parse()
                .map_err(|_| bad())
        };
        let base = scaled(lo)?;
        let stride = scaled(step)?;
        let index = |x: f64| -> Result<u32> {
            let v = scaled(x)? - base;
            if stride == 0 || v % stride != 0 {
                return Err(bad());
            }
            u32::try_from(v / stride).map_err(|_| bad())
        };
        let last = index(hi)?;
        let start = index(site.value)?;
        if !(1..=1_000_000).contains(&last) || start > last {
            return Err(bad());
        }
        Ok(Self {
            name,
            site,
            base,
            stride,
            digits,
            last,
            start,
        })
    }
    fn literal(&self, tick: u32) -> String {
        let n = self.base + self.stride * i128::from(tick);
        let mut s = format!("{:0width$}", n.abs(), width = self.digits + 1);
        if self.digits > 0 {
            s.insert(s.len() - self.digits, '.');
            s.truncate(s.trim_end_matches('0').trim_end_matches('.').len());
        }
        if n < 0 {
            s.insert(0, '-');
        }
        s
    }
    pub fn value(&self, tick: u32) -> f64 {
        self.literal(tick).parse().expect("bounded decimal")
    }
    pub fn step(&self) -> f64 {
        self.stride as f64 / 10u64.pow(self.digits as u32) as f64
    }
    pub fn metres_per_tick(&self) -> f64 {
        self.step()
            * match self.site.unit.as_str() {
                "mm" => 0.001,
                "cm" => 0.01,
                _ => 1.,
            }
    }
}

/// Source order determines order of replacement, independent of JSON key order.
pub fn parse(source: &str, rules: &Rules) -> Result<Vec<Knob>> {
    if rules.is_empty() {
        return Ok(vec![]);
    }
    let found = language::literals(source, rules.keys().map(String::as_str))?;
    let mut knobs = Vec::new();
    for (name, site) in found {
        let grid = rules[&name].map(|r| r.0);
        knobs.push(Knob::new(name, site, grid)?);
    }
    knobs.sort_by_key(|k| k.site.at);
    Ok(knobs)
}
pub fn apply(source: &str, knobs: &[Knob], p: &[u32]) -> String {
    let mut s = String::with_capacity(source.len());
    let mut last = 0;
    for (k, &tick) in knobs.iter().zip(p) {
        if tick == k.start {
            continue;
        }
        s.push_str(&source[last..k.site.at]);
        let literal = k.literal(tick);
        let digits = literal.strip_prefix('-').map_or(literal.as_str(), |tail| {
            s.push('-');
            tail
        });
        s.push_str(&k.site.sign_gap);
        s.push_str(digits);
        last = k.site.end;
    }
    s.push_str(&source[last..]);
    s
}
pub fn values(knobs: &[Knob], pos: &[u32], from: Option<&[u32]>) -> Value {
    let mut out = json!({});
    for (i, k) in knobs.iter().enumerate() {
        if from.is_none_or(|old| old[i] != pos[i]) {
            out[&k.name] = json!(k.value(pos[i]));
        }
    }
    out
}
pub fn locations(knobs: &[Knob]) -> Value {
    Value::Array(
        knobs
            .iter()
            .map(|k| {
                json!({
                    "name":k.name,"unit":k.site.unit,"at":k.site.at,"end":k.site.end,
                    "line":k.site.line,"col":k.site.col,"start":k.site.value,
                    "grid":[k.value(0),k.value(k.last),k.step()]
                })
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_numeric_spans_change() {
        let src = "# unverändert −1e2mm\r\nv3;z0=- 1e2mm;let a=.3;f=z0*a;b(f)";
        let rules: Rules = serde_json::from_str(r#"{"a":[0,1,0.1],"z0":[-100,100,1]}"#).unwrap();
        let k = parse(src, &rules).unwrap();
        assert_eq!(apply(src, &k, &[0, 3]), src);
        assert_eq!(
            apply(src, &k, &[121, 7]),
            "# unverändert −1e2mm\r\nv3;z0= 21mm;let a=0.7;f=z0*a;b(f)"
        );
        assert_eq!(k[0].value(32), -68.);
        assert_eq!(k[1].literal(10), "1");
        assert_eq!(k[1].literal(0), "0");
    }
    #[test]
    fn bad_grids_fail_closed() {
        for g in [
            "[1,2,0]",
            "[3,1,1]",
            "[1,2,0.3]",
            "[0,2,2]",
            "[1,3,1e-10]",
            "[2,5,1]",
            "[-3,0,1]",
            "[0,0,1]",
        ] {
            let rules: Rules = serde_json::from_str(&format!(r#"{{"w":{g}}}"#)).unwrap();
            assert!(parse("v3;w=1;b(w)", &rules).is_err(), "{g}");
        }
    }
}
