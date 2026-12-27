//! Plain triangles out of joined meshes and back, for models that are put
//! together from many others. Positions are in metres with Z up.
use super::super::Group;
use super::JoinedMesh;
use std::collections::HashMap;
use theo_geom::Quick;

/// One triangle with the number of its material in a `Swatches`.
#[derive(Clone, Copy)]
pub struct Face {
    pub material: usize,
    pub corners: [[f32; 3]; 3],
    pub normals: [[f32; 3]; 3],
    /// Number of the body, read by the surface shader of a game engine.
    pub body: f32,
}

/// Materials of several meshes, each one once.
#[derive(Default)]
pub struct Swatches {
    known: HashMap<String, usize>,
    pub(super) materials: Vec<serde_json::Value>,
    pub(super) effects: Vec<crate::optics::Effects>,
    marked: Vec<bool>,
}

impl Swatches {
    /// Linear base colour of a material.
    pub fn color(&self, material: usize) -> [f32; 3] {
        let base = &self.materials[material]["pbrMetallicRoughness"]["baseColorFactor"];
        [0, 1, 2].map(|i| base[i].as_f64().unwrap_or(1.) as f32)
    }
}

impl Swatches {
    /// Whether the shader of a game engine moves it, as wind and waves do.
    pub fn moves(&self, material: usize) -> bool {
        self.effects[material].optics.water
            || (self.materials[material]["name"].as_str()).is_some_and(|n| n.starts_with("Sway"))
    }
    /// Whether light passes through it, so that it casts no shadow.
    pub fn clear(&self, material: usize) -> bool {
        self.effects[material].optics.glass.is_some()
            || self.materials[material]["alphaMode"] == "BLEND"
    }
}

pub(super) const RECORD: usize = 24;
/// Triangles of one material and the numbers of their corners so far.
type Growing = (Group, HashMap<[u32; 10], u32, Quick>);

fn number(data: &[u8], at: usize) -> f32 {
    f32::from_le_bytes(data[at..at + 4].try_into().unwrap())
}
fn up([x, y, z]: [f32; 3]) -> [f32; 3] {
    [x, -z, y]
}
pub(super) fn engine([x, y, z]: [f32; 3]) -> [f32; 3] {
    [x, z, -y]
}

impl JoinedMesh {
    /// All triangles without their materials, whatever pictures they have.
    pub fn form(&self) -> Vec<Face> {
        let mut all = vec![];
        for (_, g) in &self.groups {
            let corner = |i: u32| {
                let at = i as usize * g.stride;
                up([0, 4, 8].map(|k| number(&g.data, at + k)))
            };
            all.extend(g.indices.chunks_exact(3).map(|t| Face {
                material: 0,
                corners: [t[0], t[1], t[2]].map(corner),
                normals: [[0.; 3]; 3],
                body: 0.,
            }));
        }
        all
    }
    /// All triangles, or `None` where pictures belong to the surface.
    pub fn faces(&self, palette: &mut Swatches) -> Option<Vec<Face>> {
        if !self.pngs.is_empty() || self.surface_tiles.is_some() || self.normal_map.is_some() {
            return None;
        }
        let mut all = vec![];
        for (m, g) in &self.groups {
            let plain = g.stride - if g.marked { 16 } else { 0 };
            if plain != RECORD {
                return None;
            }
            let key = format!("{} {}", g.marked, self.materials[*m]);
            let next = palette.materials.len();
            let material = *palette.known.entry(key).or_insert(next);
            if material == next {
                palette.materials.push(self.materials[*m].clone());
                palette.effects.push(self.effects[*m].clone());
                palette.marked.push(g.marked);
            }
            let vector = |i: u32, from: usize| {
                let at = i as usize * g.stride + from;
                up([0, 4, 8].map(|k| number(&g.data, at + k)))
            };
            for t in g.indices.chunks_exact(3) {
                let t = [t[0], t[1], t[2]];
                all.push(Face {
                    material,
                    corners: t.map(|i| vector(i, 0)),
                    normals: t.map(|i| vector(i, 12)),
                    body: if g.marked {
                        number(&g.data, t[0] as usize * g.stride + RECORD + 12)
                    } else {
                        0.
                    },
                });
            }
        }
        Some(all)
    }
    /// One mesh out of triangles. Their edges carry no marks.
    pub fn from_faces(palette: &Swatches, faces: &[Face]) -> Self {
        let mut groups: Vec<Option<Growing>> = palette.materials.iter().map(|_| None).collect();
        for f in faces {
            let marked = palette.marked[f.material];
            let (g, known) = groups[f.material].get_or_insert_with(|| {
                let mut g = Group::new();
                g.stride = RECORD + if marked { 16 } else { 0 };
                g.marked = marked;
                g.min = [f32::INFINITY; 3];
                g.max = [f32::NEG_INFINITY; 3];
                (g, HashMap::default())
            });
            for (p, n) in f.corners.iter().zip(&f.normals) {
                let p = engine(*p);
                let [x, y, z] = engine(*n);
                let own = [p[0], p[1], p[2], x, y, z].map(|v| v + 0.);
                let mut record = [0; 10];
                let marks = [9., 9., 9., f.body];
                let all = own.into_iter().chain(marks.into_iter().filter(|_| marked));
                for (to, v) in record.iter_mut().zip(all) {
                    *to = v.to_bits();
                }
                let next = known.len() as u32;
                let i = *known.entry(record).or_insert_with_key(|r| {
                    let words = r[..g.stride / 4].iter();
                    g.data.extend(words.flat_map(|v| v.to_le_bytes()));
                    next
                });
                g.indices.push(i);
                for k in 0..3 {
                    g.min[k] = g.min[k].min(p[k]);
                    g.max[k] = g.max[k].max(p[k]);
                }
            }
        }
        // Only the materials in use, so that nothing else reaches the file.
        let mut mesh = Self {
            effects: vec![],
            groups: vec![],
            materials: vec![],
            pngs: vec![],
            clamp: false,
            spread: false,
            misses: [0; 2],
            rmse: 0.,
            normal_map: None,
            surface_tiles: None,
        };
        for (i, g) in groups.into_iter().enumerate() {
            let Some((g, _)) = g else { continue };
            mesh.groups.push((mesh.materials.len(), g));
            mesh.materials.push(palette.materials[i].clone());
            mesh.effects.push(palette.effects[i].clone());
        }
        mesh.optimize();
        mesh
    }
    /// Triangles that only cast a shadow: one surface with two sides, whose
    /// corners share a normal, so that each place is stored once.
    pub fn shade(corners: impl IntoIterator<Item = [[f32; 3]; 3]>) -> Self {
        let mut palette = Swatches::default();
        palette
            .materials
            .push(serde_json::json!({"name":"ThShade","doubleSided":true}));
        palette.effects.push(Default::default());
        palette.marked.push(false);
        let faces = corners.into_iter().map(|corners| Face {
            material: 0,
            corners,
            normals: [[0., 0., 1.]; 3],
            body: 0.,
        });
        Self::from_faces(&palette, &faces.collect::<Vec<_>>())
    }
    /// Add the surfaces of a mesh without pictures behind those of this one.
    pub fn append(&mut self, other: Self) {
        debug_assert!(other.pngs.is_empty() && other.surface_tiles.is_none());
        let first = self.materials.len();
        self.materials.extend(other.materials);
        self.effects.extend(other.effects);
        let groups = other.groups.into_iter();
        self.groups.extend(groups.map(|(m, g)| (m + first, g)));
        for (a, b) in self.misses.iter_mut().zip(other.misses) {
            *a += b;
        }
    }
    pub fn triangles(&self) -> usize {
        self.groups.iter().map(|(_, g)| g.indices.len() / 3).sum()
    }
}
