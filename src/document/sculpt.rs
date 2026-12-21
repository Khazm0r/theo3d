//! Strict v1 input. Keep the geometry crate independent of the wire format.
use super::{
    provided,
    value::{Real, Triple},
};
use serde::Deserialize;
use theo_geom::{Brush, Falloff, Mirror, Sculpt, Stroke};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Stack {
    #[serde(default)]
    subdivide: u32,
    #[serde(default)]
    relax: Real,
    #[serde(default, deserialize_with = "super::value::objects::<_,_,256>")]
    strokes: Vec<Mark>,
}

#[derive(Deserialize)]
#[serde(remote = "Brush", rename_all = "snake_case")]
enum Kind {
    Draw,
    Inflate,
    Grab,
    Smooth,
    Flatten,
    Pinch,
    Crease,
    Mask,
}

#[derive(Deserialize)]
#[serde(remote = "Falloff", rename_all = "snake_case")]
enum Curve {
    Linear,
    Smooth,
    Sharp,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Axis {
    X,
    Y,
    Z,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Mark {
    #[serde(with = "Kind")]
    brush: Brush,
    #[serde(deserialize_with = "super::value::bounded::<_,_,256>")]
    path: Vec<Triple>,
    radius: Real,
    strength: Real,
    #[serde(default, deserialize_with = "provided")]
    normal: Option<Triple>,
    #[serde(default, deserialize_with = "provided")]
    delta: Option<Triple>,
    #[serde(default, with = "Curve")]
    falloff: Falloff,
    #[serde(default, deserialize_with = "provided")]
    mirror: Option<Axis>,
}

impl From<Stack> for Sculpt {
    fn from(stack: Stack) -> Self {
        Self {
            subdivide: stack.subdivide,
            relax: stack.relax.0,
            strokes: stack
                .strokes
                .into_iter()
                .map(|m| Stroke {
                    brush: m.brush,
                    path: m.path.into_iter().map(|v| v.0).collect(),
                    radius: m.radius.0,
                    strength: m.strength.0,
                    normal: m.normal.map(|v| v.0),
                    delta: m.delta.map(|v| v.0),
                    falloff: m.falloff,
                    mirror: m.mirror.map(|axis| match axis {
                        Axis::X => Mirror::X,
                        Axis::Y => Mirror::Y,
                        Axis::Z => Mirror::Z,
                    }),
                })
                .collect(),
        }
    }
}
