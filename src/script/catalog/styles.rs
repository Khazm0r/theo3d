//! `style=` changes the character of a space: materials, shapes and defaults.
//! A hall in another style shares its free size and its bays with the plain
//! stone hall in `spaces`. Every style draws its own walls, columns and roof.
//!
//! # Hooks for connected rooms
//!
//! `building` takes the walls, columns and roofs of its rooms from the style.
//! For everything a single hall does not have a style can add a hook, in the
//! `hooks` line of its own file:
//!
//! ```text
//! use super::openings::{Drawn, Span};
//! hooks: Hooks { doorway: Some(|kit, span| kit.castle_doorway(span)), ..Hooks::NONE },
//!
//! fn castle_doorway(&mut self, s: &Span) -> Drawn {
//!     let (wall, trim) = (self.mat("Wall"), self.mat("Trim"));
//!     let solid = self.wall(&wall, s.length, s.height, [0., s.thick], s.hole, 0.);
//!     // Without a hole it is a plain wall behind stairs.
//!     let trim = s.hole.map(|o| self.frame(&trim, o, 0., 0.2, [-0.04, s.thick]));
//!     Drawn { solid, trim: trim.unwrap_or_default() }
//! }
//! ```
//!
//! `solid` and `trim` are lines of TheoScript. Every line of `solid` is one box
//! for collisions, `trim` has none. Materials come from `kit.mat(ROLE)`.
//!
//! | Hook      | Called for                        | Local frame                    |
//! |-----------|-----------------------------------|--------------------------------|
//! | `doorway` | a piece of wall with one doorway  | X along the wall from 0 to `length`, Y from the face in the room (0) to the back (`thick`), Z from the floor to `height` |
//! | `facade`  | the outside of one bay, or a part | X along the wall, Y outwards from the outer face (0) |
//! | `corner`  | an outer corner of the walls      | the walls lie towards -X and -Y |
//! | `eaves`   | the edge of a roof above one bay  | as `facade`                    |
//! | `gable`   | an outer end wall, whole length   | as `facade`                    |
//! | `roof`    | the roof of one bay from above    | X across from the middle, Y along the bay from 0 to `length` |
//! | `below`   | the underside of one bay          | as `roof`                      |
//! | `rail`, `steps` | a rail, more parts of a flight of stairs | X along the rail, across the stairs |
//! | `side`  | a free side of stairs             | see `flights`                  |
//! | `whole`   | the outside of a room, once       | the hall: X across and Y along from the middle |
//!
//! `doorway` replaces the plain piece of wall in `openings`, the others draw
//! nothing by default. Rules for a doorway: keep `hole` free (never lower or
//! narrower, the room behind has the same one), end exactly at Y = `thick`
//! where the neighbour goes on, and fill the wall up to `height`. Outside,
//! `low` is the height below which another room hides the wall, `hole` the
//! window or entrance of this bay. A window comes from `Kit::window`. A style
//! that changes it afterwards stores the final one in `self.light`, its own
//! entrance in `self.gate` and a window in the end walls in `self.view`.
//! `outdoors` and `masonry` have roofs, shingles and more. `self.place` tells
//! what surrounds the room, `Hooks::materials` adds materials that single halls do not need. Equal
//! spans get the same random numbers and share one model. For `gable`, `door`
//! says that a door lies below it and `ends` which end it is. For `roof`,
//! `ends` are the ends where the roof goes on over the end wall.
//!
//! `Span::around` tells about corners, free ground before an entrance
//! and the largest room. `outwards` turns a part drawn for the room, such as a
//! frame or courses, to the outside. Steps go to `self.steps`, materials of
//! the outside to `Hooks::materials`.
use super::spaces::{Site, block, lamp_spots, neat, pick_bays, show};
use super::*;
pub(super) use drafts::Drafts;
mod castle;
mod covers;
mod desert;
mod drafts;
mod dungeon;
mod dwarven;
mod elven;
mod flights;
pub(super) mod gate;
mod house;
mod industrial;
mod leans;
mod masonry;
mod nordic;
mod openings;
mod outdoors;
mod outline;
pub(in crate::script) mod own;
mod rails;
mod rooms;
mod round;
mod station;
mod stone;
mod temple;
mod timber;
mod underworld;
use super::furnish::{Door, Floor, hang::Gate};
use super::goods::doors::Arch;
use openings::{Hooks, Span};

/// What a style chooses unless the script says otherwise.
struct Style {
    name: &'static str,
    /// Prefix of its models of materials.
    prefix: &'static str,
    arch: &'static str,
    roof: &'static str,
    windows: &'static str,
    /// Bay length as a share of the width, and columns from this width on.
    bay: f64,
    columns: f64,
    /// Wall thickness as a share of the width, with its limits.
    thick: [f64; 3],
    /// Colour and relative power of the lamps.
    lamp: (&'static str, f64),
    materials: &'static str,
    /// What connected rooms need beyond a single hall, see above.
    hooks: Hooks,
}
const STYLES: [Style; 10] = [
    castle::STYLE,
    temple::STYLE,
    industrial::STYLE,
    timber::STYLE,
    elven::STYLE,
    dwarven::STYLE,
    desert::STYLE,
    station::STYLE,
    nordic::STYLE,
    underworld::STYLE,
];
/// So few that a wall gets no more boxes than it needs.
const SPARSE: usize = 60;
/// Collision boxes for the side walls of a single hall.
const BOXES: usize = 1200;
const UNKNOWN: &str = "use style=stone, castle, temple, industrial, timber, elven, dwarven, desert, station, nordic or underworld";
const ROOFS: [&str; 5] = ["beams", "vault", "flat", "pitched", "open"];
const ARCHES: [&str; 3] = ["round", "pointed", "flat"];
const WINDOWS: [&str; 3] = ["tall", "high", "none"];

/// Materials of a cave or canyon: walls, floor, stones and the lamp colour.
struct Strata {
    name: &'static str,
    lamp: &'static str,
    materials: &'static str,
}
const STRATA: [Strata; 8] = [
    Strata {
        name: "Ice",
        lamp: "e0eeff",
        materials: "mat ThIceRock 8fb4c4 detail=stone frequency=.5 contrast=.34 bump=.16 rough=.2 smooth=26
mat ThIceFloor bccad1 detail=stone frequency=1.4 contrast=.14 bump=.1 rough=.74 smooth=30
mat ThIceStone 78a6bb detail=stone frequency=.8 contrast=.4 bump=.12 rough=.14 smooth=20",
    },
    Strata {
        name: "Lava",
        lamp: "ffb27a",
        materials: "mat ThLavaRock 5d5450 detail=stone frequency=1.1 contrast=.6 bump=.34 rough=.88 smooth=32
mat ThLavaFloor 453d3a detail=oxide frequency=.9 contrast=.7 bump=.26 rough=.8 smooth=30
mat ThLavaStone 6e3412 detail=oxide frequency=.9 contrast=1 bump=.34 rough=.72 smooth=32 glow=.06,.012,.0005",
    },
    Strata {
        name: "Moss",
        lamp: "f6ffe8",
        materials: "mat ThMossRock 74735f detail=stone frequency=1.1 contrast=.52 bump=.22 rough=.88 smooth=32 moss=5c7031,.5
mat ThMossFloor 555c37 detail=moss frequency=1.6 contrast=.5 bump=.2 rough=.95 smooth=30
mat ThMossStone 6d7058 detail=stone frequency=1.3 contrast=.5 bump=.2 rough=.88 smooth=32 moss=647a35,.62",
    },
    Strata {
        name: "Sandstone",
        lamp: "ffe9cf",
        materials: "mat ThSandstoneRock ad7a50 detail=stone frequency=.6 contrast=.4 bump=.17 rough=.9 smooth=32
mat ThSandstoneFloor ab8a61 detail=stone frequency=2.1 contrast=.26 bump=.08 rough=.96 smooth=30
mat ThSandstoneStone 99663f detail=stone frequency=.9 contrast=.46 bump=.18 rough=.9 smooth=32",
    },
    Strata {
        name: "Limestone",
        lamp: "fff5e6",
        materials: "mat ThLimestoneRock aba492 detail=stone frequency=.8 contrast=.36 bump=.18 rough=.82 smooth=32
mat ThLimestoneFloor 8a8272 detail=stone frequency=1.7 contrast=.34 bump=.09 rough=.9 smooth=30
mat ThLimestoneStone 9f9784 detail=stone frequency=1.2 contrast=.42 bump=.16 rough=.78 smooth=32",
    },
    Strata {
        name: "Dune",
        lamp: "ffe2b8",
        materials: "mat ThDuneRock 9c4f2f detail=stone frequency=.45 contrast=.5 bump=.2 rough=.92 smooth=32
mat ThDuneFloor d2a76f detail=ripples frequency=1.2 contrast=.16 bump=.1 rough=.97 smooth=30
mat ThDuneStone 7f3f28 detail=stone frequency=.9 contrast=.5 bump=.2 rough=.92 smooth=32",
    },
    Strata {
        name: "Crystal",
        lamp: "cfc4ff",
        materials: "mat ThCrystalRock 56566c detail=stone frequency=.9 contrast=.7 bump=.3 rough=.7 smooth=30
mat ThCrystalFloor 3c3d4c detail=stone frequency=1.5 contrast=.36 bump=.14 rough=.62 smooth=30
mat ThCrystalStone 9a78e0 detail=stone frequency=1.6 contrast=.9 bump=.08 rough=.28 smooth=4 glow=.03,.012,.1",
    },
    Strata {
        name: "Abyss",
        lamp: "ffb49a",
        materials: "mat ThAbyssRock 56505a detail=stone frequency=.7 contrast=.95 bump=.4 rough=.62 smooth=30
mat ThAbyssFloor 3a363d detail=oxide frequency=.7 contrast=.9 bump=.26 rough=.7 smooth=30
mat ThAbyssStone 8a3a30 detail=oxide frequency=1.1 contrast=1 bump=.34 rough=.5 smooth=30 glow=.1,.012,.005",
    },
];

/// `doors=` of a hall: the number of its doorways, and whether doors hang in
/// them: `doors=true`, or `doors=2,true` for both ends.
pub(super) fn doorways(w: &mut Words<'_>) -> Result<(usize, bool)> {
    let Some(value) = w.pop("doors") else {
        return Ok((1, false));
    };
    let (n, hinged) = value.split_once(',').unwrap_or(match value {
        "true" => ("1", "true"),
        "false" => ("1", "false"),
        n => (n, "false"),
    });
    match (n, hinged) {
        ("0" | "1" | "2", "true" | "false") => {
            Ok((usize::from(n.as_bytes()[0] - b'0'), hinged == "true"))
        }
        _ => Err(
            error("use doors=0, 1 or 2, or doors=true and doors=2,true for doors that open")
                .detail("option", "doors"),
        ),
    }
}

fn option<'a>(w: &mut Words<'a>, key: &str, all: &[&str], usual: &'a str) -> Result<&'a str> {
    let name = w.pop(key).unwrap_or(usual);
    if !all.contains(&name) {
        return Err(error(format!("use {key}={}", all.join(", "))).detail("option", key));
    }
    Ok(name)
}

impl Area {
    /// The materials of a style, except for those the script defines itself.
    fn dress(&mut self, key: &str, prefix: &str, materials: &str) -> Result<()> {
        if self.dyed(prefix, materials)? {
            return Ok(());
        }
        if self.made.insert(format!("{key} materials")) {
            for line in materials.lines() {
                if !self.overrides.contains(head(head(line).1).0) {
                    self.emit(line)?;
                }
            }
        }
        Ok(())
    }

    /// `style=` of a cave or canyon: the materials of its walls, floor and
    /// stones, then the colour of its lamps. `rock` keeps the usual ones.
    pub(super) fn strata(
        &mut self,
        w: &mut Words<'_>,
        rock: &str,
        lamp: &'static str,
    ) -> Result<(String, &'static str)> {
        let name = w.pop("style").unwrap_or("rock");
        if name == "rock" {
            self.rocks()?;
            return Ok((self.plain_rock(rock)?, lamp));
        }
        let Some(s) = STRATA.iter().find(|s| s.name.to_ascii_lowercase() == name) else {
            return Err(error(
                "use style=rock, ice, lava, moss, sandstone, limestone, dune, crystal or abyss",
            )
            .detail("option", "style"));
        };
        self.dress(s.name, &format!("Th{}", s.name), s.materials)?;
        let mats = ["Rock", "Floor", "Stone"].map(|k| format!("Th{}{k}", s.name));
        Ok((mats.join("/"), s.lamp))
    }

    /// A hall in any style but `stone`.
    pub(super) fn styled(
        &mut self,
        w: &mut Words<'_>,
        name: &str,
        site: &Site,
        size: [f64; 3],
    ) -> Result<()> {
        let Some(style) = STYLES.iter().find(|s| s.name == name) else {
            return Err(error(UNKNOWN).detail("option", "style"));
        };
        let mut set = Setup::parse(w, style)?;
        set.fit = self.fit(style);
        let (doors, hinged) = doorways(w)?;
        let spare = if set.roof == "open" {
            0
        } else {
            self.spare_lamps()
        };
        let lamps = w.whole("lamps", spare, 4)?;
        let mut kit = Kit::new(site, style, self.quality, size, set)?;
        self.dress(style.name, style.prefix, style.materials)?;
        kit.doors = doors;
        if set.roof != "open" {
            kit.hang(lamps, &[]);
        }
        kit.hinged = hinged;
        kit.dim = self.uses("lamp");
        kit.bowls = lamps > 0 && self.left_lamps() >= lamps + CORNERS;
        kit.draw();
        let mut floor = Floor {
            at: site.at,
            yaw: site.yaw,
            size,
            style: self.skin.as_ref().map_or(name, |s| s.name()).to_owned(),
            shut: true,
            ..Floor::default()
        };
        for (side, open) in [0, 2].into_iter().zip(kit.gates()) {
            if let Some(hole) = kit.gate.get().filter(|_| open) {
                floor.doors.push(Door {
                    side,
                    at: 0.,
                    half: hole.half,
                    outside: true,
                });
                if hinged {
                    let y = (side as f64 - 1.) * kit.half[1];
                    let yaw = if side == 0 { 180. } else { 0. };
                    let mut gate = kit.passage(site, ([0., y], yaw), &hole);
                    gate.style.clone_from(&floor.style);
                    gate.line = self.line;
                    gate.ruin.clone_from(&self.falling);
                    self.gates.push(gate);
                }
            }
        }
        if let Some(h) = kit.light {
            floor.windows(kit.bays, kit.bay, h.half, h.sill);
        }
        self.insides.insert(site.id.clone(), floor);
        // A hall of a single bay has nothing to put between two bays.
        let placed = kit.text;
        if kit.bowls {
            self.lamps += lit_corners(&kit.models, &placed);
        }
        let mut text = String::new();
        for (name, body) in kit.models {
            if placed.contains(&format!(" {name} ")) {
                text += &slim(body.lines().next().unwrap_or_default(), &body);
            }
        }
        self.emit(&(text + &placed))?;
        self.lamps(
            lamps,
            site,
            size,
            LAMP * size[2],
            style.lamp.0,
            style.lamp.1,
            &[],
        )?;
        self.welcome(site, size)
    }
}
/// Corners of a room that may carry a light.
const CORNERS: usize = 4;
/// Lights in the corners of a room, which count as lamps of the scene.
fn lit_corners(models: &[(String, String)], placed: &str) -> usize {
    let lit = |name: &str| {
        let glows = |m: &(String, String)| m.0 == name && m.1.contains("  glow ");
        name.starts_with("Nook") && models.iter().any(glows)
    };
    let names = placed.lines().filter_map(|l| l.split(' ').nth(1));
    // Rooms of one house number their models.
    names
        .map(|n| n.trim_end_matches(|c: char| c == '_' || c.is_ascii_digit()))
        .filter(|n| n.rfind("Nook").is_some_and(|i| lit(&n[i..])))
        .count()
}
/// The options of a hall or room that its style reads.
#[derive(Clone, Copy, Debug)]
struct Setup<'a> {
    windows: &'a str,
    arch: &'a str,
    roof: &'a str,
    columns: Option<usize>,
    glass: bool,
    /// Bay length, hall width from which columns come, wall thickness.
    fit: (f64, f64, [f64; 3]),
}
impl<'a> Setup<'a> {
    fn parse(w: &mut Words<'a>, style: &Style) -> Result<Self> {
        let windows = option(w, "windows", &WINDOWS, style.windows)?;
        let arch = option(w, "arch", &ARCHES, style.arch)?;
        let roof = option(w, "roof", &ROOFS, style.roof)?;
        let glass = w.flag("glass")?;
        let columns = match w.pop("columns").map(num).transpose()? {
            None => None,
            Some(n) if n.fract() == 0. && (0. ..=40.).contains(&n) => Some(n as usize),
            _ => return Err(error("use columns=0..40").detail("option", "columns")),
        };
        Ok(Self {
            windows,
            arch,
            roof,
            columns,
            glass,
            fit: (style.bay, style.columns, style.thick),
        })
    }
}
fn vault_rise(roof: &str, width: f64, height: f64) -> f64 {
    if roof == "vault" {
        (0.34 * width).min(0.45 * height)
    } else {
        0.
    }
}
impl Style {
    /// Columns of a row and the number of bays.
    fn grid(&self, [width, depth, height]: [f64; 3], set: &Setup<'_>) -> [usize; 2] {
        let (share, aisles, _) = set.fit;
        let bays = pick_bays(depth, share / 0.3 * width, share / 0.3 * height);
        // Columns come by themselves where people still pass between them.
        // Above the aisles a vault keeps three quarters of its rise.
        let room = height - 0.25 * vault_rise(set.roof, width, height) >= 2.4;
        let usual = if room && width >= aisles && height >= 0.2 * width {
            bays.min(41) - 1
        } else {
            0
        };
        let columns = set.columns.unwrap_or(usual);
        [columns, if columns > 0 { columns + 1 } else { bays }]
    }
}
/// Height of the lamps as a share of the room.
const LAMP: f64 = 0.62;

/// An opening in a wall, centred at `mid`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Hole {
    mid: f64,
    half: f64,
    sill: f64,
    /// The arch starts here and rises this far.
    spring: f64,
    rise: f64,
    point: f64,
}
impl Hole {
    /// The widest opening of the given arch between `sill` and `top`.
    fn new(arch: &str, mid: f64, width: f64, sill: f64, top: f64) -> Self {
        let (tall, point) = match arch {
            "flat" => (0., 0.),
            "round" => (0.5, 0.),
            _ => (0.86, 0.9),
        };
        let width = if tall > 0. {
            width.min(0.62 * (top - sill) / tall)
        } else {
            width
        };
        Self {
            mid,
            half: 0.5 * width,
            sill,
            spring: top - tall * width,
            rise: tall * width,
            point,
        }
    }
    fn top(&self) -> f64 {
        self.spring + self.rise
    }
    /// A low opening gets a flatter arch, never a lower passage.
    fn passable(mut self) -> Self {
        if self.rise > 0. && self.spring < 2. {
            let top = self.top();
            self.spring = self.spring.max(2_f64.min(top - 0.3));
            self.rise = top - self.spring;
            self.point = self.point.min(0.2);
        }
        self
    }
    /// Left to right along the arch, moved outwards by `off`.
    fn curve(&self, n: usize, off: f64) -> Vec<[f64; 2]> {
        let a = self.half + off;
        if self.rise == 0. {
            return vec![
                [self.mid - a, self.spring + off],
                [self.mid + a, self.spring + off],
            ];
        }
        let end = (self.point / (1. + self.point)).acos();
        let n = 2 * n.div_ceil(2);
        (0..=n)
            .map(|i| {
                let t = i as f64 / n as f64;
                let side = if t < 0.5 { -1. } else { 1. };
                let angle = (1. - (2. * t - 1.).abs()) * end;
                let x = (1. + self.point) * angle.cos() - self.point;
                [
                    self.mid + side * x * a,
                    self.spring + angle.sin() / end.sin() * (self.rise + off),
                ]
            })
            .collect()
    }
    /// The outline from the sill over the arch and back down.
    fn path(&self, n: usize, off: f64) -> Vec<[f64; 2]> {
        let a = self.half + off;
        let mut path = vec![[self.mid - a, self.sill]];
        let arch = self.curve(n, off);
        // The arch starts where the jamb ends, unless there is no jamb.
        path.extend(arch.into_iter().filter(|p| p[1] > self.sill + 1e-4));
        path.push([self.mid + a, self.sill]);
        path
    }
    /// Half the width at a height, 0 outside of the opening.
    fn reach(&self, z: f64, off: f64) -> f64 {
        let (a, top) = (self.half + off, self.top() + off);
        if z <= self.sill - off - 1e-9 || z >= top {
            return 0.;
        }
        if z <= self.spring || self.rise == 0. {
            return a;
        }
        let end = (self.point / (1. + self.point)).acos();
        let s = ((z - self.spring) / (self.rise + off) * end.sin()).min(1.);
        a * ((1. + self.point) * (1. - s * s).sqrt() - self.point).max(0.)
    }
}

/// Squared stones or boards in courses.
struct Courses {
    height: f64,
    length: f64,
    /// Depth of the joints, and how far single stones stand back.
    relief: f64,
    bevel: f64,
    rough: f64,
}

#[derive(Clone)]
struct Kit<'a> {
    site: &'a Site,
    style: &'static Style,
    q: Quality,
    size: [f64; 3],
    half: [f64; 2],
    bays: usize,
    bay: f64,
    thick: f64,
    columns: usize,
    aisle: f64,
    windows: &'a str,
    arch: &'a str,
    roof: &'a str,
    doors: usize,
    glass: bool,
    /// Rise of a vault, then the upper edge of the side walls.
    rise: f64,
    top: f64,
    /// Lower side of the roof in the middle, where lamps hang.
    ceiling: f64,
    hang: Vec<[f64; 2]>,
    /// Whether bowls of embers in the corners give light.
    bowls: bool,
    /// Whether doors hang in the doorways, in the place of open leaves that
    /// belong to the wall.
    hinged: bool,
    /// Whether the lamps can be put out.
    dim: bool,
    rng: Rng,
    /// Finished models by name, then the lines that place them.
    models: Vec<(String, String)>,
    text: String,
    /// End walls with a door of the style, if `doors` does not tell.
    entries: Option<[bool; 2]>,
    /// How much coarser small parts are in a great building, 1 for most.
    large: f64,
    /// The window of a bay.
    light: Option<Hole>,
    /// The entrance in an end wall.
    gate: std::cell::Cell<Option<Hole>>,
    /// The window in the middle of a closed end wall.
    view: Option<Hole>,
    /// What stands around a room of a building.
    place: openings::Place,
    /// Models that stand between two bays, and those of the end walls.
    between: Vec<String>,
    across: Vec<String>,
    /// Steps before an entrance, drawn by a hook beside its other parts. They
    /// rise along +Y and end at the wall, Y = 0. X runs from the end of the span.
    steps: String,
    /// Longest overhang of a roof. A neighbour may stand there.
    overhang: f64,
    /// Collision boxes for one row of bays.
    boxes: usize,
}

/// Four decimals are a tenth of a millimetre.
fn brief(p: [f64; 3]) -> String {
    p.map(|x| ((x * 1e4).round() / 1e4 + 0.).to_string())
        .join(",")
}
/// A solid between equal rings, turned so that its faces look outwards.
pub(super) fn loft(mat: &str, rings: &[Vec<[f64; 3]>]) -> String {
    let mid = |r: &[[f64; 3]]| {
        r.iter().fold([0.; 3], |a, p| {
            std::array::from_fn(|i| a[i] + p[i] / r.len() as f64)
        })
    };
    let [a, b] = [mid(&rings[0]), mid(&rings[rings.len() - 1])];
    let mut normal = [0.; 3];
    let ring = &rings[0];
    for (i, p) in ring.iter().enumerate() {
        let q = ring[(i + 1) % ring.len()];
        for (k, sum) in normal.iter_mut().enumerate() {
            let (m, n) = ((k + 1) % 3, (k + 2) % 3);
            *sum += (p[m] - a[m]) * (q[n] - a[n]) - (p[n] - a[n]) * (q[m] - a[m]);
        }
    }
    let ahead: f64 = (0..3).map(|k| normal[k] * (b[k] - a[k])).sum();
    let line: Vec<_> = rings
        .iter()
        .map(|r| {
            let mut r: Vec<_> = r.iter().copied().map(brief).collect();
            if ahead < 0. {
                r.reverse();
            }
            r.join("|")
        })
        .collect();
    format!("  loft {mat} {}\n", line.join(" "))
}
/// A closed outline in X and Z, drawn along Y.
pub(super) fn plate(mat: &str, outline: &[[f64; 2]], y: [f64; 2]) -> String {
    let ring = |y: f64| outline.iter().map(|[x, z]| [*x, y, *z]).collect();
    loft(mat, &[ring(y[0]), ring(y[1])])
}
/// A board between two points, with its width across and its depth.
pub(super) fn beam(mat: &str, a: [f64; 3], b: [f64; 3], width: f64, depth: f64) -> String {
    format!(
        "  beam {mat} {} {} {} {}\n",
        show(a),
        show(b),
        neat(width),
        neat(depth)
    )
}
pub(super) fn cylinder(
    mat: &str,
    at: [f64; 3],
    r: f64,
    h: f64,
    sides: usize,
    angle: &str,
) -> String {
    format!(
        "  cylinder {mat} {} {} {} sides={sides}{angle}\n",
        show(at),
        neat(r),
        neat(h)
    )
}
pub(super) fn lathe(mat: &str, at: [f64; 3], profile: &[[f64; 2]], sides: usize) -> String {
    let line: Vec<_> = profile
        .iter()
        .map(|[r, z]| format!("{},{}", neat(*r), neat(*z)))
        .collect();
    format!(
        "  lathe {mat} {} {} sides={sides}\n",
        show(at),
        line.join(" ")
    )
}
/// Boards along X between y0 and y1, with open joints on the side of `face`.
fn boards(mat: &str, x: [f64; 2], y: [f64; 2], n: usize, face: f64, back: f64) -> String {
    let step = (y[1] - y[0]) / n as f64;
    let cut = 0.05 * step;
    let deep = face + (back - face) * 0.3;
    let ring = |y: f64, z: f64| vec![[x[0], y, z], [x[1], y, z], [x[1], y, back], [x[0], y, back]];
    let mut rings = vec![ring(y[0], face)];
    for i in 1..n {
        let at = y[0] + i as f64 * step;
        rings.extend([ring(at - cut, face), ring(at, deep), ring(at + cut, face)]);
    }
    rings.push(ring(y[1], face));
    loft(mat, &rings)
}

/// Styles whose shapes `slim` goes over.
const SLIM: [&str; 6] = ["castle", "temple", "elven", "desert", "station", "nordic"];
/// The shapes of a model without points that nobody can see. Those that carry
/// boxes for collisions stay as they are.
fn slim(options: &str, body: &str) -> String {
    let style = STYLES.iter().find(|s| body.contains(s.prefix));
    let Some(style) = style.filter(|s| SLIM.contains(&s.name) && !options.contains("colliders="))
    else {
        return body.to_owned();
    };
    let smooth = |mat: &str| {
        let mut all = style.materials.lines().chain(style.hooks.materials.lines());
        let own = all.find(|l| l.split(' ').nth(1) == Some(mat));
        own.map_or(40., slim::smooth)
    };
    let off = slim::WALLS;
    slim::Slim {
        off,
        smooth: &smooth,
    }
    .lines(body)
}

impl<'a> Kit<'a> {
    fn new(
        site: &'a Site,
        style: &'static Style,
        q: Quality,
        size: [f64; 3],
        set: Setup<'a>,
    ) -> Result<Self> {
        let [width, depth, height] = size;
        let [columns, bays] = style.grid(size, &set);
        let bay = depth / bays as f64;
        if bay < 1. {
            return Err(error("use fewer columns, they need a metre between them")
                .detail("option", "columns"));
        }
        let [share, lo, hi] = set.fit.2;
        let rise = vault_rise(set.roof, width, height);
        Ok(Self {
            site,
            style,
            q,
            size,
            half: [0.5 * width, 0.5 * depth],
            bays,
            bay,
            thick: (share * width).clamp(lo, hi),
            columns,
            aisle: 0.33 * width,
            windows: set.windows,
            arch: set.arch,
            roof: set.roof,
            doors: 0,
            glass: set.glass,
            rise,
            top: height - rise,
            ceiling: height,
            hang: vec![],
            bowls: false,
            hinged: false,
            dim: false,
            rng: Rng(seed(&site.id, 0x51e5)),
            models: vec![],
            text: String::new(),
            entries: None,
            large: 1.,
            light: None,
            gate: Default::default(),
            view: None,
            place: Default::default(),
            between: vec![],
            across: vec![],
            steps: String::new(),
            overhang: f64::INFINITY,
            boxes: BOXES,
        })
    }
    /// Lamps hang in the middle, at the height of their light.
    fn hang(&mut self, lamps: usize, stairs: &[[f64; 4]]) {
        self.hang = lamp_spots([self.size[0], self.size[1]], lamps, stairs);
    }
    fn draw(&mut self) {
        match self.style.name {
            "stone" => self.stone(),
            "castle" => self.castle(),
            "temple" => self.temple(),
            "industrial" => self.industrial(),
            "timber" => self.timber(),
            "elven" => self.elven(),
            "dwarven" => self.dwarven(),
            "desert" => self.desert(),
            "station" => self.station(),
            "nordic" => self.nordic(),
            _ => self.underworld(),
        }
    }
}
impl Kit<'_> {
    /// The material of this style for one role, such as `Wall`.
    fn mat(&self, role: &str) -> String {
        format!("{}{role}", self.style.prefix)
    }
    /// Every part of a solid model is one box for collisions. Decoration has
    /// none, so that no box can grow across a doorway.
    fn model(&mut self, part: &str, solid: bool, body: &str) -> bool {
        if body.is_empty() {
            return false;
        }
        let id = &self.site.id;
        // A long hall repeats its walls often, and a scene has 8192 boxes.
        // A building shares them between all its rooms.
        let shared = self.boxes < BOXES;
        let most = match part {
            // Dozens of rooms share the boxes of one scene.
            "Bay" if self.boxes <= SPARSE => 5,
            "Pier" if self.boxes <= SPARSE => 3,
            "Roof" if self.boxes <= SPARSE => 5,
            "End" if self.boxes <= SPARSE => 16,
            "Bay" if shared => (self.boxes / self.bays.max(1)).clamp(10, 24),
            "End" if shared => 24,
            "Bay" => (self.boxes / self.bays.max(1)).clamp(16, 256),
            _ => 256,
        };
        let n = body.lines().count().min(most);
        let boxes = if solid {
            format!(" colliders={n}")
        } else {
            String::new()
        };
        let text = format!("model {id}{part}{boxes}\n{body}end\n");
        self.models.push((format!("{id}{part}"), text));
        true
    }
    /// One copy per bay on both side walls. X runs along the wall, Y outwards.
    fn sides(&mut self, part: &str) {
        let [x, y] = self.half;
        self.text += &self.site.row(part, self.bays, x, y, -self.bay, -90.);
        self.text += &self.site.row(part, self.bays, -x, -y, self.bay, 90.);
    }
    /// One copy at each line between two bays on both side walls.
    fn posts(&mut self, part: &str) {
        let ([x, y], n) = (self.half, self.bays - 1);
        self.between.push(part.to_owned());
        if n > 0 {
            let b = self.bay;
            self.text += &self.site.row(part, n, x, y - b, -b, -90.);
            self.text += &self.site.row(part, n, -x, b - y, b, 90.);
        }
    }
    /// One copy per bay or per line between them, along the depth.
    fn bays(&mut self, part: &str, x: f64, yaw: f64) {
        self.text += &self
            .site
            .row(part, self.bays, x, -self.half[1], self.bay, yaw);
    }
    fn lines(&mut self, part: &str, x: f64, yaw: f64) {
        if self.bays > 1 {
            let y = self.bay - self.half[1];
            self.text += &self.site.row(part, self.bays - 1, x, y, self.bay, yaw);
        }
    }
    /// End walls: `near` is the entrance. X runs over both side walls.
    fn end(&mut self, part: &str, near: bool) {
        self.across.push(part.to_owned());
        let (x, y) = (self.half[0] + self.thick, self.half[1]);
        self.text += &if near {
            self.site.put(part, x, -y, 180.)
        } else {
            self.site.put(part, -x, y, 0.)
        };
    }
    /// An opening at a place on a wall, for a door that fits into it.
    fn passage(&self, site: &Site, ([x, y], yaw): ([f64; 2], f64), hole: &Hole) -> Gate {
        let [x, y] = site.turn(x, y);
        Gate {
            at: site.at + Vec3::new(x, y, 0.),
            yaw: site.yaw + yaw,
            arch: Arch {
                half: hole.half,
                spring: hole.spring,
                rise: hole.rise,
                point: hole.point,
            },
            deep: self.thick,
            style: String::new(),
            outside: true,
            room: [String::new(), site.id.clone()],
            line: 0,
            ruin: String::new(),
            area: self.size[0] * self.size[1],
        }
    }
    /// Which end walls have a door: near, then far.
    fn gates(&self) -> [bool; 2] {
        self.entries.unwrap_or([self.doors > 0, self.doors > 1])
    }
    /// A window for one bay, if there is room for it.
    fn window(&mut self, width: f64, low: f64, high: f64) -> Option<Hole> {
        let z = self.top.min(self.size[2]);
        let [sill, top] = match self.windows {
            "none" => return None,
            "high" => [(low + 0.4) * z, high * z],
            _ => [(low * z).clamp(0.9, 2.6).min(0.5 * z), high * z],
        };
        self.light = (width >= 0.12 && top - sill >= 0.3)
            .then(|| Hole::new(self.arch, 0.5 * self.bay, width, sill, top));
        self.light
    }
    /// The entrance. People of 1.8 m pass below its shoulders.
    fn door(&self, share: f64, lo: f64, hi: f64, tall: f64) -> Hole {
        // The end walls rise to the crown of a vault.
        let z = self.size[2];
        let width = (share * self.size[0]).clamp(lo, hi);
        let top = (tall * width).min(0.66 * z).max(2.3_f64.min(0.92 * z));
        let mid = self.half[0] + self.thick;
        let mut hole = Hole::new(self.arch, mid, width, 0., top);
        if hole.rise > 0. && hole.spring < 2. {
            hole = hole.passable();
            hole.half = (0.5 * width.min(4. * hole.rise)).max(0.6);
        }
        self.gate.set(Some(hole));
        hole
    }
    /// The room belongs to a building, whose outside the hooks draw.
    fn housed(&self) -> bool {
        self.entries.is_some()
    }
    /// `n` small parts, fewer in a great building.
    fn few(&self, n: usize) -> usize {
        ((n as f64 / self.large).round() as usize).max(1)
    }
    /// A wall from x 0 to `l` and y `front` to `back`, around an opening that
    /// is wider by `splay` on the side of the room.
    fn wall(
        &self,
        mat: &str,
        l: f64,
        h: f64,
        [f, t]: [f64; 2],
        hole: Option<Hole>,
        splay: f64,
    ) -> String {
        let Some(o) = hole else {
            return block(mat, [0., f, 0.], [l, t, h]);
        };
        let wide = |off: f64| [o.mid - o.half - off, o.mid + o.half + off];
        let ([a, b], [c, d]) = (wide(splay), wide(0.));
        let flank = |x: f64, p: f64, q: f64| {
            let ring = |z: f64| vec![[x, f, z], [p, f, z], [q, t, z], [x, t, z]];
            loft(mat, &[ring(0.), ring(h)])
        };
        let mut s = flank(0., a, c) + &flank(l, b, d);
        if o.sill > 0. {
            let low = o.sill - splay.min(0.6 * o.sill);
            let ring = |x: f64| vec![[x, f, 0.], [x, t, 0.], [x, t, o.sill], [x, f, low]];
            s += &loft(mat, &[ring(a), ring(b)]);
        }
        let n = self.q.pick(6, 10, 16);
        let rings: Vec<_> = o
            .curve(n, splay)
            .iter()
            .zip(o.curve(n, 0.))
            .map(|([x, z], [u, w])| vec![[*x, f, *z], [u, t, w], [u, t, h], [*x, f, h]])
            .collect();
        s + &loft(mat, &rings)
    }
    /// A frame around an opening, down to its sill.
    fn frame(&self, mat: &str, o: Hole, inner: f64, rim: f64, y: [f64; 2]) -> String {
        let n = self.q.pick(6, 10, 16);
        let rings: Vec<_> = o
            .path(n, inner)
            .iter()
            .zip(o.path(n, inner + rim))
            .map(|([x, z], [u, w])| {
                vec![[*x, y[0], *z], [u, y[0], w], [u, y[1], w], [*x, y[1], *z]]
            })
            .collect();
        loft(mat, &rings)
    }
    fn pane(&self, o: Hole, y: f64) -> String {
        plate(
            "ThGlass",
            &o.path(self.q.pick(6, 10, 16), 0.),
            [y, y + 0.02],
        )
    }
    /// Upright and level bars across an opening.
    fn bars(&self, mat: &str, o: Hole, n: [usize; 2], size: f64, y: [f64; 2]) -> String {
        let mut s = String::new();
        let arch = o.curve(24, 0.);
        for i in 1..n[0] {
            let x = o.mid - o.half + 2. * o.half * i as f64 / n[0] as f64;
            let top = arch
                .windows(2)
                .find(|p| p[0][0] <= x + 1e-9 && x <= p[1][0] + 1e-9)
                .map_or(o.spring, |p| p[0][1].min(p[1][1]) + 0.1 * size);
            s += &block(
                mat,
                [x - 0.5 * size, y[0], o.sill],
                [x + 0.5 * size, y[1], top],
            );
        }
        for i in 1..n[1] {
            let z = o.sill + (o.top() - o.sill) * i as f64 / n[1] as f64;
            let a = o.reach(z, 0.);
            if a > 2. * size {
                let y = [y[0] + 0.15 * (y[1] - y[0]), y[1] - 0.15 * (y[1] - y[0])];
                s += &block(
                    mat,
                    [o.mid - a, y[0], z - 0.5 * size],
                    [o.mid + a, y[1], z + 0.5 * size],
                );
            }
        }
        s
    }
    /// Courses of stones or boards in front of a wall, whose joints continue
    /// from one bay to the next. They keep `off` away from an opening.
    fn courses(
        &mut self,
        mats: &[&str],
        l: f64,
        z: [f64; 2],
        hole: Option<(Hole, f64)>,
        c: &Courses,
    ) -> String {
        let n = ((z[1] - z[0]) / c.height).round().clamp(1., 60.) as usize;
        let step = (z[1] - z[0]) / n as f64;
        let across = (l / c.length).round().clamp(1., 60.) as usize;
        let block = l / across as f64;
        let bevel = c.bevel.min(0.2 * step);
        let mut s = String::new();
        for k in 0..n {
            let (low, high) = (z[0] + k as f64 * step, z[0] + (k + 1) as f64 * step);
            let shift = if k % 2 == 0 { 0. } else { 0.5 };
            let joints: Vec<_> = (0..=across)
                .map(|i| {
                    let loose = if i == 0 && shift == 0. || i == across {
                        0.
                    } else {
                        self.rng.between(-0.16, 0.16)
                    };
                    (i as f64 + shift + loose) * block
                })
                .collect();
            let back: Vec<_> = (0..=across)
                .map(|_| c.rough * c.relief * self.rng.unit())
                .collect();
            // The stone at the end continues as the first one of the next bay.
            let depth = |i: usize| {
                if i > across || i == 0 && shift > 0. {
                    back[across]
                } else {
                    back[i]
                }
            };
            let mat = mats[(self.rng.unit() * mats.len() as f64) as usize % mats.len()];
            let levels = [low, low, low + bevel, high - bevel, high, high];
            let ring_at = |x: [f64; 6], levels: [f64; 6], front: f64, cut: bool| -> Vec<[f64; 3]> {
                let y = c.relief + 0.02;
                let deep = 0.9 * c.relief;
                let front = if cut {
                    [y, deep, deep, deep, deep, y]
                } else {
                    let b = (front + bevel).min(deep);
                    [y, b, front, front, b, y]
                };
                (0..6).map(|i| [x[i], front[i], levels[i]]).collect()
            };
            let ring = |x: [f64; 6], front: f64, cut: bool| ring_at(x, levels, front, cut);
            // An opening cuts the course into two pieces with slanted ends.
            let cut = hole.map(|(o, off)| {
                let half = if o.rise == 0. {
                    [o.half + off; 6]
                } else {
                    levels.map(|z| o.reach(z.max(o.sill - off + 1e-6), off))
                };
                (
                    o.mid,
                    half,
                    low < o.top() + off && high > o.sill - off + 1e-6,
                )
            });
            let mut pieces = vec![([0.; 6], [l; 6])];
            if let Some((mid, half, true)) = cut {
                pieces = vec![
                    ([0.; 6], half.map(|a| mid - a)),
                    (half.map(|a| mid + a), [l; 6]),
                ];
            }
            // One long stone closes the course above a flat opening.
            if let Some((o, off)) = hole.filter(|(o, off)| {
                let top = o.top() + off;
                o.rise == 0. && low < top && high - top > 4. * bevel
            }) {
                let (a, top) = (o.half + off, o.top() + off);
                let levels = [top, top, top + bevel, high - bevel, high, high];
                let [p, q] = [o.mid - a, o.mid + a];
                s += &loft(
                    mat,
                    &[
                        ring_at([p; 6], levels, 0., true),
                        ring_at([p + bevel; 6], levels, 0., false),
                        ring_at([q - bevel; 6], levels, 0., false),
                        ring_at([q; 6], levels, 0., true),
                    ],
                );
            }
            for (a, b) in pieces {
                let inner = a.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                let outer = b.iter().copied().fold(f64::INFINITY, f64::min);
                if outer - inner < 3. * bevel {
                    continue;
                }
                let room = 2.5 * bevel;
                // `depth(i)` lies to the left of joint i.
                let first = joints.iter().filter(|x| **x <= inner + room).count();
                let mut rings = vec![];
                if a[0] == 0. && shift == 0. {
                    rings.push(ring([0.; 6], 0., true));
                    rings.push(ring([bevel; 6], depth(first), false));
                } else {
                    rings.push(ring(a, depth(first), false));
                }
                let mut i = first;
                while i <= across && joints[i] < outer - room {
                    let x = joints[i];
                    rings.push(ring([x - bevel; 6], depth(i), false));
                    rings.push(ring([x; 6], 0., true));
                    rings.push(ring([x + bevel; 6], depth(i + 1), false));
                    i += 1;
                }
                if b[0] == l && shift == 0. {
                    rings.push(ring([l - bevel; 6], depth(i), false));
                    rings.push(ring([l; 6], 0., true));
                } else {
                    rings.push(ring(b, depth(i), false));
                }
                s += &loft(mat, &rings);
            }
        }
        s
    }
    /// One solid slab below the whole hall keeps walking simple.
    fn slab(&mut self, mat: &str) {
        let paved = self.q != Quality::Blockout;
        let [a, b] = self.half.map(|v| v + self.thick);
        let top = if paved { -0.015 } else { 0. };
        let id = &self.site.id;
        let body = block(mat, [-a, -b, -0.6], [a, b, top]);
        let text = format!("model {id} colliders=1\n{body}end\n");
        self.models.push((id.clone(), text));
        self.text += &self.site.put("", 0., 0., 0.);
    }
    /// Paving of square slabs about `stone` wide.
    fn paving(&mut self, mats: &str, stone: f64, joint: f64, chip: f64) {
        if self.q == Quality::Blockout {
            return;
        }
        let [width, bay] = [self.size[0], self.bay];
        let nx = ((width / stone).round() as usize).clamp(2, 20);
        let ny = ((bay / stone).round() as usize).clamp(1, 12);
        let body = format!(
            "  paving {mats} {nx} {ny} {} joint={joint} chip={chip} wear=.2 at={}\n",
            show([width / nx as f64, bay / ny as f64, 0.12]),
            show([-self.half[0], 0., 0.])
        );
        self.model("Paving", false, &body);
        self.bays("Paving", 0., 0.);
    }
    /// The barrel vault of the stone hall in other materials.
    fn vault(&mut self, shells: &[&str], rib: &str) {
        let n = self.q.pick(8, 14, 20);
        let (half, spring, rise) = (self.half[0], self.top, self.rise);
        let t = self.thick.min(0.6);
        let at = |i: usize, k: f64, y: f64| {
            let (a, b) = libm::sincos(std::f64::consts::PI * i as f64 / n as f64);
            [-(half + k) * b, y, spring + (rise + k) * a]
        };
        let mut s = String::new();
        for i in 0..n {
            let ring = |y| vec![at(i, 0., y), at(i, t, y), at(i + 1, t, y), at(i + 1, 0., y)];
            let shell = shells[i % shells.len()];
            s += &loft(shell, &[ring(0.), ring(self.bay)]);
        }
        self.model("Roof", true, &s);
        self.bays("Roof", 0., 0.);
        let r = (0.02 * self.size[0]).clamp(0.08, 0.5);
        let y = [-r, r];
        let rings: Vec<_> = (0..=n)
            .map(|i| {
                let [p, q] = [at(i, -1.2 * r, 0.), at(i, 0.02, 0.)];
                vec![
                    [p[0], y[0], p[2]],
                    [p[0], y[1], p[2]],
                    [q[0], y[1], q[2]],
                    [q[0], y[0], q[2]],
                ]
            })
            .collect();
        self.model("Rib", false, &loft(rib, &rings));
        self.lines("Rib", 0., 0.);
    }
    /// The stones of an end wall may stand a little behind the end of a vault.
    /// This strip inside both keeps the sky out of the seam.
    fn seam(&mut self, mat: &str) {
        let n = self.q.pick(8, 14, 20);
        let [half, _] = self.half;
        let (mid, y) = (half + self.thick, [-0.04, 0.5 * self.thick]);
        let at = |i: usize, k: f64| {
            let (a, b) = libm::sincos(std::f64::consts::PI * i as f64 / n as f64);
            [mid - (half + k) * b, self.top + (self.rise + k) * a]
        };
        let k = [0.02, 0.6 * self.thick.min(0.6)];
        let rings: Vec<_> = (0..=n)
            .map(|i| {
                let [[a, b], [c, d]] = k.map(|k| at(i, k));
                vec![[a, y[0], b], [c, y[0], d], [c, y[1], d], [a, y[1], b]]
            })
            .collect();
        self.model("Seam", false, &loft(mat, &rings));
        self.end("Seam", true);
        self.end("Seam", false);
    }
    /// Two slopes above the walls, on rafters and purlins, with both gables.
    /// Returns the rise from the walls to the ridge.
    fn pitched(&mut self, shell: &str, wood: &str, gable: &str, tie: f64) -> f64 {
        let [width, _, height] = self.size;
        self.top = height + tie;
        let rise = (0.3 * width).min(0.26 * height).max(0.3);
        let out = self.half[0] + self.thick;
        let slope = rise / out;
        let (top, bay) = (self.top, self.bay);
        let ridge = top + rise;
        self.ceiling = ridge;
        let cover = (0.01 * width).clamp(0.08, 0.3);
        let eave = (0.03 * width + 0.15).min(self.overhang);
        let mut s = String::new();
        for side in [-1., 1.] {
            let ring = |y: f64| {
                let x = side * (out + eave);
                let z = top - slope * eave;
                vec![
                    [0., y, ridge],
                    [x, y, z],
                    [x, y, z + cover],
                    [0., y, ridge + cover],
                ]
            };
            s += &loft(shell, &[ring(0.), ring(bay)]);
        }
        self.model("Roof", true, &s);
        self.bays("Roof", 0., 0.);
        let r = (0.011 * width).clamp(0.05, 0.22);
        let n = ((bay / (0.09 * width).clamp(0.6, 1.5)).round() as usize).clamp(1, 6);
        let mut s = String::new();
        let level = |x: f64| ridge - slope * x;
        for i in 0..n {
            let y = (i as f64 + 0.5) * bay / n as f64;
            for side in [-1., 1.] {
                s += &beam(
                    wood,
                    [side * out, y, level(out) - 1.1 * r],
                    [0., y, ridge - 1.1 * r],
                    2.2 * r,
                    1.6 * r,
                );
            }
        }
        for x in [-0.5 * out, 0., 0.5 * out] {
            let z = level(x.abs()) - 1.8 * r;
            s += &block(wood, [x - 1.1 * r, 0., z - 1.7 * r], [x + 1.1 * r, bay, z]);
        }
        self.model("Rafters", false, &s);
        self.bays("Rafters", 0., 0.);
        let outline = [[0., top], [out, ridge], [2. * out, top]];
        self.model("Gable", true, &plate(gable, &outline, [0., self.thick]));
        self.end("Gable", true);
        self.end("Gable", false);
        rise
    }
    /// Lower side of a lamp, a little above the point its light comes from.
    fn lamp(&self) -> f64 {
        (LAMP + 0.06) * self.size[2] + 0.2
    }
    /// Something above each lamp, hanging from the roof.
    fn fixtures(&mut self, body: &str) {
        if self.hang.is_empty() {
            return;
        }
        if self.dim {
            let body = super::goods::uses::hanging(body, self.style.materials);
            self.model("Lamp", false, &body);
        } else {
            self.model("Lamp", false, body);
        }
        for [x, y] in std::mem::take(&mut self.hang) {
            self.text += &self.site.put("Lamp", x, y, 0.);
        }
    }
    /// Height of columns and the wall above them.
    fn crown(&self, r: f64) -> f64 {
        if self.roof == "vault" {
            let x = ((self.aisle - r) / self.half[0]).clamp(0., 1.);
            self.top + self.rise * (1. - x * x).sqrt()
        } else {
            self.size[2]
        }
    }
    /// A plain ceiling on the walls.
    fn lid(&mut self, mat: &str) {
        let out = self.half[0] + self.thick;
        let h = self.size[2];
        let cover = (0.02 * self.size[0]).clamp(0.2, 1.);
        self.model(
            "Roof",
            true,
            &block(mat, [-out, 0., h], [out, self.bay, h + cover]),
        );
        self.bays("Roof", 0., 0.);
        self.cap(mat, h, h + cover);
    }
    /// The ceiling over both end walls.
    fn cap(&mut self, mat: &str, low: f64, high: f64) {
        let body = block(mat, [0., 0., low], [self.end_length(), self.thick, high]);
        self.model("Cap", false, &body);
        self.end("Cap", true);
        self.end("Cap", false);
    }
    /// A flat stone on walls without a roof.
    fn coping(&mut self, mat: &str, tall: f64, out: f64) {
        let h = self.size[2];
        let tall = tall.clamp(0.08, 0.6);
        let y = [-out, self.thick + out];
        let l = self.end_length();
        self.model(
            "Coping",
            false,
            &block(mat, [0., y[0], h], [self.bay, y[1], h + tall]),
        );
        self.sides("Coping");
        self.model(
            "Ledge",
            false,
            &block(
                mat,
                [-out, y[0], h + 0.004],
                [l + out, y[1], h + tall + 0.004],
            ),
        );
        self.end("Ledge", true);
        self.end("Ledge", false);
    }
    fn ends_top(&self) -> f64 {
        self.top.max(self.size[2])
    }
    fn end_length(&self) -> f64 {
        2. * (self.half[0] + self.thick)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iron_is_dark_but_bright_enough_to_reflect() {
        // A metal shows its colour only in what it reflects. Below this
        // brightness it looks like a hole, even next to a lamp.
        let mut seen = 0;
        for style in &STYLES {
            for line in style.materials.lines().filter(|l| l.contains("Iron ")) {
                let hex = line.split_whitespace().nth(2).unwrap();
                let red = u8::from_str_radix(&hex[..2], 16).unwrap();
                assert!((0x40..0x90).contains(&red), "{}: {line}", style.name);
                seen += 1;
            }
        }
        assert!(seen > 4, "{seen}");
    }
}
