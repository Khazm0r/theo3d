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
    numbers(s, num)
}
fn numbers<const N: usize>(s: &str, read: impl Fn(&str) -> Result<f64>) -> Result<[f64; N]> {
    let mut groups = s.split(',');
    let mut v = [0.; N];
    for x in &mut v {
        *x = read(
            groups
                .next()
                .ok_or_else(|| error(format!("expected {N} comma-separated numbers")))?,
        )?;
    }
    if groups.next().is_some() {
        return Err(error(format!("expected {N} comma-separated numbers")));
    }
    Ok(v)
}
/// The unit of the lengths written in a script. Everything behind the parser
/// stays metric. Angles, factors, counts and JSON values never change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Unit {
    #[default]
    Metre,
    Centimetre,
}
impl Unit {
    pub fn parse(s: &str) -> Result<Self> {
        match s {
            "m" => Ok(Self::Metre),
            "cm" => Ok(Self::Centimetre),
            _ => Err(error("use unit m or unit cm")),
        }
    }
    pub fn metres(self) -> f64 {
        match self {
            Self::Metre => 1.,
            Self::Centimetre => 0.01,
        }
    }
    pub fn len(self, s: &str) -> Result<f64> {
        let x = num(s)?;
        Ok(match self {
            Self::Metre => x,
            // Shift the decimal exponent of the text. 14.3 cm is then the
            // same f64 as .143 m, so both spellings build equal files.
            Self::Centimetre if !s.contains(['e', 'E']) => num(&format!("{s}e-2"))?,
            Self::Centimetre => x / 100.,
        })
    }
    pub fn list<const N: usize>(self, s: &str) -> Result<[f64; N]> {
        numbers(s, |x| self.len(x))
    }
    pub fn xyz(self, s: &str) -> Result<Vec3> {
        Ok(Vec3::from_array(self.list(s)?))
    }
    /// A position. Without a third number it lies at height 0.
    pub fn place(self, s: &str) -> Result<Vec3> {
        if s.matches(',').count() == 1 {
            let [x, y] = self.list(s)?;
            return Ok(Vec3::new(x, y, 0.));
        }
        self.xyz(s).map_err(|e| {
            if s.matches(',').count() == 2 {
                e
            } else {
                error("expected a position x,y or x,y,z")
            }
        })
    }
    /// Rewrite an option of a model, asset or placement line for a block in
    /// metres. Options without a length stay as they are.
    pub fn metric(self, key: &str, value: &str) -> Result<String> {
        if self == Self::Metre {
            return Ok(value.to_owned());
        }
        Ok(match key {
            "at" => {
                let [x, y, z] = self.place(value)?.to_array();
                format!("{x},{y},{z}")
            }
            "spacing" | "span" | "height" | "thickness" | "size" => self.len(value)?.to_string(),
            "lod" => value
                .split(',')
                .map(|pair| match pair.split_once('@') {
                    Some((n, d)) => Ok(format!("{n}@{}", self.len(d)?)),
                    None => Ok(pair.to_owned()),
                })
                .collect::<Result<Vec<_>>>()?
                .join(","),
            _ => value.to_owned(),
        })
    }
    pub fn show(self, x: f64) -> f64 {
        match self {
            Self::Metre => x,
            Self::Centimetre => (x * 1e8).round() / 1e6,
        }
    }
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
    pub unit: Unit,
}
impl<'a> Words<'a> {
    pub fn parse(line: &'a str, unit: Unit) -> Result<Self> {
        let mut w = Self {
            unit,
            ..Self::default()
        };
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
        self.unit.xyz(self.next("a point x,y,z")?)
    }
    pub fn place(&mut self) -> Result<Vec3> {
        self.unit.place(self.next("a position x,y,z")?)
    }
    /// A positive length. Use amount for a number without a unit.
    pub fn dim(&mut self) -> Result<f64> {
        positive(self.unit.len(self.next("a positive number")?)?)
    }
    pub fn amount(&mut self) -> Result<f64> {
        positive(num(self.next("a positive number")?)?)
    }
    pub fn length(&mut self, max: usize) -> Result<usize> {
        count(self.next("a count")?, max)
    }
    pub fn pop(&mut self, k: &str) -> Option<&'a str> {
        self.keys.remove(k)
    }
    /// Preset an option the line does not name.
    pub fn usual(&mut self, k: &'a str, v: &'a str) {
        self.keys.entry(k).or_insert(v);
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
    // Options holding a length. Defaults and limits are given in metres.
    pub fn len(&mut self, k: &str, otherwise: f64) -> Result<f64> {
        let unit = self.unit;
        self.pop(k).map_or(Ok(otherwise), |s| unit.len(s))
    }
    pub fn size_len(&mut self, k: &str, otherwise: f64) -> Result<f64> {
        positive(self.len(k, otherwise)?)
    }
    pub fn limited_len(&mut self, k: &str, otherwise: f64, lo: f64, hi: f64) -> Result<f64> {
        let x = self.len(k, otherwise)?;
        range(x, lo, hi).map_err(|_| {
            let [lo, hi] = [lo, hi].map(|v| self.unit.show(v));
            error(format!("value must be in {lo}..{hi}")).detail("option", k)
        })
    }
    pub fn n(&mut self, k: &str, default: usize, max: usize) -> Result<usize> {
        self.pop(k)
            .map_or(Ok(default), |s| count(s, max))
            .map_err(|e| e.detail("option", k))
    }
    /// Angles and directions.
    /// A count that may also be zero.
    pub fn whole(&mut self, k: &str, default: usize, max: usize) -> Result<usize> {
        self.pop(k)
            .map_or(Ok(default), |s| match s {
                "0" => Ok(0),
                _ => count(s, max),
            })
            .map_err(|e| e.detail("option", k))
    }
    pub fn vector(&mut self, k: &str, default: Vec3) -> Result<Vec3> {
        self.pop(k).map_or(Ok(default), |s| Unit::Metre.xyz(s))
    }
    pub fn position(&mut self, k: &str, default: Vec3) -> Result<Vec3> {
        let unit = self.unit;
        self.pop(k).map_or(Ok(default), |s| unit.place(s))
    }
    pub fn flag(&mut self, k: &str) -> Result<bool> {
        Ok(self.switch(k)?.unwrap_or(false))
    }
    /// A flag that also tells whether it was given.
    pub fn switch(&mut self, k: &str) -> Result<Option<bool>> {
        match self.pop(k) {
            None => Ok(None),
            Some("false" | "0") => Ok(Some(false)),
            Some("true" | "1") => Ok(Some(true)),
            _ => Err(error(format!("{k} needs true or false"))),
        }
    }
    pub fn has_key(&self, k: &str) -> bool {
        self.keys.contains_key(k)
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
#[derive(Clone)]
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
