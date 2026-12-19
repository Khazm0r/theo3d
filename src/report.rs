//! Keep checked measurements, not meshes or pre-serialized reports, between
//! edits. A single requested metric should cost only its JSON payload.
use crate::diagnostic::{Diagnostic, Result};
use crate::model::SetStats;
use serde_json::{Value, json};
use theo_geom::{BooleanOp, Bounds, ChamferEdge, Contact, Metrics, RepairLog, ResultKind, Size};
use theo_io::{Scene, ShellRole};

const EDGE_QUERY_LIMIT: usize = 4096;

fn name(op: BooleanOp) -> &'static str {
    match op {
        BooleanOp::Union => "union",
        BooleanOp::Intersection => "intersection",
        BooleanOp::Difference => "difference",
    }
}
fn contact(c: Contact) -> &'static str {
    use Contact::*;
    match c {
        Identical => "identical",
        Disjoint => "disjoint",
        Inside => "inside",
        Around => "around",
        Point => "point",
        Edge => "edge",
        Face => "face",
        Overlap => "overlap",
    }
}
fn kind(k: ResultKind) -> &'static str {
    use ResultKind::*;
    match k {
        Empty => "empty",
        Single => "single",
        Separate => "separate",
        Cavity => "cavity",
        Touching => "touching",
    }
}

pub fn success(set: Option<SetStats>, repairs: &[(usize, RepairLog)]) -> Value {
    let mut value = json!({"ok":true});
    if let Some(s) = set {
        value["kind"] = json!(kind(s.kind));
        value["contact"] = json!(contact(s.contact));
    }
    if !repairs.is_empty() {
        value["fix"] = json!(repairs.iter().map(|(_, r)| r.changes()).sum::<usize>());
    }
    value
}

pub struct Snapshot {
    parts: Vec<(String, Metrics)>,
    repairs: Vec<(usize, RepairLog)>,
    size: Size,
    bounds: Option<Bounds>,
    set: Option<SetStats>,
    roles: Vec<Option<ShellRole>>,
    edges: Option<Vec<[u32; 2]>>,
    chamfers: Option<Vec<ChamferEdge>>,
}

fn bounds(b: Bounds) -> Value {
    json!([b.min.to_array(), b.max.to_array()])
}

impl Snapshot {
    pub fn of(
        scene: Option<&Scene>,
        repairs: Vec<(usize, RepairLog)>,
        set: Option<SetStats>,
        include_edges: bool,
    ) -> Self {
        let parts = scene.map_or(&[][..], Scene::parts);
        let (edges, chamfers) = match parts {
            [p] if include_edges && p.solid.metrics().size.triangles <= EDGE_QUERY_LIMIT => {
                (Some(p.solid.bevel_edges()), Some(p.solid.chamfer_edges()))
            }
            _ => (None, None),
        };
        Self {
            repairs,
            set,
            edges,
            chamfers,
            roles: (0..parts.len())
                .map(|i| scene.and_then(|s| s.role(i)))
                .collect(),
            size: scene.map(Scene::size).unwrap_or_default(),
            bounds: scene.map(Scene::bounds),
            parts: parts
                .iter()
                .map(|p| (p.id.clone(), *p.solid.metrics()))
                .collect(),
        }
    }

    pub fn full(&self) -> Value {
        let mut parts: Vec<_> = self
            .parts
            .iter()
            .map(|(id, m)| {
                json!({
                    "id":id,"vertices":m.size.vertices,"triangles":m.size.triangles,
                    "genus":m.genus,"area":m.area,"volume":m.volume,
                    "bounds":bounds(m.bounds),
                })
            })
            .collect();
        let mut result = json!({"ok":true});
        if let Some(s) = self.set {
            for (p, role) in parts.iter_mut().zip(&self.roles) {
                p["role"] = json!(if role.is_some_and(|r| r.cavity) {
                    "cavity"
                } else {
                    "outer"
                });
                p["component"] = json!(role.map_or(0, |r| r.component));
            }
            result = json!({"ok":true,"boolean":name(s.op),"kind":kind(s.kind),"contact":contact(s.contact),
                "components":s.components,"shells":parts.len(),"cavities":parts.len()-s.components,
                "bounds":self.bounds.map(bounds),"volume":s.volume,"area":s.area,"exterior_area":s.exterior});
            if !self.repairs.is_empty() {
                result["input_repairs"] = Value::Array(
                    self.repairs
                        .iter()
                        .map(|(i, r)| json!({"part":i,"repair":repair_log(r)}))
                        .collect(),
                );
            }
        } else {
            for (i, log) in &self.repairs {
                parts[*i]["repair"] = repair_log(log);
            }
        }
        result["parts"] = Value::Array(parts);
        result
    }

    /// Do not imply that a collection of possibly intersecting shells
    /// has the area, volume or genus of their union.
    pub fn select(&self, key: &str) -> Result<Value> {
        let (part, field) = match key.split_once('.') {
            Some((id, field)) => {
                let index = self
                    .parts
                    .iter()
                    .position(|(name, _)| name == id)
                    .ok_or_else(|| {
                        Diagnostic::new("unknown_id", json!({}), "no part with this id")
                    })?;
                (Some(index), field)
            }
            None => (None, key),
        };
        if part.is_none() {
            if matches!(field, "edges" | "chamfers") {
                if self.parts.len() != 1 {
                    return Err(Diagnostic::new(
                        "metric",
                        json!({"need":"one shell"}),
                        "edge query requires one shell",
                    ));
                }
                if field == "chamfers" {
                    let candidates = self.chamfers.as_ref().ok_or_else(|| {
                        Diagnostic::limit("edge query triangles", EDGE_QUERY_LIMIT)
                    })?;
                    return Ok(Value::Array(candidates.iter().map(|e|
                        json!({"edge":e.vertices,"max_exclusive":e.max_exclusive,"degrees":e.interior_degrees})
                    ).collect()));
                }
                return self
                    .edges
                    .as_ref()
                    .map(|v| json!(v))
                    .ok_or_else(|| Diagnostic::limit("edge query triangles", EDGE_QUERY_LIMIT));
            }
            if let Some(s) = self.set {
                match field {
                    "kind" => return Ok(json!(kind(s.kind))),
                    "contact" => return Ok(json!(contact(s.contact))),
                    "components" => return Ok(json!(s.components)),
                    "shells" => return Ok(json!(self.parts.len())),
                    "cavities" => return Ok(json!(self.parts.len() - s.components)),
                    "exterior" => return Ok(json!(s.exterior)),
                    "v" => return Ok(json!(s.volume)),
                    "a" => return Ok(json!(s.area)),
                    _ => {}
                }
            }
        }
        if field == "fix" {
            if self.set.is_some() && part.is_some() {
                return Err(Diagnostic::new(
                    "metric",
                    json!({"need":"fix"}),
                    "repairs refer to input parts",
                ));
            }
            return Ok(json!(
                self.repairs
                    .iter()
                    .filter(|(i, _)| part.is_none_or(|index| index == *i))
                    .map(|(_, r)| r.changes())
                    .sum::<usize>()
            ));
        }
        let part = part.map(|i| &self.parts[i].1);
        let size = part.map_or(self.size, |m| m.size);
        Ok(match field {
            "p" if part.is_none() => json!(self.parts.len()),
            "t" => json!(size.triangles),
            "n" => json!(size.vertices),
            "b" => part
                .map(|m| m.bounds)
                .or(self.bounds)
                .map_or(Value::Null, bounds),
            "g" | "a" | "v" => {
                let m = match (part, self.parts.as_slice()) {
                    (Some(m), _) | (None, [(_, m)]) => m,
                    _ => {
                        return Err(Diagnostic::new(
                            "metric",
                            json!({"need":"id.field"}),
                            "select one part",
                        ));
                    }
                };
                match field {
                    "g" => json!(m.genus),
                    "a" => json!(m.area),
                    _ => json!(m.volume),
                }
            }
            _ => {
                return Err(Diagnostic::new(
                    "metric",
                    json!({"need":"theo spec stats"}),
                    "unsupported metric",
                ));
            }
        })
    }
}

fn repair_log(r: &RepairLog) -> Value {
    let mut detail = json!({"max_move":0,"dv":r.volume_delta});
    if !r.welded.is_empty() {
        detail["weld"] = json!(r.welded);
    }
    if !r.duplicates.is_empty() {
        detail["dedup"] = json!(r.duplicates);
    }
    if !r.unused.is_empty() {
        detail["unused"] = json!(r.unused);
    }
    if !r.flipped.is_empty() {
        detail["orient"] = json!(r.flipped);
    }
    detail
}
