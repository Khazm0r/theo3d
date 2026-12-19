//! Topological checks assume in-range indices and three distinct corners per face.
use crate::{GeometryError, Mesh, Topology};

#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Edge {
    pub pair: [u32; 2],
    opposite: u32,
    pub corner: u32,
}

/// Negative sizes at roots. Union by size bounds the depth even for a long strip.
struct Components {
    parent: Vec<i32>,
    count: usize,
}

impl Components {
    fn root(&self, mut i: usize) -> usize {
        while self.parent[i] >= 0 {
            i = self.parent[i] as usize;
        }
        i
    }

    fn join(&mut self, a: u32, b: u32) {
        let mut i = self.root((a / 3) as usize);
        let mut j = self.root((b / 3) as usize);
        if i == j {
            return;
        }
        if self.parent[i] > self.parent[j] {
            std::mem::swap(&mut i, &mut j);
        }
        self.parent[i] += self.parent[j];
        self.parent[j] = i as i32;
        self.count -= 1;
    }
}

pub(crate) fn next_corner(c: u32) -> u32 {
    if c % 3 == 2 { c - 2 } else { c + 1 }
}

pub(crate) fn vertex(mesh: &Mesh, c: u32) -> u32 {
    mesh.triangles[(c / 3) as usize][(c % 3) as usize]
}

/// Single definition of a directed triangle side and its deterministic key.
/// Validation, orientation repair and the optional editor share this order.
pub(crate) fn sorted_edges(mesh: &Mesh, mut mark: impl FnMut(u32)) -> Vec<Edge> {
    let mut edges = Vec::with_capacity(mesh.triangles.len() * 3);
    for (face, &tri) in mesh.triangles.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (tri[k], tri[(k + 1) % 3]);
            mark(a);
            edges.push(Edge {
                pair: [a.min(b), a.max(b)],
                opposite: tri[(k + 2) % 3],
                corner: (3 * face + k) as u32,
            });
        }
    }
    edges.sort_unstable();
    edges
}

pub(crate) fn check(mesh: &Mesh) -> Result<Topology, GeometryError> {
    pair::<false>(mesh).map(|(topology, _)| topology)
}

/// Pair the *unoriented* sides before an explicit orientation repair.
/// The returned map alone certifies neither orientation nor vertex fans.
pub(crate) fn repair_pairs(mesh: &Mesh) -> Result<Vec<u32>, GeometryError> {
    pair::<true>(mesh).map(|(_, twins)| twins)
}

fn pair<const REPAIR: bool>(mesh: &Mesh) -> Result<(Topology, Vec<u32>), GeometryError> {
    let n = mesh.triangles.len();
    let mut used = vec![false; mesh.vertices.len()];
    let edges = sorted_edges(mesh, |v| used[v as usize] = true);
    let mut t = Topology {
        unused_vertices: used.iter().filter(|&&b| !b).count(),
        first_bad_vertex: used.iter().position(|&b| !b).map(|i| i as u32),
        ..Topology::default()
    };
    let mut components = Components {
        parent: vec![-1; n],
        count: n,
    };
    let mut around = vec![u32::MAX; n * 3];
    for group in edges.chunk_by(|a, b| a.pair == b.pair) {
        let edge = group[0];
        t.edges += 1;
        // The sort key contains the third vertex, so this also detects
        // repeated or reversed faces embedded in a non-manifold group.
        for pair in group.windows(2) {
            if pair[0].opposite == pair[1].opposite {
                let faces = [pair[0].corner as usize / 3, pair[1].corner as usize / 3];
                return Err(GeometryError::Duplicate { faces });
            }
            components.join(pair[0].corner, pair[1].corner);
        }

        match group {
            [_] => t.boundary_edges += 1,
            [a, b] if REPAIR => {
                around[a.corner as usize] = b.corner;
                around[b.corner as usize] = a.corner;
                continue;
            }
            [a, b] if vertex(mesh, a.corner) == vertex(mesh, b.corner) => t.winding_conflicts += 1,
            [a, b] => {
                // Cross the twin and advance once. This preserves the origin
                // vertex and permutes its corners around the incident fan.
                around[a.corner as usize] = next_corner(b.corner);
                around[b.corner as usize] = next_corner(a.corner);
                continue;
            }
            _ => t.non_manifold_edges += 1,
        }
        t.first_bad_edge.get_or_insert(edge.pair);
    }
    t.components = components.count;
    if !REPAIR && t.first_bad_edge.is_none() {
        check_fans(mesh, &mut around, &mut t);
    }
    if t.components != 1 || t.first_bad_edge.is_some() || t.first_bad_vertex.is_some() {
        Err(GeometryError::Topology(t))
    } else {
        Ok((t, around))
    }
}

/// Each cycle is a connected fan. Two cycles at one vertex are invalid even
/// when every edge is paired and the union of triangles is connected.
fn check_fans(mesh: &Mesh, around: &mut [u32], t: &mut Topology) {
    let mut fans = vec![0_u8; mesh.vertices.len()];
    let mut bad = 0;
    for start in 0..around.len() {
        if around[start] == u32::MAX {
            continue;
        }
        let v = vertex(mesh, start as u32);
        let count = &mut fans[v as usize];
        if *count == 1 {
            t.first_bad_vertex.get_or_insert(v);
            bad += 1;
        }
        *count = count.saturating_add(1);
        let mut c = start as u32;
        while c != u32::MAX {
            c = std::mem::replace(&mut around[c as usize], u32::MAX);
        }
    }
    t.non_manifold_vertices = Some(bad);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Primitive, Vec3};

    fn cube() -> Mesh {
        Primitive::Cuboid { size: Vec3::ONE }.mesh().unwrap()
    }

    fn report(m: &Mesh) -> Topology {
        let Err(GeometryError::Topology(t)) = check(m) else {
            panic!("expected topology error")
        };
        t
    }

    #[test]
    fn distinguishes_edge_defects() {
        let mut m = cube();
        let topology = check(&m).unwrap();
        assert_eq!(
            (
                topology.edges,
                topology.components,
                topology.non_manifold_vertices
            ),
            (18, 1, Some(0))
        );
        let f = m.triangles.pop().unwrap();
        let t = report(&m);
        assert_eq!(t.boundary_edges, 3);
        assert_eq!(t.non_manifold_vertices, None);
        m.triangles.push([f[1], f[0], f[2]]);
        assert_eq!(report(&m).winding_conflicts, 3);
        m.triangles.push([0, 1, 6]);
        assert!(report(&m).non_manifold_edges > 0);
        m.triangles.push([1, 0, 6]);
        assert_eq!(check(&m), Err(GeometryError::Duplicate { faces: [12, 13] }));
    }

    #[test]
    fn pinched_vertex_is_not_a_bridge_between_components() {
        let mut m = cube();
        let a = cube();
        m.vertices.extend_from_slice(&a.vertices[1..]);
        m.triangles.extend(
            a.triangles
                .iter()
                .map(|t| t.map(|i| if i == 0 { 0 } else { i + 7 })),
        );
        let t = report(&m);
        assert_eq!(t.components, 2);
        assert_eq!(t.first_bad_edge, None);
        assert_eq!(t.non_manifold_vertices, Some(1));
        assert_eq!(t.first_bad_vertex, Some(0));
    }

    #[test]
    fn a_single_connected_component_can_have_two_fans() {
        let mut m = Primitive::Icosphere {
            radius: 1.0,
            level: 0,
        }
        .mesh()
        .unwrap();
        // Pinch two opposite corners without creating a repeated edge.
        let other = m
            .vertices
            .iter()
            .position(|v| *v == -m.vertices[0])
            .unwrap();
        for tri in &mut m.triangles {
            for i in tri {
                if *i as usize == other {
                    *i = 0;
                } else if (*i as usize) > other {
                    *i -= 1;
                }
            }
        }
        m.vertices.remove(other);
        let t = report(&m);
        assert_eq!(t.components, 1);
        assert_eq!(t.first_bad_edge, None);
        assert_eq!(t.non_manifold_vertices, Some(1));
    }

    #[test]
    fn unused_vertex_is_not_counted_as_a_shell() {
        let mut m = cube();
        m.vertices.push(Vec3::ZERO);
        let t = report(&m);
        assert_eq!(
            (t.components, t.unused_vertices, t.first_bad_vertex),
            (1, 1, Some(8))
        );
    }
}
