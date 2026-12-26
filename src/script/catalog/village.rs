//! `village NAME houses=20` and `town NAME`: a whole place in one line. The
//! line becomes ordinary lines before anything else reads the script, so that
//! `--unpack` shows streets, houses and gardens an author can edit.
mod dress;
mod homes;
mod map;
mod plan;
mod wall;

use super::spaces::neat;
use super::*;
use map::{Block, Flat, Map, Way};
use std::collections::HashSet;

/// Most ways of one ground, and those left for the author.
const WAYS: usize = 128;

/// A script whose villages are written out.
pub(super) struct Stage {
    pub text: String,
    /// Line of the script for each line of the text.
    lines: Vec<usize>,
    /// For each village what was asked for, what stands there, and why
    /// something is missing.
    places: Vec<serde_json::Value>,
}

fn place(cmd: &str) -> bool {
    matches!(cmd, "village" | "town")
}
/// Whether a line of the script stands outside of all blocks.
fn outside(raw: &str) -> Vec<bool> {
    let mut depth = 0usize;
    raw.lines()
        .map(|line| {
            let (cmd, _) = head(line);
            let free = depth == 0 && cmd != "end";
            match cmd {
                "model" | "building" | "repeat" => depth += 1,
                "end" => depth = depth.saturating_sub(1),
                _ => {}
            }
            free
        })
        .collect()
}

fn joined(rows: &[(usize, String)]) -> String {
    rows.iter().map(|(_, l)| format!("{l}\n")).collect()
}

/// The script without its villages, or None if it has none.
pub(super) fn stage(raw: &str, packs: &Styles) -> Result<Option<Stage>> {
    let free = outside(raw);
    let mut rows: Vec<(usize, String)> = raw
        .lines()
        .enumerate()
        .map(|(i, l)| (i + 1, l.to_owned()))
        .collect();
    if !(raw.lines().zip(&free)).any(|(l, free)| *free && place(head(l).0)) {
        return Ok(None);
    }
    // Styles of the script may name the houses.
    let mut styles = packs.clone();
    for block in scan(raw)? {
        let (name, style) = block.read()?;
        styles.insert(name, Arc::new(style));
    }
    let mut names = BTreeSet::new();
    let mut places = vec![];
    let next = |rows: &[(usize, String)]| {
        let free = outside(&joined(rows));
        (0..rows.len()).find(|i| free[*i] && place(head(&rows[*i].1).0))
    };
    while let Some(i) = next(&rows) {
        let n = rows[i].0;
        let line = rows[i].1.clone();
        let fail = |e: Diagnostic| {
            if e.field("line").is_null() {
                e.detail("line", n)
            } else {
                e
            }
        };
        if i == 0 {
            return Err(fail(error("the first instruction must be world NAME")));
        }
        let (cmd, tail) = head(&line);
        let unit = rows[..i]
            .iter()
            .map(|(_, l)| head(l))
            .filter(|l| l.0 == "unit")
            .filter_map(|l| Unit::parse(l.1).ok())
            .next_back()
            .unwrap_or_default();
        let ask = Ask::read(cmd == "town", tail, unit, &styles).map_err(fail)?;
        if !names.insert(ask.name.clone()) {
            return Err(fail(error(format!("duplicate village {}", ask.name))));
        }
        places.push(build(&mut rows, i, &ask, unit).map_err(fail)?);
        // One line in each row again.
        rows = rows
            .iter()
            .flat_map(|(n, l)| {
                let blank = l.is_empty().then_some("");
                l.lines().chain(blank).map(|part| (*n, part.to_owned()))
            })
            .collect();
    }
    let text = joined(&rows);
    let lines = rows.iter().map(|r| r.0).collect();
    Ok(Some(Stage {
        text,
        lines,
        places,
    }))
}

impl Stage {
    fn line(&self, n: usize) -> usize {
        self.lines.get(n.wrapping_sub(1)).copied().unwrap_or(n)
    }
    /// Errors name the line the author wrote.
    pub fn blame(&self, e: Diagnostic) -> Diagnostic {
        match e.field("line").as_u64() {
            Some(n) => e.detail("line", self.line(n as usize)),
            None => e,
        }
    }
    pub fn finish(&self, mut s: Source<'_>) -> Source<'static> {
        let to = |n: &mut usize| *n = self.line(*n);
        for n in &mut s.origins {
            *n = self.line(*n as usize) as u32;
        }
        s.spaces.iter_mut().for_each(|z| to(&mut z.line));
        s.frames.iter_mut().flatten().for_each(to);
        s.known.rooms.iter_mut().for_each(|r| to(&mut r.0.line));
        s.known.odd = s
            .known
            .odd
            .iter()
            .map(|n| self.line(*n))
            .collect::<HashSet<_>>();
        Source {
            text: Cow::Owned(s.text.into_owned()),
            origins: s.origins,
            linked: s.linked,
            quality: s.quality,
            styles: s.styles,
            spaces: s.spaces,
            frames: s.frames,
            known: s.known,
            stage: Some((self.text.clone(), self.places.clone().into())),
            made: s.made,
        }
    }
}

/// What the line of a village asks for, in metres.
pub(super) struct Ask {
    pub name: String,
    pub town: bool,
    pub houses: usize,
    /// Styles of the houses, the first one for most of them.
    pub styles: Vec<String>,
    pub church: String,
    pub at: Option<Flat>,
    pub yaw: Option<f64>,
    pub seed: Option<u32>,
    pub furnish: bool,
    pub wall: bool,
}
impl Ask {
    /// How far pillars and bays of the houses reach out beyond plain walls.
    /// Nobody knows it of a style that the script makes itself.
    fn bays(&self) -> f64 {
        let reach = |s: &String| match s.as_str() {
            "timber" | "stone" | "nordic" | "desert" | "elven" | "industrial" | "station" => 0.,
            "castle" => 0.2,
            "temple" => 1.2,
            _ => 0.9,
        };
        let church = self.church != "castle";
        let all = self.styles.iter().chain(church.then_some(&self.church));
        all.map(reach).fold(0., f64::max)
    }
    /// The style of the town hall.
    fn hall(&self) -> &str {
        let first = self.styles[0].as_str();
        if first == "timber" { "stone" } else { first }
    }
    fn read(town: bool, tail: &str, unit: Unit, styles: &Styles) -> Result<Self> {
        let mut w = Words::parse(tail, unit)?;
        let name = w.name()?.to_owned();
        if name.len() > 16 {
            return Err(error("use a name of up to 16 characters for a village"));
        }
        let houses = w.whole("houses", if town { 40 } else { 20 }, 100)?;
        if houses < 5 {
            return Err(error("use 5 to 100 houses").detail("option", "houses"));
        }
        let usual = if town { "timber,stone" } else { "timber" };
        let list: Vec<_> = w.pop("style").unwrap_or(usual).split(',').collect();
        let halls = [
            "timber",
            "stone",
            "nordic",
            "castle",
            "desert",
            "elven",
            "dwarven",
            "temple",
            "industrial",
            "station",
            "underworld",
        ];
        if let Some(s) = list
            .iter()
            .find(|s| !halls.contains(s) && !styles.contains_key(**s))
        {
            return Err(
                error(format!("unknown style {s:.32}, use {}", halls.join(", ")))
                    .detail("option", "style"),
            );
        }
        // Churches of a timber village are the only houses of stone.
        let first = list[0];
        let church = w.pop("church").map_or(
            if matches!(first, "timber" | "stone") {
                "castle"
            } else {
                first
            },
            |s| s,
        );
        let ask = Self {
            name,
            town,
            houses,
            styles: list.iter().map(|s| (*s).to_owned()).collect(),
            church: church.to_owned(),
            at: match w.pop("at") {
                Some(s) => {
                    let p = unit.place(s).map_err(|e| e.detail("option", "at"))?;
                    Some([p.x, p.y])
                }
                None => None,
            },
            yaw: w.pop("yaw").map(num).transpose()?,
            seed: match w.has_key("seed") {
                true => Some(w.whole("seed", 1, 1_000_000)? as u32),
                false => None,
            },
            furnish: w.switch("furnish")?.unwrap_or(true),
            wall: w.switch("wall")?.unwrap_or(town && houses >= 16),
        };
        w.finish()?;
        Ok(ask)
    }
}

/// Lines that make the ground and its waters.
fn terrain(cmd: &str, tail: &str) -> bool {
    matches!(
        cmd,
        "world" | "unit" | "quality" | "ground" | "biome" | "landscape"
    ) || waters::natural(cmd, tail)
}

/// Replace row `i` by the lines of the village. Returns what stands there.
fn build(
    rows: &mut [(usize, String)],
    i: usize,
    ask: &Ask,
    unit: Unit,
) -> Result<serde_json::Value> {
    let whole = joined(rows);
    let free = outside(&whole);
    let list: Vec<(&str, &str)> = whole.lines().map(head).collect();
    let open = |j: usize| free.get(j).copied().unwrap_or(false);
    let ground = (0..list.len())
        .find(|j| open(*j) && matches!(list[*j].0, "ground" | "biome" | "landscape"));
    if ground.is_some_and(|g| g > i) {
        return Err(error(
            "put the ground, biome or landscape above the village",
        ));
    }
    let mut lead = String::new();
    // Streets need soils.
    if let Some(g) = ground {
        let key = if list[g].0 == "ground" {
            "cover="
        } else {
            "ground="
        };
        if !list[g].1.starts_with('{') && option(list[g].1, key).is_none() {
            let line = rows[g]
                .1
                .split('#')
                .next()
                .unwrap_or("")
                .trim_end()
                .to_owned();
            rows[g].1 = format!("{line} {key}meadow");
        }
    } else {
        let wide = 2. * (if ask.town { 15. } else { 18. } * (ask.houses as f64).sqrt() + 75.);
        let wide = (wide / 20.).ceil() * 20.;
        lead = format!("landscape {wide},{wide} relief=4 edge=hills cover=mixed ground=meadow");
    }
    // Read the ground alone.
    let mut probe: String = String::new();
    let mut given = 0;
    for (j, (_, line)) in rows.iter().enumerate() {
        let (cmd, tail) = head(line);
        if j == i && !lead.is_empty() {
            probe += "unit m\n";
            probe += &lead;
            probe += if unit == Unit::Metre {
                "\n"
            } else {
                "\nunit cm\n"
            };
        } else if open(j) && terrain(cmd, tail) {
            probe += line;
            probe.push('\n');
        }
        given += usize::from(open(j) && cmd == "path");
    }
    let mut area = Area::default();
    area.survey(&probe);
    for line in probe.lines() {
        let (cmd, tail) = head(line);
        if cmd == "world" {
            area.world_seed = option(tail, "seed=")
                .and_then(|s| s.parse().ok())
                .unwrap_or(1);
        }
        // Waters are read from the survey.
        if !waters::natural(cmd, tail) {
            area.line(line)?;
        }
    }
    let land = area.land(&|_| false);
    let mut rect = land
        .as_ref()
        .map_or([-500., -500., 500., 500.], |l| l.area());
    if let Some([x, y]) = area.valley {
        rect = [
            rect[0].max(-x),
            rect[1].max(-y),
            rect[2].min(x),
            rect[3].min(y),
        ];
    }
    let mut map = Map::new(land, rect.map(|v| v * 0.985))?;
    map.round = area.valley.is_some() && !area.text.contains("\n  downs ");
    let rest = list.iter().enumerate().filter(|(j, _)| *j != i);
    obstacles(&mut map, rest, &free);
    let sd = ask.seed.unwrap_or_else(|| seed(&ask.name, area.world_seed));
    let wish = plan::Wish {
        houses: ask.houses,
        town: ask.town,
        at: ask.at,
        yaw: ask.yaw,
        seed: sd,
    };
    let plan = plan::plan(&mut map, &wish)?;
    // Two painted soils fit on one ground.
    let painted: BTreeSet<&str> = list
        .iter()
        .zip(&free)
        .filter(|(l, free)| **free && l.0 == "path")
        .map(|(l, _)| option(l.1, "kind=").unwrap_or("earth"))
        .filter(|k| ["earth", "gravel", "cobbles", "slabs", "planks"].contains(k))
        .collect();
    let camera = list.iter().any(|l| l.0 == "camera");
    // Many houses share one budget of triangles.
    let plain = ask.houses > 30 && !list.iter().any(|l| l.0 == "quality");
    let (text, report) = dress::write(
        ask,
        &plan,
        &map,
        &dress::Around {
            seed: sd,
            painted: painted.into_iter().collect(),
            ways: WAYS.saturating_sub(given + 4),
            camera,
        },
    );
    let clear = clearing(&plan);
    // Everything of the village is in metres.
    let mut block = String::new();
    if unit != Unit::Metre {
        block += "unit m\n";
    }
    if !lead.is_empty() {
        block += &clear;
        block += &lead;
        block.push('\n');
    }
    block += &text;
    if unit != Unit::Metre {
        block += "unit cm\n";
    }
    rows[i].1 = block;
    if let Some(g) = ground.filter(|_| lead.is_empty()) {
        let clear = if unit_at(&list[..g]) == Unit::Metre {
            clear
        } else {
            format!("unit m\n{clear}unit cm\n")
        };
        rows[g].1 = format!("{clear}{}", rows[g].1);
    }
    if plain {
        let first = rows.iter_mut().find(|r| !head(&r.1).0.is_empty());
        if let Some((_, world)) = first {
            world.push_str("\nquality standard");
        }
    }
    Ok(report)
}
fn unit_at(lines: &[(&str, &str)]) -> Unit {
    let units = lines.iter().filter(|l| l.0 == "unit");
    units
        .filter_map(|l| Unit::parse(l.1).ok())
        .next_back()
        .unwrap_or_default()
}
/// Wild trees and rocks keep out of the streets, in strips across the place.
fn clearing(plan: &plan::Plan) -> String {
    let mut points: Vec<Flat> = vec![];
    for h in &plan.houses {
        let all = h.rooms.iter().chain(&h.yard).chain(&h.graves);
        points.extend(all.flat_map(|b| b.wider(3.).grid(5.)));
    }
    points.extend(plan.fields.iter().flat_map(|b| b.wider(1.).grid(5.)));
    if let Some(m) = &plan.market {
        points.extend(m.block.wider(3.).grid(5.));
    }
    let strip = 12.;
    let mut rows: BTreeMap<i64, Flat> = BTreeMap::new();
    for [x, y] in points {
        let row = rows
            .entry((y / strip).floor() as i64)
            .or_insert([f64::INFINITY, f64::NEG_INFINITY]);
        *row = [row[0].min(x), row[1].max(x)];
    }
    rows.iter()
        .map(|(k, [a, b])| {
            let y = strip * *k as f64;
            format!("clear {},{y},{},{}\n", a.floor(), b.ceil(), y + strip)
        })
        .collect()
}

/// What the script has put on the ground already.
fn obstacles<'a>(
    map: &mut Map,
    lines: impl Iterator<Item = (usize, &'a (&'a str, &'a str))>,
    free: &[bool],
) {
    let mut unit = Unit::default();
    // Middle, turn and reach of an open building.
    let mut house: Option<(Flat, f64, Flat)> = None;
    let turned = |tail: &str| option(tail, "yaw=").and_then(|s| num(s).ok()).unwrap_or(0.);
    let at = |s: &str, unit: Unit| unit.place(s).ok().map(|p| [p.x, p.y]);
    let block = |mid: Flat, yaw: f64, size: Flat| Block {
        mid,
        dir: map::heading(yaw.to_radians()),
        half: size.map(|v| 0.5 * v),
    };
    for (j, &(cmd, tail)) in lines {
        if let Some((mid, yaw, mut half)) = house.take() {
            if cmd == "end" {
                map.taken.push(block(mid, yaw, half.map(|v| 2. * v + 3.)));
                continue;
            }
            if cmd == "room" {
                let size = tail.split_ascii_whitespace().nth(1);
                if let Some([w, d, _]) = size.and_then(|s| unit.list::<3>(s).ok()) {
                    let beside = |k: &[&str]| k.iter().any(|k| option(tail, k).is_some());
                    if beside(&["right=", "left="]) {
                        half = [half[0] + w + 1., half[1].max(d)];
                    } else if beside(&["front=", "behind="]) {
                        half = [half[0].max(w), half[1] + d + 1.];
                    } else {
                        half = [half[0].max(0.5 * w), half[1].max(0.5 * d)];
                    }
                }
            }
            house = Some((mid, yaw, half));
            continue;
        }
        if cmd == "building" {
            let mid = option(tail, "at=").and_then(|s| at(s, unit));
            house = Some((mid.unwrap_or_default(), turned(tail), [1.; 2]));
            continue;
        }
        if !free.get(j).copied().unwrap_or(false) {
            continue;
        }
        let words: Vec<_> = tail
            .split_ascii_whitespace()
            .filter(|w| !w.contains('='))
            .collect();
        match cmd {
            "unit" => unit = Unit::parse(tail).unwrap_or(unit),
            "hall" | "cave" | "canyon" => {
                let size = words.first().and_then(|s| unit.list::<3>(s).ok());
                let mid = option(tail, "at=").and_then(|s| at(s, unit));
                if let Some([w, d, _]) = size {
                    let mid = mid.unwrap_or_default();
                    map.taken.push(block(mid, turned(tail), [w + 6., d + 6.]));
                }
            }
            // The ground of another village counts by its houses.
            "site" if words.get(1) != Some(&"village") => {
                let mid = words.get(2).and_then(|s| at(s, unit));
                let size = words.get(3).and_then(|s| unit.list::<2>(s).ok());
                if let (Some(mid), Some(size)) = (mid, size) {
                    map.taken.push(block(mid, turned(tail), size));
                }
            }
            "put" if option(tail, "in=").is_none() && option(tail, "on=").is_none() => {
                if let Some(mid) = words.get(1).and_then(|s| at(s, unit)) {
                    map.taken.push(block(mid, 0., [2.5, 2.5]));
                }
            }
            "path" => {
                let line: Option<Vec<Flat>> =
                    words.iter().map(|s| unit.list::<2>(s).ok()).collect();
                let width = option(tail, "width=").and_then(|s| unit.len(s).ok());
                if let Some(line) = line.filter(|l| l.len() > 1) {
                    let points: Vec<_> = line.iter().map(|p| [p[0], p[1]]).collect();
                    map.ways.push(Way {
                        line: crate::world::ground::way(&points),
                        width: width.unwrap_or(2.),
                    });
                }
            }
            _ => {}
        }
    }
}
