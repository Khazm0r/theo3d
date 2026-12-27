//! `field CENTRE WIDTH,LENGTH crop=wheat` ploughs a piece of land and plants
//! it in rows. Rows run along Y and turn with `yaw`.
use super::*;
use crate::generate::plants::{SPECIES, soil::Furrows, species};
use crate::world::{Heights, MAX_INSTANCES};
use std::cell::RefCell;

/// Names for a crop, its plant, metres between and along the rows, height of
/// the ridges, whether its copies turn freely and how much they differ.
type Crop = (&'static str, &'static str, [f64; 3], bool, f64);
const CROPS: &[Crop] = &[
    ("wheat", "wheat", [0.62, 0.7, 0.05], false, 0.06),
    ("cabbage", "cabbage", [0.75, 0.55, 0.13], true, 0.14),
    ("corn", "corn", [0.75, 0.34, 0.11], true, 0.1),
    ("vines", "vine", [2.2, 2., 0.08], false, 0.),
    ("flowers", "flower", [0.55, 0.32, 0.1], true, 0.14),
    ("carrots", "carrot", [0.5, 0.17, 0.13], true, 0.16),
    ("pumpkins", "pumpkin", [1.7, 1.4, 0.12], true, 0.18),
    ("tomatoes", "tomato", [1., 0.6, 0.13], true, 0.08),
];
/// Any other model stands in rows like these.
const OTHER: [f64; 3] = [0.8, 0.8, 0.12];

/// Heights that the fields of one ground have asked for.
pub(super) struct Asked {
    /// Fingerprint of the ground with its waters and seed.
    of: u128,
    answers: Vec<(Vec<[f32; 3]>, Vec<f64>)>,
}
/// The finished ground. The same script is read twice in one run, with and
/// without its furniture, and its fields ask the same again.
struct Below {
    heights: Heights,
    old: Option<Arc<Asked>>,
    new: RefCell<Asked>,
}
impl Below {
    fn at(&self, points: Vec<[f32; 3]>) -> Result<Vec<f64>> {
        let mut old = self.old.iter().flat_map(|a| &a.answers);
        let all = match old.find(|a| a.0 == points) {
            Some((_, all)) => all.clone(),
            None => self.heights.at(&points)?,
        };
        self.new.borrow_mut().answers.push((points, all.clone()));
        Ok(all)
    }
}

/// The model that a `field` line plants.
pub(in crate::script) fn model(tail: &str) -> &str {
    let crop = tail
        .split_ascii_whitespace()
        .find_map(|s| s.strip_prefix("crop="));
    let crop = crop.unwrap_or("wheat");
    CROPS.iter().find(|c| c.0 == crop).map_or(crop, |c| c.1)
}

/// The area of a field.
#[derive(Clone)]
pub(super) struct Field {
    mid: Vec3,
    half: [f64; 2],
    yaw: f64,
    /// Sine and cosine of the yaw.
    turn: [f64; 2],
    pub line: usize,
}
impl Field {
    fn read(w: &mut Words<'_>, line: usize) -> Result<Self> {
        let mid = w.place()?;
        let text = w.next("width,length of the field")?;
        let [x, y] = w.unit.list(text)?;
        if !(1.0..=250.).contains(&x) || !(1.0..=250.).contains(&y) {
            return Err(error("a field is 1 to 250 metres wide and long"));
        }
        let yaw = w.opt("yaw", 0.)?;
        let (s, c) = libm::sincos(yaw.to_radians());
        Ok(Self {
            mid,
            half: [0.5 * x, 0.5 * y],
            yaw,
            turn: [s, c],
            line,
        })
    }
    fn world(&self, x: f64, y: f64) -> Vec3 {
        let [s, c] = self.turn;
        self.mid + Vec3::new(x * c - y * s, x * s + y * c, 0.)
    }
    /// Across and along the rows, from the middle.
    fn local(&self, x: f64, y: f64) -> [f64; 2] {
        let [s, c] = self.turn;
        let (x, y) = (x - self.mid.x, y - self.mid.y);
        [x * c + y * s, y * c - x * s]
    }
    pub(super) fn covers(&self, x: f64, y: f64, gap: f64) -> bool {
        let [x, y] = self.local(x, y);
        x.abs() < self.half[0] + gap && y.abs() < self.half[1] + gap
    }
}
/// All fields of a script, for `scatter`. Mistakes are reported later.
pub(super) fn find(source: &super::super::catalog::Source<'_>) -> Vec<Field> {
    let mut unit = Unit::default();
    let mut inside = false;
    let mut list = vec![];
    let text = source.text.trim_start_matches('\u{feff}');
    for (i, s) in text.lines().enumerate() {
        let (cmd, tail) = split(s.split('#').next().unwrap_or("").trim());
        match cmd {
            "model" => inside = true,
            "end" => inside = false,
            "unit" if !inside => unit = Unit::parse(tail).unwrap_or(unit),
            "field" if !inside => {
                let field =
                    Words::parse(tail, unit).and_then(|mut w| Field::read(&mut w, source.line(i)));
                list.extend(field);
            }
            _ => {}
        }
    }
    list
}
/// Soil that is laid once the ground is complete.
pub(super) struct Bed {
    field: Field,
    rows: usize,
    spacing: f64,
    ridge: f64,
    seed: u32,
    season: Value,
    detail: f64,
    /// Its plants among all members.
    plants: std::ops::Range<usize>,
}
/// Metres that the soil may leave the ground between two of its points. More
/// shows as a bare spot, or as a plant above the soil.
const LOOSE: f64 = 0.02;
/// Rows and steps of one piece of soil.
const PIECE: f64 = 14.;
fn pieces(all: f64) -> usize {
    ((all / PIECE).ceil() as usize).clamp(1, 12)
}
/// Pieces along rows of this length, steps in each of them and their length.
fn steps(long: f64) -> (usize, usize, f64) {
    let along = pieces(long);
    let count = (long / along as f64 / 0.75).ceil().max(1.);
    (along, count as usize, long / along as f64 / count)
}

impl State {
    pub(super) fn field(&mut self, w: &mut Words<'_>, line: usize, tail: &str) -> Result<()> {
        let field = Field::read(w, line)?;
        let name = w.pop("crop").unwrap_or("wheat");
        let id = model(tail);
        let known = CROPS.iter().find(|c| c.0 == name || c.1 == name);
        if !self.aliases.contains_key(id) {
            let list: Vec<_> = CROPS.iter().map(|c| c.0).collect();
            let why = format!(
                "unknown crop {name:.48}, use {} or a model above this line",
                list.join(", ")
            );
            return Err(error(why).detail("option", "crop"));
        }
        let [row, step, ridge] = known.map_or(OTHER, |c| c.2);
        let row = w.limited_len("rows", row, 0.3, 8.)?;
        let step = w.limited_len("spacing", step, 0.1, 20.)?;
        let sd = w
            .pop("seed")
            .map_or(Ok(seed(&format!("field {id}"), self.seed)), to_seed)?;
        let bare = w.pop("furrows").is_some_and(|v| v == "false");
        let season = w
            .pop("season")
            .map(|s| ground::one_of("season", s, &ground::SEASONS));
        let season = season.transpose()?;
        let detail = w.limited("detail", 1., 0.2, 1.)?;
        let snap = self.job.get("ground").is_some();
        let free = known.is_none_or(|c| c.3);
        let vary = known.map_or(0.1, |c| c.4);
        let mut rng = Rng(sd);
        let rows = ((2. * field.half[0] / row) as usize).max(1);
        // The rows end a little before the field does.
        let long = 2. * field.half[1] - 0.3;
        let count = ((long / step) as usize).max(1);
        let wide = 2. * field.half[0] / rows as f64;
        let high = if bare { 0. } else { 0.02 + ridge };
        let slope = steps(2. * field.half[1]).2;
        let taken = self.layout.members.len();
        if taken + rows * count > MAX_INSTANCES {
            return Err(Diagnostic::limit("instances", MAX_INSTANCES));
        }
        self.layout.spend(rows * count)?;
        for i in 0..rows {
            // Neighbouring rows are shifted, as a seeder leaves them.
            let shift = if free {
                rng.between(-0.3, 0.3) * step
            } else {
                0.
            };
            for j in 0..count {
                let loose = if free { 0.07 } else { 0. };
                let x = (i as f64 + 0.5) * wide - field.half[0];
                let y = (j as f64 + 0.5 - 0.5 * count as f64) * step + shift * 0.5;
                let x = x + rng.between(-loose, loose) * wide;
                let y = y + rng.between(-loose, loose) * 2. * step;
                let mut at = field.world(x, y);
                let turn = rng.unit();
                let scale = 1. + rng.between(-vary, vary);
                if self.layout.water.wet(at.x, at.y, 0.3)
                    || self.layout.plots.covers(at.x, at.y, 0.4)
                    || self.layout.ways.iter().any(|w| w.covers(at.x, at.y, 0.2))
                {
                    continue;
                }
                // Ridges run down into the ground over the last step.
                let end = ((field.half[1] - y.abs()) / slope).min(1.);
                at.z += if bare {
                    0.
                } else {
                    high - (1. - end) * (high + 0.065)
                };
                let yaw = field.yaw + if free { 360. * turn } else { 0. };
                let mut none = Words::parse("", self.unit)?;
                let mut p = Placement::new(id, at, &mut none)?;
                (p.yaw, p.scale, p.snap) = (yaw, scale, snap);
                self.layout.put(p)?;
            }
        }
        if self.layout.members.len() == taken {
            return Err(error(
                "no free place on this field, move it off water and buildings",
            ));
        }
        if !bare {
            self.beds.push(Bed {
                field,
                rows,
                spacing: wide,
                ridge,
                seed: sd,
                season: json!(season.unwrap_or("summer")),
                detail,
                plants: taken..self.layout.members.len(),
            });
        }
        Ok(())
    }

    /// Lay the soil of all fields on the finished ground.
    pub(super) fn plough(&mut self) -> Result<()> {
        let beds = std::mem::take(&mut self.beds);
        let ground = self.job.get("ground").filter(|_| !beds.is_empty());
        let ground = ground.map(|g| -> Result<_> {
            let mut print = theo_geom::Print::default();
            print.text(&g.to_string());
            print.text(&json!(self.layout.water).to_string());
            print.word(u64::from(self.seed));
            let of = print.finish();
            Ok(Below {
                heights: Heights::new(g, &self.layout.water, self.seed)?,
                old: self.previous.3.iter().find(|a| a.of == of).cloned(),
                new: Asked {
                    of,
                    answers: vec![],
                }
                .into(),
            })
        });
        let ground = ground.transpose()?;
        for (n, bed) in beds.into_iter().enumerate() {
            let line = bed.field.line;
            self.layout.line = line;
            self.soil(n + 1, &bed, ground.as_ref())
                .map_err(|e| e.detail("line", line))?;
        }
        if let Some(g) = ground.filter(|_| self.cache) {
            self.templates.3.push(Arc::new(g.new.into_inner()));
        }
        Ok(())
    }
    fn soil(&mut self, index: usize, bed: &Bed, ground: Option<&Below>) -> Result<()> {
        let field = &bed.field;
        let long = 2. * field.half[1];
        let across = pieces(2. * field.half[0]).min(bed.rows);
        let (along, steps, step) = steps(long);
        // First row, number of rows and corner of a piece.
        let piece = |i: usize, j: usize| {
            let [a, b] = [i, i + 1].map(|i| i * bed.rows / across);
            let x0 = a as f64 * bed.spacing - field.half[0];
            (b - a, x0, (j * steps) as f64 * step - field.half[1])
        };
        let mut points = vec![];
        for (i, j) in (0..across).flat_map(|i| (0..along).map(move |j| (i, j))) {
            let (rows, x0, y0) = piece(i, j);
            for m in 0..=steps {
                for k in 0..=2 * rows {
                    let x = x0 + 0.5 * k as f64 * bed.spacing;
                    let p = field.world(x, y0 + m as f64 * step);
                    points.push([p.x as f32, p.y as f32, 0.]);
                }
            }
        }
        // All at once, a long list is shared between the cores.
        let flat = vec![0.; points.len()];
        let (all, lifts) = match ground {
            Some(g) => {
                let all = g.at(points);
                let all = all.map_err(|_| error("the field reaches beyond the ground"))?;
                let lifts = self.follow(bed, g, &all, [across, along])?;
                (all, lifts)
            }
            None => (flat.clone(), flat),
        };
        let mut all = all.into_iter().zip(lifts).map(|(z, up)| z + up);
        let mut made: Vec<(String, String)> = vec![];
        for i in 0..across {
            for j in 0..along {
                let (rows, x0, y0) = piece(i, j);
                let mid = [
                    x0 + 0.5 * rows as f64 * bed.spacing,
                    y0 + 0.5 * steps as f64 * step,
                ];
                let mut heights: Vec<_> = all.by_ref().take((steps + 1) * (2 * rows + 1)).collect();
                let mean = heights.iter().sum::<f64>() / heights.len() as f64;
                let level = (mean * 1000.).round() / 1000.;
                for h in &mut heights {
                    *h = ((*h - level) * 1000.).round() / 1000.;
                }
                let furrows = Furrows {
                    rows,
                    spacing: bed.spacing,
                    steps,
                    step,
                    ridge: bed.ridge,
                    ends: [i == 0, i + 1 == across, j == 0, j + 1 == along],
                    heights,
                    season: serde_json::from_value(bed.season.clone()).expect("a season"),
                    detail: bed.detail,
                };
                let make = json!({"furrows":furrows});
                // Equal pieces of flat land share one model.
                let key = make.to_string();
                let id = match made.iter().find(|m| m.0 == key) {
                    Some(m) => m.1.clone(),
                    None => {
                        let id = format!("ThField{index}_{}", made.len() + 1);
                        let sd = variation(bed.seed, made.len());
                        let proto = json!({"recipe":{"v":1,"seed":sd,"make":make}});
                        self.register(proto, Located::whole(&id, field.line, Nature::Soft))?;
                        self.aliases.insert(id.clone(), vec![id.clone()]);
                        made.push((key, id.clone()));
                        id
                    }
                };
                let mut at = field.world(mid[0], mid[1]);
                at.z += level;
                let mut none = Words::parse("", self.unit)?;
                let mut p = Placement::new(&id, at, &mut none)?;
                p.yaw = field.yaw;
                self.layout.put(p)?;
            }
        }
        Ok(())
    }
    /// Where the ground bends between the points of the soil, lift these over
    /// it and set the plants on the soil. Gives the lift of each of `all`.
    fn follow(
        &mut self,
        bed: &Bed,
        ground: &Below,
        all: &[f64],
        [across, along]: [usize; 2],
    ) -> Result<Vec<f64>> {
        let field = &bed.field;
        let (_, steps, step) = steps(2. * field.half[1]);
        let (wide, long) = (2 * bed.rows, along * steps);
        let at = |k: usize, m: usize| m * (wide + 1) + k;
        // Pieces share their seams, so the lifts belong to the whole field.
        let mut spots = Vec::with_capacity(all.len());
        for (i, j) in (0..across).flat_map(|i| (0..along).map(move |j| (i, j))) {
            let [a, b] = [i, i + 1].map(|i| 2 * (i * bed.rows / across));
            let rows = j * steps..=(j + 1) * steps;
            spots.extend(rows.flat_map(|m| (a..=b).map(move |k| at(k, m))));
        }
        let mut soil = vec![0.; at(wide, long) + 1];
        for (&n, &z) in spots.iter().zip(all) {
            soil[n] = z;
        }
        // The middle of each square and of its sides.
        let mut points = vec![];
        let mut ends = vec![];
        for (m, k) in (0..=long).flat_map(|m| (0..=wide).map(move |k| (m, k))) {
            for [a, b] in [[1, 0], [0, 1], [1, 1]] {
                if k + a > wide || m + b > long {
                    continue;
                }
                let x = 0.5 * (k as f64 + 0.5 * a as f64) * bed.spacing - field.half[0];
                let y = (m as f64 + 0.5 * b as f64) * step - field.half[1];
                let p = field.world(x, y);
                points.push([p.x as f32, p.y as f32, 0.]);
                ends.push([at(k, m), at(k + a, m), at(k, m + b), at(k + a, m + b)]);
            }
        }
        let bare = points.len();
        let members = &mut self.layout.members[bed.plants.clone()];
        points.extend((members.iter()).map(|p| [p.at.x as f32, p.at.y as f32, 0.]));
        let found = ground.at(points);
        let found = found.map_err(|_| error("the field reaches beyond the ground"))?;
        let (between, below) = found.split_at(bare);
        let mut lifts = vec![0f64; soil.len()];
        for (z, ends) in between.iter().zip(&ends) {
            let over = z - 0.25 * ends.iter().map(|&n| soil[n]).sum::<f64>();
            if over > LOOSE {
                for &n in ends {
                    lifts[n] = lifts[n].max(over);
                }
            }
        }
        for (z, up) in soil.iter_mut().zip(&lifts) {
            *z += up;
        }
        for (p, z) in members.iter_mut().zip(below) {
            let [x, y] = field.local(p.at.x, p.at.y);
            let place = |v: f64, n: usize| {
                let v = v.clamp(0., n as f64);
                let i = (v as usize).min(n - 1);
                (i, v - i as f64)
            };
            let (k, u) = place((x + field.half[0]) / (0.5 * bed.spacing), wide);
            let (m, v) = place((y + field.half[1]) / step, long);
            let side = |m: usize| soil[at(k, m)] * (1. - u) + soil[at(k + 1, m)] * u;
            let off = side(m) * (1. - v) + side(m + 1) * v - z;
            if off.abs() > LOOSE {
                p.at.z += off;
            }
        }
        Ok(spots.iter().map(|&n| lifts[n]).collect())
    }
    /// A few plants of a kind need not show all of its variants.
    pub(super) fn thin(&mut self) {
        if self.grown.is_empty() {
            return;
        }
        self.layout.assign(&self.families, self.seed);
        let members = &self.layout.members;
        let used: BTreeSet<_> = members.iter().filter_map(|p| p.variant.as_ref()).collect();
        let spare: BTreeSet<_> = self
            .grown
            .iter()
            .filter_map(|id| self.families.get(id))
            .filter(|all| all.iter().any(|n| used.contains(n)))
            .flatten()
            .filter(|n| !used.contains(n))
            .cloned()
            .collect();
        self.drop_models(&spare);
    }
}

/// `asset ID bush height=1.4 season=autumn`, for all plants of the list.
pub(super) fn recipe(kind: &str, w: &mut Words<'_>) -> Result<Option<Value>> {
    let Some(s) = species(kind) else {
        return Ok(None);
    };
    let season = w.pop("season").unwrap_or("summer");
    let mut plant = json!({"kind":kind,"height":w.size_len("height",s.height)?,
        "season":ground::one_of("season", season, &ground::SEASONS)?,
        "detail":w.limited("detail",1.,0.2,1.)?});
    if let Some(form) = w.pop("form") {
        if s.forms.is_empty() {
            let why = format!("{kind} has no other forms, leave form out");
            return Err(error(why).detail("option", "form"));
        }
        plant["form"] = json!(ground::one_of("form", form, s.forms)?);
    }
    if let Some(color) = w.pop("color") {
        plant["color"] = json!(color);
    }
    Ok(Some(json!({"plant":plant})))
}
/// Names of all plants, for errors.
pub(super) fn names() -> String {
    let all: Vec<_> = SPECIES.iter().map(|s| s.name).collect();
    all.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate::basin::Waters;

    #[test]
    fn a_second_reading_ploughs_the_same_field() {
        let read = |relief: u32, before: Option<&Templates>| {
            let text = format!(
                "world A seed=3\nground size=60 cells=12 relief={relief} cover=meadow\n\
                 field 3,-2 30,34 crop=corn yaw=20\nfield -30,20 12,9 crop=cabbage\n"
            );
            let source = super::super::super::catalog::expand(&text, &Default::default()).unwrap();
            compile(&source, true, before, false).unwrap()
        };
        let first = read(12, None);
        assert_eq!(first.templates.3[0].answers.len(), 4);
        assert_eq!(first.world, read(12, Some(&first.templates)).world);
        // Another ground below the same points.
        assert_eq!(read(9, None).world, read(9, Some(&first.templates)).world);
    }

    /// The ground has sharp bends that lie between the points of the soil.
    #[test]
    fn soil_covers_a_bend_and_carries_its_plants() {
        let (mut bent, mut count) = (0, 0);
        for seed in 1..=6u32 {
            let crop = [
                "cabbage", "corn", "wheat", "carrots", "tomatoes", "pumpkins",
            ];
            let (crop, plant, [_, _, ridge], ..) = CROPS
                .iter()
                .find(|c| c.0 == crop[seed as usize - 1])
                .unwrap();
            let text = format!(
                "world A seed={seed}\nground size=60 cells=12 relief=16 cover=meadow\n\
                 field 3,-2 30,34 crop={crop} yaw={}\n",
                17 * seed
            );
            let source = super::super::super::catalog::expand(&text, &Default::default()).unwrap();
            let field = find(&source).pop().unwrap();
            let world: Value =
                serde_json::from_str(&compile(&source, false, None, false).unwrap().world).unwrap();
            let ground = Heights::new(&world["ground"], &Waters::default(), seed).unwrap();
            let number = |v: &Value| v.as_f64().unwrap();
            let at = |v: &Value| [0, 1, 2].map(|i| number(&v["at"][i]));
            let (mut plants, mut pieces) = (vec![], vec![]);
            for p in world["place"].as_array().unwrap() {
                let id = p["id"].as_str().unwrap();
                let list = world["prototypes"].as_array().unwrap();
                match list.iter().find(|m| m["id"] == *id) {
                    Some(m) if id.starts_with("ThField") => {
                        pieces.push((at(p), m["recipe"]["make"]["furrows"].clone()));
                    }
                    _ if id.starts_with(plant) => plants.push(at(p)),
                    _ => {}
                }
            }
            // Height of the soil between two ridges, without its furrows.
            let soil = |x: f64, y: f64| {
                let [x, y] = field.local(x, y);
                let on = pieces.iter().find_map(|(mid, f)| {
                    let [mx, my] = field.local(mid[0], mid[1]);
                    let wide = 2 * f["rows"].as_u64().unwrap() as usize;
                    let long = f["steps"].as_u64().unwrap() as usize;
                    let (dx, dy) = (0.5 * number(&f["spacing"]), number(&f["step"]));
                    let u = (x - mx) / dx + 0.5 * wide as f64;
                    let v = (y - my) / dy + 0.5 * long as f64;
                    if u < 0. || v < 0. || u > wide as f64 || v > long as f64 {
                        return None;
                    }
                    let (i, j) = ((u as usize).min(wide - 1), (v as usize).min(long - 1));
                    let (u, v) = (u - i as f64, v - j as f64);
                    let z = |i: usize, j: usize| number(&f["heights"][j * (wide + 1) + i]);
                    let side = |j: usize| z(i, j) * (1. - u) + z(i + 1, j) * u;
                    Some(mid[2] + side(j) * (1. - v) + side(j + 1) * v)
                });
                on.unwrap()
            };
            let list: Vec<_> = plants
                .iter()
                .map(|p| [p[0] as f32, p[1] as f32, 0.])
                .collect();
            for (p, z) in plants.iter().zip(ground.at(&list).unwrap()) {
                if 17. - field.local(p[0], p[1])[1].abs() < 0.8 {
                    continue;
                }
                let off = z + p[2] - soil(p[0], p[1]) - 0.02 - ridge;
                assert!(off.abs() < LOOSE + 0.005, "{crop} {p:?}: {off:.3}");
                count += 1;
                bent += usize::from((p[2] - 0.02 - ridge).abs() > LOOSE);
            }
            let list: Vec<_> = (0..90 * 90)
                .map(|i| {
                    let p =
                        field.world(f64::from(i % 90) / 3. - 14.8, f64::from(i / 90) / 3. - 14.8);
                    [p.x as f32, p.y as f32, 0.]
                })
                .collect();
            for (p, z) in list.iter().zip(ground.at(&list).unwrap()) {
                let over = z - soil(f64::from(p[0]), f64::from(p[1]));
                assert!(over < 0.035, "{crop} {p:?}: bare ground {over:.3}");
            }
        }
        assert!(count > 5000 && bent > 50, "{count} {bent}");
    }
}
