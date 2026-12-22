//! Which separately modelled parts hold together, and which narrowly miss.
//! Distances are measurements for a hint. They never change geometry, and a
//! bounded amount of work leaves an unusually dense model without an answer.
use crate::{
    Bounds, Mesh, Vec3, contact,
    spatial::{FaceIndex, Nearest},
};
use std::cell::OnceCell;

/// Parts connected by contact, overlap or containment.
#[derive(Clone, Debug, PartialEq)]
pub struct Cluster {
    /// Input indices in ascending order.
    pub parts: Vec<usize>,
    pub bounds: Bounds,
    /// Closest part outside this cluster, if it lies within the search reach.
    pub gap: Option<Gap>,
}

/// An open distance between a part of one cluster and a part of another.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gap {
    pub part: usize,
    pub other: usize,
    /// From the closest point of `part` to the closest point of `other`.
    pub offset: Vec3,
}
impl Gap {
    pub fn distance(&self) -> f64 {
        self.offset.length()
    }
}

/// A closed, outward oriented surface with its exact bounds.
#[derive(Clone, Copy, Debug)]
pub struct Shape<'a> {
    pub mesh: &'a Mesh,
    pub bounds: Bounds,
    /// Shapes with the same unit belong together from the start, for example
    /// the pieces of one procedural lantern.
    pub unit: usize,
}

/// Triangle pairs per call. This is around a quarter of a second of work.
const WORK: usize = 2_000_000;

pub(crate) struct Item<'a> {
    pub mesh: &'a Mesh,
    pub bounds: Bounds,
    index: OnceCell<FaceIndex>,
}

impl<'a> Item<'a> {
    pub fn new(s: &Shape<'a>) -> Self {
        Self {
            mesh: s.mesh,
            bounds: s.bounds,
            index: OnceCell::new(),
        }
    }
    pub fn index(&self) -> &FaceIndex {
        self.index.get_or_init(|| FaceIndex::new(self.mesh))
    }
    /// Smallest offset below `limit`. Stop as soon as it reaches `enough`.
    fn offset(&self, other: &Self, limit: f64, enough: f64, work: &mut usize) -> Option<Vec3> {
        let mut search = Nearest {
            meshes: [self.mesh, other.mesh],
            best: limit,
            offset: None,
            enough,
            work,
        };
        self.index().nearest(other.index(), &mut search);
        search.offset
    }
    /// Solid angle test. The sum is near zero outside and one full turn
    /// inside. It is only ambiguous right on the surface.
    pub fn contains(&self, p: Vec3) -> bool {
        let mesh = self.mesh;
        let sum: f64 = mesh
            .triangles
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(|i| mesh.vertices[i as usize] - p);
                let (x, y, z) = (a.length(), b.length(), c.length());
                let d = x * y * z + a.dot(b) * z + b.dot(c) * x + c.dot(a) * y;
                libm::atan2(a.dot(b.cross(c)), d)
            })
            .sum();
        sum.abs() > std::f64::consts::PI
    }
    fn holds(&self, other: &Self) -> bool {
        self.bounds.min.cmple(other.bounds.min).all()
            && self.bounds.max.cmpge(other.bounds.max).all()
            && self.contains(other.mesh.vertices[0])
    }
}

/// The next larger number. Searches look for distances below a limit.
fn above(x: f64) -> f64 {
    f64::from_bits(x.max(0.).to_bits() + 1)
}

fn root(sets: &mut [usize], mut i: usize) -> usize {
    while sets[i] != i {
        sets[i] = sets[sets[i]];
        i = sets[i];
    }
    i
}
fn join(sets: &mut [usize], a: usize, b: usize) {
    let (a, b) = (root(sets, a), root(sets, b));
    sets[a.max(b)] = a.min(b);
}

/// Sweep along the longest axis for boxes closer than `reach`.
fn pairs(items: &[Item<'_>], reach: f64, mut visit: impl FnMut(usize, usize, f64)) {
    let all = items
        .iter()
        .map(|i| i.bounds)
        .reduce(Bounds::union)
        .expect("nonempty");
    let axis = (all.max - all.min).max_position();
    let mut order: Vec<_> = (0..items.len()).collect();
    order.sort_by(|&a, &b| {
        let key = |i: usize| items[i].bounds.min[axis];
        key(a).total_cmp(&key(b)).then(a.cmp(&b))
    });
    for (k, &a) in order.iter().enumerate() {
        let end = items[a].bounds.max[axis] + reach;
        for &b in &order[k + 1..] {
            if items[b].bounds.min[axis] > end {
                break;
            }
            let d = items[a].bounds.distance(items[b].bounds);
            if d <= reach {
                visit(a.min(b), a.max(b), d);
            }
        }
    }
}

/// Group shapes that are at most `touch` apart and measure the smallest gap
/// of each group up to `reach` of its bounds. The result is ordered by first
/// shape. It is None if the bounded search did not finish.
pub fn clusters(
    shapes: &[Shape<'_>],
    touch: f64,
    reach: impl Fn(Bounds) -> f64,
) -> Option<Vec<Cluster>> {
    if shapes.is_empty() {
        return Some(vec![]);
    }
    let items: Vec<_> = shapes.iter().map(Item::new).collect();
    let mut sets: Vec<_> = (0..items.len()).collect();
    let mut units = std::collections::BTreeMap::new();
    for (i, s) in shapes.iter().enumerate() {
        let first = *units.entry(s.unit).or_insert(i);
        join(&mut sets, first, i);
    }
    let mut work = WORK;
    let mut near = vec![];
    pairs(&items, touch, |a, b, _| {
        let cost = items[a].mesh.triangles.len() + items[b].mesh.triangles.len();
        near.push((cost, a, b));
    });
    // Cheap pairs first. They usually connect most of a model already.
    near.sort_unstable();
    for (_, a, b) in near {
        if root(&mut sets, a) == root(&mut sets, b) {
            continue;
        }
        let (p, q) = (&items[a], &items[b]);
        let limit = above(touch);
        if p.offset(q, limit, touch, &mut work).is_some() || p.holds(q) || q.holds(p) {
            join(&mut sets, a, b);
        }
        if work == 0 {
            return None;
        }
    }
    let owner: Vec<_> = (0..items.len()).map(|i| root(&mut sets, i)).collect();
    let mut groups = std::collections::BTreeMap::<usize, Cluster>::new();
    for (i, &g) in owner.iter().enumerate() {
        let c = groups.entry(g).or_insert_with(|| Cluster {
            parts: vec![],
            bounds: items[i].bounds,
            gap: None,
        });
        c.parts.push(i);
        c.bounds = c.bounds.union(items[i].bounds);
    }
    if groups.len() < 2 {
        return Some(groups.into_values().collect());
    }
    let limits: std::collections::BTreeMap<_, _> =
        groups.iter().map(|(&g, c)| (g, reach(c.bounds))).collect();
    let widest = limits.values().copied().fold(0., f64::max);
    let mut open = vec![];
    pairs(&items, widest, |a, b, d| {
        if owner[a] != owner[b] && d <= limits[&owner[a]].max(limits[&owner[b]]) {
            open.push((d, a, b));
        }
    });
    open.sort_unstable_by(|x, y| x.0.total_cmp(&y.0).then((x.1, x.2).cmp(&(y.1, y.2))));
    for (d, a, b) in open {
        let sides = [(owner[a], a, b), (owner[b], b, a)];
        let limit = sides
            .iter()
            .map(|(g, ..)| groups[g].gap.map_or(above(limits[g]), |g| g.distance()))
            .fold(0., f64::max);
        if d >= limit {
            continue;
        }
        let found = items[a].offset(&items[b], limit, 0., &mut work);
        if work == 0 {
            return None;
        }
        let Some(offset) = found else { continue };
        for ((g, part, other), offset) in sides.into_iter().zip([offset, -offset]) {
            let gap = Gap {
                part,
                other,
                offset,
            };
            let c = groups.get_mut(&g).expect("known cluster");
            if gap.distance() <= limits[&g] && c.gap.is_none_or(|g| gap.distance() < g.distance()) {
                c.gap = Some(gap);
            }
        }
    }
    Some(groups.into_values().collect())
}

fn on_segment(p: Vec3, a: Vec3, b: Vec3) -> Vec3 {
    let d = b - a;
    a + d * ((p - a).dot(d) / d.length_squared()).clamp(0., 1.)
}

/// Closest point of a non-degenerate triangle.
pub(crate) fn on_triangle(p: Vec3, [a, b, c]: [Vec3; 3]) -> Vec3 {
    let n = (b - a).cross(c - a);
    let inside = [(a, b), (b, c), (c, a)]
        .iter()
        .all(|&(u, v)| (v - u).cross(p - u).dot(n) >= 0.);
    if inside {
        return p - n * ((p - a).dot(n) / n.length_squared());
    }
    p + shortest([(a, b), (b, c), (c, a)].map(|(u, v)| on_segment(p, u, v) - p))
}

/// Shortest offset from the first segment to the second one.
fn segments(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> Vec3 {
    let (u, v, w) = (b - a, d - c, a - c);
    let (uu, uv, vv) = (u.length_squared(), u.dot(v), v.length_squared());
    let (uw, vw) = (u.dot(w), v.dot(w));
    let det = uu * vv - uv * uv;
    if det > 1e-12 * uu * vv {
        let s = (uv * vw - vv * uw) / det;
        let t = (uu * vw - uv * uw) / det;
        if (0. ..=1.).contains(&s) && (0. ..=1.).contains(&t) {
            return v * t - u * s - w;
        }
    }
    // One endpoint is involved in every parallel or clamped case.
    shortest([
        on_segment(a, c, d) - a,
        on_segment(b, c, d) - b,
        c - on_segment(c, a, b),
        d - on_segment(d, a, b),
    ])
}

fn shortest<const N: usize>(all: [Vec3; N]) -> Vec3 {
    all.into_iter()
        .min_by(|x, y| x.length_squared().total_cmp(&y.length_squared()))
        .expect("nonempty")
}

/// Offset from the closest point of A to the closest point of B.
/// None if their planes already keep them at least `limit` apart.
pub(crate) fn offset(a: [Vec3; 3], b: [Vec3; 3], limit: f64) -> Option<Vec3> {
    if apart(a, b, limit) || apart(b, a, limit) {
        return None;
    }
    if contact::unconnected(a, b) {
        return Some(Vec3::ZERO);
    }
    let mut best = Vec3::splat(f64::INFINITY);
    for i in 0..3 {
        best = shortest([
            best,
            on_triangle(a[i], b) - a[i],
            b[i] - on_triangle(b[i], a),
        ]);
        for j in 0..3 {
            best = shortest([best, segments(a[i], a[(i + 1) % 3], b[j], b[(j + 1) % 3])]);
        }
    }
    Some(best)
}

fn apart([a, b, c]: [Vec3; 3], other: [Vec3; 3], limit: f64) -> bool {
    let n = (b - a).cross(c - a);
    let [x, y, z] = other.map(|p| (p - a).dot(n));
    let near = if x > 0. {
        x.min(y).min(z)
    } else {
        -x.max(y).max(z)
    };
    near > 0. && near * near >= limit * limit * n.length_squared()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Primitive, Solid, Transform};

    fn solid(shape: Primitive, ops: &[Transform]) -> Solid {
        shape
            .mesh()
            .unwrap()
            .transformed(ops)
            .unwrap()
            .validate()
            .unwrap()
    }
    fn cube(size: f64, at: Vec3) -> Solid {
        let shape = Primitive::Cuboid {
            size: Vec3::splat(size),
        };
        solid(shape, &[Transform::Translate(at)])
    }
    fn shapes(list: &[Solid]) -> Vec<Shape<'_>> {
        list.iter()
            .enumerate()
            .map(|(unit, s)| Shape {
                mesh: s.mesh(),
                bounds: s.metrics().bounds,
                unit,
            })
            .collect()
    }

    #[test]
    fn contact_overlap_and_containment_join_parts_but_a_slit_does_not() {
        let list = [
            cube(2., Vec3::ZERO),
            cube(2., Vec3::X * 2.),
            cube(0.5, Vec3::ZERO),
            cube(2., Vec3::new(1., 1.5, 0.)),
            cube(2., Vec3::new(0., 0., 2.25)),
        ];
        let found = clusters(&shapes(&list), 0.01, |_| 1.).unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].parts, [0, 1, 2, 3]);
        let gap = found[1].gap.unwrap();
        assert_eq!((gap.part, gap.other), (4, 0));
        assert!((gap.offset - Vec3::Z * -0.25).length() < 1e-12);
        let back = found[0].gap.unwrap();
        assert_eq!((back.part, back.other, back.offset), (0, 4, -gap.offset));
        // Out of reach, and small enough to count as contact.
        assert_eq!(
            clusters(&shapes(&list), 0.01, |_| 0.2).unwrap()[1].gap,
            None
        );
        assert_eq!(clusters(&shapes(&list), 0.3, |_| 1.).unwrap().len(), 1);
        // Pieces of one command are one group from the start.
        let mut joined = shapes(&list);
        joined[4].unit = 0;
        assert_eq!(clusters(&joined, 0.01, |_| 1.).unwrap().len(), 1);
        assert_eq!(clusters(&[], 0.01, |_| 1.).unwrap(), []);
    }

    #[test]
    fn tree_search_finds_the_same_gap_as_all_triangle_pairs() {
        let mut state = 0x31d0_7a55u32;
        let mut random = || {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            f64::from(state >> 16) / 65536.
        };
        for _ in 0..60 {
            let mut part = |x: f64| {
                let ball = Primitive::Sphere {
                    radius: 0.3 + random(),
                    segments: 11,
                    rings: 6,
                };
                let at = Vec3::new(x, random() * 2., random() * 2.);
                let turn = Vec3::new(random(), random(), random()) * 180.;
                solid(ball, &[Transform::Rotate(turn), Transform::Translate(at)])
            };
            let list = [part(0.), part(1.8)];
            let mut best = f64::INFINITY;
            let face = |s: &Solid, t: [u32; 3]| t.map(|i| s.mesh().vertices[i as usize]);
            for t in &list[0].mesh().triangles {
                for u in &list[1].mesh().triangles {
                    let v = offset(face(&list[0], *t), face(&list[1], *u), f64::INFINITY);
                    best = best.min(v.unwrap().length());
                }
            }
            let found = clusters(&shapes(&list), 0., |_| 10.).unwrap();
            if best == 0. {
                assert_eq!(found.len(), 1);
            } else {
                assert!((found[0].gap.unwrap().distance() - best).abs() < 1e-12);
            }
        }
    }

    #[test]
    fn segment_distance_handles_crossing_parallel_and_clamped_lines() {
        let v = Vec3::new;
        for (line, expected) in [
            (
                [v(-1., 0., 0.), v(1., 0., 0.), v(0., -1., 2.), v(0., 1., 2.)],
                v(0., 0., 2.),
            ),
            (
                [v(0., 0., 0.), v(4., 0., 0.), v(1., 3., 0.), v(2., 3., 0.)],
                v(0., 3., 0.),
            ),
            (
                [v(0., 0., 0.), v(1., 0., 0.), v(3., 0., 0.), v(3., 1., 0.)],
                v(2., 0., 0.),
            ),
        ] {
            let [a, b, c, d] = line;
            let near = segments(a, b, c, d);
            assert!((near - expected).length() < 1e-12, "{near} {expected}");
            assert!((segments(c, d, a, b).length() - expected.length()).abs() < 1e-12);
        }
    }
}
