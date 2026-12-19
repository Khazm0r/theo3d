//! Triangulate each input face in its own exact 2-D projection. All vertices
//! exist before constraint insertion. Edges between consecutive vertices of
//! the common intersection graph must be present in both triangulations.
use super::{
    Budget, Result, construction,
    exact::{Pool, Tri, sign},
};
use crate::{Bounds, GeometryError};
use std::cmp::Ordering;
use std::collections::{BTreeSet, VecDeque};

const MAX_PATCH: usize = 512;
type Edge = [u32; 2];

#[derive(Default)]
pub(super) struct Cuts {
    points: BTreeSet<u32>,
    segments: BTreeSet<Edge>,
}

fn edge(a: u32, b: u32) -> Edge {
    [a.min(b), a.max(b)]
}

impl Cuts {
    pub fn record(&mut self, polygon: &[u32]) -> Result<()> {
        self.points.extend(polygon);
        if self.points.len() > MAX_PATCH {
            return Err(GeometryError::Limit {
                resource: "boolean cut points on one face",
                limit: MAX_PATCH,
            });
        }
        for (&a, &b) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
            if a != b {
                self.segments.insert(edge(a, b));
            }
        }
        Ok(())
    }

    pub fn split(
        &self,
        pool: &Pool,
        axis: usize,
        face: Tri,
        work: &mut Budget,
    ) -> Result<Vec<Tri>> {
        let mut mesh = Patch {
            pool,
            axis,
            triangles: vec![face],
        };
        if self.points.is_empty() {
            return Ok(mesh.triangles);
        }
        let mut points = self.points.clone();
        points.extend(face);
        let direction = mesh.side(face[0], face[1], face[2]);
        for &p in &points {
            if face.contains(&p) {
                continue;
            }
            work.charge(mesh.triangles.len())?;
            mesh.insert(p, direction)?;
        }
        let mut required = BTreeSet::new();
        for &[a, b] in &self.segments {
            work.charge(points.len())?;
            let k = (0..3)
                .find(|&k| pool.get(a).cmp_axis(pool.get(b), k) != Ordering::Equal)
                .unwrap();
            let cmp = |&x: &u32, &y: &u32| pool.get(x).cmp_axis(pool.get(y), k);
            let line = pool.line(a, b, axis);
            let span = mesh.bounds(a).union(mesh.bounds(b));
            let mut along: Vec<_> = points
                .iter()
                .copied()
                .filter(|&p| span.overlaps(mesh.bounds(p)))
                .filter(|&p| sign(&line.eval(pool.get(p))) == 0 && cmp(&p, &a) != cmp(&p, &b))
                .collect();
            along.sort_unstable_by(cmp);
            for pair in along.windows(2) {
                required.insert(edge(pair[0], pair[1]));
            }
        }
        for &e in &required {
            mesh.constrain(e, work)?;
        }
        let actual: BTreeSet<_> = mesh.triangles.iter().flat_map(|&t| edges(t)).collect();
        if !required.is_subset(&actual) {
            return Err(construction("crossed intersection constraints"));
        }
        Ok(mesh.triangles)
    }
}

fn edges([a, b, c]: Tri) -> [Edge; 3] {
    [edge(a, b), edge(b, c), edge(c, a)]
}

struct Patch<'a> {
    pool: &'a Pool,
    axis: usize,
    triangles: Vec<Tri>,
}

impl Patch<'_> {
    // Rounding is monotone. Strictly separated rounded intervals imply
    // strictly separated exact intervals. Equal endpoints stay candidates.
    // Only the integer predicates below can accept a cut or a crossing.
    fn bounds(&self, id: u32) -> Bounds {
        Bounds::point(self.pool.positions()[id as usize])
    }

    fn side(&self, a: u32, b: u32, p: u32) -> i8 {
        sign(&self.pool.line(a, b, self.axis).eval(self.pool.get(p)))
    }

    fn insert(&mut self, p: u32, dir: i8) -> Result<()> {
        let mut next = Vec::with_capacity(self.triangles.len() + 2);
        let point = self.bounds(p);
        'faces: for &t in &self.triangles {
            let [a, b, c] = t.map(|id| self.bounds(id));
            if !a.union(b).union(c).overlaps(point) {
                next.push(t);
                continue;
            }
            let mut signs = [0; 3];
            for i in 0..3 {
                signs[i] = self.side(t[i], t[(i + 1) % 3], p) * dir;
                if signs[i] < 0 {
                    next.push(t);
                    continue 'faces;
                }
            }
            // If p is on an edge, split *both* incident triangles into two.
            for i in 0..3 {
                if signs[i] > 0 {
                    next.push([t[i], t[(i + 1) % 3], p]);
                }
            }
        }
        if next.len() == self.triangles.len() {
            return Err(construction("cut point outside source triangle"));
        }
        self.triangles = next;
        Ok(())
    }

    fn crosses(&self, [a, b]: Edge, [u, v]: Edge) -> bool {
        a != u
            && a != v
            && b != u
            && b != v
            && self
                .bounds(a)
                .union(self.bounds(b))
                .overlaps(self.bounds(u).union(self.bounds(v)))
            && self.side(a, b, u) * self.side(a, b, v) < 0
            && self.side(u, v, a) * self.side(u, v, b) < 0
    }

    /// Remove proper crossings by replacing convex quadrilateral diagonals.
    /// Non-convex pairs are retried after neighboring replacements. A bounded
    /// queue and an explicit postcondition prevent unchecked partial results.
    fn constrain(&mut self, target: Edge, work: &mut Budget) -> Result<()> {
        work.charge(self.triangles.len())?;
        if self.triangles.iter().any(|&t| edges(t).contains(&target)) {
            return Ok(());
        }
        let mut queue = VecDeque::new();
        for &t in &self.triangles {
            for i in 0..3 {
                let (u, v) = (t[i], t[(i + 1) % 3]);
                if u < v && self.crosses(target, [u, v]) {
                    queue.push_back([u, v]);
                }
            }
        }
        let mut stalled = 0;
        while let Some([a, b]) = queue.pop_front() {
            work.charge(self.triangles.len())?;
            let mut pair = [None; 2];
            for (index, t) in self.triangles.iter().enumerate() {
                if let Some(i) = t.iter().position(|&x| x == a) {
                    if t[(i + 1) % 3] == b {
                        pair[0] = Some((index, t[(i + 2) % 3]));
                    }
                    if t[(i + 2) % 3] == b {
                        pair[1] = Some((index, t[(i + 1) % 3]));
                    }
                }
            }
            let [Some((i, c)), Some((j, d))] = pair else {
                return Err(construction("missing diagonal in cut patch"));
            };
            if self.side(c, d, a) * self.side(c, d, b) >= 0 {
                queue.push_back([a, b]);
                stalled += 1;
                if stalled >= queue.len() {
                    return Err(construction("non-convex cut patch stalled"));
                }
                continue;
            }
            stalled = 0;
            self.triangles[i] = [c, d, b];
            self.triangles[j] = [d, c, a];
            if self.crosses(target, [c, d]) {
                queue.push_back([c, d]);
            }
        }
        Ok(())
    }
}
