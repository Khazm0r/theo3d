use super::{Result, error};
use std::collections::{BTreeMap, VecDeque};
use theo_geom::Vec3;

pub(super) fn ident(s: &str) -> Result<&str> {
    if s.len() > 48 || !theo_io::valid_id(s) {
        return Err(error(
            "use a 1..48 character name (letters, digits, _ or -)",
        ));
    }
    Ok(s)
}
pub(super) fn num(s: &str) -> Result<f64> {
    crate::model::real(s)
        .filter(|v| v.abs() <= 4_000_000.)
        .ok_or_else(|| {
            error(format!(
                "expected a finite number within +/-4000000, found {:.48}",
                s
            ))
        })
}
pub(super) fn count(s: &str, max: usize) -> Result<usize> {
    s.parse::<usize>()
        .ok()
        .filter(|n| (1..=max).contains(n))
        .ok_or_else(|| error(format!("expected a whole number in 1..{max}")))
}
pub(super) fn number_list<const N: usize>(s: &str) -> Result<[f64; N]> {
    let mut groups = s.split(',');
    let mut v = [0.; N];
    for x in &mut v {
        *x = num(groups
            .next()
            .ok_or_else(|| error(format!("expected {N} comma-separated numbers")))?)?;
    }
    if groups.next().is_some() {
        return Err(error(format!("expected {N} comma-separated numbers")));
    }
    Ok(v)
}
pub(super) fn xyz(raw: &str) -> Result<Vec3> {
    Ok(Vec3::from_array(number_list(raw)?))
}
pub(super) fn positive(x: f64) -> Result<f64> {
    if x < 0.00001 {
        return Err(error("dimension must be at least 0.00001 m"));
    }
    Ok(x)
}
pub(super) fn range(x: f64, lo: f64, hi: f64) -> Result<f64> {
    if !(lo..=hi).contains(&x) {
        return Err(error(format!("value must be in {lo}..{hi}")));
    }
    Ok(x)
}

#[derive(Clone, Default)]
pub(super) struct Words<'a> {
    pos: VecDeque<&'a str>,
    keys: BTreeMap<&'a str, &'a str>,
}
impl<'a> Words<'a> {
    pub fn parse(line: &'a str) -> Result<Self> {
        let mut w = Self::default();
        for x in line.split_ascii_whitespace() {
            if let Some((k, v)) = x.split_once('=') {
                if k.is_empty() || v.is_empty() || w.keys.insert(k, v).is_some() {
                    return Err(error(format!("missing or duplicate option {:.48}", k)));
                }
            } else {
                w.pos.push_back(x)
            }
        }
        Ok(w)
    }
    pub fn next(&mut self, needed: &str) -> Result<&'a str> {
        self.pos
            .pop_front()
            .ok_or_else(|| error(format!("expected {needed}")))
    }
    pub fn name(&mut self) -> Result<&'a str> {
        ident(self.next("a name")?)
    }
    pub fn point(&mut self) -> Result<Vec3> {
        xyz(self.next("a point x,y,z")?)
    }
    pub fn dim(&mut self) -> Result<f64> {
        positive(num(self.next("a positive number")?)?)
    }
    pub fn length(&mut self, max: usize) -> Result<usize> {
        count(self.next("a count")?, max)
    }
    pub fn pop(&mut self, k: &str) -> Option<&'a str> {
        self.keys.remove(k)
    }
    pub fn opt(&mut self, k: &str, otherwise: f64) -> Result<f64> {
        self.pop(k).map_or(Ok(otherwise), num)
    }
    pub fn size(&mut self, k: &str, otherwise: f64) -> Result<f64> {
        positive(self.opt(k, otherwise)?)
    }
    pub fn limited(&mut self, k: &str, otherwise: f64, lo: f64, hi: f64) -> Result<f64> {
        range(self.opt(k, otherwise)?, lo, hi).map_err(|e| e.detail("option", k))
    }
    pub fn n(&mut self, k: &str, default: usize, max: usize) -> Result<usize> {
        self.pop(k)
            .map_or(Ok(default), |s| count(s, max))
            .map_err(|e| e.detail("option", k))
    }
    pub fn vector(&mut self, k: &str, default: Vec3) -> Result<Vec3> {
        self.pop(k).map_or(Ok(default), xyz)
    }
    pub fn flag(&mut self, k: &str) -> Result<bool> {
        match self.pop(k) {
            None | Some("false" | "0") => Ok(false),
            Some("true" | "1") => Ok(true),
            _ => Err(error(format!("{k} needs true or false"))),
        }
    }
    pub fn has(&self) -> bool {
        !self.pos.is_empty()
    }
    pub fn finish(self) -> Result<()> {
        if let Some(s) = self
            .pos
            .front()
            .copied()
            .or_else(|| self.keys.keys().next().copied())
        {
            return Err(error(format!("unexpected argument {:.48}", s)));
        }
        Ok(())
    }
}
/// An independent random stream for each named model and scatter operation.
pub(super) fn seed(s: &str, start: u32) -> u32 {
    s.bytes().fold(start ^ 0x811c9dc5, |h, x| {
        (h ^ u32::from(x)).wrapping_mul(0x01000193)
    })
}
pub(super) struct Rng(pub u32);
impl Rng {
    pub fn unit(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e3779b9);
        let mut x = self.0;
        x = (x ^ (x >> 16)).wrapping_mul(0x21f0aaad);
        x = (x ^ (x >> 15)).wrapping_mul(0x735a2d97);
        ((x ^ (x >> 15)) as f64 + 0.5) / 4294967296.
    }
    pub fn between(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.unit()
    }
    pub fn pick<'a>(&mut self, choices: &'a str) -> &'a str {
        let n = choices.bytes().filter(|c| *c == b'/').count() + 1;
        choices
            .split('/')
            .nth((self.unit() * n as f64) as usize)
            .unwrap_or(choices)
    }
}
