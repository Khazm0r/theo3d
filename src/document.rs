//! Strict JSON v1. The schema can evolve independently of geometry types.
use crate::diagnostic::{Diagnostic, Result};
use crate::model::{Bevel, Combine, Plan, Program, Source};
use serde::Deserialize;
use serde_json::json;
use theo_geom::BooleanOp;
use theo_geom::{Mesh, Primitive, RepairOptions, Transform};
mod sculpt;
pub(crate) mod value;
use value::{Object, Real, Triple};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    v: u32,
    parts: Vec<Object<InputPart>>,
    #[serde(default, deserialize_with = "provided")]
    boolean: Option<Operation>,
    #[serde(default, deserialize_with = "provided")]
    bevel: Option<Chamfer>,
}

// Missing fields are optional. An explicit JSON null is not a valid command.
pub(crate) fn provided<'de, T: Deserialize<'de>, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Operation {
    Union,
    Intersection,
    Difference,
}

#[derive(Deserialize)]
struct Chamfer(u32, u32, Real);

impl From<Chamfer> for Bevel {
    fn from(Chamfer(a, b, w): Chamfer) -> Self {
        Bevel(a, b, w.0)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InputPart {
    id: String,
    shape: Shape,
    #[serde(default, deserialize_with = "value::optional_object")]
    sculpt: Option<sculpt::Stack>,
    #[serde(default)]
    split: Vec<[u32; 2]>,
    #[serde(default, deserialize_with = "provided")]
    bevel: Option<Chamfer>,
    #[serde(default)]
    ops: Vec<Op>,
}

fn segments() -> u32 {
    32
}
fn sphere_rings() -> u32 {
    16
}
fn capsule_rings() -> u32 {
    8
}
fn torus_segments() -> u32 {
    48
}
fn torus_rings() -> u32 {
    12
}
fn ico_level() -> u32 {
    2
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Shape {
    Box(Triple),
    Cylinder(Object<Cylinder>),
    Cone(Object<Cone>),
    Sphere(Object<Sphere>),
    Icosphere(Object<Icosphere>),
    Capsule(Object<Capsule>),
    Torus(Object<Torus>),
    Pipe(Object<Pipe>),
    Mesh(Object<RawMesh>),
    Sweep(Object<Sweep>),
    Loft(Object<Loft>),
    Lathe(Object<Lathe>),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cylinder {
    radius: Real,
    height: Real,
    #[serde(default = "segments")]
    segments: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cone {
    radius: Real,
    height: Real,
    #[serde(default)]
    top: Real,
    #[serde(default = "segments")]
    segments: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sphere {
    radius: Real,
    #[serde(default = "segments")]
    segments: u32,
    #[serde(default = "sphere_rings")]
    rings: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Icosphere {
    radius: Real,
    #[serde(default = "ico_level")]
    level: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Capsule {
    radius: Real,
    height: Real,
    #[serde(default = "segments")]
    segments: u32,
    #[serde(default = "capsule_rings")]
    rings: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Torus {
    major: Real,
    minor: Real,
    #[serde(default = "torus_segments")]
    segments: u32,
    #[serde(default = "torus_rings")]
    rings: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pipe {
    outer: Real,
    inner: Real,
    height: Real,
    #[serde(default = "segments")]
    segments: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawMesh {
    vertices: Vec<Triple>,
    triangles: Vec<[u32; 3]>,
    #[serde(default, deserialize_with = "repair_options")]
    repair: RepairOptions,
    /// Many separate shells that may cross, such as leaves.
    #[serde(default)]
    swarm: bool,
}

fn one_step() -> u32 {
    1
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sweep {
    #[serde(deserialize_with = "value::bounded::<_,_,4096>")]
    path: Vec<[Real; 4]>,
    #[serde(default = "segments")]
    segments: u32,
    #[serde(default = "one_step")]
    steps: u32,
    #[serde(default)]
    twist: Real,
    #[serde(default)]
    fluting: Real,
    #[serde(default)]
    phase: Real,
    #[serde(default)]
    limit_bends: bool,
    #[serde(default)]
    flatten: Real,
}

#[derive(Deserialize)]
#[serde(transparent)]
struct Ring(#[serde(deserialize_with = "value::bounded::<_,_,1024>")] Vec<Triple>);

#[derive(Default, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Caps {
    #[default]
    Fan,
    Strip,
    Closed,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Loft {
    #[serde(deserialize_with = "value::bounded::<_,_,4096>")]
    rings: Vec<Ring>,
    #[serde(default)]
    caps: Caps,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Lathe {
    #[serde(deserialize_with = "value::bounded::<_,_,1024>")]
    section: Vec<[Real; 2]>,
    #[serde(default = "torus_segments")]
    segments: u32,
}

fn repair_options<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<RepairOptions, D::Error> {
    use serde::de::Error;
    let mut allow = RepairOptions::default();
    for action in Vec::<String>::deserialize(d)? {
        let flag = match action.as_str() {
            "orient" => &mut allow.orient,
            "unused" => &mut allow.unused,
            "weld" => &mut allow.weld,
            "dedup" => &mut allow.dedup,
            _ => return Err(D::Error::custom("expected orient, unused, weld or dedup")),
        };
        if *flag {
            return Err(D::Error::custom("duplicate repair permission"));
        }
        *flag = true;
    }
    Ok(allow)
}

impl From<Shape> for Source {
    fn from(shape: Shape) -> Self {
        Self::Builtin(match shape {
            Shape::Box(size) => Primitive::Cuboid { size: size.0 },
            Shape::Cylinder(Object(p)) => Primitive::Cylinder {
                radius: p.radius.0,
                height: p.height.0,
                segments: p.segments,
            },
            Shape::Cone(Object(p)) => Primitive::Cone {
                radius: p.radius.0,
                height: p.height.0,
                top: p.top.0,
                segments: p.segments,
            },
            Shape::Sphere(Object(p)) => Primitive::Sphere {
                radius: p.radius.0,
                segments: p.segments,
                rings: p.rings,
            },
            Shape::Icosphere(Object(p)) => Primitive::Icosphere {
                radius: p.radius.0,
                level: p.level,
            },
            Shape::Capsule(Object(p)) => Primitive::Capsule {
                radius: p.radius.0,
                height: p.height.0,
                segments: p.segments,
                rings: p.rings,
            },
            Shape::Torus(Object(p)) => Primitive::Torus {
                major: p.major.0,
                minor: p.minor.0,
                segments: p.segments,
                rings: p.rings,
            },
            Shape::Pipe(Object(p)) => Primitive::Pipe {
                outer: p.outer.0,
                inner: p.inner.0,
                height: p.height.0,
                segments: p.segments,
            },
            Shape::Sweep(Object(s)) => {
                return Self::Profile(theo_geom::Profile::Sweep {
                    path: s.path.into_iter().map(|p| p.map(|v| v.0)).collect(),
                    segments: s.segments,
                    steps: s.steps,
                    twist: s.twist.0,
                    fluting: s.fluting.0,
                    phase: s.phase.0,
                    limit_bends: s.limit_bends,
                    flatten: s.flatten.0,
                });
            }
            Shape::Loft(Object(s)) => {
                return Self::Profile(theo_geom::Profile::Loft {
                    rings: s
                        .rings
                        .into_iter()
                        .map(|r| r.0.into_iter().map(|p| p.0).collect())
                        .collect(),
                    caps: match s.caps {
                        Caps::Fan => theo_geom::Caps::Fan,
                        Caps::Strip => theo_geom::Caps::Strip,
                        Caps::Closed => theo_geom::Caps::Closed,
                    },
                });
            }
            Shape::Lathe(Object(s)) => {
                return Self::Profile(theo_geom::Profile::Lathe {
                    section: s.section.into_iter().map(|p| p.map(|v| v.0)).collect(),
                    segments: s.segments,
                });
            }
            Shape::Mesh(Object(p)) => {
                let mesh = Mesh {
                    vertices: p.vertices.into_iter().map(|t| t.0).collect(),
                    triangles: p.triangles,
                };
                return if p.swarm {
                    Self::Swarm(mesh, p.repair)
                } else {
                    Self::Raw(mesh, p.repair)
                };
            }
        })
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum Op {
    Move(Triple),
    Rotate(Triple),
    Scale(Triple),
}

impl From<Op> for Transform {
    fn from(op: Op) -> Self {
        match op {
            Op::Move(v) => Self::Translate(v.0),
            Op::Rotate(v) => Self::Rotate(v.0),
            Op::Scale(v) => Self::Scale(v.0),
        }
    }
}

pub(crate) fn invalid(path: &str, e: &serde_json::Error) -> Diagnostic {
    let path: String = path.chars().take(128).collect();
    let short: String = e
        .to_string()
        .split(" at line ")
        .next()
        .unwrap_or_default()
        .chars()
        .take(128)
        .collect();
    Diagnostic::new(
        "json",
        json!({"path":path,"line":e.line(),"col":e.column(),"why":short}),
        e.to_string().chars().take(256).collect::<String>(),
    )
}

pub fn parse(input: &str) -> Result<Program> {
    let mut de = serde_json::Deserializer::from_str(input);
    let Object(doc): Object<Document> = serde_path_to_error::deserialize(&mut de)
        .map_err(|e| invalid(&e.path().to_string(), e.inner()))?;
    de.end().map_err(|e| invalid(".", &e))?;
    if doc.v != 1 {
        return Err(Diagnostic::new(
            "version",
            json!({"need":1}),
            "expected document version 1",
        ));
    }
    if doc.bevel.is_some() && doc.boolean.is_none() {
        return Err(Diagnostic::new(
            "json",
            json!({"path":"bevel","need":"boolean or part.bevel"}),
            "document bevel needs boolean",
        ));
    }
    let combine = doc.boolean.map(|op| Combine {
        op: match op {
            Operation::Union => BooleanOp::Union,
            Operation::Intersection => BooleanOp::Intersection,
            Operation::Difference => BooleanOp::Difference,
        },
        bevel: doc.bevel.map(Bevel::from),
    });
    let parts = doc
        .parts
        .into_iter()
        .map(|Object(p)| Plan {
            id: p.id,
            source: p.shape.into(),
            sculpt: p.sculpt.map(Into::into),
            splits: p.split,
            bevel: p.bevel.map(Bevel::from),
            ops: p.ops.into_iter().map(Transform::from).collect(),
        })
        .collect();
    Ok(Program {
        parts,
        combine,
        unit: 1.,
    })
}
