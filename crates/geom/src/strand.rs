//! Follow a thin strand, like the stem of a climbing plant, past the solids
//! around it. A single touching leaf does not attach a stem to its wall, and
//! an overlap alone does not tell if a root is anchored or cuts through.
use crate::{Shape, Vec3, joint::Item, spatial::Bounds};

/// What a centre line meets on its way.
#[derive(Clone, Debug, PartialEq)]
pub struct Strand {
    /// Share of the length without any surface within the hold distance.
    pub free: f64,
    /// Closest surface, seen from the middle of the unattached samples.
    pub nearest: Option<(usize, Vec3)>,
    pub passage: Option<Passage>,
}

/// The strand enters a solid, vanishes in it and comes out again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Passage {
    pub shape: usize,
    /// Middle of the hidden stretch.
    pub at: Vec3,
    /// Largest distance to the surface, up to the range of the search.
    pub depth: f64,
}

/// Triangles visited by inside tests per call.
const WORK: usize = 6_000_000;
const SAMPLES: f64 = 192.;

fn resample(line: &[(Vec3, f64)]) -> Vec<(Vec3, f64)> {
    let length: f64 = line.windows(2).map(|p| p[0].0.distance(p[1].0)).sum();
    let thin = line.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let step = thin.max(length / SAMPLES);
    let mut out = vec![];
    for pair in line.windows(2) {
        let ((a, ra), (b, rb)) = (pair[0], pair[1]);
        let n = (a.distance(b) / step).ceil().max(1.);
        for i in 0..n as usize {
            let t = i as f64 / n;
            out.push((a.lerp(b, t), ra * (1. - t) + rb * t));
        }
    }
    out.extend(line.last());
    out
}

/// `line` holds centres and radii. A sample is attached if a surface is at
/// most `hold` away from the skin of the strand. Only shapes marked in
/// `hard` can be cut through. None means that the bounded search gave up.
pub fn strand(
    line: &[(Vec3, f64)],
    hold: f64,
    shapes: &[Shape<'_>],
    hard: impl Fn(usize) -> bool,
) -> Option<Strand> {
    let points = resample(line);
    if points.len() < 3 {
        return None;
    }
    let step = points
        .windows(2)
        .map(|p| p[0].0.distance(p[1].0))
        .fold(0., f64::max);
    let widest = points.iter().map(|p| p.1).fold(0., f64::max);
    let reach = (widest + hold).max(step * 1.01).max(widest * 1.01);
    let whole = points
        .iter()
        .map(|p| Bounds::point(p.0))
        .reduce(Bounds::union)?;
    let items: Vec<_> = shapes.iter().map(Item::new).collect();
    let mut held = vec![false; points.len()];
    // Deepest solid around every sample.
    let mut within: Vec<Option<(usize, f64)>> = vec![None; points.len()];
    let mut work = WORK;
    for (k, item) in items.iter().enumerate() {
        if whole.distance(item.bounds) > reach {
            continue;
        }
        let mut state: Option<bool> = None;
        for (i, &(p, r)) in points.iter().enumerate() {
            let d = Bounds::point(p).distance(item.bounds);
            if d > reach {
                state = Some(false);
                continue;
            }
            let distance = item.index().toward(item.mesh, p, reach).map(Vec3::length);
            // Without a surface in between, the next sample is on the same
            // side. This saves nearly all of the expensive inside tests.
            let inside = match state {
                _ if d > 0. => false,
                Some(s) if distance.is_none_or(|d| d > step) => s,
                _ => {
                    work = work.checked_sub(item.mesh.triangles.len())?;
                    item.contains(p)
                }
            };
            state = Some(inside);
            held[i] |= inside || distance.is_some_and(|d| d <= r + hold);
            let depth = distance.unwrap_or(reach);
            if inside && hard(k) && within[i].is_none_or(|(_, old)| depth > old) {
                within[i] = Some((k, depth));
            }
        }
    }
    let loose: Vec<_> = (0..points.len()).filter(|&i| !held[i]).collect();
    let nearest = loose.get(loose.len() / 2).and_then(|&i| {
        let p = points[i].0;
        let mut best: Option<(usize, Vec3)> = None;
        for (k, item) in items.iter().enumerate() {
            let limit = best.map_or(f64::INFINITY, |(_, v)| v.length());
            if Bounds::point(p).distance(item.bounds) < limit {
                if let Some(v) = item.index().toward(item.mesh, p, limit) {
                    if v.length() < limit {
                        best = Some((k, v));
                    }
                }
            }
        }
        best
    });
    let mut passage: Option<Passage> = None;
    let mut run: Option<(usize, f64)> = None;
    let mut open = within[0].is_none();
    for (i, w) in within.iter().enumerate() {
        match w {
            Some((_, depth)) if open => {
                let (start, deepest) = run.unwrap_or((i, 0.));
                run = Some((start, deepest.max(*depth)));
            }
            // A strand that starts inside grows out of the solid.
            Some(_) => {}
            None => {
                if let Some((start, depth)) = run.take() {
                    let middle = (start + i - 1) / 2;
                    let (at, radius) = points[middle];
                    let deepest = passage.is_none_or(|p| depth > p.depth);
                    if let Some((shape, _)) = within[middle].filter(|_| depth > radius && deepest) {
                        passage = Some(Passage { shape, at, depth });
                    }
                }
                open = true;
            }
        }
    }
    Some(Strand {
        free: loose.len() as f64 / points.len() as f64,
        nearest,
        passage,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Primitive, Solid, Transform};

    fn block(size: Vec3, at: Vec3) -> Solid {
        let mesh = Primitive::Cuboid { size }.mesh().unwrap();
        let moved = mesh.transformed(&[Transform::Translate(at)]).unwrap();
        moved.validate().unwrap()
    }
    fn follow(line: &[Vec3], solids: &[Solid], hard: bool) -> Strand {
        let line: Vec<_> = line.iter().map(|&p| (p, 0.05)).collect();
        let shapes: Vec<_> = solids
            .iter()
            .enumerate()
            .map(|(unit, s)| Shape {
                mesh: s.mesh(),
                bounds: s.metrics().bounds,
                unit,
            })
            .collect();
        strand(&line, 0.04, &shapes, |_| hard).unwrap()
    }

    #[test]
    fn only_a_line_that_enters_and_leaves_cuts_through() {
        let v = Vec3::new;
        // Two touching stones count as one obstacle.
        let stones = [
            block(Vec3::splat(1.), v(0., 0., 0.)),
            block(Vec3::splat(1.), v(0.9, 0., 0.)),
        ];
        let across = follow(&[v(-2., 0., 0.1), v(3., 0., 0.1)], &stones, true);
        let hit = across.passage.unwrap();
        assert!(hit.depth > 0.05 && hit.at.distance(v(0.45, 0., 0.1)) < 0.06);
        assert!(across.free > 0.4 && across.free < 0.8);
        for line in [
            [v(0., 0., 0.), v(3., 0., 0.)],
            [v(-2., 0., 0.), v(0.2, 0., 0.)],
            [v(-2., 0., 0.56), v(3., 0., 0.56)],
            // Half sunk into the surface, still visible.
            [v(-2., 0., 0.48), v(3., 0., 0.48)],
            [v(-2., 0., 2.), v(3., 0., 2.)],
        ] {
            assert_eq!(follow(&line, &stones, true).passage, None, "{line:?}");
        }
        assert_eq!(
            follow(&[v(-2., 0., 0.1), v(3., 0., 0.1)], &stones, false).passage,
            None
        );
    }

    #[test]
    fn a_stem_needs_its_wall_for_most_of_its_length() {
        let v = Vec3::new;
        let wall = [block(v(4., 0.2, 3.), v(0., 0., 1.5))];
        let climb = |y: f64| follow(&[v(0., y, 0.), v(0.2, y, 3.)], &wall, true);
        assert_eq!(climb(-0.15).free, 0.);
        assert_eq!(climb(-0.18).free, 0.);
        let off = climb(-0.4);
        assert_eq!(off.free, 1.);
        let (shape, offset) = off.nearest.unwrap();
        assert_eq!(shape, 0);
        assert!((offset - v(0., 0.3, 0.)).length() < 1e-9);
        let none = follow(&[v(0., 0., 0.), v(0., 0., 3.)], &[], true);
        assert_eq!((none.free, none.nearest), (1., None));
    }
}
