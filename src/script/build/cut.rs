//! Takes a box out of the parts drawn so far, for example the slabs of a
//! floor around a stair. The faces of the cut are closed.
use super::*;
use crate::model::{self, Program};
use theo_geom::{BooleanOp, BooleanResult, Primitive, Solid, Transform};

pub(in crate::script) fn solid(value: &Value) -> Result<Solid> {
    let mut part = value.clone();
    part["id"] = json!("cut");
    let program: Program = crate::document::parse(&json!({"v":1,"parts":[part]}).to_string())?;
    let scene = model::evaluate(program, None)?.scene;
    let part = scene.and_then(|s| s.parts().first().cloned());
    Ok(part.expect("one part").solid)
}
impl Body {
    /// `cut X,Y,Z W,D,H`: middle and size of the box, like those of `box`.
    pub(super) fn cut(&mut self, tail: &str, unit: Unit) -> Result<()> {
        let mut w = Words::parse(tail, unit)?;
        let (at, size) = (w.point()?, w.point()?);
        let angle = w.vector("angle", O)?;
        w.finish()?;
        positive(size.min_element())?;
        // A lid is cut without its chest.
        let still: Vec<_> = self.parts.drain(..self.from).collect();
        if self.parts.is_empty() {
            return Err(error("put cut after the shapes it cuts"));
        }
        let moves = [Transform::Rotate(angle), Transform::Translate(at)];
        let tool = |more: f64| {
            let size = size + Vec3::splat(more);
            let mesh = Primitive::Cuboid { size }.mesh();
            let mesh = mesh.and_then(|m| m.transformed(&moves));
            mesh.and_then(theo_geom::Mesh::validate)
                .map_err(Diagnostic::construction)
        };
        // Edges that nearly meet spoil a cut. One millimetre more helps.
        let tools = [tool(0.)?, tool(0.001)?, tool(0.004)?];
        let mut parts = Vec::with_capacity(self.parts.len());
        for piece in std::mem::take(&mut self.parts) {
            // Leaves and cloth are not solid enough for a clean cut.
            if piece.origin.nature == Nature::Soft {
                parts.push(piece);
                continue;
            }
            let body = solid(&piece.value)?;
            let fail = |why: &str| {
                let line = piece.origin.line;
                error(format!(
                    "cannot cut the {} part of line {line}: {why}",
                    piece.mat
                ))
            };
            let mut list = tools
                .iter()
                .filter_map(|t| body.boolean(BooleanOp::Difference, t).ok());
            let first = list.next().ok_or_else(|| fail("move the cut a little"))?;
            // A splinter cannot be saved, take the next box if there is one.
            let sound = |s: &BooleanResult| {
                let mut all = s.components().iter();
                all.all(|c| theo_io::check_part_f32(c.outer().solid()).is_ok())
            };
            let rest = if sound(&first) {
                first
            } else {
                list.find(sound).unwrap_or(first)
            };
            for c in rest.components() {
                if !c.cavities().is_empty() {
                    return Err(fail("the box lies inside it, let it reach the surface"));
                }
                let mesh = c.outer().solid().mesh();
                if mesh == body.mesh() {
                    parts.push(Piece {
                        mat: piece.mat.clone(),
                        value: piece.value.clone(),
                        origin: piece.origin,
                    });
                    continue;
                }
                let points: Vec<_> = mesh.vertices.iter().map(|p| p.to_array()).collect();
                let value =
                    json!({"shape":{"mesh":{"vertices":points,"triangles":mesh.triangles}}});
                self.bytes += value.to_string().len() + piece.mat.len() + 24;
                if self.bytes > crate::MAX_EXPANDED {
                    return Err(Diagnostic::limit("expanded_bytes", crate::MAX_EXPANDED));
                }
                parts.push(Piece {
                    mat: piece.mat.clone(),
                    value,
                    origin: Origin {
                        vine: None,
                        ..piece.origin
                    },
                });
            }
        }
        if parts.is_empty() {
            return Err(error(
                "the cut leaves nothing of the model, make it smaller",
            ));
        }
        if parts.len() > theo_io::MAX_PARTS * 64 {
            return Err(Diagnostic::limit("parts", theo_io::MAX_PARTS * 64));
        }
        self.parts = still;
        self.parts.append(&mut parts);
        Ok(())
    }
}
