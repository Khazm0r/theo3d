//! Indexed triangles in metres in a right-handed coordinate system (Z up).
//! A raw [Mesh] can contain errors. Only validation can create a solid.

mod assembly;
mod batch;
mod bevel;
mod boolean;
mod contact;
mod edit;
mod error;
mod joint;
mod primitive;
mod print;
mod profile;
mod quick;
pub use profile::{Caps, Profile};
mod reduce;
mod repair;
mod sculpt;
pub use sculpt::{Brush, Falloff, MAX_SCULPT_WORK, Mirror, Sculpt, Stroke};
mod spatial;
mod strand;
mod topology;
mod transform;
mod validate;

pub use assembly::{Assembly, Instance};
pub use batch::{try_parts, worker_budget};
pub use bevel::ChamferEdge;
pub use boolean::{
    BooleanOp, BooleanResult, Component, Contact, FaceSource, Operand, ResultKind, Shell,
    check_shell_separation, material_parents, material_volume,
};
pub use edit::{EdgeId, EdgeKind, EdgeOrigin, EditMesh, HalfEdge, Split};
pub use error::{GeometryError, Topology};
pub use glam::DVec3 as Vec3;
pub use joint::{Cluster, Gap, Shape, clusters};
pub use primitive::Primitive;
pub use print::Print;
pub use quick::Quick;
pub use reduce::Reduction;
pub use repair::{RepairLog, RepairOptions};
pub use spatial::{Bounds, MAX_CANDIDATES};
pub use strand::{Passage, Strand, strand};
pub use transform::{Transform, rotated};
pub use validate::{Metrics, Solid};

/// Allocation bounds also ensure that every face corner fits in a u32.
pub const MAX_VERTICES: usize = 1_000_000;
pub const MAX_TRIANGLES: usize = 1_000_000;

/// Positions are shared by index. Outward faces are counterclockwise from outside.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mesh {
    pub vertices: Vec<Vec3>,
    pub triangles: Vec<[u32; 3]>,
}

/// Topological size of a mesh before allocating its buffers.
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct Size {
    pub vertices: usize,
    pub triangles: usize,
}

impl Size {
    /// Check both limits, without allocating or doing arithmetic on untrusted counts.
    pub fn check(self) -> Result<Self, GeometryError> {
        if self.vertices > MAX_VERTICES {
            return Err(GeometryError::Limit {
                resource: "vertices",
                limit: MAX_VERTICES,
            });
        }
        if self.triangles > MAX_TRIANGLES {
            return Err(GeometryError::Limit {
                resource: "triangles",
                limit: MAX_TRIANGLES,
            });
        }
        Ok(self)
    }
}

impl Mesh {
    pub fn size(&self) -> Size {
        Size {
            vertices: self.vertices.len(),
            triangles: self.triangles.len(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_checks_include_the_boundary() {
        let max = Size {
            vertices: MAX_VERTICES,
            triangles: MAX_TRIANGLES,
        };
        assert_eq!(max.check(), Ok(max));
        assert!(
            Size {
                vertices: usize::MAX,
                ..max
            }
            .check()
            .is_err()
        );
        assert!(
            Size {
                triangles: MAX_TRIANGLES + 1,
                ..max
            }
            .check()
            .is_err()
        );
        assert_eq!(Mesh::default().size(), Size::default());
    }
}
