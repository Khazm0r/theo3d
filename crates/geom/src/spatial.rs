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
