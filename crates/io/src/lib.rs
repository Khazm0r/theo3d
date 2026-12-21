//! Geometry-only exporters for ordered collections of validated parts.
//!
//! The input coordinate system is right-handed, Z up, in metres. Only glTF
//! changes the axes. Parts are independent shells, never implicitly fused.

use std::collections::BTreeSet;
use std::fmt;
use std::io::{self, Write};
use theo_geom::{BooleanResult, Bounds, GeometryError, ResultKind, Size, Solid};

mod gltf;
pub mod meshopt;
mod precision;
mod simple;

pub use gltf::write_gltf_container;

pub const MAX_PARTS: usize = 256;

/// Single-file formats. Gltf embeds the binary buffer in a data URI.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Format {
    Obj,
    Stl,
    Glb,
    Gltf,
}

impl Format {
    /// File extension without the dot, case-insensitive.
    pub fn from_extension(ext: &str) -> Option<Self> {
        match ext.to_ascii_lowercase().as_str() {
            "obj" => Some(Self::Obj),
            "stl" => Some(Self::Stl),
            "glb" => Some(Self::Glb),
            "gltf" => Some(Self::Gltf),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Part {
    pub id: String,
    pub solid: Solid,
}

/// Ordered, non-empty set of uniquely named solids.
#[derive(Debug, Clone)]
pub struct Scene {
    parts: Vec<Part>,
    size: Size,
    bounds: Bounds,
    roles: Vec<ShellRole>,
    touching: bool,
}

/// Cavity shells are stored as ordinary validated Solids. Their oriented
/// boundary, in all four file formats, points into the void.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShellRole {
    pub component: usize,
    pub cavity: bool,
}

#[derive(Debug)]
#[non_exhaustive]
pub enum ExportError {
    EmptyResult,
    Touching,
    PartCount,
    InvalidName { part: usize },
    DuplicateName { part: usize },
    Budget(GeometryError),
    Precision { part: usize, reason: String },
    Io(io::Error),
}

impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyResult => write!(f, "the empty set has no surface to export"),
            Self::Touching => write!(
                f,
                "point or edge contact cannot be exported as a manifold body"
            ),
            Self::PartCount => write!(f, "expected 1..={MAX_PARTS} parts"),
            Self::InvalidName { part } => write!(
                f,
                "part {part}: use 1..=64 ASCII letters, digits, '-' or '_'"
            ),
            Self::DuplicateName { part } => write!(f, "part {part}: duplicate id"),
            Self::Budget(e) => e.fmt(f),
            Self::Precision { part, reason } => write!(
                f,
                "part {part}: f32 precision loss ({reason}), recenter, resize or use OBJ"
            ),
            Self::Io(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for ExportError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            Self::Budget(e) => Some(e),
            _ => None,
        }
    }
}

impl From<io::Error> for ExportError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

/// Validate text before it can enter an OBJ record. No whitespace or escapes.
pub fn valid_id(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}

impl Scene {
    pub fn new(parts: Vec<Part>) -> Result<Self, ExportError> {
        if parts.is_empty() || parts.len() > MAX_PARTS {
            return Err(ExportError::PartCount);
        }
        let mut size = Size::default();
        let mut names = BTreeSet::new();
        let mut bounds = parts[0].solid.metrics().bounds;
        for (part, p) in parts.iter().enumerate() {
            if !valid_id(&p.id) {
                return Err(ExportError::InvalidName { part });
            }
            if !names.insert(&p.id) {
                return Err(ExportError::DuplicateName { part });
            }
            let m = p.solid.metrics();
            size.vertices += m.size.vertices;
            size.triangles += m.size.triangles;
            size.check().map_err(ExportError::Budget)?;
            bounds = bounds.union(m.bounds);
        }
        Ok(Self {
            parts,
            size,
            bounds,
            roles: Vec::new(),
            touching: false,
        })
    }

    /// Build a one-shell material component, e.g. after trimming its edge.
    /// Keep the same glTF role as a one-component boolean result.
    pub fn single_component(solid: Solid) -> Result<Self, ExportError> {
        let mut scene = Self::new(vec![Part {
            id: "p0".to_owned(),
            solid,
        }])?;
        scene.roles.push(ShellRole {
            component: 0,
            cavity: false,
        });
        Ok(scene)
    }

    /// Preserve component membership and cavity orientation. An empty set
    /// has no Scene. Pure point or edge unions remain inspectable only.
    pub fn from_boolean(result: BooleanResult) -> Result<Self, ExportError> {
        let kind = result.kind();
        if kind == ResultKind::Empty {
            return Err(ExportError::EmptyResult);
        }
        let mut parts = vec![];
        let mut roles = vec![];
        for (i, c) in result.into_components().into_iter().enumerate() {
            let (outer, voids) = c.into_shells();
            parts.push(Part {
                id: format!("p{i}"),
                solid: outer.into_solid(),
            });
            roles.push(ShellRole {
                component: i,
                cavity: false,
            });
            for (j, h) in voids.into_iter().enumerate() {
                parts.push(Part {
                    id: format!("p{i}_h{j}"),
                    solid: h.into_solid(),
                });
                roles.push(ShellRole {
                    component: i,
                    cavity: true,
                });
            }
        }
        let mut scene = Self::new(parts)?;
        scene.roles = roles;
        scene.touching = kind == ResultKind::Touching;
        Ok(scene)
    }

    pub fn role(&self, part: usize) -> Option<ShellRole> {
        self.roles.get(part).copied()
    }

    /// Face indices in material-boundary order, with voids facing inward.
    pub fn oriented(&self, part: usize, mut t: [u32; 3]) -> [u32; 3] {
        if self.role(part).is_some_and(|r| r.cavity) {
            t.swap(1, 2);
        }
        t
    }

    pub fn parts(&self) -> &[Part] {
        &self.parts
    }
    pub fn size(&self) -> Size {
        self.size
    }
    pub fn bounds(&self) -> Bounds {
        self.bounds
    }

    /// Check that this material has a well-defined boundary for f64 consumers.
    pub fn check_boundary(&self) -> Result<(), ExportError> {
        if self.touching {
            return Err(ExportError::Touching);
        }
        Ok(())
    }

    /// Check the boundary and any required rounding before encoding attributes.
    pub fn check_output(&self, format: Format) -> Result<(), ExportError> {
        self.check_boundary()?;
        if format != Format::Obj {
            precision::check_scene(self)?;
        }
        Ok(())
    }

    /// Check target precision before writing any bytes. Callers own buffering,
    /// flushing and publication. A failing writer may contain partial data.
    pub fn write(&self, format: Format, mut out: impl Write) -> Result<(), ExportError> {
        self.check_output(format)?;
        match format {
            Format::Obj => simple::obj(self, &mut out)?,
            Format::Stl => simple::stl(self, &mut out)?,
            Format::Glb | Format::Gltf => gltf::write(self, format, &mut out)?,
        }
        Ok(())
    }
}
/// Check a prospective replacement before committing to a level of detail.
pub fn check_part_f32(solid: &Solid) -> Result<(), String> {
    precision::check(solid).map(|_| ())
}

impl Scene {
    /// Replace all parts in order, preserving dimensions, topology, ids and
    /// any signed material boundary. A cavity must stay inside its own shell.
    pub fn detail(&self, solids: Vec<Solid>) -> Result<Self, ExportError> {
        self.check_boundary()?;
        if solids.len() != self.parts.len() {
            return Err(ExportError::PartCount);
        }
        let failure = |part, reason| ExportError::Precision { part, reason };
        let mut parts = Vec::with_capacity(solids.len());
        for (i, (solid, old)) in solids.into_iter().zip(&self.parts).enumerate() {
            let (a, b) = (solid.metrics(), old.solid.metrics());
            if a.bounds != b.bounds || a.genus != b.genus {
                return Err(failure(i, "bounds or genus changed".into()));
            }
            parts.push(Part {
                id: old.id.clone(),
                solid,
            });
        }
        let mut next = Self::new(parts)?;
        next.roles.clone_from(&self.roles);
        if self.roles.len() > 1 {
            theo_geom::check_shell_separation(next.parts.iter().map(|p| &p.solid))
                .map_err(|e| failure(0, e.to_string()))?;
            let parents = |s: &Self| {
                theo_geom::material_parents(
                    s.parts
                        .iter()
                        .zip(&s.roles)
                        .map(|(p, r)| (r.cavity, &p.solid)),
                )
                .map_err(|e| failure(0, e.to_string()))
            };
            if parents(self)? != parents(&next)? {
                return Err(failure(0, "shell nesting changed in detail level".into()));
            }
        }
        Ok(next)
    }
}
