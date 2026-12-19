//! Parametric arrangements of independent primitives. These functions
//! describe placements, leaving transforms, validation and export on the
//! very same path as an explicitly written sequence of primitives.
use crate::{GeometryError, Primitive, Transform, Vec3};

/// An individual part in the local coordinates of a generated assembly.
#[derive(Clone, Debug, PartialEq)]
pub struct Instance {
    pub shape: Primitive,
    pub ops: Vec<Transform>,
}

impl Instance {
    pub fn new(shape: Primitive) -> Self {
        Self {
            shape,
            ops: Vec::new(),
        }
    }

    fn translated(mut self, v: Vec3) -> Self {
        self.ops.push(Transform::Translate(v));
        self
    }

    fn polar(mut self, i: u32, n: u32) -> Self {
        if i != 0 {
            self.ops.push(Transform::Rotate(
                Vec3::Z * (360. * f64::from(i) / f64::from(n)),
            ));
        }
        self
    }
}

/// All dimensions are in metres, all segments are around the Z axis.
/// Mating surfaces may touch or overlap. Each part keeps its own shell.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Assembly {
    /// Rectangular top supported at the four corners, feet on Z=0.
    Deck {
        width: f64,
        depth: f64,
        height: f64,
        thickness: f64,
        radius: f64,
        inset: f64,
        segments: u32,
    },
    /// A centred rectangular bar with regularly spaced posts on its upper face.
    Rail {
        count: u32,
        radius: f64,
        height: f64,
        thickness: f64,
        pitch: f64,
        depth: f64,
        margin: f64,
        segments: u32,
    },
    /// Ring, hub and centred radial bars spanning their nominal radii.
    Wheel {
        outer: f64,
        inner: f64,
        hub: f64,
        thickness: f64,
        spokes: u32,
        width: f64,
        depth: f64,
        segments: u32,
    },
    /// Shaft with two symmetric annular collars. The inset is the distance
    /// between the shaft end and the outer face of the nearest collar.
    Axle {
        radius: f64,
        length: f64,
        outer: f64,
        thickness: f64,
        inset: f64,
        segments: u32,
    },
}

fn check(ok: bool, field: &'static str, rule: &'static str) -> Result<(), GeometryError> {
    if !ok {
        return Err(GeometryError::Parameter { field, rule });
    }
    Ok(())
}

impl Assembly {
    /// Expand within bounded counts. Reject impossible fits, never clamp a dimension.
    pub fn expand(self) -> Result<Vec<Instance>, GeometryError> {
        use Primitive::{Cuboid, Cylinder, Pipe};
        let mut parts = Vec::new();
        match self {
            Self::Deck {
                width,
                depth,
                height,
                thickness,
                radius,
                inset,
                segments,
            } => {
                let x = width * 0.5 - inset;
                let y = depth * 0.5 - inset;
                check(
                    inset >= radius && x >= radius && y >= radius,
                    "inset",
                    "must fit distinct supports under the deck",
                )?;
                let top = Cuboid {
                    size: Vec3::new(width, depth, thickness),
                };
                parts.push(Instance::new(top).translated(Vec3::Z * (height + 0.5 * thickness)));
                let support = Cylinder {
                    radius,
                    height,
                    segments,
                };
                for (u, v) in [(x, y), (-x, y), (-x, -y), (x, -y)] {
                    parts.push(Instance::new(support).translated(Vec3::new(u, v, 0.5 * height)));
                }
            }
            Self::Rail {
                count,
                radius,
                height,
                thickness,
                pitch,
                depth,
                margin,
                segments,
            } => {
                check((1..=255).contains(&count), "count", "must be in 1..=255")?;
                check(
                    pitch.is_finite() && pitch >= 2. * radius,
                    "pitch",
                    "must be finite and at least the diameter",
                )?;
                check(
                    margin >= radius && depth >= 2. * radius,
                    "margin",
                    "posts must fit on the rail",
                )?;
                let span = pitch * f64::from(count - 1);
                parts.push(Instance::new(Cuboid {
                    size: Vec3::new(span + 2. * margin, depth, thickness),
                }));
                let post = Cylinder {
                    radius,
                    height,
                    segments,
                };
                for i in 0..count {
                    let x = f64::from(i) * pitch - span * 0.5;
                    parts.push(Instance::new(post).translated(Vec3::new(
                        x,
                        0.,
                        0.5 * (height + thickness),
                    )));
                }
            }
            Self::Wheel {
                outer,
                inner,
                hub,
                thickness,
                spokes,
                width,
                depth,
                segments,
            } => {
                check((1..=254).contains(&spokes), "spokes", "must be in 1..=254")?;
                check(
                    hub > 0. && hub < inner && inner < outer,
                    "hub",
                    "requires 0 < hub < inner < outer",
                )?;
                check(
                    width <= 2. * hub && depth <= thickness,
                    "spokes",
                    "must fit hub diameter and rim thickness",
                )?;
                parts.push(Instance::new(Pipe {
                    outer,
                    inner,
                    height: thickness,
                    segments,
                }));
                parts.push(Instance::new(Cylinder {
                    radius: hub,
                    height: thickness,
                    segments,
                }));
                let spoke = Cuboid {
                    size: Vec3::new(inner - hub, width, depth),
                };
                for i in 0..spokes {
                    parts.push(
                        Instance::new(spoke)
                            .translated(Vec3::X * (0.5 * (hub + inner)))
                            .polar(i, spokes),
                    );
                }
            }
            Self::Axle {
                radius,
                length,
                outer,
                thickness,
                inset,
                segments,
            } => {
                check(
                    inset >= 0.0 && thickness + inset <= length * 0.5,
                    "inset",
                    "must fit two distinct collars on the shaft",
                )?;
                parts.push(Instance::new(Cylinder {
                    radius,
                    height: length,
                    segments,
                }));
                let collar = Pipe {
                    outer,
                    inner: radius,
                    height: thickness,
                    segments,
                };
                let offset = 0.5 * (length - thickness) - inset;
                for z in [-offset, offset] {
                    parts.push(Instance::new(collar).translated(Vec3::Z * z));
                }
            }
        }
        for part in &parts {
            part.shape.size()?;
        }
        Ok(parts)
    }
}
