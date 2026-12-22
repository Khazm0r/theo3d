//! Broad phase over face AABBs. Every unordered candidate pair is visited once.
use crate::{GeometryError, Mesh, Vec3, contact};

/// Axis-aligned bounds in model coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub min: Vec3,
    pub max: Vec3,
}

impl Bounds {
    pub(crate) fn point(p: Vec3) -> Self {
        Self { min: p, max: p }
    }

    pub fn union(self, other: Self) -> Self {
        Self {
            min: self.min.min(other.min),
            max: self.max.max(other.max),
        }
    }

    pub(crate) fn overlaps(self, other: Self) -> bool {
        self.min.cmple(other.max).all() && other.min.cmple(self.max).all()
    }

    /// Zero for boxes that touch or overlap.
    pub(crate) fn distance(self, other: Self) -> f64 {
        (self.min - other.max)
            .max(other.min - self.max)
            .max(Vec3::ZERO)
            .length()
    }
}

struct FaceBox {
    bounds: Bounds,
    face: u32,
}

#[derive(Copy, Clone)]
struct Node {
    bounds: Bounds,
    start: usize,
    end: usize,
    children: Option<[usize; 2]>,
}

fn build(nodes: &mut Vec<Node>, items: &mut [FaceBox], start: usize) -> usize {
    let bounds = items
        .iter()
        .skip(1)
        .fold(items[0].bounds, |b, i| b.union(i.bounds));
    let end = start + items.len();
    let children = if items.len() <= 8 {
        None
    } else {
        let axis = (bounds.max - bounds.min).max_position();
        let mid = items.len() / 2;
        let key = |i: &FaceBox| i.bounds.min[axis] + i.bounds.max[axis];
        items.select_nth_unstable_by(mid, |a, b| {
            key(a).total_cmp(&key(b)).then(a.face.cmp(&b.face))
        });
        let (left, right) = items.split_at_mut(mid);
        Some([build(nodes, left, start), build(nodes, right, start + mid)])
    };
    nodes.push(Node {
        bounds,
        start,
        end,
        children,
    });
    nodes.len() - 1
}

/// Limits the quadratic case (e.g. adversarial star-shaped inputs).
pub const MAX_CANDIDATES: usize = 32_000_000;

struct Search<'a> {
    mesh: &'a Mesh,
    items: Vec<FaceBox>,
    nodes: Vec<Node>,
    candidates: usize,
    limit: usize,
}

impl Search<'_> {
    fn visit(&mut self, i: usize, j: usize) -> Result<(), GeometryError> {
        let (a, b) = (self.nodes[i], self.nodes[j]);
        if !a.bounds.overlaps(b.bounds) {
            return Ok(());
        }
        match (a.children, b.children) {
            (Some([l, r]), _) if i == j => {
                self.visit(l, l)?;
                self.visit(l, r)?;
                self.visit(r, r)
            }
            (Some([l, r]), _) if b.children.is_none() || a.end - a.start >= b.end - b.start => {
                self.visit(l, j)?;
                self.visit(r, j)
            }
            (_, Some([l, r])) => {
                self.visit(i, l)?;
                self.visit(i, r)
            }
            _ => {
                for p in a.start..a.end {
                    let start = if i == j { p + 1 } else { b.start };
                    for q in start..b.end {
                        let (u, v) = (&self.items[p], &self.items[q]);
                        if !u.bounds.overlaps(v.bounds) {
                            continue;
                        }
                        self.candidates += 1;
                        if self.candidates > self.limit {
                            return Err(GeometryError::Limit {
                                resource: "intersection candidates",
                                limit: self.limit,
                            });
                        }
                        let (f, g) = (u.face as usize, v.face as usize);
                        let triangles = &self.mesh.triangles;
                        if contact::forbidden(self.mesh, triangles[f], triangles[g]) {
                            return Err(GeometryError::Intersection {
                                faces: [f.min(g), f.max(g)],
                            });
                        }
                    }
                }
                Ok(())
            }
        }
    }
}

/// The same hierarchy supports independent queries between two meshes.
pub(crate) struct FaceIndex {
    items: Vec<FaceBox>,
    nodes: Vec<Node>,
    root: usize,
}

pub(crate) fn face_bounds(mesh: &Mesh, face: [u32; 3]) -> Bounds {
    let [a, b, c] = face.map(|j| Bounds::point(mesh.vertices[j as usize]));
    a.union(b).union(c)
}

impl FaceIndex {
    pub fn new(mesh: &Mesh) -> Self {
        let mut items: Vec<_> = mesh
            .triangles
            .iter()
            .enumerate()
            .map(|(i, face)| FaceBox {
                bounds: face_bounds(mesh, *face),
                face: i as u32,
            })
            .collect();
        let mut nodes = Vec::with_capacity(items.len() / 3 + 1);
        let root = build(&mut nodes, &mut items, 0);
        Self { items, nodes, root }
    }

    pub fn query(&self, bounds: Bounds, output: &mut Vec<usize>) {
        output.clear();
        self.collect(self.root, bounds, output);
    }
    fn collect(&self, node: usize, bounds: Bounds, output: &mut Vec<usize>) {
        let n = self.nodes[node];
        if !n.bounds.overlaps(bounds) {
            return;
        }
        if let Some([a, b]) = n.children {
            self.collect(a, bounds, output);
            self.collect(b, bounds, output);
        } else {
            for item in &self.items[n.start..n.end] {
                if item.bounds.overlaps(bounds) {
                    output.push(item.face as usize);
                }
            }
        }
    }

    /// Offset from a point to the closest face, if it is within `limit`.
    pub fn toward(&self, mesh: &Mesh, p: Vec3, limit: f64) -> Option<Vec3> {
        let mut best = (limit, None);
        let mut stack = vec![(0., self.root)];
        while let Some((d, i)) = stack.pop() {
            let node = self.nodes[i];
            if d > best.0 {
                continue;
            }
            if let Some(children) = node.children {
                let mut next = children.map(|k| {
                    let d = Bounds::point(p).distance(self.nodes[k].bounds);
                    (d, k)
                });
                if next[0].0 < next[1].0 {
                    next.swap(0, 1);
                }
                stack.extend(next);
                continue;
            }
            for item in &self.items[node.start..node.end] {
                let face = mesh.triangles[item.face as usize];
                let offset =
                    crate::joint::on_triangle(p, face.map(|v| mesh.vertices[v as usize])) - p;
                let d = offset.length();
                if d <= best.0 {
                    best = (d, Some(offset));
                }
            }
        }
        best.1
    }

    /// Descend into the closer half first and drop everything beyond `best`.
    pub fn nearest(&self, other: &Self, search: &mut Nearest<'_>) {
        let d = self.nodes[self.root]
            .bounds
            .distance(other.nodes[other.root].bounds);
        if d < search.best {
            self.closer(self.root, other, other.root, search);
        }
    }
    fn closer(&self, i: usize, other: &Self, j: usize, search: &mut Nearest<'_>) {
        let (a, b) = (self.nodes[i], other.nodes[j]);
        let split_a = b.children.is_none() || a.end - a.start >= b.end - b.start;
        let next = match (a.children, b.children) {
            (Some([l, r]), _) if split_a => [(l, j), (r, j)],
            (_, Some([l, r])) => [(i, l), (i, r)],
            (Some([l, r]), None) => [(l, j), (r, j)],
            (None, None) => {
                for p in &self.items[a.start..a.end] {
                    for q in &other.items[b.start..b.end] {
                        if search.done() {
                            return;
                        }
                        if p.bounds.distance(q.bounds) < search.best {
                            search.test(p.face, q.face);
                        }
                    }
                }
                return;
            }
        };
        let mut next = next.map(|(p, q)| {
            let d = self.nodes[p].bounds.distance(other.nodes[q].bounds);
            (d, p, q)
        });
        if next[1].0 < next[0].0 {
            next.swap(0, 1);
        }
        for (d, p, q) in next {
            if d < search.best && !search.done() {
                self.closer(p, other, q, search);
            }
        }
    }
}

/// Shared state of one distance query between two meshes.
pub(crate) struct Nearest<'a> {
    pub meshes: [&'a Mesh; 2],
    pub best: f64,
    pub offset: Option<Vec3>,
    pub enough: f64,
    /// Remaining triangle pairs. Zero means that the answer is incomplete.
    pub work: &'a mut usize,
}
impl Nearest<'_> {
    fn done(&self) -> bool {
        *self.work == 0 || self.best <= self.enough
    }
    fn test(&mut self, f: u32, g: u32) {
        *self.work -= 1;
        let [a, b] = [(0, f), (1, g)].map(|(k, face)| {
            let mesh = self.meshes[k];
            mesh.triangles[face as usize].map(|v| mesh.vertices[v as usize])
        });
        let Some(offset) = crate::joint::offset(a, b, self.best) else {
            return;
        };
        let distance = offset.length();
        if distance < self.best {
            self.best = distance;
            self.offset = Some(offset);
        }
    }
}

pub(crate) fn check(mesh: &Mesh, limit: usize) -> Result<usize, GeometryError> {
    let FaceIndex { items, nodes, root } = FaceIndex::new(mesh);
    let mut search = Search {
        mesh,
        items,
        nodes,
        candidates: 0,
        limit,
    };
    search.visit(root, root)?;
    Ok(search.candidates)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Primitive;

    #[test]
    fn candidate_count_matches_all_pairs() {
        let mesh = Primitive::Sphere {
            radius: 1.,
            segments: 13,
            rings: 7,
        }
        .mesh()
        .unwrap();
        let mut n = 0;
        for (i, t) in mesh.triangles.iter().enumerate() {
            let bbox = |t: &[u32; 3]| {
                let [a, b, c] = t.map(|k| Bounds::point(mesh.vertices[k as usize]));
                a.union(b).union(c)
            };
            for u in &mesh.triangles[..i] {
                n += usize::from(bbox(t).overlaps(bbox(u)));
            }
        }
        assert_eq!(check(&mesh, n), Ok(n));
        assert!(matches!(
            check(&mesh, n - 1),
            Err(GeometryError::Limit { .. })
        ));
    }

    #[test]
    fn hierarchy_reports_indices_in_input_order() {
        let mut m = Mesh::default();
        for i in 0..40 {
            let p = Vec3::X * (i as f64 * 2.0);
            m.vertices.extend([p, p + Vec3::X, p + Vec3::Y]);
            m.triangles.push([i * 3, i * 3 + 1, i * 3 + 2]);
        }
        assert_eq!(check(&m, 0), Ok(0));
        m.vertices[3 * 35] = m.vertices[3 * 4] + Vec3::splat(0.1);
        m.vertices[3 * 35 + 1] = m.vertices[3 * 35] - Vec3::Z;
        assert_eq!(
            check(&m, 10),
            Err(GeometryError::Intersection { faces: [4, 35] })
        );
    }
}
