//! `land=` of a ground line and `where=` of scattered things.
use super::*;
use crate::generate::land::{KINDS, Land};

/// One word: the kind, then its numbers in metres.
pub(in crate::script) fn read(word: &str) -> Result<Land> {
    let bad = || error("use land=desert:width,depth,tall,clear,seed").detail("option", "land");
    let (kind, list) = word.split_once(':').ok_or_else(bad)?;
    let kind = ground::one_of("land", kind, &KINDS)?;
    let v: Vec<f64> = list.split(',').map(num).collect::<Result<_>>()?;
    if v.len() != 5 && v.len() != 8 || !(0.0..=f64::from(u32::MAX)).contains(&v[4]) {
        return Err(bad());
    }
    let mut land =
        json!({"kind":kind,"size":[v[0],v[1]],"tall":v[2],"clear":v[3],"seed":v[4] as u32});
    if v.len() == 8 {
        land["shore"] = json!(v[5..]);
    }
    let land: Land = serde_json::from_value(land).map_err(|_| bad())?;
    land.check()?;
    Ok(land)
}
/// The same word for a ground line.
pub(in crate::script) fn word(land: &Land) -> String {
    let mut v = vec![land.size[0], land.size[1], land.tall, land.clear];
    v.push(f64::from(land.seed));
    if land.shore != [0.; 3] {
        v.extend(land.shore);
    }
    let kind = json!(land.kind);
    let list: Vec<_> = v.iter().map(f64::to_string).collect();
    format!("{}:{}", kind.as_str().unwrap_or(""), list.join(","))
}

/// Places for scattered things.
#[derive(Clone, Copy, PartialEq)]
pub(in crate::script) enum On {
    /// Out of the water, which is usual.
    Dry,
    /// Dry and nearly level.
    Flat,
    /// Steep ground.
    Slope,
    /// Up to a knee deep in standing water, and its edge.
    Shallow,
    /// Under water.
    Water,
    /// The strip along the edge of the water.
    Shore,
    /// The second soil: gravel of a desert, sand of a coast, old lava.
    Patch,
    /// Everything but the second soil.
    Main,
    /// Where a sea leaves what it carried.
    Strand,
    Any,
}
const PLACES: [&str; 10] = [
    "dry", "flat", "slope", "shallow", "water", "shore", "patch", "main", "strand", "any",
];
impl On {
    pub fn read(word: &str) -> Result<Self> {
        let word = ground::one_of("where", word, &PLACES)?;
        Ok(match word {
            "dry" => Self::Dry,
            "flat" => Self::Flat,
            "slope" => Self::Slope,
            "shallow" => Self::Shallow,
            "water" => Self::Water,
            "shore" => Self::Shore,
            "patch" => Self::Patch,
            "main" => Self::Main,
            "strand" => Self::Strand,
            _ => Self::Any,
        })
    }
}

/// A landscape and the distance of the samples of its ground.
pub(in crate::script) struct Known {
    pub land: Land,
    pub cell: f64,
}
impl Known {
    pub fn suits(&self, on: On, x: f64, y: f64) -> bool {
        if on == On::Any {
            return true;
        }
        // Of a coast the sea itself keeps things away from its water.
        let h = self.land.height(x, y, self.cell);
        let above = self.land.level().map_or(9., |z| h - z);
        let steep = || {
            let d = 0.5 * self.cell.max(1.);
            let h = |x, y| self.land.height(x, y, self.cell);
            let [a, b] = [h(x + d, y) - h(x - d, y), h(x, y + d) - h(x, y - d)];
            a.hypot(b) / (2. * d)
        };
        let patch = || self.land.place(x, y, self.cell, 0.5, 0.5).soils[0];
        match on {
            On::Strand => {
                let [shore, beach, _] = self.land.shore;
                let inland = shore + self.land.bay(x) - y;
                beach > 0. && (0.35 * beach..0.95 * beach).contains(&inland)
            }
            On::Shallow => (-0.55..0.06).contains(&above),
            On::Water => above < -0.1,
            On::Shore => (-0.12..0.3).contains(&above),
            _ if above < 0.12 => false,
            On::Flat => steep() < 0.22,
            On::Slope => steep() > 0.4,
            On::Patch => patch() > 0.55 && steep() < 0.8,
            On::Main => patch() < 0.35,
            _ => true,
        }
    }
}

/// The landscape of the ground line, before all placements. A wrong line is
/// reported later.
pub(super) fn find(source: &super::super::catalog::Source<'_>) -> Option<Known> {
    let text = source.text.trim_start_matches('\u{feff}');
    let mut unit = Unit::default();
    let mut inside = false;
    for s in text.lines() {
        let (cmd, tail) = split(s.split('#').next().unwrap_or("").trim());
        match cmd {
            "model" => inside = true,
            "end" => inside = false,
            "unit" if !inside => unit = Unit::parse(tail).unwrap_or(unit),
            "ground" if !inside && tail.contains("land") => {
                let ground: Value = if tail.starts_with('{') {
                    serde_json::from_str(tail).ok()?
                } else {
                    ground::settings(&mut Words::parse(tail, unit).ok()?).ok()?
                };
                return Some(Known {
                    land: serde_json::from_value(ground["land"].clone()).ok()?,
                    cell: ground["size"].as_f64()? / ground["cells"].as_f64()?,
                });
            }
            _ => {}
        }
    }
    None
}
