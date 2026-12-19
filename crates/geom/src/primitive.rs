use crate::transform::sin_cos_degrees;
use crate::{GeometryError, Mesh, Size, Vec3};
use std::f64::consts::FRAC_1_SQRT_2;

mod ico;

/// Centred primitives. Radii are measured to vertices, not to the midpoints
/// of polygon edges. Rings on a sphere count intervals from pole to pole.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum Primitive {
    Cuboid {
        size: Vec3,
    },
    Cylinder {
        radius: f64,
        height: f64,
        segments: u32,
    },
    /// A zero top radius produces a single apex.
    Cone {
        radius: f64,
        top: f64,
        height: f64,
        segments: u32,
    },
    Sphere {
        radius: f64,
        segments: u32,
        rings: u32,
    },
    Icosphere {
        radius: f64,
        level: u32,
    },
    /// The height includes both caps. Rings count intervals per hemisphere.
    Capsule {
        radius: f64,
        height: f64,
        segments: u32,
        rings: u32,
    },
    /// Major is the distance from the axis to the centre of the tube.
    Torus {
        major: f64,
        minor: f64,
        segments: u32,
        rings: u32,
    },
    Pipe {
        outer: f64,
        inner: f64,
        height: f64,
        segments: u32,
    },
}

fn require(ok: bool, field: &'static str, rule: &'static str) -> Result<(), GeometryError> {
    if ok {
        Ok(())
    } else {
        Err(GeometryError::Parameter { field, rule })
    }
}

fn length(field: &'static str, x: f64) -> Result<(), GeometryError> {
    require(
        x.is_finite() && x > 0.0,
        field,
        "must be finite and positive",
    )
}

fn sides(segments: u32) -> Result<usize, GeometryError> {
    require(
        (3..=2048).contains(&segments),
        "segments",
        "must be in 3..=2048",
    )?;
    Ok(segments as usize)
}

impl Primitive {
    /// Validate parameters and return exact buffer counts, without allocation.
    /// All products below are bounded by the parameter ranges even on 32-bit targets.
    pub fn size(self) -> Result<Size, GeometryError> {
        use Primitive::*;
        let (vertices, triangles) = match self {
            Cuboid { size } => {
                require(
                    size.is_finite() && size.min_element() > 0.0,
                    "box",
                    "needs three finite positive dimensions",
                )?;
                (8, 12)
            }
            Cylinder {
                radius,
                height,
                segments,
            }
            | Cone {
                radius,
                height,
                segments,
                ..
            } => {
                length("radius", radius)?;
                length("height", height)?;
                let n = sides(segments)?;
                let mut loops = 2;
                if let Cone { top, .. } = self {
                    require(
                        top.is_finite() && top >= 0.0,
                        "top",
                        "must be finite and nonnegative",
                    )?;
                    if top == 0.0 {
                        loops = 1;
                    }
                }
                (loops * n + 2, 2 * loops * n)
            }
            Sphere {
                radius,
                segments,
                rings,
            } => {
                length("radius", radius)?;
                require((2..=2048).contains(&rings), "rings", "must be in 2..=2048")?;
                let n = (rings as usize - 1) * sides(segments)?;
                (n + 2, 2 * n)
            }
            Icosphere { radius, level } => {
                length("radius", radius)?;
                require(level <= 7, "level", "must be in 0..=7")?;
                let n = 4_usize.pow(level);
                (10 * n + 2, 20 * n)
            }
            Capsule {
                radius,
                height,
                segments,
                rings,
            } => {
                length("radius", radius)?;
                length("height", height)?;
                require(
                    height > 2.0 * radius,
                    "height",
                    "must exceed the diameter, use sphere for equality",
                )?;
                require((1..=2048).contains(&rings), "rings", "must be in 1..=2048")?;
                let n = 2 * rings as usize * sides(segments)?;
                (n + 2, 2 * n)
            }
            Torus {
                major,
                minor,
                segments,
                rings,
            } => {
                length("major", major)?;
                length("minor", minor)?;
                require(major > minor, "minor", "must be smaller than major")?;
                require((3..=2048).contains(&rings), "rings", "must be in 3..=2048")?;
                let n = rings as usize * sides(segments)?;
                (n, 2 * n)
            }
            Pipe {
                outer,
                inner,
                height,
                segments,
            } => {
                length("outer", outer)?;
                length("inner", inner)?;
                length("height", height)?;
                require(outer > inner, "inner", "must be smaller than outer")?;
                let n = sides(segments)?;
                (4 * n, 8 * n)
            }
        };
        Size {
            vertices,
            triangles,
        }
        .check()
    }

    /// Build an indexed raw mesh. Validate it after applying all transforms.
    pub fn mesh(self) -> Result<Mesh, GeometryError> {
        use Primitive::*;
        let size = self.size()?;
        let mut mesh = Mesh {
            vertices: Vec::with_capacity(size.vertices),
            triangles: Vec::with_capacity(size.triangles),
        };
        match self {
            Cuboid { size } => cuboid(&mut mesh, size),
            Icosphere { radius, level } => ico::generate(&mut mesh, radius, level),
            Cylinder {
                radius,
                height,
                segments,
            } => frustum(&mut mesh, radius, radius, height, segments),
            Cone {
                radius,
                top,
                height,
                segments,
            } => frustum(&mut mesh, radius, top, height, segments),
            Sphere {
                radius,
                segments,
                rings,
            } => {
                let profile = (0..=rings).map(|i| {
                    let (s, c) = circle(i, 2 * rings);
                    Ring::arc(radius, s, -radius * c)
                });
                revolve(&mut mesh, segments, profile, false);
            }
            Capsule {
                radius,
                height,
                segments,
                rings,
            } => {
                let half = height * 0.5 - radius;
                let profile = (0..=2 * rings + 1).map(|i| {
                    let (k, z) = if i <= rings {
                        (i, -half)
                    } else {
                        (i - 1, half)
                    };
                    let (s, c) = circle(k, 4 * rings);
                    Ring::arc(radius, s, z - radius * c)
                });
                revolve(&mut mesh, segments, profile, false);
            }
            Torus {
                major,
                minor,
                segments,
                rings,
            } => {
                let profile = (0..rings).map(|i| {
                    let (s, c) = circle(i, rings);
                    (major + minor * c, minor * s)
                });
                revolve(&mut mesh, segments, profile, true);
            }
            Pipe {
                outer,
                inner,
                height,
                segments,
            } => {
                let z = 0.5 * height;
                revolve(
                    &mut mesh,
                    segments,
                    [(outer, -z), (outer, z), (inner, z), (inner, -z)],
                    true,
                );
            }
        }
        // Underflow can move an entire finite ring onto the axis.
        if mesh.size() != size {
            return Err(GeometryError::Parameter {
                field: "dimensions",
                rule: "are too small to represent the requested rings",
            });
        }
        Ok(mesh)
    }
}

fn cuboid(mesh: &mut Mesh, size: Vec3) {
    let Vec3 { x, y, z } = size * 0.5;
    for h in [-z, z] {
        for (u, v) in [(-x, -y), (x, -y), (x, y), (-x, y)] {
            mesh.vertices.push(Vec3::new(u, v, h));
        }
    }
    quad(mesh, 0, 3, 2, 1);
    quad(mesh, 4, 5, 6, 7);
    for a in 0..4 {
        let b = (a + 1) % 4;
        quad(mesh, a, b, b + 4, a + 4);
    }
}

fn quad(mesh: &mut Mesh, a: u32, b: u32, c: u32, d: u32) {
    mesh.triangles.extend([[a, b, c], [a, c, d]]);
}

fn frustum(mesh: &mut Mesh, r: f64, top: f64, height: f64, segments: u32) {
    let z = 0.5 * height;
    let profile = [(0.0, -z), (r, -z), (top, z), (0.0, z)];
    let count = if top == 0.0 { 3 } else { 4 };
    revolve(mesh, segments, profile.into_iter().take(count), false);
}

fn circle(i: u32, count: u32) -> (f64, f64) {
    // Reduce integer ring indices before evaluating the first octant. Two
    // reflected meridians then have exactly the same heights and offsets.
    // An independent sin(pi - a) can differ from sin(a) by several ULPs,
    // leaving a spurious sliver where two such rings meet.
    let quadrant = 4 * i / count;
    let phase = 4 * i % count;
    let octant = phase.min(count - phase);
    let (s, c) = if 2 * phase == count {
        (FRAC_1_SQRT_2, FRAC_1_SQRT_2)
    } else if 3 * octant == count {
        (0.5, 3.0_f64.sqrt() * 0.5)
    } else {
        sin_cos_degrees(90.0 * f64::from(octant) / f64::from(count))
    };
    let (s, c) = if phase == octant { (s, c) } else { (c, s) };
    match quadrant {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

struct Ring {
    radius: f64,
    z: f64,
    diagonal: f64,
}

impl From<(f64, f64)> for Ring {
    fn from((radius, z): (f64, f64)) -> Self {
        Self {
            radius,
            z,
            diagonal: radius * FRAC_1_SQRT_2,
        }
    }
}

impl Ring {
    fn arc(radius: f64, sine: f64, z: f64) -> Self {
        let mut ring = Self::from((radius * sine, z));
        // A 45-degree latitude and longitude give an exact factor of
        // 1/2. Squaring the rounded radical would change that coordinate.
        if sine == FRAC_1_SQRT_2 {
            ring.diagonal = radius * 0.5;
        }
        ring
    }
}

/// A profile corner on the axis is one vertex, not a row of coincident points.
#[derive(Clone, Copy)]
struct Row {
    start: u32,
    pole: bool,
}

fn revolve(
    mesh: &mut Mesh,
    segments: u32,
    profile: impl IntoIterator<Item = impl Into<Ring>>,
    closed: bool,
) {
    let directions: Vec<_> = (0..segments).map(|i| circle(i, segments)).collect();
    let mut rows = Vec::new();
    for row in profile {
        let Ring {
            radius: r,
            z,
            diagonal,
        } = row.into();
        rows.push(Row {
            start: mesh.vertices.len() as u32,
            pole: r == 0.0,
        });
        if r == 0.0 {
            mesh.vertices.push(Vec3::new(0.0, 0.0, z));
        } else {
            mesh.vertices.extend(directions.iter().map(|&(s, c)| {
                if s.abs() == FRAC_1_SQRT_2 {
                    Vec3::new(diagonal.copysign(c), diagonal.copysign(s), z)
                } else {
                    Vec3::new(r * c, r * s, z)
                }
            }));
        }
    }
    if closed {
        rows.push(rows[0]);
    }
    for pair in rows.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        for i in 0..segments {
            let j = (i + 1) % segments;
            match (a.pole, b.pole) {
                (false, false) => quad(mesh, a.start + i, a.start + j, b.start + j, b.start + i),
                (true, false) => mesh.triangles.push([a.start, b.start + j, b.start + i]),
                (false, true) => mesh.triangles.push([a.start + i, a.start + j, b.start]),
                (true, true) => {}
            }
        }
    }
}
