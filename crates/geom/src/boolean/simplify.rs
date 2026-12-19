//! A cut through a planar tessellation diagonal can create an artificial
//! vertex extremely close to a real corner. Remove only nodes proved to be
//! interior to an exact plane or a straight crease. Never snap to a neighbor.
use super::{
    Budget, FaceSource, Result, construction,
    exact::{Plane, Pool, Tri, sign},
};
use crate::Vec3;
use std::collections::BTreeMap;

type Facet = (Tri, FaceSource);

fn source_plane(src: FaceSource) -> FaceSource {
    match src {
        FaceSource::Triangle(op, f) | FaceSource::Plane(op, f) => FaceSource::Plane(op, f),
    }
}

/// Ear clipping in the dominant projection. Points on the boundary of an
/// ear also block removal, so no hanging nodes can be introduced.
fn triangulate(
    pool: &Pool,
    plane: &Plane,
    mut polygon: Vec<u32>,
    src: FaceSource,
    out: &mut Vec<Facet>,
    work: &mut Budget,
) -> Result<()> {
    let dir = plane.facing(plane.axis);
    let side = |u, v, p| sign(&pool.line(u, v, plane.axis).eval(pool.get(p))) * dir;
    while polygon.len() >= 3 {
        let n = polygon.len();
        let mut ear = None;
        for i in 0..n {
            work.charge(n)?;
            let (a, b, c) = (polygon[(i + n - 1) % n], polygon[i], polygon[(i + 1) % n]);
            if side(a, b, c) <= 0 {
                continue;
            }
            if polygon.iter().any(|&p| {
                p != a
                    && p != b
                    && p != c
                    && side(a, b, p) >= 0
                    && side(b, c, p) >= 0
                    && side(c, a, p) >= 0
            }) {
                continue;
            }
            ear = Some((i, [a, b, c]));
            break;
        }
        let (i, t) = ear.ok_or_else(|| construction("ambiguous planar boundary in cut"))?;
        out.push((t, src));
        polygon.remove(i);
    }
    Ok(())
}

pub(super) fn remove_redundant(
    pool: &Pool,
    first: usize,
    faces: &mut Vec<Facet>,
    work: &mut Budget,
) -> Result<()> {
    let mut incident = vec![Vec::<usize>::new(); pool.len()];
    for (i, (t, _)) in faces.iter().enumerate() {
        for &p in t {
            incident[p as usize].push(i);
        }
    }
    let retired = [u32::MAX; 3];
    for id in first..pool.len() {
        let p = id as u32;
        let mut edges = BTreeMap::new();
        for &i in &incident[id] {
            let (t, _) = faces[i];
            if let Some(k) = t.iter().position(|&x| x == p) {
                if edges.insert(t[(k + 1) % 3], (t[(k + 2) % 3], i)).is_some() {
                    return Err(construction("non-manifold edge at cut"));
                }
            }
        }
        if edges.is_empty() {
            continue;
        }
        work.charge(edges.len())?;
        let first = *edges.first_key_value().unwrap().0;
        let mut start = first;
        let mut ring = vec![];
        let mut slots = vec![];
        let mut planes = vec![];
        // One closed vertex fan. Preserve the orientation of its outer edges.
        loop {
            let (next, i) = edges
                .remove(&start)
                .ok_or_else(|| construction("open vertex fan at cut"))?;
            ring.push(start);
            slots.push(i);
            planes.push(Plane::through(pool.tri(faces[i].0)));
            start = next;
            if start == first {
                break;
            }
        }
        if !edges.is_empty() {
            return Err(construction("multiple vertex fans at cut"));
        }
        let n = ring.len();
        let turns: Vec<_> = (0..n)
            .filter(|&i| planes[i] != planes[(i + n - 1) % n])
            .collect();
        let mut replacement = vec![];
        let mut fill = |start: usize, len: usize, closed: bool| -> Result<()> {
            let src = faces[slots[start]].1;
            let src = if (1..len).all(|i| faces[slots[(start + i) % n]].1 == src) {
                src
            } else {
                source_plane(src)
            };
            let polygon = (0..len + usize::from(!closed))
                .map(|i| ring[(start + i) % n])
                .collect();
            triangulate(pool, &planes[start], polygon, src, &mut replacement, work)
        };
        match turns.as_slice() {
            [] => fill(0, n, true)?,
            &[a, b] => {
                // Two distinct planes define a line. Both transitions and p
                // lie on this line. Require p strictly between the endpoints.
                if planes[a].parallel(&planes[b]) {
                    continue;
                }
                let (u, v) = (pool.get(ring[a]), pool.get(ring[b]));
                let m = pool.get(p);
                if !(0..3).any(|k| {
                    m.cmp_axis(u, k).reverse() == m.cmp_axis(v, k) && !m.cmp_axis(u, k).is_eq()
                }) {
                    continue;
                }
                fill(a, b - a, false)?;
                fill(b, n - b + a, false)?;
            }
            _ => continue,
        }
        if replacement.len() + 2 != n {
            return Err(construction("invalid retriangulation of cut"));
        }
        for &i in &slots {
            faces[i].0 = retired;
        }
        for (i, item) in slots.into_iter().zip(replacement) {
            faces[i] = item;
            for v in item.0 {
                let list = &mut incident[v as usize];
                if !list.contains(&i) {
                    list.push(i);
                }
            }
        }
    }
    faces.retain(|(f, _)| *f != retired);
    improve_diagonals(pool, faces, work)
}

fn shape(t: Tri, points: &[Vec3]) -> f64 {
    let [a, b, c] = t.map(|i| points[i as usize]);
    let longest = (b - a)
        .length_squared()
        .max((c - a).length_squared())
        .max((c - b).length_squared());
    if longest == 0. {
        return 0.;
    }
    (b - a).cross(c - a).length() / longest
}

/// A slightly bent intersection curve can have three almost collinear
/// vertices. Instead of cutting off the narrow ear, draw a diagonal from
/// its middle point to the opposite side. Only exact, convex, *planar*
/// quadrilaterals may change diagonal. The quality metric is a preference,
/// never a tolerance for modifying the surface.
fn improve_diagonals(pool: &Pool, faces: &mut [Facet], work: &mut Budget) -> Result<()> {
    let points = pool.positions();
    let mut pending = Vec::new();
    let mut adjacent = BTreeMap::new();
    for (i, &(t, _)) in faces.iter().enumerate() {
        if shape(t, points) < 0.005 {
            pending.push(i);
        }
        for k in 0..3 {
            if adjacent.insert((t[k], t[(k + 1) % 3]), i).is_some() {
                return Err(construction("duplicate directed edge in material boundary"));
            }
        }
    }
    while let Some(i) = pending.pop() {
        work.charge(1)?;
        let (t, left) = faces[i];
        let quality = shape(t, points);
        if quality >= 0.005 {
            continue;
        }
        let plane = Plane::through(pool.tri(t));
        let mut order = [0, 1, 2];
        let length =
            |k: usize| (points[t[k] as usize] - points[t[(k + 1) % 3] as usize]).length_squared();
        order.sort_by(|&a, &b| length(b).total_cmp(&length(a)));
        for k in order {
            let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
            let j = *adjacent
                .get(&(b, a))
                .ok_or_else(|| construction("open material boundary"))?;
            let (other, right) = faces[j];
            let d = other
                .into_iter()
                .find(|&x| x != a && x != b)
                .ok_or_else(|| construction("collapsed face"))?;
            if c == d || adjacent.contains_key(&(c, d)) {
                continue;
            }
            let f = [c, d, b];
            let g = [d, c, a];
            let qf = shape(f, points);
            let qg = shape(g, points);
            let before = quality.min(shape(other, points));
            if qf.min(qg) <= before * 1.01 {
                continue;
            }
            if sign(&plane.eval(pool.get(d))) != 0 {
                continue;
            }
            let line = pool.line(c, d, plane.axis);
            let dir = plane.facing(plane.axis);
            if sign(&line.eval(pool.get(b))) != dir || sign(&line.eval(pool.get(a))) != -dir {
                continue;
            }
            let origin = if left == right {
                left
            } else {
                source_plane(left)
            };
            faces[i] = (f, origin);
            faces[j] = (
                g,
                if left == right {
                    right
                } else {
                    source_plane(right)
                },
            );
            adjacent.remove(&(a, b));
            adjacent.remove(&(b, a));
            for h in [i, j] {
                let t = faces[h].0;
                for r in 0..3 {
                    adjacent.insert((t[r], t[(r + 1) % 3]), h);
                    // This new triangle may unblock the next narrow ear.
                    if let Some(&next) = adjacent.get(&(t[(r + 1) % 3], t[r])) {
                        if next != i && next != j && shape(faces[next].0, points) < 0.005 {
                            pending.push(next);
                        }
                    }
                }
                if shape(t, points) < 0.005 {
                    pending.push(h);
                }
            }
            break;
        }
    }
    Ok(())
}
