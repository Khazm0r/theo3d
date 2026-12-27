//! Room between trees, and between them and boulders and fences. Scattered
//! lines know only names, so the size comes from the kind of a plant.
use super::distribution::Placement;
use super::*;
use crate::generate::plants::species;

/// Half the length of a piece of a fence, or a little more.
const FENCE: f64 = 1.3;
/// Low branches and roots, as a share of the crown.
const LOW: f64 = 0.6;
/// Crown of a bare tree as a share of its height.
const SNAG: f64 = 0.25;
/// Side of the squares that keep neighbours together.
const CELL: f64 = 8.;

/// What a copy needs of the ground around it, in metres at scale 1.
#[derive(Clone, Copy)]
pub(super) struct Body {
    foot: f64,
    /// Radius of the crown of a tree, 0 for all others.
    crown: f64,
}
impl Body {
    pub fn plant(kind: &str, height: f64) -> Option<Self> {
        let s = species(kind).filter(|s| s.crown > 0.)?;
        Some(Self {
            foot: LOW * s.crown * height,
            crown: s.crown * height,
        })
    }
    /// The rocks or the bare tree of a model, unless they surround something
    /// else.
    pub fn model(lines: &[(usize, String)], unit: Unit) -> Option<Self> {
        let (mut foot, mut whole) = (0_f64, 0_f64);
        for (_, line) in lines {
            let (cmd, tail) = split(line);
            let share = match cmd {
                "boulder" | "columns" => 1.,
                // Its size is that of a box.
                "strata" | "snag" => 0.5,
                _ => continue,
            };
            let mut words = Words::parse(tail, unit).ok()?;
            words.next("a material").ok()?;
            if cmd == "snag" {
                let crown = SNAG * words.dim().ok()?;
                return Some(Self {
                    foot: LOW * crown,
                    crown,
                });
            }
            let size = words.point().ok()?;
            let at = words.position("at", Vec3::ZERO).ok()?;
            let r = share * size.x.max(size.y);
            whole = whole.max(r);
            foot = foot.max(at.truncate().length() + r);
        }
        (whole > 0. && foot < 2.5 * whole).then_some(Self { foot, crown: 0. })
    }
    pub fn of(id: &str, known: &BTreeMap<String, Self>) -> Option<Self> {
        let kind = || species(id).and_then(|s| Self::plant(id, s.height));
        known.get(id).copied().or_else(kind)
    }
    pub fn scaled(self, k: f64) -> Self {
        Self {
            foot: k * self.foot,
            crown: k * self.crown,
        }
    }
    /// Least distance of two middles. Crowns may reach into each other half
    /// way, as in a wood. Boulders may lie on boulders.
    fn apart(self, other: Self) -> f64 {
        match (self.crown > 0., other.crown > 0.) {
            (true, true) => 0.5 * (self.crown + other.crown),
            (false, false) => 0.,
            _ => self.foot + other.foot,
        }
    }
}

type Thing = ([f64; 2], Body);
/// Everything trees keep away from, in squares.
#[derive(Default)]
pub(super) struct Stand {
    cells: BTreeMap<(i64, i64), Vec<Thing>>,
    widest: f64,
}
impl Stand {
    pub fn new(members: &[Placement], fences: &[[f64; 2]], known: &BTreeMap<String, Body>) -> Self {
        let mut all = Self::default();
        let mut last: Option<(&str, Option<Body>)> = None;
        for p in members {
            // Copies of a line follow each other.
            let body = match last {
                Some((id, body)) if id == p.id => body,
                _ => Body::of(&p.id, known),
            };
            last = Some((&p.id, body));
            if let Some(body) = body {
                all.add([p.at.x, p.at.y], body.scaled(p.scale));
            }
        }
        let foot = FENCE;
        for at in fences {
            all.add(*at, Body { foot, crown: 0. });
        }
        all
    }
    pub fn add(&mut self, at: [f64; 2], body: Body) {
        self.widest = self.widest.max(body.foot);
        let cell = at.map(|v| (v / CELL).floor() as i64);
        (self.cells.entry(cell.into()).or_default()).push((at, body));
    }
    /// The nearest thing that is too close, and how many were looked at.
    pub fn close(&self, at: [f64; 2], body: Body) -> (Option<([f64; 2], f64)>, usize) {
        let reach = self.widest + body.foot;
        let [lo, hi] = [-reach, reach].map(|d| at.map(|v| ((v + d) / CELL).floor() as i64));
        let (mut found, mut looked) = (None, 1);
        let mut best = f64::INFINITY;
        for x in lo[0]..=hi[0] {
            for y in lo[1]..=hi[1] {
                let Some(list) = self.cells.get(&(x, y)) else {
                    continue;
                };
                looked += list.len();
                for (p, other) in list {
                    let d = (p[0] - at[0]).hypot(p[1] - at[1]);
                    let apart = body.apart(*other);
                    if d < apart && d < best {
                        best = d;
                        found = Some((*p, apart));
                    }
                }
            }
        }
        (found, looked)
    }
}

/// Middles of the pieces of all fences. The catalog writes them below the
/// lines that scatter.
pub(super) fn fences(source: &super::super::catalog::Source<'_>) -> Vec<[f64; 2]> {
    let mut unit = Unit::default();
    let mut model = None;
    let mut pieces = BTreeSet::new();
    let mut list = vec![];
    for s in source.text.trim_start_matches('\u{feff}').lines() {
        let (cmd, tail) = split(s.trim());
        let mut words = tail.split_ascii_whitespace();
        match (cmd, model) {
            ("model", _) => model = words.next(),
            ("end", Some(_)) => model = None,
            (_, Some(id)) => {
                if tail.contains("ThBarrier") {
                    pieces.insert(id);
                }
            }
            ("unit", _) => unit = Unit::parse(tail).unwrap_or(unit),
            ("put", _) if !pieces.is_empty() => {
                let at = words.next().filter(|id| pieces.contains(id));
                let at = at.and(words.next()).map(|at| unit.place(at));
                if let Some(Ok(at)) = at {
                    list.push([at.x, at.y]);
                }
            }
            _ => {}
        }
    }
    list
}
