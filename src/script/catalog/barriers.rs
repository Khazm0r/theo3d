//! `barrier` lines: walls, fences and hedges along points. They are laid out
//! after all other lines, because they follow the finished ground and leave
//! gaps for the paths.
use super::spaces::{neat, show};
use super::styles::own::Group;
use super::*;
use crate::script::build::barrier::{Decay, PERIOD};
use crate::script::words::seed;

/// A line that waits for the end of the script.
#[derive(Clone)]
pub(super) struct Barrier {
    line: usize,
    tail: String,
    unit: Unit,
    mood: String,
}

#[derive(Clone, Copy, PartialEq)]
enum Family {
    /// Stone, brick and plaster with worked ends and corners.
    Wall,
    Town,
    /// Posts at the start of each piece.
    Fence,
    /// Neither posts nor stones at the ends.
    Plain,
}
/// Name, family, length of a piece, height, thickness.
type Kind = (&'static str, Family, f64, f64, f64);
const KINDS: [Kind; 11] = [
    ("fieldstone", Family::Wall, 2.4, 1.1, 0.5),
    ("ashlar", Family::Wall, 2.4, 1.8, 0.45),
    ("brick", Family::Wall, 2.4, 1.8, 0.36),
    ("plaster", Family::Wall, 3., 2., 0.36),
    ("town", Family::Town, 4., 6., 2.6),
    ("palisade", Family::Plain, 2., 2.8, 0.2),
    ("planks", Family::Fence, 2., 1.6, 0.1),
    ("wattle", Family::Plain, 1.8, 1.2, 0.09),
    ("rails", Family::Fence, 2.4, 1.2, 0.13),
    ("iron", Family::Fence, 2.2, 1.7, 0.34),
    ("hedge", Family::Plain, 2., 1.5, 0.8),
];
/// Sharper turns need a corner of its own stones.
const CORNER: f64 = 35.;
/// Height of a room in a tower above the walk.
const ROOM: f64 = 3.;
/// Distinct models of one line before its pieces get more alike.
const MODELS: usize = 160;

/// Colours of a style: stone, wood, plaster, brick, roof tiles, iron, leaves.
const LOOKS: [(&str, [&str; 7]); 11] = [
    (
        "stone",
        [
            "8f8678", "6e5842", "d8cdb4", "7d4636", "8f573d", "2b2a2a", "40592a",
        ],
    ),
    (
        "castle",
        [
            "8c8375", "64503a", "cfc3a6", "7d4433", "6f4a3a", "2a2a2c", "3d5528",
        ],
    ),
    (
        "temple",
        [
            "cfc0a2", "7b5a3c", "eee6d6", "a5684a", "a9603c", "4a4032", "4a6130",
        ],
    ),
    (
        "industrial",
        [
            "8a8680", "7d664c", "c9c4b8", "76402f", "5a5a5c", "26282b", "435a30",
        ],
    ),
    (
        "timber",
        [
            "8f8778", "785e44", "e2d6bb", "8a4a33", "8f5236", "2d2b2a", "45602a",
        ],
    ),
    (
        "elven",
        [
            "b9b9a9", "a48f70", "dfe0d4", "a58f78", "5f7f74", "6f6a52", "4a6a3a",
        ],
    ),
    (
        "dwarven",
        [
            "626a72", "4f3a2a", "96928c", "5f4a44", "3e4550", "4a3a28", "3a4c2c",
        ],
    ),
    (
        "desert",
        [
            "c9a777", "7a5436", "e3c79c", "b07a4c", "a8663c", "3a2f28", "5c6a34",
        ],
    ),
    (
        "station",
        [
            "9a9fa3", "8a8f92", "cfd3d4", "7f8488", "6b7277", "3c4348", "44603c",
        ],
    ),
    (
        "nordic",
        [
            "7c7f80", "6a5038", "d5d2c6", "75453a", "4c5054", "2a2c2e", "3a5030",
        ],
    ),
    (
        "underworld",
        [
            "4e4856", "3a333b", "6d6470", "42343c", "352f3b", "2c2a30", "3a4236",
        ],
    ),
];
/// A colour made lighter or darker.
fn shade(hex: &str, k: f64) -> String {
    let n = u32::from_str_radix(hex, 16).unwrap_or(0x808080);
    let part = |s: u32| ((f64::from((n >> s) & 255) * k).round().min(255.)) as u32;
    format!("{:02x}{:02x}{:02x}", part(16), part(8), part(0))
}
/// All materials of a style by their role.
fn paints(style: &str) -> Vec<(&'static str, String)> {
    let all = LOOKS.iter().find(|l| l.0 == style).unwrap_or(&LOOKS[0]).1;
    let [stone, wood, plaster, brick, tile, iron, leaf] = all;
    let hewn = |k: f64, more: &str| format!("{} detail=hewn {more}", shade(stone, k));
    vec![
        ("Stone", hewn(1., "age=.45")),
        ("Pale", hewn(1.14, "age=.4")),
        ("Dark", hewn(0.8, "age=.5")),
        ("Mossy", hewn(0.86, "age=.55 moss=5c7031,.45")),
        ("Cope", hewn(1.08, "age=.5")),
        (
            "Core",
            format!(
                "{} detail=stone frequency=7 bump=.06 contrast=.4 rough=.96",
                shade(stone, 0.72)
            ),
        ),
        (
            "Moss",
            "566a2e detail=stone frequency=18 bump=.05 contrast=.5 rough=.98".into(),
        ),
        (
            "Brick",
            format!(
                "{brick} 8d8073 texture=brick scale=.75,.75 texels=512 detail=stone frequency=1.7 contrast=.3 bump=.06 rough=.9"
            ),
        ),
        (
            "Clay",
            format!("{brick} detail=stone frequency=9 contrast=.3 bump=.03 rough=.9"),
        ),
        (
            "Plaster",
            format!("{plaster} detail=stone frequency=1.3 contrast=.16 bump=.012 rough=.93"),
        ),
        (
            "Tile",
            format!("{tile} detail=stone frequency=5 contrast=.35 bump=.03 rough=.88"),
        ),
        ("Wood", format!("{wood} detail=wood age=.55")),
        ("Board", format!("{} detail=wood age=.6", shade(wood, 1.16))),
        ("Grey", format!("{} detail=wood age=.75", shade(wood, 0.86))),
        ("Twig", format!("{} detail=wood age=.4", shade(wood, 0.72))),
        (
            "Iron",
            format!("{iron} detail=metal metal=.55 rough=.56 rust=.15"),
        ),
        (
            "Leaf",
            format!("{leaf} detail=stone frequency=16 bump=.02 contrast=.45 rough=.85"),
        ),
        (
            "Leaves",
            format!(
                "{} detail=stone frequency=16 bump=.02 contrast=.45 rough=.85",
                shade(leaf, 1.12)
            ),
        ),
    ]
}

type P2 = [f64; 2];
fn gap(a: P2, b: P2) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// One straight side between two points.
struct Leg {
    from: P2,
    dir: P2,
    long: f64,
    /// Degrees.
    yaw: f64,
}
impl Leg {
    fn at(&self, s: f64, side: f64) -> P2 {
        [
            self.from[0] + self.dir[0] * s - self.dir[1] * side,
            self.from[1] + self.dir[1] * s + self.dir[0] * side,
        ]
    }
    /// Place along the side and distance from it.
    fn find(&self, p: P2) -> (f64, f64) {
        let d = [p[0] - self.from[0], p[1] - self.from[1]];
        let s = (d[0] * self.dir[0] + d[1] * self.dir[1]).clamp(0., self.long);
        (s, gap(self.at(s, 0.), p))
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Hole {
    Gate,
    Gap,
}
/// An opening in one side.
#[derive(Clone, Copy, Debug)]
struct Opening {
    leg: usize,
    mid: f64,
    wide: f64,
    hole: Hole,
}
/// How a stretch of pieces ends.
#[derive(Clone, Copy, PartialEq)]
enum End {
    /// Neighbours go on, turned by this many degrees.
    Turn(f64),
    Open,
    /// Hidden in a pier or a tower.
    Hidden,
}
/// Pieces without an opening between them.
struct Stretch {
    leg: usize,
    span: [f64; 2],
    ends: [End; 2],
    /// Middle of an arch in this stretch and its width.
    arch: Option<(f64, f64)>,
}
struct Piece {
    leg: usize,
    span: [f64; 2],
    ends: [End; 2],
    arch: Option<(f64, f64)>,
    z: [f64; 2],
    slope: f64,
}

/// What a line asks for.
struct Ask {
    kind: Kind,
    legs: Vec<Leg>,
    closed: bool,
    high: f64,
    thick: f64,
    ruin: f64,
    seed: u32,
    id: String,
    z: Option<f64>,
    gates: Vec<(P2, Option<f64>, Hole)>,
    crossing: Option<Hole>,
    towers: Vec<P2>,
    /// Sets of stones or boards for pieces of the same form.
    variants: usize,
}

fn spots(w: &mut Words<'_>, key: &str) -> Result<Vec<(P2, Option<f64>)>> {
    let Some(text) = w.pop(key) else {
        return Ok(vec![]);
    };
    text.split('|')
        .map(|s| {
            if s.matches(',').count() == 2 {
                let [x, y, wide] = w.unit.list(s)?;
                if !(0.6..=12.).contains(&wide) {
                    let why = format!("{key}= takes a width of 0.6 to 12 m");
                    return Err(error(why).detail("option", key.to_owned()));
                }
                Ok(([x, y], Some(wide)))
            } else {
                Ok((w.unit.list(s)?, None))
            }
        })
        .collect()
}

fn ask(w: &mut Words<'_>, usual: u32) -> Result<Ask> {
    let name = w.pop("kind").unwrap_or("fieldstone");
    let kind = *KINDS.iter().find(|k| k.0 == name).ok_or_else(|| {
        let all: Vec<_> = KINDS.iter().map(|k| k.0).collect();
        error(format!("use kind={}", all.join("|"))).detail("option", "kind")
    })?;
    let town = kind.1 == Family::Town;
    let range = if town { (3.5, 14.) } else { (0.5, 5.) };
    let high = w.limited_len("height", kind.3, range.0, range.1)?;
    let range = match kind.1 {
        Family::Town => (1.8, 6.),
        Family::Wall => (0.24, 1.5),
        _ => (0.05, 2.),
    };
    let thick = w.limited_len("thickness", kind.4, range.0, range.1)?;
    let close = w.flag("close")?;
    let left = match w.pop("side") {
        None | Some("right") => false,
        Some("left") => true,
        _ => return Err(error("use side=left or right").detail("option", "side")),
    };
    let ruin = w.limited("ruin", 0., 0., 1.)?;
    let seed = w
        .pop("seed")
        .map_or(Ok(usual), crate::script::compile::to_seed)?;
    let id = w.pop("id").unwrap_or("ThBarrier").to_owned();
    crate::script::words::ident(&id)?;
    if id.len() > 40 {
        return Err(error("use a shorter id for this barrier").detail("option", "id"));
    }
    let variants = w.whole("variants", 5, 5)?.max(1);
    let z = match w.clone().pop("z") {
        Some(_) => Some(w.len("z", 0.)?),
        None => None,
    };
    let mut gates = vec![];
    for (key, hole) in [("gate", Hole::Gate), ("gap", Hole::Gap)] {
        gates.extend(spots(w, key)?.into_iter().map(|(p, wide)| (p, wide, hole)));
    }
    let crossing = match w.pop("crossing") {
        None | Some("gate") => Some(Hole::Gate),
        Some("gap") => Some(Hole::Gap),
        Some("none") => None,
        _ => {
            let why = "use crossing=gate, gap or none";
            return Err(error(why).detail("option", "crossing"));
        }
    };
    let towers = w.pop("towers");
    if towers.is_some() && !town {
        let why = "towers= is for kind=town, other barriers have none";
        return Err(error(why).detail("option", "towers"));
    }
    let mut points: Vec<P2> = vec![];
    while w.has() {
        let p: P2 = w.unit.list(w.next("a point x,y")?)?;
        if points.last().is_some_and(|q| gap(p, *q) < 0.3) {
            return Err(error("two points of the barrier are the same, remove one"));
        }
        points.push(p);
    }
    let ring = points.len() > 3 && gap(points[0], points[points.len() - 1]) < 0.3;
    if ring {
        points.pop();
    }
    let closed = ring || close;
    if !(2 + usize::from(closed)..=256).contains(&points.len()) {
        return Err(error(
            "barrier needs 2 to 256 points, 3 for a ring, such as barrier 0,0 12,0 12,8",
        ));
    }
    let n = points.len();
    let area: f64 = (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            a[0] * b[1] - a[1] * b[0]
        })
        .sum();
    // The outer side is to the right of the line.
    if if closed { (area < 0.) != left } else { left } {
        points.reverse();
    }
    let legs: Vec<_> = (0..if closed { n } else { n - 1 })
        .map(|i| {
            let (from, to) = (points[i], points[(i + 1) % n]);
            let long = gap(from, to);
            let dir = [(to[0] - from[0]) / long, (to[1] - from[1]) / long];
            Leg {
                from,
                dir,
                long,
                yaw: libm::atan2(dir[1], dir[0]).to_degrees(),
            }
        })
        .collect();
    let total: f64 = legs.iter().map(|l| l.long).sum();
    if total > 5000. {
        return Err(error("a barrier is at most 5 km long, use several lines"));
    }
    let towers = match towers {
        None | Some("none") => vec![],
        Some("corners") => points.clone(),
        Some(s) if s.contains(',') => {
            let all: Result<Vec<P2>> = s.split('|').map(|s| w.unit.list(s)).collect();
            all?
        }
        Some(s) => {
            let n: usize = s
                .parse()
                .ok()
                .filter(|n| (1..=64).contains(n))
                .ok_or_else(|| {
                    error("use towers=corners, a number or points x,y|x,y")
                        .detail("option", "towers")
                })?;
            let steps = if closed { n } else { (n - 1).max(1) };
            (0..n)
                .map(|i| {
                    let mut s = total * i as f64 / steps as f64;
                    let mut leg = 0;
                    while leg + 1 < legs.len() && s > legs[leg].long {
                        s -= legs[leg].long;
                        leg += 1;
                    }
                    // Close to a corner it stands on it.
                    let l = &legs[leg];
                    let s = if s < 5. {
                        0.
                    } else if s > l.long - 5. {
                        l.long
                    } else {
                        s
                    };
                    l.at(s, 0.)
                })
                .collect()
        }
    };
    Ok(Ask {
        kind,
        legs,
        closed,
        high,
        thick,
        ruin,
        seed,
        id,
        z,
        gates,
        crossing,
        towers,
        variants,
    })
}

/// Turn from one side to the next in degrees, left is positive.
fn turn(a: &Leg, b: &Leg) -> f64 {
    let cross = a.dir[0] * b.dir[1] - a.dir[1] * b.dir[0];
    let dot = a.dir[0] * b.dir[0] + a.dir[1] * b.dir[1];
    libm::atan2(cross, dot).to_degrees()
}

/// Where a line crosses a side: the place and the sine between them.
fn crossings(leg: &Leg, line: &[P2]) -> Vec<(f64, f64)> {
    let mut all = vec![];
    for p in line.windows(2) {
        let d = [p[1][0] - p[0][0], p[1][1] - p[0][1]];
        let det = leg.dir[0] * d[1] - leg.dir[1] * d[0];
        let long = d[0].hypot(d[1]);
        if det.abs() < 0.1 * long {
            continue;
        }
        let r = [p[0][0] - leg.from[0], p[0][1] - leg.from[1]];
        let s = (r[0] * d[1] - r[1] * d[0]) / det;
        let t = (r[0] * leg.dir[1] - r[1] * leg.dir[0]) / det;
        if (0. ..=leg.long).contains(&s) && (0. ..1.).contains(&t) {
            all.push((s, det.abs() / long));
        }
    }
    all
}

/// A square tower over the line.
struct Tower {
    at: P2,
    yaw: f64,
    side: f64,
    /// Sides that a wall reaches and how far from their middle.
    doors: [Option<f64>; 4],
    z: f64,
    /// Place along the whole line in pieces, for ruins.
    cell: usize,
}
impl Tower {
    fn new(at: P2, dirs: &[P2], side: f64) -> Self {
        // Turned so that the walls meet its sides as straight as possible.
        let angle = |d: P2| libm::atan2(d[1], d[0]).to_degrees();
        let first = dirs.first().map_or(0., |d| angle(*d));
        let off = dirs.get(1).map_or(0., |d| {
            let t = angle(*d) - first;
            t - 90. * (t / 90.).round()
        });
        let yaw = first + 0.5 * off;
        let mut tower = Self {
            at,
            yaw,
            side,
            doors: [None; 4],
            z: 0.,
            cell: 0,
        };
        for d in dirs {
            let (face, _, across) = tower.exit(*d);
            let most = 0.5 * side - 1.25;
            tower.doors[face] = Some(across.clamp(-most, most));
        }
        tower
    }
    /// Side through which a direction leaves, the distance to it and the
    /// place on it. Sides count from +X against the clock.
    fn exit(&self, d: P2) -> (usize, f64, f64) {
        let t = libm::atan2(d[1], d[0]).to_degrees() - self.yaw;
        let face = (t / 90.).round();
        let rest = (t - 90. * face).to_radians();
        let half = 0.5 * self.side;
        let face = (face as i64).rem_euclid(4) as usize;
        (face, half / libm::cos(rest), half * libm::tan(rest))
    }
}

/// Models of one line and where they stand.
#[derive(Default)]
struct Plan {
    /// Shapes of each model by its number.
    models: Vec<String>,
    known: BTreeMap<String, usize>,
    puts: Vec<(usize, [f64; 3], f64)>,
}
impl Plan {
    fn put(&mut self, shape: String, at: [f64; 3], yaw: f64) {
        let next = self.models.len();
        let index = *self.known.entry(shape.clone()).or_insert(next);
        if index == next {
            self.models.push(shape);
        }
        self.puts.push((index, at, yaw));
    }
}
/// Heights of the ground for many points at once.
struct Relief<'a> {
    land: Option<&'a crate::world::Heights>,
    flat: f64,
}
impl Relief<'_> {
    fn heights(&self, points: &[P2]) -> Result<Vec<f64>> {
        match self.land {
            Some(land) if !points.is_empty() => {
                let points = points.iter().map(|p| [p[0] as f32, p[1] as f32, 0.]);
                land.at(&points.collect::<Vec<_>>())
            }
            _ => Ok(vec![self.flat; points.len()]),
        }
    }
}
/// Numbers of a few digits keep pieces alike.
fn round(x: f64) -> f64 {
    (x * 1000.).round() / 1000. + 0.
}
fn chance(seed_: u32, salt: &str, i: usize) -> f64 {
    let s = seed(
        salt,
        seed_.wrapping_add((i as u32).wrapping_mul(0x9e37_79b9)),
    );
    f64::from(s) / 4_294_967_296.
}

struct Layout<'a> {
    ask: &'a Ask,
    relief: Relief<'a>,
    ways: &'a [(Vec<P2>, f64)],
    plain: bool,
}
impl Layout<'_> {
    fn family(&self) -> Family {
        self.ask.kind.1
    }
    /// Material roles of a part.
    fn mats(&self, part: &str) -> &'static str {
        let old = self.ask.ruin >= 0.25;
        match (part, self.ask.kind.0) {
            ("run" | "heap", "brick") => "Brick/Stone/Pale/Clay/Core/Moss",
            ("run" | "heap", "plaster") => "Plaster/Stone/Pale/Tile/Brick/Moss",
            ("run" | "post", "iron") if old => "Iron/Stone/Mossy/Cope/Core/Moss",
            ("run" | "post", "iron") => "Iron/Stone/Pale/Cope/Core/Moss",
            ("run", "hedge") => "Leaf/Leaves/Twig",
            (_, "palisade" | "planks" | "wattle" | "rails" | "hedge") | ("leaf", _) => {
                "Wood/Board/Grey/Iron/Twig"
            }
            _ if old => "Stone/Mossy/Dark/Cope/Core/Moss",
            _ => "Stone/Pale/Dark/Cope/Core/Moss",
        }
    }
    fn shape(&self, part: &str, kind: &str, size: [f64; 3], more: &str, seed: u32) -> String {
        let mats: Vec<_> = self
            .mats(part)
            .split('/')
            .map(|r| format!("ThBarrier{r}"))
            .collect();
        let size = size.map(|v| round(v).to_string()).join(",");
        let plain = if self.plain { " plain=true" } else { "" };
        format!(
            "seed={seed}\n  barrier {part} {kind} {} {size}{more}{plain}",
            mats.join("/")
        )
    }
    fn decay(&self, cell: usize) -> String {
        if self.ask.ruin <= 0. {
            return String::new();
        }
        let a = self.ask;
        format!(
            " ruin={} wild={} cell={}",
            neat(a.ruin),
            a.seed,
            cell % PERIOD
        )
    }

    /// Openings of the script and of the paths, without any overlap.
    fn openings(&self) -> Result<Vec<Opening>> {
        let a = self.ask;
        let usual = if self.family() == Family::Town {
            3.
        } else {
            1.6
        };
        let mut all: Vec<Opening> = vec![];
        let mut fit = |leg: usize, s: f64, wide: f64, hole: Hole, own: bool| -> Result<()> {
            let long = a.legs[leg].long;
            // Piers and the stones of an arch need some room beside it.
            let edge = 0.5 * wide
                + match (self.family(), hole) {
                    (Family::Town, Hole::Gate) => 1.4 + 0.6 * a.thick,
                    (Family::Town, _) => 0.7 * a.thick,
                    _ => 0.7 + 0.5 * a.thick,
                };
            if 2. * edge > long {
                if !own {
                    return Ok(());
                }
                return Err(error(format!(
                    "a gate of {wide} m needs a straight side of {} m",
                    (20. * edge).ceil() / 10.
                ))
                .detail("option", "gate"));
            }
            let mid = s.clamp(edge, long - edge);
            let hit =
                |o: &&Opening| o.leg == leg && (o.mid - mid).abs() < 0.5 * (o.wide + wide) + 1.2;
            if all.iter().any(|o| hit(&o)) {
                if own {
                    return Err(
                        error("two gates or gaps overlap, move one").detail("option", "gate")
                    );
                }
                return Ok(());
            }
            all.push(Opening {
                leg,
                mid,
                wide,
                hole,
            });
            Ok(())
        };
        for (p, wide, hole) in &a.gates {
            let near = a.legs.iter().map(|l| l.find(*p)).enumerate();
            let (leg, (s, far)) = near
                .min_by(|x, y| x.1.1.total_cmp(&y.1.1))
                .expect("a barrier has a side");
            if far > 2. {
                let key = if *hole == Hole::Gate { "gate" } else { "gap" };
                return Err(error(format!(
                    "{key}={},{} lies {:.1} m beside the barrier",
                    p[0], p[1], far
                ))
                .detail("option", key));
            }
            fit(leg, s, wide.unwrap_or(usual), *hole, true)?;
        }
        if let Some(hole) = a.crossing {
            for (line, wide) in self.ways {
                for (i, leg) in a.legs.iter().enumerate() {
                    for (s, sine) in crossings(leg, line) {
                        let wide = ((wide / sine + 0.3) * 10.).ceil() / 10.;
                        fit(i, s, wide.clamp(1.2, 12.), hole, false)?;
                    }
                }
            }
        }
        all.sort_by(|a, b| (a.leg, a.mid).partial_cmp(&(b.leg, b.mid)).unwrap());
        Ok(all)
    }
    fn towers(&self) -> Result<Vec<Tower>> {
        let a = self.ask;
        let side = (a.thick + 2.8).max(5.);
        let mut all: Vec<Tower> = vec![];
        for p in &a.towers {
            let mut dirs = vec![];
            let mut at = *p;
            for (i, leg) in a.legs.iter().enumerate() {
                let (s, far) = leg.find(*p);
                if far > 2. {
                    continue;
                }
                at = leg.at(s, 0.);
                let back = [-leg.dir[0], -leg.dir[1]];
                if s > leg.long - 0.5 {
                    at = leg.at(leg.long, 0.);
                    dirs.push(back);
                    let next = a.legs.get(i + 1).or(a.legs.first().filter(|_| a.closed));
                    dirs.extend(next.map(|l| l.dir));
                } else if s < 0.5 {
                    at = leg.from;
                    if i > 0 || a.closed {
                        let before = &a.legs[(i + a.legs.len() - 1) % a.legs.len()];
                        dirs.push([-before.dir[0], -before.dir[1]]);
                    }
                    dirs.push(leg.dir);
                } else {
                    dirs.extend([back, leg.dir]);
                }
                break;
            }
            if dirs.is_empty() {
                let why = format!("towers= point {},{} lies beside the barrier", p[0], p[1]);
                return Err(error(why).detail("option", "towers"));
            }
            if all.iter().any(|t| gap(t.at, at) < side + 2.) {
                return Err(
                    error("two towers stand too close, use fewer").detail("option", "towers")
                );
            }
            all.push(Tower::new(at, &dirs, side));
        }
        Ok(all)
    }
    /// Straight stretches between corners, openings and towers.
    fn stretches(&self, holes: &[Opening], towers: &[Tower]) -> Vec<Stretch> {
        let a = self.ask;
        let n = a.legs.len();
        let mut all = vec![];
        for (i, leg) in a.legs.iter().enumerate() {
            let before = (i > 0 || a.closed).then(|| turn(&a.legs[(i + n - 1) % n], leg));
            let after = (i + 1 < n || a.closed).then(|| turn(leg, &a.legs[(i + 1) % n]));
            let end = |t: Option<f64>| t.map_or(End::Open, End::Turn);
            // Parts of the side that something else fills, in order.
            let mut cuts: Vec<([f64; 2], End)> = vec![];
            for t in towers {
                let (s, far) = leg.find(t.at);
                if far > 0.1 {
                    continue;
                }
                let back = t.exit([-leg.dir[0], -leg.dir[1]]).1 - 0.28;
                let on = t.exit(leg.dir).1 - 0.28;
                cuts.push(([s - back, s + on], End::Hidden));
            }
            let mut arches = vec![];
            for o in holes.iter().filter(|o| o.leg == i) {
                if self.family() == Family::Town && o.hole == Hole::Gate {
                    arches.push((o.mid, o.wide));
                    continue;
                }
                let (more, end) = match (self.family(), o.hole) {
                    (Family::Wall, Hole::Gate) => (0.5 * a.thick, End::Hidden),
                    (Family::Fence, Hole::Gate) if a.kind.0 == "iron" => (0.2, End::Hidden),
                    _ => (0., End::Open),
                };
                let half = 0.5 * o.wide + more;
                cuts.push(([o.mid - half, o.mid + half], end));
            }
            cuts.sort_by(|a, b| a.0[0].total_cmp(&b.0[0]));
            let mut from = (0., end(before));
            let last = (leg.long, end(after));
            let close = cuts.iter().map(|(c, e)| (c[0], *e));
            let open = cuts.iter().map(|(c, e)| (c[1], *e));
            let ends: Vec<_> = close
                .chain([last])
                .zip(open.map(Some).chain([None]))
                .collect();
            for (to, next) in ends {
                if to.0 - from.0 > 0.15 {
                    // An arch has a stretch of its own.
                    let mut s = from;
                    for (mid, wide) in &arches {
                        let half = 0.5 * wide + 1.3;
                        if *mid < s.0 || *mid > to.0 {
                            continue;
                        }
                        let lo = (mid - half).max(s.0);
                        let hi = (mid + half).min(to.0);
                        if lo - s.0 > 0.15 {
                            all.push(Stretch {
                                leg: i,
                                span: [s.0, lo],
                                ends: [s.1, End::Turn(0.)],
                                arch: None,
                            });
                        }
                        let ends = [
                            if lo - s.0 > 0.15 { End::Turn(0.) } else { s.1 },
                            if to.0 - hi > 0.15 {
                                End::Turn(0.)
                            } else {
                                to.1
                            },
                        ];
                        all.push(Stretch {
                            leg: i,
                            span: [lo, hi],
                            ends,
                            arch: Some((mid - lo, *wide)),
                        });
                        s = (hi, End::Turn(0.));
                    }
                    if to.0 - s.0 > 0.15 {
                        all.push(Stretch {
                            leg: i,
                            span: [s.0, to.0],
                            ends: [s.1, to.1],
                            arch: None,
                        });
                    }
                }
                if let Some(next) = next {
                    from = next;
                }
            }
        }
        all
    }
    /// Cut the stretches into pieces of few different lengths.
    fn pieces(&self, all: &[Stretch]) -> Vec<Piece> {
        let mut list = vec![];
        for s in all {
            let long = s.span[1] - s.span[0];
            let n = if s.arch.is_some() {
                1
            } else {
                (long / self.ask.kind.2).round().max(1.) as usize
            };
            let least = ((long / n as f64) * 10. + 1e-6).floor() / 10.;
            let more = ((long - least * n as f64) * 10. + 1e-6).floor() as usize;
            let mut x = s.span[0];
            for i in 0..n {
                let far = if i + 1 == n {
                    s.span[1]
                } else {
                    // The longer ones lie evenly between the others.
                    let extra = (i + 1) * more / n > i * more / n;
                    x + least + if extra { 0.1 } else { 0. }
                };
                list.push(Piece {
                    leg: s.leg,
                    span: [x, far],
                    ends: [
                        if i == 0 { s.ends[0] } else { End::Turn(0.) },
                        if i + 1 == n { s.ends[1] } else { End::Turn(0.) },
                    ],
                    arch: s.arch,
                    z: [0.; 2],
                    slope: 0.,
                });
                x = far;
            }
        }
        list
    }
    /// Let the pieces follow the ground in steps of `grain`.
    fn climb(&self, list: &mut [Piece], ground: &[[f64; 2]], grain: f64) {
        let mut z = 0.;
        let n = list.len();
        for i in 0..n {
            let long = list[i].span[1] - list[i].span[0];
            let fresh = !matches!(list[i].ends[0], End::Turn(_)) || i == 0;
            if fresh {
                z = ground[i][0];
            }
            // The next piece or both starts of a ring share this height.
            let joined = matches!(list[i].ends[1], End::Turn(_)) && i + 1 == n;
            let goal = if joined { list[0].z[0] } else { ground[i][1] };
            let mut slope = (goal - z) / long;
            if self.family() == Family::Town && list[i].arch.is_some() {
                slope = 0.;
            } else if joined {
                slope = round(slope);
            } else {
                slope = round((slope / grain).round() * grain);
            }
            slope = slope.clamp(-1.6, 1.6);
            let p = &mut list[i];
            p.slope = slope;
            p.z = [z, z + slope * long];
            z = p.z[1];
        }
    }

    fn build(&self, holes: &[Opening], towers: &mut [Tower]) -> Result<Plan> {
        let a = self.ask;
        let mut pieces = self.pieces(&self.stretches(holes, towers));
        if pieces.is_empty() {
            return Err(error("this barrier is too short for its gates"));
        }
        let ends: Vec<_> = pieces
            .iter()
            .flat_map(|p| p.span.map(|s| a.legs[p.leg].at(s, 0.)))
            .collect();
        let z = self.relief.heights(&ends)?;
        // Both ends of neighbours take the same height.
        let ground: Vec<[f64; 2]> = z.chunks(2).map(|z| [z[0], z[1]]).collect();
        let mut plan = Plan::default();
        for (grain, variants) in [(0.05, 5), (0.1, 3), (0.2, 2), (0.2, 1)] {
            if variants > a.variants && a.variants > 1 {
                continue;
            }
            let variants = variants.min(a.variants);
            self.climb(&mut pieces, &ground, grain);
            plan = Plan::default();
            self.runs(&mut plan, &pieces, variants);
            if plan.models.len() <= MODELS {
                break;
            }
        }
        self.joints(&mut plan, &pieces);
        self.gates(&mut plan, &pieces, holes)?;
        if a.ruin > 0. {
            self.fallen(&mut plan, &pieces, holes)?;
        }
        self.keeps(&mut plan, &pieces, towers)?;
        Ok(plan)
    }
    fn runs(&self, plan: &mut Plan, pieces: &[Piece], variants: usize) {
        let a = self.ask;
        let mut last = usize::MAX;
        for (i, p) in pieces.iter().enumerate() {
            let leg = &a.legs[p.leg];
            let mut more = String::new();
            let mut join = [0, 0];
            let mut miter = [0., 0.];
            for e in 0..2 {
                if let End::Turn(t) = p.ends[e] {
                    join[e] = i32::from(t.abs() < CORNER);
                    let tan = libm::tan((0.5 * t.clamp(-150., 150.)).to_radians());
                    miter[e] = round(if e == 0 { tan } else { -tan });
                }
            }
            if join != [0, 0] {
                more += &format!(" join={},{}", join[0], join[1]);
            }
            if miter != [0., 0.] {
                more += &format!(" miter={},{}", miter[0], miter[1]);
            }
            if p.slope != 0. {
                more += &format!(" slope={}", neat(p.slope));
            }
            if let Some((mid, wide)) = p.arch {
                more += &format!(
                    " arch={},{},{}",
                    round(mid),
                    round(wide),
                    round(self.arch(wide))
                );
            }
            more += &self.decay(i);
            let mut v = (chance(a.seed, "piece", i) * variants as f64) as usize;
            if v == last {
                v = (v + 1) % variants;
            }
            last = v;
            let size = [p.span[1] - p.span[0], a.thick, a.high];
            let shape = self.shape("run", a.kind.0, size, &more, 11 + v as u32);
            let at = leg.at(p.span[0], 0.);
            plan.put(shape, [at[0], at[1], p.z[0]], leg.yaw);
        }
    }
    /// Height of the opening in a town wall.
    fn arch(&self, wide: f64) -> f64 {
        (wide * 1.15).max(2.7).min(self.ask.high - 0.9)
    }
    /// Stones at corners and free ends, the last posts.
    fn joints(&self, plan: &mut Plan, pieces: &[Piece]) {
        let a = self.ask;
        let family = self.family();
        let stony = matches!(family, Family::Wall | Family::Town);
        for (i, p) in pieces.iter().enumerate() {
            let leg = &a.legs[p.leg];
            let v = 21 + (chance(a.seed, "joint", i) * 3.) as u32;
            let arm = if family == Family::Town { 0.95 } else { 0.5 };
            let size = [arm, a.thick, a.high];
            let slope = |s: f64| {
                if s == 0. {
                    String::new()
                } else {
                    format!(" slope={}", neat(s))
                }
            };
            for e in 0..2 {
                let at = leg.at(p.span[e], 0.);
                let at = [at[0], at[1], p.z[e]];
                let decay = self.decay(i + e);
                match p.ends[e] {
                    End::Turn(t) if e == 0 && stony && t.abs() >= CORNER => {
                        let before = &pieces[(i + pieces.len() - 1) % pieces.len()];
                        let mut more = format!(" turn={}", round(t.clamp(-150., 150.)));
                        if before.slope != 0. {
                            more += &format!(" before={}", neat(before.slope));
                        }
                        more += &slope(p.slope);
                        let shape = self.shape("corner", "quoins", size, &(more + &decay), v);
                        plan.put(shape, at, leg.yaw);
                    }
                    End::Open if stony => {
                        let side = if e == 0 { 1. } else { -1. };
                        let more = slope(side * p.slope) + &decay;
                        let shape = self.shape("end", "quoins", size, &more, v);
                        plan.put(shape, at, leg.yaw + 180. * e as f64);
                    }
                    // Each piece brings the post at its start.
                    End::Open | End::Hidden if e == 1 && family == Family::Fence => {
                        let size = [a.thick, a.thick, a.high];
                        let shape = self.shape("post", a.kind.0, size, &decay, v);
                        plan.put(shape, at, leg.yaw);
                    }
                    _ => {}
                }
            }
        }
    }
    /// Number of the piece beside a place of a side.
    fn near(&self, pieces: &[Piece], leg: usize, s: f64) -> usize {
        let far = |p: &Piece| {
            if p.leg == leg {
                (p.span[0] - s).max(s - p.span[1]).max(0.)
            } else {
                f64::INFINITY
            }
        };
        let all = pieces.iter().enumerate();
        all.min_by(|a, b| far(a.1).total_cmp(&far(b.1)))
            .map_or(0, |p| p.0)
    }
    /// Piers or posts and open leaves.
    fn gates(&self, plan: &mut Plan, pieces: &[Piece], holes: &[Opening]) -> Result<()> {
        let a = self.ask;
        for o in holes.iter().filter(|o| o.hole == Hole::Gate) {
            let leg = &a.legs[o.leg];
            let half = 0.5 * o.wide;
            let edges = [o.mid - half, o.mid + half];
            let town = self.family() == Family::Town;
            let wall = self.family() == Family::Wall || a.kind.0 == "iron";
            // Leaves of a town gate hang behind the arch.
            let depth = if town { 0.5 * a.thick + 0.06 } else { 0. };
            let cell = self.near(pieces, o.leg, o.mid);
            let decay = self.decay(cell);
            let ground = self.relief.heights(&edges.map(|s| leg.at(s, 0.)))?;
            let floor = if town {
                [pieces[cell].z[0]; 2]
            } else {
                [ground[0], ground[1]]
            };
            let single = o.wide <= 1.7;
            for (i, side) in [-1., 1.].into_iter().enumerate() {
                let z = floor[i];
                let mut hinge = 0.03;
                if wall {
                    let more = if a.kind.0 == "plaster" { 0.3 } else { 0.14 };
                    let wide = (a.thick + more).max(0.42);
                    let at = leg.at(edges[i] + side * 0.5 * wide, 0.);
                    let high = a.high + if a.kind.0 == "iron" { 0.25 } else { 0.3 };
                    let size = [wide, wide, high];
                    let shape = self.shape("pier", "quoins", size, &decay, 31 + i as u32);
                    plan.put(shape, [at[0], at[1], z], leg.yaw);
                } else if !town {
                    let wide = (a.thick + 0.06).clamp(0.16, 0.24);
                    let at = leg.at(edges[i] + side * 0.5 * wide, 0.);
                    let size = [wide, wide, a.high + 0.18];
                    let shape = self.shape("post", "rails", size, &decay, 31 + i as u32);
                    plan.put(shape, [at[0], at[1], z], leg.yaw);
                } else {
                    hinge = -0.04;
                }
                if single && i == 1 {
                    continue;
                }
                let long = if single { o.wide - 0.06 } else { half - 0.04 };
                let high = if town {
                    self.arch(o.wide) - 0.1
                } else {
                    a.high.min(2.4) - 0.05
                };
                let kind = match a.kind.0 {
                    "town" | "palisade" => "town",
                    "iron" => "iron",
                    "rails" => "rails",
                    _ => "planks",
                };
                let size = [long, 0.05, high.max(0.7)];
                let shape = self.shape("leaf", kind, size, &decay, 41);
                // They stand open, one a little further than the other.
                let open = 84. + 12. * chance(a.seed, "leaf", 2 * cell + i);
                let at = leg.at(edges[i] - side * hinge, depth);
                let yaw = if i == 0 {
                    leg.yaw + open
                } else {
                    leg.yaw + 180. - open
                };
                plan.put(shape, [at[0], at[1], z + 0.02], yaw);
            }
        }
        Ok(())
    }
    /// What lies in front of broken places, never on a way.
    fn fallen(&self, plan: &mut Plan, pieces: &[Piece], holes: &[Opening]) -> Result<()> {
        let a = self.ask;
        if a.kind.0 == "hedge" {
            return Ok(());
        }
        let decay = Decay {
            ruin: a.ruin,
            seed: a.seed,
        };
        let mut heaps = vec![];
        for (i, p) in pieces.iter().enumerate() {
            let leg = &a.legs[p.leg];
            for j in 0..4 {
                let salt = 4 * i + j;
                let t = (0.5 + (j / 2) as f64) * 0.5 + 0.2 * (chance(a.seed, "along", salt) - 0.5);
                let loss = decay.loss((i % PERIOD) as f64 + t);
                if loss < 0.1 + 0.5 * chance(a.seed, "heap", salt) {
                    continue;
                }
                let side = if j % 2 == 0 { -1. } else { 1. };
                let much = loss * (a.high / 1.5).clamp(0.6, 2.4);
                // Three sizes are enough.
                let step = [0.45, 0.8, 1.3, 2.];
                let much = step.into_iter().rfind(|s| *s <= much).unwrap_or(step[0]);
                let size = [1.1 + 0.9 * much, 0.65 + 0.6 * much, 0.24 + 0.26 * much];
                let off = 0.5 * a.thick + (0.3 + 0.12 * chance(a.seed, "off", salt)) * size[1];
                let s = p.span[0] + t * (p.span[1] - p.span[0]);
                let at = leg.at(s, side * off);
                let reach = 0.5 * size[0] + 0.35;
                let near = |o: &Opening| o.leg == p.leg && (o.mid - s).abs() < 0.5 * o.wide + reach;
                let way = self.ways.iter().any(|(line, wide)| {
                    line.windows(2).any(|q| {
                        let d = [q[1][0] - q[0][0], q[1][1] - q[0][1]];
                        let r = [at[0] - q[0][0], at[1] - q[0][1]];
                        let t = (r[0] * d[0] + r[1] * d[1]) / (d[0] * d[0] + d[1] * d[1]);
                        let t = t.clamp(0., 1.);
                        (r[0] - t * d[0]).hypot(r[1] - t * d[1]) < 0.5 * wide + reach
                    })
                });
                if way || holes.iter().any(near) {
                    continue;
                }
                let v = 51 + (chance(a.seed, "form", salt) * 3.) as u32;
                let turn = 24. * (chance(a.seed, "turn", salt) - 0.5) + 180. * (j / 2) as f64;
                let shape = self.shape("heap", a.kind.0, size, "", v);
                heaps.push((shape, at, leg.yaw + turn));
            }
        }
        let points: Vec<_> = heaps.iter().map(|h| h.1).collect();
        let z = self.relief.heights(&points)?;
        for ((shape, at, yaw), z) in heaps.into_iter().zip(z) {
            plan.put(shape, [at[0], at[1], z - 0.03], yaw);
        }
        Ok(())
    }
    /// Place of the pattern at which a tower breaks like the walls that meet
    /// it, the same for every `ruin`.
    fn suits(&self, t: &Tower, pieces: &[Piece], ends: impl Iterator<Item = [usize; 2]>) -> usize {
        let decay = Decay {
            ruin: self.ask.ruin,
            seed: self.ask.seed,
        };
        let ends: Vec<_> = ends
            .map(|[i, e]| {
                let p = &pieces[i];
                let far = self.ask.legs[p.leg].at(p.span[1 - e], 0.);
                let face = t.exit([far[0] - t.at[0], far[1] - t.at[1]]).0;
                (face as f64 + 0.5, decay.weak((i % PERIOD + e) as f64))
            })
            .collect();
        let miss = |c: usize| {
            let c = c as f64;
            // The last side ends where the first one begins.
            let round = (decay.weak(c) - decay.weak(c + 4.)).abs();
            let all = ends.iter().map(|(u, w)| (decay.weak(c + u) - w).abs());
            all.fold(round, f64::max)
        };
        let all = (0..PERIOD - 4).map(|c| (c, miss(c)));
        all.min_by(|a, b| a.1.total_cmp(&b.1)).map_or(0, |c| c.0)
    }
    /// Towers with a room at the height of the walk.
    fn keeps(&self, plan: &mut Plan, pieces: &[Piece], towers: &mut [Tower]) -> Result<()> {
        let a = self.ask;
        let shell = 0.55;
        for t in towers {
            let ends = pieces.iter().enumerate().flat_map(|(i, p)| {
                let leg = &a.legs[p.leg];
                [0, 1].map(|e| (gap(leg.at(p.span[e], 0.), t.at), p.z[e], [i, e]))
            });
            let near = ends.filter(|e| e.0 < 0.8 * t.side);
            let all: Vec<_> = near.collect();
            // The walk of the higher wall leads into the room.
            t.z = all.iter().map(|e| e.1).fold(f64::NEG_INFINITY, f64::max);
            if !t.z.is_finite() {
                t.z = self.relief.heights(&[t.at])?[0];
            }
            t.cell = all.first().map_or(0, |e| e.2[0]);
            if a.ruin > 0. {
                t.cell = self.suits(t, pieces, all.iter().map(|e| e.2));
            }
            let top = a.high + ROOM;
            let decay = self.decay(t.cell);
            let turn = |x: f64, y: f64| {
                let (s, c) = libm::sincos(t.yaw.to_radians());
                [t.at[0] + c * x - s * y, t.at[1] + s * x + c * y, t.z]
            };
            let half = 0.5 * t.side;
            let mid = half - 0.5 * shell;
            for face in 0..4 {
                let decay = self.decay(t.cell + face);
                // Each side runs so that its outer face looks away.
                let yaw = 90. * (face as f64 + 1.);
                let (s, c) = libm::sincos((90. * face as f64).to_radians());
                let mut more = String::new();
                if let Some(d) = t.doors[face] {
                    more = format!(" arch={},1.1,2.15", round(mid + d));
                }
                more += &format!(" walk={} miter=1,-1{decay}", round(a.high));
                let size = [t.side - shell, shell, top];
                let shape = self.shape("run", "tower", size, &more, 61 + face as u32);
                let at = turn(mid * c + mid * s, mid * s - mid * c);
                plan.put(shape, at, t.yaw + yaw);
                let more = format!(" turn=90{decay}");
                let size = [0.8, shell, top];
                let shape = self.shape("corner", "quoins", size, &more, 71 + face as u32 % 2);
                plan.put(shape, at, t.yaw + yaw);
            }
            let size = [t.side - 2. * shell + 0.4, a.high, top];
            let shape = self.shape("drum", "quoins", size, &decay, 81);
            plan.put(shape, turn(0., 0.), t.yaw);
        }
        Ok(())
    }
}

impl Area {
    pub(super) fn fence(&mut self, tail: &str) {
        self.barriers.push(Barrier {
            line: self.line,
            tail: tail.to_owned(),
            unit: self.unit,
            mood: self.mood.clone(),
        });
    }
    /// Lay out all lines on the finished ground.
    pub(super) fn barriers(&mut self) -> Result<()> {
        let all = std::mem::take(&mut self.barriers);
        if all.is_empty() {
            return Ok(());
        }
        let ways = super::super::compile::ground::courses(&self.text);
        let mut land = self.land(&|_| false);
        if let Some(land) = &mut land {
            land.finish(&self.works());
        }
        let land = land.map(|l| l.relief()).transpose()?;
        let mut names = BTreeSet::new();
        let mut shared = BTreeMap::new();
        for b in all {
            self.line = b.line;
            self.unit = b.unit;
            self.frames.push([b.line; 2]);
            let done = self.barrier(&b, land.as_ref(), &ways, &mut names, &mut shared);
            self.skin = None;
            done.map_err(|e| e.detail("line", b.line))?;
        }
        Ok(())
    }
    fn barrier(
        &mut self,
        b: &Barrier,
        land: Option<&crate::world::Heights>,
        ways: &[(Vec<P2>, f64)],
        names: &mut BTreeSet<String>,
        shared: &mut BTreeMap<String, String>,
    ) -> Result<()> {
        let mut w = Words::parse(&b.tail, b.unit)?;
        let name = w.pop("style").unwrap_or(&b.mood).to_owned();
        let own = self.chosen(&name)?;
        self.wear(&name, own, "barrier")?;
        let base = self.base(if name.is_empty() { "stone" } else { &name });
        if !LOOKS.iter().any(|l| l.0 == base) {
            let all: Vec<_> = LOOKS.iter().map(|l| l.0).collect();
            return Err(error(format!("use style={}", all.join(", "))).detail("option", "style"));
        }
        let base = base.to_owned();
        let a = ask(&mut w, self.world_seed)?;
        w.finish()?;
        // Names of the models stay different from each other.
        let mut id = a.id.clone();
        let mut n = 2;
        while !names.insert(id.clone()) {
            id = format!("{}{n}", a.id);
            n += 1;
        }
        let layout = Layout {
            relief: Relief {
                land: land.filter(|_| a.z.is_none()),
                flat: a.z.unwrap_or(0.),
            },
            ask: &a,
            ways,
            plain: self.quality == Quality::Blockout,
        };
        let holes = layout.openings()?;
        let mut towers = layout.towers()?;
        let plan = layout.build(&holes, &mut towers)?;
        let prefix = format!("ThBarrier{}", capital(&base));
        self.metric(|s| {
            let mut text = String::new();
            for (role, paint) in paints(&base) {
                let old = format!("ThBarrier{role}");
                let used = |m: &String| m.split([' ', '/', '\n']).any(|w| w == old);
                if !plan.models.iter().any(used) {
                    continue;
                }
                let mat = format!("{prefix}{role}");
                let line = format!("mat {mat} {paint}");
                if s.dye(Group::Good, "ThBarrier", &old, &line)? {
                    continue;
                }
                if !s.overrides.contains(&mat) && s.made.insert(format!("{mat} barrier")) {
                    s.emit(&line)?;
                }
            }
            let plain = s.skin.is_none();
            // Fences without a name of their own use the same pieces.
            let share = plain && a.id == "ThBarrier";
            let mut pieces = vec![];
            for (i, shape) in plan.models.iter().enumerate() {
                let shape = if plain {
                    shape.replace("ThBarrier", &prefix)
                } else {
                    shape.clone()
                };
                let name = format!("{id}_{}", i + 1);
                if let Some(known) = shared.get(&shape).filter(|_| share) {
                    pieces.push(known.clone());
                    continue;
                }
                text += &format!("model {name} {shape}\nend\n");
                if share {
                    shared.insert(shape, name.clone());
                }
                pieces.push(name);
            }
            for (i, at, yaw) in &plan.puts {
                let yaw = neat(yaw - 360. * (yaw / 360.).round());
                let turn = if yaw == 0. {
                    String::new()
                } else {
                    format!(" yaw={yaw}")
                };
                text += &format!("put {} {}{turn}\n", pieces[*i], show(at.map(round)));
            }
            for line in a.line(64) {
                let points: Vec<_> = line
                    .iter()
                    .map(|p| format!("{},{}", neat(round(p[0])), neat(round(p[1]))))
                    .collect();
                let wide = neat(round(a.thick + 0.6));
                text += &format!("avoid {} width={wide}\n", points.join(" "));
            }
            s.emit(&text)
        })
    }
}
impl Ask {
    /// Its course in parts of at most `most` points.
    fn line(&self, most: usize) -> Vec<Vec<P2>> {
        let mut all: Vec<P2> = self.legs.iter().map(|l| l.from).collect();
        all.extend(self.legs.last().map(|l| l.at(l.long, 0.)));
        let mut parts = vec![];
        let mut i = 0;
        while i + 1 < all.len() {
            let end = (i + most).min(all.len());
            parts.push(all[i..end].to_vec());
            i = end - 1;
        }
        parts
    }
}
fn capital(name: &str) -> String {
    let (a, b) = name.split_at(1);
    a.to_ascii_uppercase() + b
}
