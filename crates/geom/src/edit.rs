//! Optional half-edge representation of a closed triangle mesh.
//!
//! Links are indexed by face corner (3 * face + side). Corner numbers
//! are private. Public borrows expire before a change can rearrange them.
//! Vertex and face slots are append-only and edge IDs are never recycled.
use crate::topology::{next_corner as next, sorted_edges, vertex};
use crate::validate::{face_normal, valid_position};
use crate::{GeometryError, Mesh, Size, Solid, Vec3, contact};

const RETIRED: u32 = u32::MAX;

/// Local to one edit session. A split retires its ID, never reassigning it.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EdgeId(pub u32);

/// History stays available even after the corresponding edge is retired.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum EdgeOrigin {
    /// Sorted pair of vertex indices in the original Solid.
    Input([u32; 2]),
    /// One half of an earlier edge.
    Segment(EdgeId),
    /// A spoke from a split point to the opposite corner in an original face.
    Face(u32),
}

/// Exact sign for the stored f64 vertices. No angle threshold or snapping.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum EdgeKind {
    Coplanar,
    Convex,
    Concave,
}

/// New IDs in a split. The first segment joins the lower numbered endpoint.
/// The first new face and spoke belong to its outgoing half-edge.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct Split {
    pub vertex: u32,
    pub segments: [EdgeId; 2],
    pub spokes: [EdgeId; 2],
    pub faces: [u32; 2],
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
struct Link {
    twin: u32,
    edge: EdgeId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Record {
    // Half-edge from the smaller endpoint to the larger one.
    corner: u32,
    source: EdgeOrigin,
}

/// A topology editor, built only on demand. Only [Self::commit] seals the
/// result. Until then global contacts and volume have not been rechecked.
#[derive(Debug, Clone, PartialEq)]
pub struct EditMesh {
    mesh: Mesh,
    links: Vec<Link>,
    edges: Vec<Record>,
    outgoing: Vec<u32>,
    face_origins: Vec<u32>,
}

/// One directed side, borrowed from the current revision of the editor.
#[derive(Copy, Clone)]
pub struct HalfEdge<'a> {
    edit: &'a EditMesh,
    corner: u32,
}

fn prev(c: u32) -> u32 {
    next(next(c))
}

impl HalfEdge<'_> {
    pub fn origin(self) -> u32 {
        vertex(&self.edit.mesh, self.corner)
    }

    pub fn destination(self) -> u32 {
        self.next().origin()
    }

    pub fn face(self) -> u32 {
        self.corner / 3
    }

    pub fn id(self) -> EdgeId {
        self.edit.links[self.corner as usize].edge
    }

    pub fn next(self) -> Self {
        Self {
            corner: next(self.corner),
            ..self
        }
    }

    pub fn prev(self) -> Self {
        Self {
            corner: prev(self.corner),
            ..self
        }
    }

    pub fn twin(self) -> Self {
        Self {
            corner: self.edit.links[self.corner as usize].twin,
            ..self
        }
    }

    /// The next outgoing side around this vertex.
    pub fn around(self) -> Self {
        self.twin().next()
    }

    /// The sign at the fourth vertex distinguishes a true crease from
    /// a planar tessellation diagonal, even near a plane.
    pub fn kind(self) -> EdgeKind {
        let v = |i: u32| self.edit.mesh.vertices[i as usize];
        let tri = [self.origin(), self.destination(), self.prev().origin()].map(v);
        let side = contact::side(tri, v(self.twin().prev().origin()));
        if side > 0. {
            EdgeKind::Convex
        } else if side < 0. {
            EdgeKind::Concave
        } else {
            EdgeKind::Coplanar
        }
    }
}

impl Solid {
    /// Keep the current checked solid as a rollback point.
    ///
    /// ```
    /// use theo_geom::{Primitive, Vec3};
    /// let original = Primitive::Cuboid { size: Vec3::ONE }.mesh()?.validate()?;
    /// let mut edit = original.edit();
    /// let added = edit.split_between(0, 1)?;
    /// assert_eq!(added.vertex, 8);
    /// let revised = edit.commit()?;
    /// assert_eq!(revised.metrics().size.triangles, 14);
    /// assert_eq!(original.metrics().size.triangles, 12);
    /// # Ok::<(), theo_geom::GeometryError>(())
    /// ```
    pub fn edit(&self) -> EditMesh {
        self.clone().into_edit()
    }

    /// Reuse the two geometry buffers when no rollback copy is needed.
    pub fn into_edit(self) -> EditMesh {
        let mut edit = EditMesh {
            links: vec![
                Link {
                    twin: RETIRED,
                    edge: EdgeId(RETIRED)
                };
                3 * self.metrics().size.triangles
            ],
            edges: Vec::with_capacity(self.metrics().edges),
            outgoing: vec![RETIRED; self.metrics().size.vertices],
            face_origins: (0..self.metrics().size.triangles as u32).collect(),
            mesh: self.into_mesh(),
        };
        // Input is a Solid. Every sorted undirected group has exactly two
        // oppositely oriented sides and every vertex has a single closed fan.
        let sides = sorted_edges(&edit.mesh, |_| {});
        for pair in sides.chunks_exact(2) {
            let (a, b) = (pair[0], pair[1]);
            debug_assert_eq!(a.pair, b.pair);
            for c in [a.corner, b.corner] {
                edit.outgoing[vertex(&edit.mesh, c) as usize] = c;
            }
            edit.insert_edge(a.corner, b.corner, EdgeOrigin::Input(a.pair));
        }
        edit
    }
}

impl EditMesh {
    pub fn mesh(&self) -> &Mesh {
        &self.mesh
    }

    pub fn face_origin(&self, face: u32) -> Option<u32> {
        self.face_origins.get(face as usize).copied()
    }

    pub fn edge_origin(&self, id: EdgeId) -> Option<EdgeOrigin> {
        self.edges.get(id.0 as usize).map(|r| r.source)
    }

    fn half(&self, corner: u32) -> HalfEdge<'_> {
        HalfEdge { edit: self, corner }
    }

    /// One representative per live edge in order of creation.
    pub fn edges(&self) -> impl Iterator<Item = HalfEdge<'_>> {
        self.edges
            .iter()
            .filter(|r| r.corner != RETIRED)
            .map(|r| self.half(r.corner))
    }

    pub fn edge(&self, id: EdgeId) -> Option<HalfEdge<'_>> {
        let c = self.edges.get(id.0 as usize)?.corner;
        (c != RETIRED).then(|| self.half(c))
    }

    pub fn face(&self, face: u32) -> Option<HalfEdge<'_>> {
        self.mesh
            .triangles
            .get(face as usize)
            .map(|_| self.half(3 * face))
    }

    /// Visit each outgoing half-edge once. An unknown vertex has an empty fan.
    pub fn fan(&self, v: u32) -> impl Iterator<Item = HalfEdge<'_>> {
        let start = self.outgoing.get(v as usize).copied();
        let mut cursor = start;
        std::iter::from_fn(move || {
            let side = self.half(cursor?);
            cursor = Some(side.around().corner).filter(|&c| Some(c) != start);
            Some(side)
        })
    }

    pub fn between(&self, a: u32, b: u32) -> Option<HalfEdge<'_>> {
        self.fan(a).find(|h| h.destination() == b)
    }

    /// Look up the edge by endpoints in either order. The result is independent
    /// of the order supplied.
    pub fn split_between(&mut self, a: u32, b: u32) -> Result<Split, GeometryError> {
        let id = self
            .between(a, b)
            .ok_or(GeometryError::MissingEdge { vertices: [a, b] })?
            .id();
        self.split(id)
    }

    /// Bisect one edge and both incident triangles. All fallible checks
    /// precede mutation. Relinking touches only the four output faces and
    /// their exterior twins. The original face slots each keep one child.
    pub fn split(&mut self, id: EdgeId) -> Result<Split, GeometryError> {
        let left = self
            .edge(id)
            .ok_or(GeometryError::RetiredEdge { edge: id.0 })?;
        let right = left.twin();
        let [c, d] = [left.corner, right.corner];
        let [a, b] = [left.origin(), right.origin()];
        let [u, v] = [left.prev().origin(), right.prev().origin()];
        let size = self.mesh.size();
        Size {
            vertices: size.vertices + 1,
            triangles: size.triangles + 2,
        }
        .check()?;
        let p = self.midpoint([a, b], [u, v])?;
        let m = size.vertices as u32;
        self.mesh.vertices.push(p);
        self.outgoing.extend([next(c)]);
        self.outgoing[a as usize] = c;
        self.outgoing[b as usize] = d;
        self.edges[id.0 as usize].corner = RETIRED;
        // (a,b,u) -> (a,m,u), (m,b,u). Apply symmetrically across b->a.
        let (f, first) = self.split_side(c, m, b, u);
        let (g, second) = self.split_side(d, m, a, v);
        let segments = [
            self.insert_edge(c, 3 * g, EdgeOrigin::Segment(id)),
            self.insert_edge(d, 3 * f, EdgeOrigin::Segment(id)),
        ];
        Ok(Split {
            vertex: m,
            segments,
            spokes: [first, second],
            faces: [f, g],
        })
    }

    /// Re-run the full independent mesh check, including self-intersection
    /// detection and signed volume. No editor metadata reaches the exporter.
    pub fn commit(self) -> Result<Solid, GeometryError> {
        self.mesh.validate()
    }

    fn link(&mut self, a: u32, b: u32, edge: EdgeId) {
        self.links[a as usize] = Link { twin: b, edge };
        self.links[b as usize] = Link { twin: a, edge };
        self.edges[edge.0 as usize].corner = if vertex(&self.mesh, a) < vertex(&self.mesh, b) {
            a
        } else {
            b
        };
    }

    fn insert_edge(&mut self, a: u32, b: u32, source: EdgeOrigin) -> EdgeId {
        let id = EdgeId(self.edges.len() as u32);
        self.edges.push(Record { corner: a, source });
        self.link(a, b, id);
        id
    }

    fn split_side(&mut self, c: u32, m: u32, b: u32, opposite: u32) -> (u32, EdgeId) {
        let f = self.mesh.triangles.len() as u32;
        let source = self.face_origins[(c / 3) as usize];
        let moved = self.links[next(c) as usize];
        self.mesh.triangles[(c / 3) as usize][(next(c) % 3) as usize] = m;
        self.mesh.triangles.push([m, b, opposite]);
        self.face_origins.push(source);
        self.links.extend([moved; 3]);
        self.link(3 * f + 1, moved.twin, moved.edge);
        let spoke = self.insert_edge(next(c), 3 * f + 2, EdgeOrigin::Face(source));
        (f, spoke)
    }

    fn midpoint(&self, vertices: [u32; 2], opposite: [u32; 2]) -> Result<Vec3, GeometryError> {
        let get = |i: u32| self.mesh.vertices[i as usize];
        let [a, b] = vertices.map(get);
        // Coordinates in a Solid are bounded by 1e30.
        let p = (a + b) * 0.5;
        let err = GeometryError::SplitPrecision { vertices };
        // Relative test, no distance for globally merging close vertices.
        // Refuse a rounded split that would materially change either normal
        // or the area ratio in a thin adjacent face.
        const REL: f64 = 1e-10;
        if !valid_position(p) || ((p - a) - (b - p)).length() > REL * (b - a).length() {
            return Err(err);
        }
        for u in opposite.map(get) {
            let half_normal = (b - a).cross(u - a) * 0.5;
            for (x, y) in [(a, p), (p, b)] {
                let Some((n, _)) = face_normal(y - x, u - x, u - y) else {
                    return Err(err);
                };
                if (n - half_normal).length() > REL * half_normal.length() {
                    return Err(err);
                }
            }
        }
        Ok(p)
    }
}
