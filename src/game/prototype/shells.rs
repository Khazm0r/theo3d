//! Models out of hundreds of separate stones. One solid may be a single shell
//! and a model has few parts, so the stones go straight into the mesh.
use super::{Catalog, Diagnostic, EXPANDED, Level, Model, PAYLOAD, Result, STORED};
use crate::generate::paving::{Heap, Palette, Shell};
use serde_json::{Value, json};
use theo_geom::{Bounds, MAX_TRIANGLES, Vec3};
use theo_io::Scene;
use theo_render::{Face, GameMaterials, JoinedMesh, Look, Swatches};

/// Edges sharper than this stay sharp, as a cosine.
const CREASE: f64 = 0.6;

/// The stones of a model from a distance on.
#[derive(Debug)]
pub(crate) struct Course {
    pub distance: f64,
    pub heap: Heap,
    pub palette: Palette,
}

fn scene(doc: &Value) -> Result<Scene> {
    let built = crate::build_with_limit(&doc.to_string(), Some(MAX_TRIANGLES), None)?.0;
    Ok(built.scene.ok_or(theo_io::ExportError::EmptyResult)?)
}
fn joined((doc, look): &(Value, Value)) -> Result<(Scene, JoinedMesh)> {
    let scene = scene(doc)?;
    let look = Look::parse(&look.to_string())?;
    let mesh = GameMaterials::new(&scene, &look, None, None)?.join(&scene)?;
    Ok((scene, mesh))
}

/// Triangles with normals that follow round edges and stop at sharp ones.
fn faces(material: usize, s: &Shell, out: &mut Vec<Face>) {
    let normal = |f: &[u32; 3]| {
        let [a, b, c] = f.map(|i| s.points[i as usize]);
        (b - a).cross(c - a)
    };
    let flat: Vec<Vec3> = s.faces.iter().map(normal).collect();
    let mut around = vec![vec![]; s.points.len()];
    for (k, f) in s.faces.iter().enumerate() {
        for &i in f {
            around[i as usize].push(k);
        }
    }
    for (f, n) in s.faces.iter().zip(&flat) {
        let Some(own) = n.try_normalize() else {
            continue;
        };
        let normals = f.map(|i| {
            let near = around[i as usize].iter().map(|k| flat[*k]);
            let sum: Vec3 = near.filter(|m| m.dot(own) >= CREASE * m.length()).sum();
            sum.try_normalize().unwrap_or(own).as_vec3().to_array()
        });
        out.push(Face {
            material,
            corners: f.map(|i| s.points[i as usize].as_vec3().to_array()),
            normals,
            body: 0.5,
        });
    }
}

fn mesh(c: &Course) -> Result<(Option<Scene>, JoinedMesh)> {
    let shells = c.heap.shells();
    let mut stones = None;
    if !shells.is_empty() {
        // One small body per material carries its settings into the mesh.
        let (_, sample) = joined(&c.palette.samples(&shells))?;
        let mut palette = Swatches::default();
        let known = sample.faces(&mut palette).unwrap_or_default();
        let mut all = vec![];
        for (k, s) in shells.iter().enumerate() {
            let at = |f: &&Face| (f.corners[0][0] / 10.).round() as usize == k;
            let material = known.iter().find(at).map_or(0, |f| f.material);
            faces(material, s, &mut all);
        }
        stones = Some(JoinedMesh::from_faces(&palette, &all));
    }
    let Some(solid) = c.heap.solid(&c.palette) else {
        let mesh = stones.ok_or(theo_io::ExportError::EmptyResult)?;
        return Ok((None, mesh));
    };
    let (scene, mut whole) = joined(&solid)?;
    if let Some(stones) = stones {
        whole.append(stones);
    }
    Ok((Some(scene), whole))
}

impl Catalog {
    pub(super) fn courses(
        &mut self,
        list: &[Course],
        index: usize,
        copies: usize,
    ) -> Result<Model> {
        let mut levels: Vec<Level> = vec![];
        let mut source = None;
        for (i, c) in list.iter().enumerate() {
            let (scene, mesh) = mesh(c)?;
            let n = mesh.triangles();
            if i == 0 {
                source = scene;
                self.expanded += (n * copies) as u64;
                if self.expanded > EXPANDED {
                    return Err(Diagnostic::limit("expanded_triangles", EXPANDED as usize));
                }
            }
            self.triangles += n;
            self.bytes += mesh.payload();
            if self.triangles > STORED {
                return Err(Diagnostic::limit("world_triangles", STORED));
            }
            if self.bytes > PAYLOAD {
                return Err(Diagnostic::limit("world_mesh_bytes", PAYLOAD));
            }
            let name = format!("P{index:03}L{i}");
            let mut report = mesh.report();
            report["name"] = json!(name);
            report["cap"] = json!(n);
            report["distance"] = json!(c.distance as f32);
            levels.push(Level {
                mesh: self.library.insert(name, mesh),
                distance: c.distance as f32,
                triangles: n,
                report,
            });
        }
        let points = list.iter().flat_map(|c| c.heap.points());
        let whole = Bounds {
            min: Vec3::INFINITY,
            max: Vec3::NEG_INFINITY,
        };
        let bounds = points.fold(whole, |b, p| Bounds {
            min: b.min.min(p),
            max: b.max.max(p),
        });
        // Checks look at one plain body in its place.
        let source = match source {
            Some(s) => s,
            None => {
                let (mid, size) = ((bounds.min + bounds.max) * 0.5, bounds.max - bounds.min);
                scene(
                    &json!({"v":1,"parts":[{"id":"stones","shape":{"box":size.to_array()},
                    "ops":[{"move":mid.to_array()}]}]}),
                )?
            }
        };
        Ok(Model {
            levels,
            bounds,
            parts: 1,
            boxes: vec![],
            ramp: false,
            wind: false,
            hull: false,
            terrain: None,
            source: std::sync::Arc::new(source),
            hints: crate::hints::Memory::default(),
        })
    }
}
