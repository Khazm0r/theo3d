//! `usable` lines of a model: which of its parts turn or slide, which ones
//! burn, and where somebody sits or lies.
use super::*;
use crate::world::usable::{Usage, Way};

/// Parts of a model that belong together.
#[derive(Default)]
pub(super) struct Section {
    pub parts: Vec<super::super::build::Piece>,
    /// How they move or burn. The fixed parts have none.
    pub usage: Option<Usage>,
    pub colliders: Option<usize>,
}
/// Reads the lines and remembers which parts follow each of them.
#[derive(Default)]
pub(super) struct Sections {
    list: Vec<(usize, Section)>,
    points: Vec<Usage>,
}

/// The moving parts and points of one model.
const MOST: usize = 16;

impl Sections {
    /// `usable turn at=-.5,0,0 angle=90` after `count` parts.
    pub fn line(&mut self, of: &str, tail: &str, unit: Unit, count: usize) -> Result<()> {
        let mut w = Words::parse(tail, unit)?;
        let what = w.next("turn, slide, lamp, flame, fixed, sit or lie")?;
        let mut colliders = None;
        let mut moves = |w: &mut Words<'_>| -> Result<f64> {
            colliders = Some(w.whole("colliders", 1, 64)?);
            w.limited("time", 0.8, 0.05, 60.)
        };
        let way = match what {
            "fixed" => None,
            "turn" => {
                let at = w.pop("at").ok_or_else(|| {
                    error("turn needs at=x,y,z, a point of the hinge").detail("option", "at")
                })?;
                let at = unit.xyz(at)?;
                let axis = w.vector("axis", Vec3::Z)?;
                if axis.length() < 1e-6 {
                    return Err(error("use an axis with a length").detail("option", "axis"));
                }
                let angle = w.limited("angle", 90., -360., 360.)?;
                Some(Way::Turn {
                    at: point(at),
                    axis: point(axis.normalize()),
                    angle,
                    time: moves(&mut w)?,
                })
            }
            "slide" => {
                let by = w.pop("by").ok_or_else(|| {
                    error("slide needs by=x,y,z, the way to the open place").detail("option", "by")
                })?;
                Some(Way::Slide {
                    by: point(unit.xyz(by)?),
                    time: moves(&mut w)?,
                })
            }
            "lamp" => Some(Way::Lamp),
            "flame" => Some(Way::Flame),
            "sit" | "lie" => {
                let at = point(w.position("at", Vec3::ZERO)?);
                let yaw = w.opt("yaw", 0.)?;
                let way = if what == "sit" {
                    Way::Sit { at, yaw }
                } else {
                    Way::Lie { at, yaw }
                };
                Some(way)
            }
            _ => {
                return Err(error(format!(
                    "unknown usable {what:.24}, use turn, slide, lamp, flame, fixed, sit or lie"
                )));
            }
        };
        let kind = w.pop("as").map(ident).transpose()?.unwrap_or("").to_owned();
        w.finish()?;
        if self.points.len() + self.list.len() >= MOST {
            return Err(error(format!("at most {MOST} usable lines per model")));
        }
        let usage = way.map(|way| Usage {
            of: of.to_owned(),
            kind,
            way,
        });
        match usage {
            Some(u) if matches!(u.way, Way::Sit { .. } | Way::Lie { .. }) => self.points.push(u),
            usage => self.list.push((
                count,
                Section {
                    parts: vec![],
                    usage,
                    colliders,
                },
            )),
        }
        Ok(())
    }
    /// The fixed parts first, then those of each line. Points go with the first.
    pub fn sort(
        self,
        parts: Vec<super::super::build::Piece>,
    ) -> Result<(Vec<Section>, Vec<Usage>)> {
        let mut fixed = Section::default();
        let mut rest = vec![];
        let mut parts = parts.into_iter();
        let mut at = 0;
        let ends: Vec<_> = self.list.iter().skip(1).map(|s| s.0).collect();
        if let Some((first, _)) = self.list.first() {
            fixed.parts.extend(parts.by_ref().take(*first));
            at = *first;
        }
        for (i, (_, mut s)) in self.list.into_iter().enumerate() {
            let own: Vec<_> = match ends.get(i) {
                Some(end) => parts.by_ref().take(end - at).collect(),
                None => parts.by_ref().collect(),
            };
            at += own.len();
            if s.usage.is_none() {
                fixed.parts.extend(own);
                continue;
            }
            if own.is_empty() {
                return Err(error(
                    "put the parts that move or burn below their usable line",
                ));
            }
            s.parts = own;
            rest.push(s);
        }
        fixed.parts.extend(parts);
        let mut all = vec![];
        if !fixed.parts.is_empty() {
            all.push(fixed);
        }
        all.extend(rest);
        Ok((all, self.points))
    }
}
