//! `land=` of a ground line and `where=` of scattered things.
use super::*;
use crate::generate::hills::Hill;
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
    /// Gentle ground in groups with open land between them.
    Thicket,
    /// The same behind the dunes or the edge of the cliffs of a coast.
    Lee,
    Any,
}
const PLACES: [&str; 12] = [
    "dry", "flat", "slope", "shallow", "water", "shore", "patch", "main", "strand", "thicket",
    "lee", "any",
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
            "thicket" => Self::Thicket,
            "lee" => Self::Lee,
            _ => Self::Any,
        })
    }
}

/// A landscape and the distance of the samples of its ground.
pub(in crate::script) struct Known {
    pub land: Land,
    pub cell: f64,
    pub hills: Vec<Hill>,
}
impl Known {
    fn height(&self, x: f64, y: f64) -> f64 {
        let h = self.land.height(x, y, self.cell);
        self.hills.iter().fold(h, |h, i| i.shape(h, x, y))
    }
    pub fn suits(&self, on: On, x: f64, y: f64) -> bool {
        if on == On::Any {
            return true;
        }
        // Of a coast the sea itself keeps things away from its water.
        let h = self.height(x, y);
        let above = self.land.level().map_or(9., |z| h - z);
        let steep = || {
            let d = 0.5 * self.cell.max(1.);
            let h = |x, y| self.height(x, y);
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
            On::Thicket => self.land.grove(x, y) > 0. && steep() < 0.4,
            On::Lee => self.land.lee(x, y) && self.land.grove(x, y) > 0.04 && steep() < 0.4,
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
                    hills: vec![],
                });
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate::basin::Kind;

    /// Water or lava below the ground cannot be seen.
    #[test]
    fn no_ground_covers_the_middle_of_a_water() {
        let mut bad = vec![];
        for size in [60, 90, 150, 200, 300, 400, 1000, 2000] {
            for seed in 1..=6 {
                for kind in KINDS.iter().flat_map(|k| match *k {
                    "desert" => vec!["desert oasis=true"],
                    "coast" => vec!["coast", "coast shore=cliffs", "coast shore=beach"],
                    k => vec![k],
                }) {
                    look(size, seed, kind, &mut bad);
                }
            }
        }
        assert!(bad.is_empty(), "{} {}", bad.len(), bad.join("\n"));
    }
    fn look(size: i32, seed: i32, kind: &str, bad: &mut Vec<String>) {
        let name = format!("{kind} {size} seed {seed}");
        // The cells of a draft are wider than a stream there.
        let quality = if size > 1000 { "standard" } else { "blockout" };
        let text = format!(
            "world T seed={seed}\nquality {quality}\nlandscape {size},{size} kind={kind}\n"
        );
        let source = super::super::super::catalog::expand(&text, &Default::default()).unwrap();
        let waters = super::super::water::find(&source).unwrap();
        let line = source.text.lines().find_map(|l| l.strip_prefix("ground "));
        let mut words = Words::parse(line.unwrap(), Unit::Metre).unwrap();
        let ground = ground::settings(&mut words).unwrap();
        let heights = |points: &[[f64; 2]]| {
            let half = 0.5 * f64::from(size) - 0.5;
            let on = points.iter().filter(|p| p.iter().all(|v| v.abs() < half));
            let list: Vec<_> = on.map(|p| [p[0] as f32, p[1] as f32, 0.]).collect();
            crate::world::heights(&ground, &waters, seed as u32, &list).unwrap()
        };
        if kind == "swamp" {
            // Islands stand out of it, but not everywhere.
            let step = f64::from(size) / 40.;
            let grid: Vec<_> = (0..1600)
                .map(|i| [i % 40 - 20, i / 40 - 20].map(|v| (f64::from(v) + 0.5) * step))
                .collect();
            let level = read(word_of(line.unwrap())).unwrap().level().unwrap();
            let wet = heights(&grid).iter().filter(|h| **h < level).count();
            assert!(wet > 160, "{name}: {wet}");
            return;
        }
        assert!(!waters.0.is_empty(), "{name}");
        for plan in waters.0.iter() {
            let b = &plan.basin;
            let top = b.at[2] - b.drop;
            let places: Vec<([f64; 2], f64)> = match b.kind {
                Kind::River => {
                    // Its spring joins the lake, its end runs out.
                    let all = &plan.stations;
                    let n = all.len();
                    let inner = all[n / 12..n - n / 12].iter();
                    inner.map(|s| (s.at, s.level)).collect()
                }
                Kind::Sea => (4..9)
                    .map(|y| (plan.beach(0., 0.02 * f64::from(size * y) / 4.), 0.))
                    .collect(),
                _ => vec![([0.; 2], 0.)],
            };
            for (p, level) in places {
                for h in heights(&[plan.world(p)]) {
                    if h >= top + level {
                        bad.push(format!(
                            "{name}: {} {p:.1?} ground {h:.2} surface {:.2}",
                            b.water,
                            top + level
                        ));
                    }
                }
            }
        }
    }
    fn word_of(line: &str) -> &str {
        let word = line.split(' ').find_map(|w| w.strip_prefix("land="));
        word.unwrap()
    }
}
