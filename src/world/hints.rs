//! Look for loose parts, ivy beside its wall and roots through stones in
//! script models. A rope of one model may well end at the post of another
//! one, so look at the placed neighbours before reporting anything.
use super::{Batch, Instance, Job, Model, Prototype};
use crate::hints::{self, Local, Loose, Report};
use crate::script::{
    build::{Nature, Origin, Vine},
    compile::Located,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use theo_geom::{Bounds, Mesh, Shape, Strand, Vec3};

/// Placements of a model to search for support.
const PLACES: usize = 8;
/// A climber may cross a window. Below this share it still holds on.
const FREE: f64 = 0.5;

struct Group<'a> {
    /// Prototypes that together form one script model.
    range: Range<usize>,
    origins: Vec<Origin>,
    shapes: Vec<Shape<'a>>,
    whole: Bounds,
    triangles: usize,
}
struct Scene<'a> {
    origins: &'a [Located],
    models: &'a [Model],
    batches: &'a [Batch],
    /// Models that move by themselves, such as the leaf of a door.
    moving: Vec<bool>,
}
/// Part of another placement in the coordinates of the examined model.
struct Neighbour {
    mesh: Mesh,
    bounds: Bounds,
    nature: Nature,
}
enum Finding {
    Gap(theo_geom::Gap),
    /// Vine, optional closest part of the same model, offset and free share.
    Unattached(usize, Option<(Option<usize>, Vec3)>, f64),
    /// Vine, optional part of the same model and deepest point.
    Through(usize, Option<usize>, Vec3),
}

fn groups<'a>(scene: &Scene<'a>) -> Vec<Group<'a>> {
    let mut list = vec![];
    let mut first = 0;
    while first < scene.origins.len() {
        let more = scene.origins[first + 1..].iter();
        // A leaf hangs in its frame with a gap all around.
        let still = |i: usize| !scene.moving.get(i).is_some_and(|m| *m);
        let more = more.zip(first + 1..);
        let more = more.take_while(|(o, i)| o.continued && still(*i));
        let range = first..first + 1 + more.count();
        first = range.end;
        let mut group = Group {
            range: range.clone(),
            origins: vec![],
            shapes: vec![],
            whole: scene.models[range.start].bounds,
            triangles: 0,
        };
        for k in range {
            group.whole = group.whole.union(scene.models[k].bounds);
            let parts = scene.models[k].source.parts().iter();
            for (part, origin) in parts.zip(&scene.origins[k].parts) {
                let mesh = part.solid.mesh();
                group.triangles += mesh.triangles.len();
                group.origins.push(*origin);
                group.shapes.push(Shape {
                    mesh,
                    bounds: part.solid.metrics().bounds,
                    unit: origin.unit,
                });
            }
        }
        if !group.shapes.is_empty() {
            list.push(group);
        }
    }
    list
}

fn corners(b: Bounds, map: impl Fn(Vec3) -> Vec3) -> Bounds {
    let corner = |i: usize| {
        let pick = |k: usize| if i >> k & 1 == 0 { b.min[k] } else { b.max[k] };
        let p = map(Vec3::new(pick(0), pick(1), pick(2)));
        Bounds { min: p, max: p }
    };
    (1..8).map(corner).fold(corner(0), Bounds::union)
}
fn close(a: Bounds, b: Bounds, reach: f64) -> bool {
    let r = Vec3::splat(reach);
    (a.min - r).cmple(b.max).all() && b.min.cmple(a.max + r).all()
}
/// World position in the coordinates of a placed model.
fn back(place: &Instance, p: Vec3) -> Vec3 {
    let (s, c) = libm::sincos(f64::from(place.yaw).to_radians());
    let d = (p - Vec3::from_array(place.at.map(f64::from))) / f64::from(place.scale);
    Vec3::new(c * d.x + s * d.y, c * d.y - s * d.x, d.z)
}

impl Scene<'_> {
    fn places(&self, group: &Group<'_>) -> impl Iterator<Item = &Instance> {
        let model = group.range.start;
        self.batches
            .iter()
            .filter(move |b| b.model == model)
            .flat_map(|b| &b.items)
            .take(PLACES)
    }
    /// Parts of all other placements around some boxes of a placed model.
    fn around(
        &self,
        group: &Group<'_>,
        place: &Instance,
        boxes: &[Bounds],
        reach: f64,
    ) -> Vec<Neighbour> {
        let Some(area) = boxes.iter().copied().reduce(Bounds::union) else {
            return vec![];
        };
        let world = corners(area, |p| place.transform(p));
        let wide = reach * f64::from(place.scale);
        let mut found = vec![];
        for batch in self.batches {
            let model = &self.models[batch.model];
            // Terrain is one surface below everything, not a holder.
            if model.terrain.is_some() || !close(world, batch.bounds, wide) {
                continue;
            }
            for other in &batch.items {
                let itself = group.range.contains(&batch.model)
                    && (other.at, other.yaw, other.scale) == (place.at, place.yaw, place.scale);
                let map = |p: Vec3| back(place, other.transform(p));
                if itself || !close(area, corners(model.bounds, map), reach) {
                    continue;
                }
                let from = self.origins.get(batch.model);
                for (i, part) in model.source.parts().iter().enumerate() {
                    let bounds = corners(part.solid.metrics().bounds, map);
                    if boxes.iter().any(|b| close(*b, bounds, reach)) {
                        let mesh = part.solid.mesh();
                        found.push(Neighbour {
                            mesh: Mesh {
                                vertices: mesh.vertices.iter().map(|&p| map(p)).collect(),
                                triangles: mesh.triangles.clone(),
                            },
                            bounds,
                            nature: from.map_or(Nature::Stone, |f| {
                                f.parts.get(i).map_or(f.nature, |o| o.nature)
                            }),
                        });
                    }
                }
            }
        }
        found
    }

    /// Does another placed model hold this group in at least one place?
    /// An unfinished search counts as support, it must not raise an alarm.
    fn held(&self, group: &Group<'_>, item: &Loose) -> bool {
        let touch = hints::touch(group.whole);
        let own: Vec<_> = item
            .parts
            .iter()
            .map(|&i| Shape {
                unit: 0,
                ..group.shapes[i]
            })
            .collect();
        let boxes: Vec<_> = own.iter().map(|s| s.bounds).collect();
        self.places(group).any(|place| {
            let others = self.around(group, place, &boxes, touch);
            if others.is_empty() {
                return false;
            }
            let mut shapes = own.clone();
            shapes.extend(shapes_of(&others));
            theo_geom::clusters(&shapes, touch, |_| 0.)
                .is_none_or(|list| list[0].parts.last().is_some_and(|&i| i >= own.len()))
        })
    }

    /// Follow a stem past the rest of its model and the given neighbours.
    fn follow(group: &Group<'_>, stem: usize, vine: Vine, others: &[Neighbour]) -> Option<Strand> {
        let ids = group.beside(stem);
        let mut shapes: Vec<_> = ids.iter().map(|&i| group.shapes[i]).collect();
        shapes.extend(shapes_of(others));
        let line = centres(group.shapes[stem].mesh, vine.sides);
        theo_geom::strand(&line, vine.hold.unwrap_or(0.), &shapes, |k| {
            let nature = match ids.get(k) {
                Some(&i) => group.origins[i].nature,
                None => others[k - ids.len()].nature,
            };
            nature != Nature::Soft
        })
    }

    fn vine(&self, group: &Group<'_>, stem: usize, vine: Vine, alone: &Strand) -> Vec<Finding> {
        let mut best = alone.clone();
        let mut passage = best.passage;
        let loose = |s: &Strand| vine.hold.is_some() && s.free > FREE;
        // A root of a tree that is planted many times may well dive below
        // some pavement. A single one was made for exactly this place.
        let single = self.places(group).nth(1).is_none();
        if loose(&best) || single && passage.is_none() {
            let area = group.shapes[stem].bounds;
            let mut reach = vine.hold.unwrap_or(0.);
            if loose(&best) {
                reach = reach.max(0.25 * (area.max - area.min).max_element());
            }
            for place in self.places(group) {
                let others = self.around(group, place, &[area], reach);
                if others.is_empty() {
                    continue;
                }
                let Some(s) = Self::follow(group, stem, vine, &others) else {
                    continue;
                };
                if single {
                    passage = passage.or(s.passage);
                }
                if s.free < best.free || best.nearest.is_none() {
                    best = s;
                }
                if !loose(&best) {
                    break;
                }
            }
        }
        let ids = group.beside(stem);
        let inner = |k: usize| ids.get(k).copied();
        let mut findings = vec![];
        if let Some(p) = passage {
            findings.push(Finding::Through(stem, inner(p.shape), p.at));
        }
        if loose(&best) {
            let near = best.nearest.map(|(k, offset)| (inner(k), offset));
            findings.push(Finding::Unattached(stem, near, best.free));
        }
        findings
    }

    fn local(&self, group: &Group<'_>) -> Local {
        let from = &group.origins;
        // Builtin and library models are finished work. All their parts
        // share the line that uses them, and the author cannot edit them.
        let header = self.origins[group.range.start].line;
        let stems = from.iter().enumerate().filter(|(_, o)| o.line != header);
        let same = |a: usize, b: usize| from[a].line == from[b].line;
        Local {
            loose: hints::loose(&group.shapes, group.whole, hints::touch(group.whole), same),
            stems: stems
                .filter_map(|(i, o)| Some((i, Self::follow(group, i, o.vine?, &[])?)))
                .collect(),
        }
    }

    fn check(&self, group: &Group<'_>) -> Option<Vec<Finding>> {
        let from = &group.origins;
        let first = &self.origins[group.range.start];
        let sources = self.models[group.range.clone()].iter();
        let local = self.models[group.range.start].hints.get(
            sources.map(|m| m.source.clone()).collect(),
            from.iter()
                .map(|o| Origin {
                    line: o.line.wrapping_sub(first.line),
                    ..*o
                })
                .collect(),
            || self.local(group),
        );
        let mut findings = vec![];
        for (i, alone) in &local.stems {
            if let Some(vine) = from[*i].vine {
                findings.extend(self.vine(group, *i, vine, alone));
            }
        }
        // The stem check is more precise than the outline of all leaves.
        let climbers: BTreeSet<_> = from
            .iter()
            .filter(|o| o.vine.is_some_and(|v| v.hold.is_some()))
            .map(|o| o.unit)
            .collect();
        for item in local.loose.as_ref()? {
            let ends = [item.gap.part, item.gap.other];
            let fine = if item.grounded {
                // Only built things are expected to join without a slit.
                ends.iter().any(|&i| from[i].nature != Nature::Built)
            } else {
                item.parts.iter().all(|&i| climbers.contains(&from[i].unit))
                    || self.held(group, item)
            };
            if !fine {
                findings.push(Finding::Gap(item.gap));
            }
        }
        Some(findings)
    }
}

impl Group<'_> {
    /// All parts that do not belong to the same plant.
    fn beside(&self, stem: usize) -> Vec<usize> {
        let unit = self.origins[stem].unit;
        (0..self.shapes.len())
            .filter(|&i| self.origins[i].unit != unit)
            .collect()
    }
}

fn shapes_of(others: &[Neighbour]) -> impl Iterator<Item = Shape<'_>> {
    others.iter().enumerate().map(|(i, n)| Shape {
        mesh: &n.mesh,
        bounds: n.bounds,
        unit: usize::MAX - i,
    })
}

/// Centre and mean radius of every ring of a swept stem.
fn centres(mesh: &Mesh, sides: usize) -> Vec<(Vec3, f64)> {
    // Two more vertices close the ends.
    let rings = mesh.vertices[..mesh.vertices.len().saturating_sub(2)].chunks_exact(sides);
    rings
        .map(|ring| {
            let n = ring.len() as f64;
            let centre = ring.iter().sum::<Vec3>() / n;
            let radius = ring.iter().map(|p| p.distance(centre)).sum::<f64>() / n;
            (centre, radius)
        })
        .collect()
}

pub(super) fn inspect(
    origins: &[Located],
    job: &Job,
    models: &[Model],
    batches: &[Batch],
) -> Report {
    let moves = |p: &Prototype| p.usable.iter().any(|u| u.way.moves());
    let scene = Scene {
        moving: job.prototypes.iter().map(moves).collect(),
        origins,
        models,
        batches,
    };
    let groups = groups(&scene);
    let work = groups.iter().map(|g| g.triangles).sum();
    let found = theo_geom::try_parts(
        groups.iter(),
        work,
        |g| g.triangles,
        |_, g| Ok::<_, std::convert::Infallible>(scene.check(g)),
    )
    .unwrap_or_else(|e| match e {});
    let mut report = Report::default();
    // Report repeated parts and seed variants of a model once.
    let mut unique = BTreeMap::<_, (f64, Value, usize)>::new();
    for (g, list) in groups.iter().zip(found) {
        let from = &origins[g.range.start];
        let Some(list) = list else {
            report.skipped.push(from.id.clone());
            continue;
        };
        let line = |i: usize| g.origins[i].line;
        let point = |p: Vec3| hints::vector(p, from.unit);
        for finding in list {
            let (kind, a, b, weight, mut entry) = match finding {
                Finding::Gap(gap) => (
                    "gap",
                    line(gap.part),
                    Some(line(gap.other)),
                    gap.distance(),
                    json!({"gap":point(gap.offset)}),
                ),
                Finding::Unattached(stem, near, free) => {
                    let mut v = json!({"free":(free * 100.).round() / 100.});
                    if let Some((_, offset)) = near {
                        v["gap"] = json!(point(offset));
                    }
                    let near = near.and_then(|n| n.0).map(line);
                    ("unattached", line(stem), near, -free, v)
                }
                Finding::Through(stem, solid, at) => (
                    "through",
                    line(stem),
                    solid.map(line),
                    0.,
                    json!({"at":point(at)}),
                ),
            };
            entry["model"] = json!(from.id);
            entry["line"] = json!(a);
            entry["why"] = json!(kind);
            if let Some(b) = b {
                entry["near"] = json!(b);
            }
            let ends = if kind == "gap" {
                (a.min(b.unwrap_or(a)), a.max(b.unwrap_or(a)))
            } else {
                (a, b.unwrap_or(0))
            };
            let old = unique
                .entry((from.line, ends, kind))
                .or_insert_with(|| (weight, entry.clone(), 0));
            if weight < old.0 {
                (old.0, old.1) = (weight, entry);
            }
            old.2 += 1;
        }
    }
    report.entries = unique
        .into_values()
        .map(|(_, mut entry, count)| {
            if count > 1 {
                entry["count"] = json!(count);
            }
            entry
        })
        .collect();
    report
}
