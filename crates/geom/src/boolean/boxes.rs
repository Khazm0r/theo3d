//! Exact rectangular cell arrangement for certified axis-aligned boxes.
//! Each cut coordinate is already an input value. No rounded midpoints,
//! voxel step, or assumption about vertex count or tessellation is needed.
use super::{
    BooleanOp, BooleanResult, Contact, FaceSource, Operand, Result, boundary::Boundary, simple,
};
use crate::{Bounds, Solid, Vec3};
use std::collections::BTreeMap;

pub(super) type Planes = [[u32; 2]; 3];

/// A validated, closed connected surface lying entirely on the six sides
/// of its box covers the boundary. Bounds alone would be insufficient.
pub(super) fn planes(s: &Solid) -> Option<Planes> {
    let b = s.metrics().bounds;
    let mut ids = [[u32::MAX; 2]; 3];
    for (i, f) in s.mesh().triangles.iter().enumerate() {
        let v = f.map(|j| s.mesh().vertices[j as usize]);
        let k = (0..3).find(|&k| v[0][k] == v[1][k] && v[0][k] == v[2][k])?;
        let side = if v[0][k] == b.min[k] {
            0
        } else if v[0][k] == b.max[k] {
            1
        } else {
            return None;
        };
        ids[k][side] = i as u32;
    }
    ids.iter()
        .flatten()
        .all(|&id| id != u32::MAX)
        .then_some(ids)
}

fn classify(a: Bounds, b: Bounds) -> Contact {
    if a == b {
        return Contact::Identical;
    }
    if a.min.cmplt(b.min).all() && a.max.cmpgt(b.max).all() {
        return Contact::Inside;
    }
    if b.min.cmplt(a.min).all() && b.max.cmpgt(a.max).all() {
        return Contact::Around;
    }
    let lo = a.min.max(b.min);
    let hi = a.max.min(b.max);
    if lo.cmpgt(hi).any() {
        return Contact::Disjoint;
    }
    [
        Contact::Overlap,
        Contact::Face,
        Contact::Edge,
        Contact::Point,
    ][lo.cmpeq(hi).bitmask().count_ones() as usize]
}

pub(super) fn apply(
    a: &Solid,
    b: &Solid,
    op: BooleanOp,
    planes: [Planes; 2],
) -> Result<BooleanResult> {
    let bounds = [a.metrics().bounds, b.metrics().bounds];
    let contact = classify(bounds[0], bounds[1]);
    if let Some(result) = simple(a, b, op, contact) {
        return Ok(result);
    }
    let cuts: [Vec<f64>; 3] = std::array::from_fn(|k| {
        let mut coordinates: Vec<_> = bounds.iter().flat_map(|b| [b.min[k], b.max[k]]).collect();
        coordinates.sort_by(f64::total_cmp);
        coordinates.dedup();
        coordinates
    });
    let count = cuts.each_ref().map(|axis| axis.len() - 1);
    let occupancy = |cell: [usize; 3]| {
        if (0..3).any(|k| cell[k] >= count[k]) {
            return [false; 2];
        }
        bounds.map(|b| {
            (0..3).all(|k| b.min[k] <= cuts[k][cell[k]] && cuts[k][cell[k] + 1] <= b.max[k])
        })
    };
    let material = |[in_a, in_b]: [bool; 2]| match op {
        BooleanOp::Union => in_a || in_b,
        BooleanOp::Intersection => in_a && in_b,
        BooleanOp::Difference => in_a && !in_b,
    };

    // Drop a coordinate only if crossing this entire plane never changes
    // material. An overlap one ULP wide can disappear inside a union, but
    // the very same interval must remain in the intersection. No distances
    // are compared here. Keep the original cells for plane provenance.
    let active: [Vec<usize>; 3] = std::array::from_fn(|k| {
        let u = (k + 1) % 3;
        let v = (k + 2) % 3;
        (0..=count[k])
            .filter(|&i| {
                if i == 0 || i == count[k] {
                    return true;
                }
                (0..count[u]).any(|j| {
                    (0..count[v]).any(|l| {
                        let mut cell = [0; 3];
                        cell[u] = j;
                        cell[v] = l;
                        cell[k] = i - 1;
                        let before = material(occupancy(cell));
                        cell[k] = i;
                        before != material(occupancy(cell))
                    })
                })
            })
            .collect()
    });
    let mut ids = BTreeMap::new();
    let mut boundary = Boundary::default();
    for x in 0..active[0].len() - 1 {
        for y in 0..active[1].len() - 1 {
            for z in 0..active[2].len() - 1 {
                let cell = [x, y, z];
                let low = std::array::from_fn(|i| active[i][cell[i]]);
                if !material(occupancy(low)) {
                    continue;
                }
                for k in 0..3 {
                    for side in 0..=1 {
                        let cut = active[k][cell[k] + side];
                        let mut inside = low;
                        inside[k] = cut - side;
                        let here = occupancy(inside);
                        let mut other = low;
                        other[k] = cut.wrapping_sub(1 - side);
                        let there = occupancy(other);
                        if material(there) {
                            continue;
                        }
                        let owner = usize::from(here[0] == there[0]);
                        let which = if owner == 0 { Operand::A } else { Operand::B };
                        let plane = if here[owner] { side } else { 1 - side };
                        let src = FaceSource::Plane(which, planes[owner][k][plane]);
                        let mut face = [[0, 0], [1, 0], [1, 1], [0, 1]].map(|[u, v]| {
                            let mut corner = cell;
                            corner[k] += side;
                            corner[(k + 1) % 3] += u;
                            corner[(k + 2) % 3] += v;
                            *ids.entry(corner).or_insert_with(|| {
                                let point = Vec3::from_array(std::array::from_fn(|i| {
                                    cuts[i][active[i][corner[i]]]
                                }));
                                boundary.vertices.push(point);
                                boundary.vertices.len() as u32 - 1
                            })
                        });
                        if side == 0 {
                            face.swap(1, 3);
                        }
                        let [a, b, c, d] = face;
                        boundary.faces.extend([([a, b, c], src), ([a, c, d], src)]);
                    }
                }
            }
        }
    }
    boundary.finish(contact)
}
