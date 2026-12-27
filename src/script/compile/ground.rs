//! `ground ... cover=`, `path` and materials made of soils.
use super::*;
use crate::world::ground::MAX_PATHS;
use theo_render::COVERS;

pub(in crate::script) const SEASONS: [&str; 3] = ["summer", "autumn", "winter"];
pub(in crate::script) const KINDS: [&str; 10] = [
    "earth",
    "gravel",
    "cobbles",
    "slabs",
    "planks",
    "cobble",
    "flagstones",
    "stepping",
    "boards",
    "pebbles",
];
/// Kinds made of single stones or boards instead of paint.
const LAID: [&str; 5] = ["cobble", "flagstones", "stepping", "boards", "pebbles"];

/// Whether a `path` line asks for modelled stones, whose detail follows the
/// `quality` of an area.
pub(in crate::script) fn modelled(tail: &str) -> bool {
    tail.split_ascii_whitespace().any(|w| {
        w.starts_with("kerb=")
            || w.starts_with("ruts=")
            || w.strip_prefix("kind=").is_some_and(|k| LAID.contains(&k))
    }) && !tail.contains("detail=")
}

/// One name out of a list, or an error that lists them.
pub(in crate::script) fn one_of<'a>(key: &str, name: &'a str, all: &[&str]) -> Result<&'a str> {
    if !all.contains(&name) {
        return Err(error(format!("use {key}={}", all.join("|"))).detail("option", key));
    }
    Ok(name)
}

/// `mat Floor ground=straw`: soils in world metres on any shape.
pub(super) fn finish(cover: &str, w: &mut Words<'_>) -> Result<Value> {
    let cover = one_of("ground", cover, &COVERS)?;
    let season = one_of("season", w.pop("season").unwrap_or("summer"), &SEASONS)?;
    Ok(
        json!({"color":"808080","roughness":0.9,"metal":0.,"smooth":40.,
        "ground":{"cover":cover,"season":season}}),
    )
}

/// The options of `ground` that need a cover: season, grass, flowers.
fn dress(cover: &str, w: &mut Words<'_>) -> Result<Value> {
    let cover = one_of("cover", cover, &COVERS)?;
    let mut dress = json!({"cover":cover});
    if let Some(season) = w.pop("season") {
        dress["season"] = json!(one_of("season", season, &SEASONS)?);
    }
    for key in ["grass", "flowers"] {
        let amount = w.limited(key, 1., 0., 3.)?;
        if amount != 1. {
            dress[key] = json!(amount);
        }
    }
    Ok(dress)
}

/// `ground ... cover=meadow`: soils, grass and collision for paths.
pub(in crate::script) fn settings(w: &mut Words<'_>) -> Result<Value> {
    let pair = |s: &str| -> Result<[i32; 2]> {
        let (a, b) = s
            .split_once(',')
            .ok_or_else(|| error("use two tile indices x,y"))?;
        let v = |p: &str| {
            p.parse::<i32>()
                .ok()
                .filter(|i| (-2048..=2048).contains(i))
                .ok_or_else(|| error("invalid grid index"))
        };
        Ok([v(a)?, v(b)?])
    };
    let dress = w.pop("cover").map(|c| dress(c, w)).transpose()?;
    if dress.is_none() {
        for key in ["season", "grass", "flowers"] {
            if w.pop(key).is_some() {
                return Err(
                    error(format!("{key}= needs a cover, add cover=meadow")).detail("option", key)
                );
            }
        }
    }
    let grid = pair(w.pop("grid").unwrap_or("2,2"))?;
    let size = w.size_len("size", 24.)?;
    // Paths need steps below a metre. The world holds a million triangles.
    let fine = (size / 0.75).ceil().clamp(24., 128.);
    let most = (150_000. / f64::from(grid[0].max(1) * grid[1].max(1))).sqrt();
    let cells = if dress.is_some() {
        fine.min(most).max(8.) as usize
    } else {
        24
    };
    // Without `cover` the middle tiles stay where they always were.
    let first = match w.pop("first") {
        Some(s) => pair(s)?,
        None if dress.is_some() => grid.map(|n| -(n / 2)),
        None => [-1, -1],
    };
    let mut ground = json!({"first":first,"grid":grid,
        "size":size,"cells":w.n("cells",cells,128)?,"base":w.size_len("base",0.5)?,
        "plaza":w.len("plaza",0.)?,"relief":w.len("relief",1.)?});
    ground["collision"] = match (w.pop("collision"), &dress) {
        (None, Some(_)) | (Some("true"), _) => json!(true),
        (None, None) | (Some("false"), None) => json!(false),
        (Some("false"), Some(_)) => {
            return Err(
                error("a ground with a cover always has collision, leave the option out")
                    .detail("option", "collision"),
            );
        }
        _ => return Err(error("use collision=true or false").detail("option", "collision")),
    };
    if let Some(land) = w.pop("land") {
        ground["land"] = json!(super::land::read(land)?);
    }
    if let Some(dress) = dress {
        ground["dress"] = dress;
    }
    Ok(ground)
}

/// A way worn into the ground.
struct Path {
    points: Vec<[f64; 2]>,
    width: f64,
    kind: String,
    /// Settings of modelled ways, none for painted ones.
    laid: serde_json::Map<String, Value>,
}
/// `kerb=true ruts=.4 wear=.6` and the amount of detail.
fn laid(kind: &str, w: &mut Words<'_>) -> Result<serde_json::Map<String, Value>> {
    let mut all = serde_json::Map::new();
    match w.pop("kerb") {
        Some("true") => {
            all.insert("kerb".into(), json!(true));
        }
        None | Some("false") => {}
        _ => return Err(error("use kerb=true or false").detail("option", "kerb")),
    }
    if kind == "stepping" && all.contains_key("kerb") {
        return Err(
            error("stepping stones lie in the grass, leave the kerb out").detail("option", "kerb"),
        );
    }
    let ruts = w.limited("ruts", 0., 0., 1.)?;
    if ruts > 0. {
        const SOFT: [&str; 5] = ["earth", "gravel", "pebbles", "cobble", "flagstones"];
        if !SOFT.contains(&kind) {
            return Err(
                error(format!("wheels leave ruts= in kind={}", SOFT.join("|")))
                    .detail("option", "ruts"),
            );
        }
        all.insert("ruts".into(), json!(ruts));
    }
    let known = LAID.contains(&kind) || all.contains_key("kerb");
    if let Some(wear) = w.pop("wear") {
        if !known {
            return Err(
                error(format!("wear= needs kerb=true or kind={}", LAID.join("|")))
                    .detail("option", "wear"),
            );
        }
        let wear = wear.parse().ok().filter(|v| (0. ..=1.).contains(v));
        let wear: f64 = wear.ok_or_else(|| error("use wear=0 to 1").detail("option", "wear"))?;
        all.insert("wear".into(), json!(wear));
    }
    if let Some(detail) = w.pop("detail") {
        let detail = one_of("detail", detail, &["hero", "standard", "blockout"])?;
        if detail != "hero" {
            all.insert("detail".into(), json!(detail));
        }
    }
    Ok(all)
}
fn path(w: &mut Words<'_>) -> Result<Path> {
    let kind = one_of("kind", w.pop("kind").unwrap_or("earth"), &KINDS)?.to_owned();
    let laid = laid(&kind, w)?;
    let width = w.limited_len("width", 2., 0.3, 20.)?;
    let mut points: Vec<[f64; 2]> = vec![];
    while w.has() {
        let p: [f64; 2] = w.unit.list(w.next("a point x,y")?)?;
        if points
            .last()
            .is_some_and(|q| (p[0] - q[0]).hypot(p[1] - q[1]) <= 0.1)
        {
            return Err(error("two points of the path are the same, remove one"));
        }
        points.push(p);
    }
    if !(2..=64).contains(&points.len()) {
        return Err(error(
            "path needs 2 to 64 points, such as path -20,0 0,4 20,0",
        ));
    }
    Ok(Path {
        points,
        width,
        kind,
        laid,
    })
}

/// `avoid`: read before all placements, here only its mistakes count.
pub(super) fn strip(w: &mut Words<'_>) -> Result<()> {
    path(w).map(|_| ())
}

/// Middle and half width of a path that scattered copies avoid.
pub(super) struct Way {
    line: Vec<[f64; 2]>,
    half: f64,
    bounds: [f64; 4],
    source: usize,
    /// Otherwise a strip that only keeps copies away.
    pub path: bool,
}
impl Way {
    /// For the check: its line in the script, middle and width.
    pub fn course(&self) -> crate::world::check::Course {
        crate::world::check::Course {
            line: self.source,
            points: self.line.clone(),
            width: 2. * self.half,
        }
    }
    /// Whether a point is on the way or less than `gap` beside it.
    pub fn covers(&self, x: f64, y: f64, gap: f64) -> bool {
        let reach = self.half + gap;
        let [x0, y0, x1, y1] = self.bounds;
        x > x0 - reach
            && y > y0 - reach
            && x < x1 + reach
            && y < y1 + reach
            && self.line.windows(2).any(|p| {
                let ([ax, ay], [bx, by]) = (p[0], p[1]);
                let (dx, dy) = (bx - ax, by - ay);
                let t = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)).clamp(0., 1.);
                (x - ax - dx * t).hypot(y - ay - dy * t) < reach
            })
    }
    pub fn len(&self) -> usize {
        self.line.len()
    }
}
/// All paths of a script. `scatter` avoids them wherever they are written.
/// Mistakes are reported later, together with their line.
pub(super) fn ways(source: &super::super::catalog::Source<'_>) -> Vec<Way> {
    let mut unit = Unit::default();
    let mut list = vec![];
    let text = source.text.trim_start_matches('\u{feff}');
    for (index, line) in text.lines().enumerate() {
        let (cmd, tail) = split(line.trim());
        if cmd == "unit" {
            unit = Unit::parse(tail).unwrap_or(unit);
        } else if matches!(cmd, "path" | "avoid") {
            let Ok(p) = Words::parse(tail, unit).and_then(|mut w| path(&mut w)) else {
                continue;
            };
            let line = if cmd == "path" {
                crate::world::ground::way(&p.points)
            } else {
                p.points
            };
            let ends = |k: usize, f: fn(f64, f64) -> f64| {
                line.iter().map(|p| p[k]).reduce(f).unwrap_or(0.)
            };
            list.push(Way {
                bounds: [
                    ends(0, f64::min),
                    ends(1, f64::min),
                    ends(0, f64::max),
                    ends(1, f64::max),
                ],
                half: 0.5 * p.width,
                line,
                source: source.line(index),
                path: cmd == "path",
            });
        }
    }
    list
}

/// Middles and widths of the paths in a text without any catalog lines.
pub(in crate::script) fn courses(text: &str) -> Vec<(Vec<[f64; 2]>, f64)> {
    let all = ways(&plain(text)).into_iter().filter(|w| w.path);
    all.map(|w| (w.line, 2. * w.half)).collect()
}
fn plain(text: &str) -> super::super::catalog::Source<'_> {
    super::super::catalog::Source {
        text: text.into(),
        origins: vec![],
        linked: false,
        quality: "",
        styles: Default::default(),
        spaces: vec![],
        frames: vec![],
        known: Default::default(),
        stage: None,
        made: Default::default(),
    }
}
/// The buildings of a text without any catalog lines.
pub(in crate::script) fn built(text: &str) -> crate::generate::plots::Plots {
    super::plot::find(&plain(text)).unwrap_or_default()
}
/// Give a ground the paths and buildings of a text. Mistakes are reported
/// later, together with their line.
pub(in crate::script) fn finished(text: &str, ground: &mut Value) {
    let mut job = json!({"ground":ground.take()});
    let mut unit = Unit::default();
    for (cmd, tail) in text.lines().map(|l| split(l.trim())) {
        if cmd == "unit" {
            unit = Unit::parse(tail).unwrap_or(unit);
        } else if cmd == "path" {
            let _ = Words::parse(tail, unit).and_then(|mut w| wear(&mut job, &mut w));
        }
    }
    if let Some(plots) = super::plot::find(&plain(text))
        .ok()
        .filter(|p| !p.is_empty())
    {
        let firm = job["ground"].get("hills").is_some();
        job["ground"]["plots"] = if firm {
            json!(plots.firm())
        } else {
            json!(plots)
        };
    }
    *ground = job["ground"].take();
}

/// Add a `path` line to the ground above it.
pub(super) fn wear(job: &mut Value, w: &mut Words<'_>) -> Result<()> {
    let p = path(w)?;
    let ground = job
        .get_mut("ground")
        .ok_or_else(|| error("put the ground above the path, such as ground cover=meadow"))?;
    let dress = ground.get_mut("dress").ok_or_else(|| {
        error("a path needs soils, add cover=meadow to the ground or ground=meadow to the area")
    })?;
    if dress.get("paths").is_none() {
        dress["paths"] = json!([]);
    }
    let list = dress["paths"].as_array_mut().expect("a list of paths");
    if list.len() >= MAX_PATHS {
        return Err(Diagnostic::limit("paths", MAX_PATHS));
    }
    // Planks lie on a bed of earth. Modelled stones need no paint of their own.
    let free = |kind: &str| LAID.contains(&kind) && kind != "pebbles";
    let bed = |kind: &str| match kind {
        "planks" => "earth".to_owned(),
        "pebbles" => "gravel".to_owned(),
        _ => kind.to_owned(),
    };
    let mut kinds: BTreeSet<_> = list
        .iter()
        .filter_map(|p| p["kind"].as_str())
        .chain([&*p.kind])
        .filter(|k| !free(k))
        .map(bed)
        .collect();
    if free(&p.kind) {
        kinds.clear();
    }
    if kinds.len() > 2 {
        return Err(
            error("one ground takes paths of two kinds, use one of them again")
                .detail("option", "kind"),
        );
    }
    let mut way = json!({"points":p.points,"width":p.width,"kind":p.kind});
    way.as_object_mut().expect("a way").extend(p.laid);
    list.push(way);
    Ok(())
}

/// Lower the terrain below a water surface. `outline` is its closed shore,
/// `level` the height of the water, `depth` the deepest place below it and
/// `bank` the width of the slope on both sides. Works on every ground.
#[allow(dead_code)]
pub(in crate::script) fn lower(
    job: &mut Value,
    outline: &[[f64; 2]],
    level: f64,
    depth: f64,
    bank: f64,
) -> Result<()> {
    let ground = job
        .get_mut("ground")
        .ok_or_else(|| error("put the ground above the water"))?;
    if ground.get("dips").is_none() {
        ground["dips"] = json!([]);
    }
    let list = ground["dips"].as_array_mut().expect("a list of dips");
    if list.len() >= 64 {
        return Err(Diagnostic::limit("dips", 64));
    }
    list.push(json!({"outline":outline,"level":level,"depth":depth,"bank":bank}));
    Ok(())
}
