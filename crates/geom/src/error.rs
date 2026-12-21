use std::fmt;

/// Counts are over distinct undirected edges and edge-connected face components.
/// Vertex fans are evaluated only for meshes with properly paired half-edges.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Topology {
    pub edges: usize,
    pub boundary_edges: usize,
    pub non_manifold_edges: usize,
    pub winding_conflicts: usize,
    pub components: usize,
    pub unused_vertices: usize,
    pub non_manifold_vertices: Option<usize>,
    pub first_bad_edge: Option<[u32; 2]>,
    pub first_bad_vertex: Option<u32>,
}

/// All indices are zero-based. The first failing validation stage stops the check.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum GeometryError {
    Parameter {
        field: &'static str,
        rule: &'static str,
    },
    Limit {
        resource: &'static str,
        limit: usize,
    },
    Transform {
        op: usize,
        rule: &'static str,
    },
    Empty,
    Coordinate {
        vertex: usize,
    },
    Index {
        face: usize,
        index: u32,
    },
    Degenerate {
        face: usize,
    },
    MissingEdge {
        vertices: [u32; 2],
    },
    RetiredEdge {
        edge: u32,
    },
    SplitPrecision {
        vertices: [u32; 2],
    },
    Construction {
        reason: &'static str,
    },
    Bevel {
        vertices: [u32; 2],
        reason: &'static str,
        /// A strict upper bound from the neighboring edges, in metres.
        max_exclusive: Option<f64>,
    },
    SculptMiss {
        stroke: usize,
    },
    NonOrientable {
        vertices: [u32; 2],
    },
    Duplicate {
        faces: [usize; 2],
    },
    Topology(Topology),
    Intersection {
        faces: [usize; 2],
    },
    Orientation {
        signed_volume: f64,
    },
}

impl fmt::Display for GeometryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parameter { field, rule } => write!(f, "{field} {rule}"),
            Self::Limit { resource, limit } => write!(f, "{resource} limit exceeded ({limit})"),
            Self::Transform { op, rule } => write!(f, "operation {op}: {rule}"),
            Self::Empty => write!(f, "a solid needs vertices and triangles"),
            Self::Coordinate { vertex } => write!(
                f,
                "vertex {vertex} must have finite coordinates, zero or 1e-60 to 1e30 in magnitude"
            ),
            Self::Index { face, index } => {
                write!(f, "face {face} references missing vertex {index}")
            }
            Self::Degenerate { face } => write!(f, "face {face} is degenerate or too thin"),
            Self::MissingEdge { vertices: [a, b] } => {
                write!(f, "no edge between vertices {a} and {b}")
            }
            Self::SculptMiss { stroke } => write!(
                f,
                "stroke {stroke} missed every eligible vertex; increase the radius or subdivide"
            ),
            Self::NonOrientable { vertices: [a, b] } => {
                write!(f, "inconsistent orientation cycle at edge {a}–{b}")
            }
            Self::RetiredEdge { edge } => write!(f, "edge {edge} is inactive or unknown"),
            Self::SplitPrecision { vertices: [a, b] } => {
                write!(f, "edge {a}–{b} cannot be split reliably in f64")
            }
            Self::Construction { reason } => write!(f, "solid construction failed: {reason}"),
            Self::Bevel {
                vertices: [a, b],
                reason,
                max_exclusive,
            } => {
                write!(f, "cannot bevel edge {a}–{b}: {reason}")?;
                if let Some(w) = max_exclusive {
                    write!(f, ", width must be positive and below {w} m")?;
                }
                Ok(())
            }
            Self::Duplicate { faces: [a, b] } => {
                write!(f, "faces {a} and {b} use the same three vertices")
            }
            Self::Topology(t) => write!(
                f,
                "expected one oriented closed shell, found {} component(s), {} boundary edges, {} non-manifold edges, {} winding conflicts, {} unused vertices, bad vertex fans: {}",
                t.components,
                t.boundary_edges,
                t.non_manifold_edges,
                t.winding_conflicts,
                t.unused_vertices,
                t.non_manifold_vertices
                    .map_or_else(|| "not checked".into(), |n| n.to_string())
            ),
            Self::Intersection { faces: [a, b] } => write!(
                f,
                "faces {a} and {b} intersect outside their shared topology"
            ),
            Self::Orientation { signed_volume } => write!(
                f,
                "signed volume {signed_volume} is negative or numerically indeterminate"
            ),
        }
    }
}

impl std::error::Error for GeometryError {}
