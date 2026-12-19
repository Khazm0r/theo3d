//! A regular closed sweep is a useful special case of a reduction. When
//! the requested prefix ends on a complete column we can refit the rings
//! together. This keeps both rims of thin walls aligned. Recognise the
//! connectivity *and* the positions, never infer shape from counts alone.
use super::{Mesh, Solid, Vec3};
use crate::transform::sin_cos_degrees;

fn axes(row: &[Vec3]) -> (Vec3, Vec3, Vec3) {
    let c = row.iter().map(|p| *p - row[0]).sum::<Vec3>() / row.len() as f64 + row[0];
    let x = row[0] - c;
    let q = row.len() / 4;
    let (sin, cos) = sin_cos_degrees(360. * q as f64 / row.len() as f64);
    (c, x, (row[q] - c - cos * x) / sin)
}

pub(super) fn fit(base: &Solid, removed: usize) -> Option<(Solid, f64)> {
    let old = base.mesh();
    if base.metrics().genus != 1 || old.triangles[0][0..2] != [0, 1] {
        return None;
    }
    let n = old.triangles[0][2].checked_sub(1)? as usize;
    if n < 12 || old.vertices.len() % n != 0 {
        return None;
    }
    let rows = old.vertices.len() / n;
    if !(3..=4).contains(&rows) || removed % rows != 0 {
        return None;
    }
    let target = n - removed / rows;
    if target < 8 || target >= n || old.triangles.len() != 2 * rows * n {
        return None;
    }
    for r in 0..rows {
        for i in 0..n {
            let v = |r: usize, i: usize| ((r % rows) * n + i % n) as u32;
            let (a, b, c, d) = (v(r, i), v(r, i + 1), v(r + 1, i + 1), v(r + 1, i));
            let k = (r * n + i) * 2;
            if old.triangles[k] != [a, b, c] || old.triangles[k + 1] != [a, c, d] {
                return None;
            }
        }
    }
    let b = base.metrics().bounds;
    let tol = (b.max - b.min).min_element() * 1e-10;
    let mut points = Vec::with_capacity(target * rows);
    let at = |i: usize, n: usize| sin_cos_degrees(360. * i as f64 / n as f64);
    // Balance the sag of an inscribed chord against a small outward offset.
    let sag = |n: usize| 1. - sin_cos_degrees(180. / n as f64).1;
    let scale = 1. + (sag(target) - sag(n)) * 0.66;
    let mut deviation = 0f64;
    let mut stretch = 0f64;
    for row in old.vertices.chunks_exact(n) {
        let (c, x, y) = axes(row);
        for (i, &p) in row.iter().enumerate() {
            let (s, k) = at(i, n);
            if (c + x * k + y * s).distance(p) > tol {
                return None;
            }
        }
        for i in 0..target {
            let turn = if target % 4 == 2 {
                90. / target as f64
            } else {
                0.
            };
            let (s, k) = sin_cos_degrees(360. * i as f64 / target as f64 + turn);
            let q = (c + (x * k + y * s) * scale).clamp(b.min, b.max);
            let col = ((i as f64 / target as f64 + turn / 360.) * n as f64).round() as usize % n;
            deviation = deviation.max(q.distance(row[col]));
            points.push(q);
        }
    }
    // Require exact support points in all six directions.
    let mut triangles = Vec::with_capacity(2 * points.len());
    for r in 0..rows {
        for i in 0..target {
            let v = |r: usize, i: usize| ((r % rows) * target + i % target) as u32;
            let (a, b, c, d) = (v(r, i), v(r, i + 1), v(r + 1, i + 1), v(r + 1, i));
            triangles.extend([[a, b, c], [a, c, d]]);
        }
    }
    let lo = points.iter().copied().reduce(Vec3::min)?;
    let hi = points.iter().copied().reduce(Vec3::max)?;
    let factor = (b.max - b.min) / (hi - lo);
    if !factor.is_finite() || factor.max_element() > 1.05 {
        return None;
    }
    for p in &mut points {
        let old = *p;
        for i in 0..3 {
            p[i] = if p[i] == lo[i] {
                b.min[i]
            } else if p[i] == hi[i] {
                b.max[i]
            } else {
                b.min[i] + (p[i] - lo[i]) * factor[i]
            };
        }
        stretch = stretch.max(p.distance(old));
    }
    let mesh = Mesh {
        vertices: points,
        triangles,
    };
    let fitted = mesh.validate().ok()?;
    let m = fitted.metrics();
    (m.bounds == b && m.genus == 1 && (m.volume / base.metrics().volume - 1.).abs() <= 0.16)
        .then_some((fitted, deviation + stretch))
}
