//! Takes a box out of the parts drawn so far, for example the slabs of a
//! floor around a stair. The faces of the cut are closed.
use super::*;
use crate::model::{self, Program};
use theo_geom::{BooleanOp, Primitive, Solid, Transform};

fn solid(value: &Value) -> Result<Solid> {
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
        if self.parts.is_empty() {
            return Err(error("put cut after the shapes it cuts"));
        }
        let tool = Primitive::Cuboid { size };
        let moves = [Transform::Rotate(angle), Transform::Translate(at)];
        let tool = tool.mesh().and_then(|m| m.transformed(&moves));
        let tool = tool
            .and_then(theo_geom::Mesh::validate)
            .map_err(Diagnostic::construction)?;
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
            let rest = body
                .boolean(BooleanOp::Difference, &tool)
                .map_err(|_| fail("move the cut a little"))?;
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
        self.parts = parts;
        Ok(())
    }
}
