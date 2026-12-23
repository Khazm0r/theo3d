//! Stable error codes and short, structured witnesses. Full text is opt-in.
use serde_json::{Value, json};
use std::io;
use theo_geom::GeometryError;
use theo_io::ExportError;

#[derive(Debug)]
pub(crate) struct Diagnostic {
    pub status: u8,
    fields: Value,
    message: String,
}

pub(crate) type Result<T> = std::result::Result<T, Diagnostic>;

impl Diagnostic {
    pub(crate) fn field(&self, key: &str) -> &Value {
        &self.fields[key]
    }

    pub fn text(&self) -> &str {
        &self.message
    }

    pub fn new(code: &str, mut fields: Value, message: impl Into<String>) -> Self {
        fields["err"] = json!(code);
        Self {
            status: 2,
            fields,
            message: message.into(),
        }
    }

    pub fn syntax(at: usize, expected: &str) -> Self {
        Self::new(
            "syntax",
            json!({"at":at,"need":expected}),
            format!("expected {expected} at byte {at}"),
        )
    }

    pub fn detail(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.fields[key] = value.into();
        self
    }

    pub fn limit(resource: &str, limit: usize) -> Self {
        Self::new(
            "limit",
            json!({"resource":resource,"max":limit}),
            match advice(resource) {
                "" => format!("{resource} limit exceeded"),
                a => format!("{resource} limit exceeded, at most {limit}: {a}"),
            },
        )
    }

    pub fn geometry(part: usize, e: GeometryError) -> Self {
        use GeometryError::*;
        let (code, mut fields) = match &e {
            Parameter { field, rule } => ("param", json!({"field":field,"need":rule})),
            Limit { resource, limit } => ("limit", json!({"resource":resource,"max":limit})),
            Transform { op, rule } => ("transform", json!({"op":op,"need":rule})),
            Empty => ("empty", json!({})),
            Coordinate { vertex } => ("coordinate", json!({"vertex":vertex})),
            Index { face, index } => ("index", json!({"face":face,"index":index})),
            Degenerate { face } => ("degenerate", json!({"face":face})),
            MissingEdge { vertices } => ("edge", json!({"edge":vertices})),
            SplitPrecision { vertices } => ("split_precision", json!({"edge":vertices})),
            Construction { reason } => ("construction", json!({"why":reason})),
            Bevel {
                vertices,
                reason,
                max_exclusive,
            } => {
                let mut detail = json!({"edge":vertices,"why":reason});
                if let Some(limit) = max_exclusive {
                    detail["max_exclusive"] = json!(limit);
                }
                let code = match *reason {
                    "width" | "first" | "second" => "bevel_width",
                    "precision" => "bevel_precision",
                    _ => "bevel_edge",
                };
                (code, detail)
            }
            SculptMiss { stroke } => ("sculpt_miss", json!({"stroke":stroke})),
            NonOrientable { vertices } => ("non_orientable", json!({"edge":vertices})),
            Duplicate { faces } => ("duplicate_face", json!({"faces":faces})),
            Intersection { faces } => ("intersection", json!({"faces":faces})),
            Orientation { signed_volume } => ("orientation", json!({"volume":signed_volume})),
            Topology(t) => {
                let mut fields = json!({});
                for (key, n) in [
                    ("boundary", t.boundary_edges),
                    ("non_manifold_edges", t.non_manifold_edges),
                    ("winding", t.winding_conflicts),
                    ("unused", t.unused_vertices),
                    ("bad_fans", t.non_manifold_vertices.unwrap_or(0)),
                ] {
                    if n > 0 {
                        fields[key] = json!(n);
                    }
                }
                if t.components != 1 {
                    fields["components"] = json!(t.components);
                }
                if let Some(edge) = t.first_bad_edge {
                    fields["edge"] = json!(edge);
                }
                if let Some(v) = t.first_bad_vertex {
                    fields["vertex"] = json!(v);
                }
                ("topology", fields)
            }
            _ => ("geometry", json!({})),
        };
        fields["part"] = json!(part);
        Self::new(code, fields, e.to_string())
    }

    pub fn split(part: usize, split: usize, error: GeometryError) -> Self {
        let mut d = Self::geometry(part, error);
        d.fields["split"] = json!(split);
        d
    }

    pub fn construction(error: GeometryError) -> Self {
        let mut d = Self::geometry(0, error);
        d.fields.as_object_mut().unwrap().remove("part");
        d.fields["stage"] = json!("result");
        d
    }

    /// Per-part edits are made in input units. A result edit is made on
    /// transformed coordinates, so its width bound starts in meters.
    pub fn input_units(mut self, scale: f64) -> Self {
        let Some(mut bound) = self.fields["max_exclusive"].as_f64() else {
            return self;
        };
        let unit = match scale {
            0.001 => "mm",
            0.01 => "cm",
            _ => return self,
        };
        if self.fields["stage"] == "result" {
            bound /= scale;
        }
        self.fields["max_exclusive"] = json!(bound);
        self.fields["unit"] = json!(unit);
        self.message = format!("bevel width must be positive and below {bound} {unit}");
        self
    }

    pub fn render(mut self, verbose: bool) -> Value {
        if verbose {
            self.fields["message"] = json!(self.message);
        }
        self.fields
    }
}

impl From<io::Error> for Diagnostic {
    fn from(e: io::Error) -> Self {
        let mut d = Self::new(
            "io",
            json!({"kind":format!("{:?}",e.kind())}),
            e.to_string(),
        );
        d.status = 3;
        d
    }
}

impl From<ExportError> for Diagnostic {
    fn from(e: ExportError) -> Self {
        use ExportError::*;
        if let Io(source) = e {
            return source.into();
        }
        let (code, fields) = match &e {
            EmptyResult => ("empty_result", json!({"try":"omit -o"})),
            Touching => ("touching", json!({"try":"separate or overlap the solids"})),
            InvalidName { part } => ("id", json!({"part":part})),
            DuplicateName { part } => ("duplicate_id", json!({"part":part})),
            PartCount => ("parts", json!({"min":1,"max":theo_io::MAX_PARTS})),
            Precision { part, .. } => ("precision", json!({"part":part,"try":"recenter or obj"})),
            Budget(why) => ("limit", json!({"reason":why.to_string()})),
            _ => ("export", json!({})),
        };
        Self::new(code, fields, e.to_string())
    }
}

impl From<theo_render::Error> for Diagnostic {
    fn from(e: theo_render::Error) -> Self {
        use theo_render::Error::*;
        match e {
            Io(io) => io.into(),
            Export(error) => error.into(),
            Limit { resource, max } => Self::limit(resource, max),
            Invalid { path, why } if path == "device" => {
                Self::new("device", json!({"path":path}), why)
            }
            Invalid { path, why } if path.starts_with("atlas") || path == "texture_size" => {
                Self::new("texture", json!({"path":path}), why)
            }
            Invalid { path, why } => Self::new("look", json!({"path":path}), why),
            Syntax {
                path,
                line,
                column,
                why,
            } => {
                let mut fields = json!({"path":path});
                if line > 0 && column > 0 {
                    fields["line"] = json!(line);
                    fields["col"] = json!(column);
                }
                Self::new("look", fields, why)
            }
            _ => Self::new("render", json!({}), e.to_string()),
        }
    }
}

/// The usual way out for limits that a large world can reach.
fn advice(resource: &str) -> &'static str {
    match resource {
        "colliders" => {
            "furniture and decoration rarely need collision, lower colliders= on models that are placed often"
        }
        "instances" => "use fewer or larger pieces in rows and scatter, or split the world",
        "prototypes" => "give rooms of one style the same size, lower variants= or split the world",
        "expanded_bytes" | "expanded_script_bytes" | "shape_bytes" => {
            "use quality standard, build repeated things once and place them with put, or split the world"
        }
        "world_triangles" | "world_mesh_bytes" => {
            "use quality standard or lower sides= and cells= of the largest models. In buildings use fewer room sizes, equal rooms share their models"
        }
        "expanded_triangles" => "place the models with the most triangles less often",
        "materials" => "reuse materials, rooms of one style share theirs",
        "chunks" | "batches" => "use a larger chunk= or split the world",
        _ => "",
    }
}
