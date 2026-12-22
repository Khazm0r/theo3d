//! Triangle contacts with topology-aware exclusions. We only need signs,
//! never rounded coordinates of a constructed intersection point.
use crate::{Mesh, Vec3};
use robust::{Coord, Coord3D, orient2d, orient3d};

type Point = Coord<f64>;
type Triangle = [Vec3; 3];

fn point(v: Vec3) -> Coord3D<f64> {
    Coord3D {
        x: v.x,
        y: v.y,
        z: v.z,
    }
}

pub(crate) fn side([a, b, c]: Triangle, p: Vec3) -> f64 {
    // Exactly axis-aligned coplanar faces are frequent on caps and boxes.
    // Equality is sufficient here and deliberately uses no distance epsilon.
    if (a.x == b.x && a.x == c.x && a.x == p.x)
        || (a.y == b.y && a.y == c.y && a.y == p.y)
        || (a.z == b.z && a.z == c.z && a.z == p.z)
    {
        return 0.0;
    }
    orient3d(point(a), point(b), point(c), point(p))
}

fn same_side(a: f64, b: f64) -> bool {
    (a > 0.0 && b > 0.0) || (a < 0.0 && b < 0.0)
}

fn consistent(a: f64, b: f64, c: f64) -> bool {
    (a >= 0.0 && b >= 0.0 && c >= 0.0) || (a <= 0.0 && b <= 0.0 && c <= 0.0)
}

/// Drop the coordinate with the greatest normal magnitude. Projection is
/// injective within this plane. The input triangles are already non-degenerate.
fn projection([a, b, c]: Triangle) -> impl Fn(Vec3) -> Point + Copy {
    let n = (b - a).cross(c - a).abs();
    let axis = n.max_position();
    move |p| Point {
        x: p[(axis + 1) % 3],
        y: p[(axis + 2) % 3],
    }
}

fn inside([a, b, c]: [Point; 3], p: Point) -> bool {
    consistent(orient2d(a, b, p), orient2d(b, c, p), orient2d(c, a, p))
}

fn overlap_1d(a: f64, b: f64, c: f64, d: f64) -> bool {
    a.max(b) >= c.min(d) && c.max(d) >= a.min(b)
}

fn segments(a: Point, b: Point, c: Point, d: Point) -> bool {
    // The box check also handles collinear disjoint intervals.
    overlap_1d(a.x, b.x, c.x, d.x)
        && overlap_1d(a.y, b.y, c.y, d.y)
        && !same_side(orient2d(a, b, c), orient2d(a, b, d))
        && !same_side(orient2d(c, d, a), orient2d(c, d, b))
}

fn segment_hits(tri: Triangle, p: Vec3, q: Vec3, sp: f64, sq: f64) -> bool {
    if same_side(sp, sq) {
        return false;
    }
    if sp == 0.0 && sq == 0.0 {
        let project = projection(tri);
        let t = tri.map(project);
        let (p, q) = (project(p), project(q));
        return inside(t, p)
            || inside(t, q)
            || (0..3).any(|i| segments(p, q, t[i], t[(i + 1) % 3]));
    }
    // The segment crosses the plane. Its intersection is inside exactly
    // when the triangle edges have consistent orientation around the line.
    let [a, b, c] = tri;
    consistent(side([p, q, a], b), side([p, q, b], c), side([p, q, c], a))
}

fn any_edge_hits(a: Triangle, b: Triangle, signs: [f64; 3]) -> bool {
    (0..3).any(|i| {
        let j = (i + 1) % 3;
        segment_hits(b, a[i], a[j], signs[i], signs[j])
    })
}

fn strictly_outside([a, b, c]: [f64; 3]) -> bool {
    same_side(a, b) && same_side(a, c)
}

pub(crate) fn unconnected(a: Triangle, b: Triangle) -> bool {
    let ab = a.map(|p| side(b, p));
    if strictly_outside(ab) {
        return false;
    }
    let ba = b.map(|p| side(a, p));
    !strictly_outside(ba) && (any_edge_hits(a, b, ab) || any_edge_hits(b, a, ba))
}

/// A projected line through the shared vertex and an edge of A can strictly
/// separate both free vertices of B from A. Every convex combination in B
/// except the shared point then lies outside A, including in 3D.
fn separate_fans(a: Triangle, i: usize, b: Triangle, j: usize) -> bool {
    let project = projection(a);
    let o = project(a[i]);
    let u = project(a[(i + 1) % 3]);
    let v = project(a[(i + 2) % 3]);
    let p = project(b[(j + 1) % 3]);
    let q = project(b[(j + 2) % 3]);
    let orientation = orient2d(o, u, v);
    let outside =
        |edge, sign| same_side(sign, orient2d(o, edge, p)) && same_side(sign, orient2d(o, edge, q));
    outside(u, -orientation) || outside(v, orientation)
}

fn opposite_hits(a: Triangle, shared: usize, b: Triangle) -> bool {
    let (p, q) = (a[(shared + 1) % 3], a[(shared + 2) % 3]);
    segment_hits(b, p, q, side(b, p), side(b, q))
}

/// Test whether the intersection exceeds the common indexed simplex.
/// The caller has already ruled out degenerate triangles and duplicate faces.
pub(crate) fn forbidden(mesh: &Mesh, ia: [u32; 3], ib: [u32; 3]) -> bool {
    let get = |i: u32| mesh.vertices[i as usize];
    let a = ia.map(get);
    let b = ib.map(get);
    let shared = ia.map(|i| ib.contains(&i));
    match shared.iter().filter(|&&s| s).count() {
        0 => unconnected(a, b),
        1 => {
            // With a shared point any extension of the intersection must
            // reach an opposite edge of at least one of the two triangles.
            let i = shared.iter().position(|&s| s).unwrap();
            let j = ib.iter().position(|&v| v == ia[i]).unwrap();
            !separate_fans(a, i, b, j) && (opposite_hits(a, i, b) || opposite_hits(b, j, a))
        }
        2 => {
            // Two different planes meet along the shared edge only. In one
            // plane the remaining vertices must lie on opposite sides.
            let i = shared.iter().position(|&s| !s).unwrap();
            let j = ib.iter().position(|v| !ia.contains(v)).unwrap();
            if side(a, b[j]) != 0.0 {
                return false;
            }
            let project = projection(a);
            let u = project(a[(i + 1) % 3]);
            let v = project(a[(i + 2) % 3]);
            same_side(orient2d(u, v, project(a[i])), orient2d(u, v, project(b[j])))
        }
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Vec3 as V;

    fn check(other: [V; 3], b: [u32; 3], expected: bool) {
        let mut vertices = vec![V::ZERO, V::X, V::Y];
        vertices.extend(other);
        // All vertex orders, argument orders, and three projection axes.
        for _ in 0..3 {
            let mesh = Mesh {
                vertices: vertices.clone(),
                triangles: vec![],
            };
            for a in permutations([0, 1, 2]) {
                for b in permutations(b) {
                    assert_eq!(forbidden(&mesh, a, b), expected, "{a:?} {b:?} {vertices:?}");
                    assert_eq!(forbidden(&mesh, b, a), expected);
                }
            }
            for p in &mut vertices {
                *p = V::new(p.y, p.z, p.x);
            }
        }
    }

    fn permutations([a, b, c]: [u32; 3]) -> [[u32; 3]; 6] {
        [
            [a, b, c],
            [a, c, b],
            [b, a, c],
            [b, c, a],
            [c, a, b],
            [c, b, a],
        ]
    }

    #[test]
    fn early_separation_matches_all_edge_tests_on_a_lattice() {
        let mut state = 0x5ca7_1d03u32;
        let mut scalar = || {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            ((state >> 16) % 11) as f64 - 5.
        };
        for i in 0..12000 {
            let mut point = || V::new(scalar(), scalar(), if i % 3 == 0 { 0. } else { scalar() });
            let degenerate = |[x, y, z]: Triangle| (y - x).cross(z - x) == V::ZERO;
            let (a, b) = loop {
                let a = [point(), point(), point()];
                let b = [if i % 2 == 0 { a[0] } else { point() }, point(), point()];
                if !degenerate(a) && !degenerate(b) {
                    break (a, b);
                }
            };
            if i % 2 == 0 {
                let full = opposite_hits(a, 0, b) || opposite_hits(b, 0, a);
                assert!(!(full && separate_fans(a, 0, b, 0)));
            } else {
                let full = any_edge_hits(a, b, a.map(|p| side(b, p)))
                    || any_edge_hits(b, a, b.map(|p| side(a, p)));
                assert_eq!(unconnected(a, b), full);
            }
        }
    }

    #[test]
    fn orientation_sign_matches_integer_determinants_near_a_plane() {
        // The huge parallel components nearly cancel. The exact sign is
        // determined by a one-unit step orthogonal to the common diagonal.
        for k in [10_i64, 1_000_000, 1_000_000_000, 1_000_000_000_000] {
            for step in [-1, 0, 1] {
                let v = |p: [i64; 3]| V::from_array(p.map(|x| x as f64));
                let (p, q, r) = (
                    [k, k + 1, k],
                    [k - 1, k, k],
                    [2 * k - 1, 2 * k + 1, 2 * k + step],
                );
                let [x, y, z] = p.map(i128::from);
                let [a, b, c] = q.map(i128::from);
                let [d, e, f] = r.map(i128::from);
                let det = x * (b * f - c * e) - y * (a * f - c * d) + z * (a * e - b * d);
                let actual = side([v(p), v(q), v(r)], V::ZERO);
                assert_eq!(actual.partial_cmp(&0.), Some(det.cmp(&0)));
            }
        }
    }

    #[test]
    fn coplanar_interior_edge_and_separated() {
        let x = V::X;
        let y = V::Y;
        check(
            [x * 0.1 + y * 0.1, x * 0.2 + y * 0.1, x * 0.1 + y * 0.2],
            [3, 4, 5],
            true,
        );
        check([x, y, x + y], [3, 4, 5], true);
        check([-x, -x * 2., -x - y], [3, 4, 5], false);
        check([x + y, x * 0.6 + y * 0.6, y * 2.], [3, 4, 5], false);
        check([x * 0.5, -y, x - y], [3, 4, 5], true);
        check(
            [x * 0.5 - y, x * 0.5 + y * 2., x * 0.6 - y],
            [3, 4, 5],
            true,
        );
    }

    #[test]
    fn transverse_crossing_and_tangency() {
        let p = V::new(0.25, 0.25, 0.);
        check([p + V::Z, p - V::Z, V::X * 2.], [3, 4, 5], true);
        check([p, p + V::Z, V::X + V::Z], [3, 4, 5], true);
        check([p + 1e-40 * V::Z, p + V::Z, V::X + V::Z], [3, 4, 5], false);
        check([V::X + V::Y, V::X * 2., V::Z], [3, 4, 5], false);
        check([V::X * 0.5, V::Y * 0.5, V::Z], [3, 4, 5], true);
    }

    #[test]
    fn permitted_shared_corner_and_extra_contacts() {
        check([-V::X, -V::Y, V::ZERO], [0, 3, 4], false);
        check([V::Z, -V::X, V::ZERO], [0, 3, 4], false);
        check([V::X * 2., V::Y * 2., V::ZERO], [0, 3, 4], true);
        check([V::X * 0.5, V::Z, V::ZERO], [0, 3, 4], true);
        check([V::X + V::Z, V::Y - V::Z, V::ZERO], [0, 3, 4], true);
    }

    #[test]
    fn permitted_shared_edge_and_fold() {
        check([-V::Y, V::ZERO, V::ZERO], [0, 1, 3], false);
        check([V::Y * 2., V::ZERO, V::ZERO], [0, 1, 3], true);
        check([V::Y + 1e-45 * V::Z, V::ZERO, V::ZERO], [0, 1, 3], false);
    }
}
