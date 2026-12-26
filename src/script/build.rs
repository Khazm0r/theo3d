//! Parametric parts are ordinary, inspectable v1 commands. The existing
//! geometry engine still checks each part and enforces the triangle budget.
pub(in crate::script) mod barrier;
mod craft;
pub(in crate::script) mod cut;
mod forms;
pub(crate) mod garden;
mod masonry;
mod rock;
use super::{error, words::*};
use crate::{Diagnostic, Result};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};
use theo_geom::Vec3;
const O: Vec3 = Vec3::ZERO;
const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;
fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}
fn radial(a: f64) -> Vec3 {
    v(a.cos(), a.sin(), 0.)
}
fn rounded(x: f64) -> f64 {
    (x * 1_000_000.).round() / 1_000_000.
}
pub(super) fn point(p: Vec3) -> [f64; 3] {
    p.to_array().map(rounded)
}
fn circle(a: f64, z: f64, r: f64) -> Vec3 {
    radial(a) * r + Z * z
}

pub(super) struct Piece {
    pub mat: String,
    pub value: Value,
    pub origin: Origin,
}
/// Source line and command run of a part. All pieces of one procedural
/// lantern or wall share a unit. Each step of a repeat starts another one.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Origin {
    pub line: usize,
    pub unit: usize,
    pub nature: Nature,
    pub vine: Option<Vine>,
}
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Nature {
    Built,
    /// Loose stones do not need to fit together.
    Stone,
    /// Plants, ropes and fabric. They may weave through each other.
    Soft,
}
/// A swept stem, root or branch. Its mesh starts with rings of `sides`.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Vine {
    pub sides: usize,
    /// Climbers need a surface at most this far from their stem, in metres.
    pub hold: Option<f64>,
}
pub(super) struct Body {
    seed: u32,
    sequence: u32,
    bytes: usize,
    unit: usize,
    nature: Nature,
    pub parts: Vec<Piece>,
    /// First part of the latest section. A `cut` leaves those before it whole.
    pub from: usize,
    // Centre and approximate horizontal/vertical radii in model coordinates.
    rocks: Vec<(Vec3, f64, f64)>,
    falls: Vec<(Vec3, f64, f64)>,
    /// Coarser levels and collision boxes that shapes bring along.
    pub extra: barrier::Extra,
}
struct Builder<'a> {
    body: &'a mut Body,
    materials: &'a BTreeMap<String, Value>,
    line: usize,
    ops: Vec<Value>,
    rng: Rng,
}
fn shift(ops: &mut Vec<Value>, a: Vec3) {
    if a != O {
        ops.push(json!({"move":point(a)}))
    }
}
fn rotate(ops: &mut Vec<Value>, a: Vec3) {
    if a != O {
        ops.push(json!({"rotate":point(a)}))
    }
}
fn scale(ops: &mut Vec<Value>, a: Vec3) {
    if a != Vec3::ONE {
        ops.push(json!({"scale":point(a)}))
    }
}
fn palette<'a>(w: &mut Words<'a>) -> Result<&'a str> {
    let s = w.next("a material")?;
    if s.len() > 256 {
        return Err(error("palette too long"));
    }
    for id in s.split('/') {
        ident(id)?;
    }
    Ok(s)
}
impl Body {
    pub fn new(seed: u32) -> Self {
        Self {
            seed,
            sequence: 0,
            bytes: 0,
            unit: 0,
            nature: Nature::Built,
            parts: Vec::new(),
            rocks: vec![],
            falls: vec![],
            extra: barrier::Extra::default(),
            from: 0,
        }
    }
    pub fn add(
        &mut self,
        cmd: &str,
        tail: &str,
        line: usize,
        materials: &BTreeMap<String, Value>,
        unit: Unit,
    ) -> Result<()> {
        // Before the counter, so that a cut keeps the look of later parts.
        if cmd == "cut" {
            return self.cut(tail, unit);
        }
        self.sequence += 1;
        self.unit += 1;
        self.nature = match cmd {
            "boulder" | "spray" | "cavern" | "gorge" | "ridge" | "pool" | "bed" | "apron"
            | "downs" | "strata" | "columns" | "crust" | "plume" => Nature::Stone,
            "root" | "branch" | "fir" | "crown" | "fern" | "ivy" | "brook" | "fall" | "leaf"
            | "cascade" | "reeds" | "rope" | "cloth" | "banner" | "robe" | "snag" | "shrub"
            | "driftwood" => Nature::Soft,
            _ => Nature::Built,
        };
        if cmd == "part" {
            let (id, raw) = tail
                .split_once(char::is_whitespace)
                .ok_or_else(|| error("use part MAT {shape,ops,...}"))?;
            let value: Value = serde_json::from_str(raw).map_err(|e| error(e.to_string()))?;
            if !value.is_object() || value.get("id").is_some() {
                return Err(error("part expects a JSON object without id"));
            }
            let mut b = Builder {
                body: self,
                materials,
                line,
                ops: vec![],
                rng: Rng(0),
            };
            return b.raw(ident(id)?, value);
        }
        let mut w = Words::parse(tail, unit)?;
        let n = w.n("repeat", 1, 2048)?;
        let step = w.position("by", O)?;
        let at = w.position("at", O)?;
        let rot = w.vector("rot", O)?;
        let spin = w.opt("spin", 0.)?;
        let size = w.size("scale", 1.)?;
        let salt = match w.pop("seed") {
            Some(s) => s
                .parse::<u32>()
                .map_err(|_| error("expected unsigned seed"))?,
            None => seed(cmd, self.seed.wrapping_add(self.sequence)),
        };
        let mut b = Builder {
            body: self,
            materials,
            line,
            ops: Vec::new(),
            rng: Rng(salt),
        };
        for i in 0..n {
            b.body.unit += 1;
            b.ops.clear();
            scale(&mut b.ops, Vec3::splat(size));
            rotate(&mut b.ops, rot + Z * (spin * i as f64));
            shift(&mut b.ops, at + step * i as f64);
            let mut args = w.clone();
            match cmd {
                "arcade" | "stairs" | "paving" | "roof" | "bridge" | "wall" => {
                    b.masonry(cmd, &mut args)?
                }
                "root" | "fir" | "crown" | "fern" | "branch" | "ivy" | "brook" | "fall"
                | "boulder" | "pool" | "bed" | "cascade" | "reeds" | "apron" | "downs"
                | "strata" | "snag" | "shrub" | "driftwood" | "columns" | "crust" | "plume" => {
                    b.garden(cmd, &mut args)?
                }
                "bell" | "rope" | "banner" | "lantern" | "leaf" | "spray" | "cloth" | "robe" => {
                    b.craft(cmd, &mut args)?
                }
                "cavern" | "gorge" | "ridge" => b.rock(cmd, &mut args)?,
                "barrier" => b.barrier(&mut args)?,
                _ => b.form(cmd, &mut args)?,
            }
            args.finish()?;
        }
        Ok(())
    }
}
impl Builder<'_> {
    fn raw(&mut self, mat: &str, value: Value) -> Result<()> {
        if !self.materials.contains_key(mat) {
            return Err(error(format!("unknown material {mat}")));
        }
        if self.body.parts.len() >= theo_io::MAX_PARTS * 64 {
            return Err(Diagnostic::limit("parts", theo_io::MAX_PARTS * 64));
        }
        self.body.bytes += value.to_string().len() + mat.len() + 24;
        if self.body.bytes > crate::MAX_EXPANDED {
            return Err(Diagnostic::limit("expanded_bytes", crate::MAX_EXPANDED));
        }
        self.body.parts.push(Piece {
            mat: mat.into(),
            value,
            origin: Origin {
                line: self.line,
                unit: self.body.unit,
                nature: self.body.nature,
                vine: None,
            },
        });
        Ok(())
    }
    /// Remember the latest part as the stem of a plant.
    fn vine(&mut self, sides: usize, hold: Option<f64>) {
        // The uniform scale of the command comes first, if there is one.
        let size = self.ops.first().and_then(|op| op["scale"][0].as_f64());
        if let Some(part) = self.body.parts.last_mut() {
            part.origin.vine = Some(Vine {
                sides,
                hold: hold.map(|h| h * size.unwrap_or(1.)),
            });
        }
    }
    fn shape(
        &mut self,
        mat: &str,
        shape: Value,
        pos: Vec3,
        angles: Vec3,
        stretch: Vec3,
    ) -> Result<()> {
        let mut ops = vec![];
        scale(&mut ops, stretch);
        rotate(&mut ops, angles);
        shift(&mut ops, pos);
        ops.extend(self.ops.iter().cloned());
        let mut obj = json!({});
        obj["shape"] = shape;
        if !ops.is_empty() {
            obj["ops"] = Value::Array(ops);
        }
        self.raw(mat, obj)
    }
    fn solid(&mut self, m: &str, shape: Value, p: Vec3) -> Result<()> {
        self.shape(m, shape, p, O, Vec3::ONE)
    }
    fn block(&mut self, m: &str, p: Vec3, size: Vec3, r: Vec3) -> Result<()> {
        positive(size.min_element())?;
        self.shape(m, json!({"box":point(size)}), p, r, Vec3::ONE)
    }
    fn sphere(&mut self, m: &str, p: Vec3, radii: Vec3, angle: Vec3, n: usize) -> Result<()> {
        positive(radii.min_element())?;
        self.shape(
            m,
            json!({"sphere":{"radius":1,"segments":n,"rings":n.div_ceil(2)}}),
            p,
            angle,
            radii,
        )
    }
    fn rod(&mut self, m: &str, p: Vec3, q: Vec3, thick: f64, n: usize) -> Result<()> {
        self.tube(m, &[(p, thick), (q, thick)], n, 1, 0., 0.)
    }
    fn tube(
        &mut self,
        m: &str,
        pts: &[(Vec3, f64)],
        sides: usize,
        steps: usize,
        grooves: f64,
        twist: f64,
    ) -> Result<()> {
        let pts: Vec<_> = pts
            .iter()
            .map(|(p, r)| [rounded(p.x), rounded(p.y), rounded(p.z), rounded(*r)])
            .collect();
        self.solid(m,json!({"sweep":{"path":pts,"segments":sides,"steps":steps,"fluting":grooves,"twist":twist,"limit_bends":true}}),O)
    }
    fn loft(&mut self, m: &str, rings: &[Vec<Vec3>], caps: &str) -> Result<()> {
        let data: Vec<_> = rings
            .iter()
            .map(|row| row.iter().copied().map(point).collect::<Vec<_>>())
            .collect();
        self.solid(m, json!({"loft":{"rings":data,"caps":caps}}), O)
    }
    fn lathe(&mut self, m: &str, p: Vec3, pairs: &[[f64; 2]], sides: usize) -> Result<()> {
        let pairs: Vec<_> = pairs.iter().map(|s| s.map(rounded)).collect();
        self.solid(m, json!({"lathe":{"section":pairs,"segments":sides}}), p)
    }
    fn hoop(&mut self, m: &str, p: Vec3, r: f64, t: f64, n: usize) -> Result<()> {
        self.solid(
            m,
            json!({"torus":{"major":rounded(r),"minor":rounded(t),"segments":n,"rings":6}}),
            p,
        )
    }
}
