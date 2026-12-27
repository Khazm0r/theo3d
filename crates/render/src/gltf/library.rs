//! Shared world geometry. Only materials with matching bindings can share a
//! primitive. Selected scenes do not store invisible levels or their images.
mod cache;
mod faces;
mod loose;
mod paint;
mod preview;
use super::{Buffer, Error, Format, Group, Result, Value, Write, json, write_gltf_container};
pub use faces::{Face, Swatches};
pub use loose::Loose;
pub use preview::{Contact, Probe};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use theo_geom::Quick;

/// An already validated level of one prototype. Each surface is a separate
/// indexed triangle list containing one or more original parts.
pub struct JoinedMesh {
    pub(super) effects: Vec<crate::optics::Effects>,
    pub(super) groups: Vec<(usize, Group)>,
    pub(super) materials: Vec<Value>,
    pub(super) pngs: Vec<(String, Vec<u8>)>,
    pub(super) clamp: bool,
    /// One picture over the whole mesh, with mipmaps but without repeats.
    pub(super) spread: bool,
    pub(super) misses: [usize; 2],
    pub(super) rmse: f64,
    pub(super) normal_map: Option<Value>,
    // Export-only PBR tiles. Keep the unshaded substrate for native previews.
    pub(super) surface_tiles: Option<[Vec<u8>; 2]>,
}
impl JoinedMesh {
    pub(super) fn optimize(&mut self) {
        for (_, g) in &mut self.groups {
            let [a, b] = cache::optimize(g);
            self.misses[0] += a;
            self.misses[1] += b;
        }
    }
    /// The two counters simulate a 16-entry LRU post-transform vertex cache.
    pub fn report(&self) -> Value {
        let mut vertices = 0;
        let mut triangles = 0;
        let mut attrs = 0;
        let mut indices = 0;
        let mut bindings = vec![];
        for (m, g) in &self.groups {
            let n = g.data.len() / g.stride;
            vertices += n;
            triangles += g.indices.len() / 3;
            attrs += g.data.len();
            indices += g.indices.len() * if n <= u16::MAX as usize { 2 } else { 4 };
            bindings
                .push(json!({"material":self.materials[*m]["name"],"triangles":g.indices.len()/3}));
        }
        let mut images: usize = self.pngs.iter().map(|(_, png)| png.len()).sum();
        if let Some([color, mr]) = &self.surface_tiles {
            images = images - self.pngs[0].1.len() + color.len() + mr.len();
        }
        let mut info = json!({"vertices":vertices,"triangles":triangles,"vertex_bytes":attrs,"index_bytes":indices,
            "image_bytes":images,"surfaces":bindings,"lru16_before":self.misses[0],"lru16_after":self.misses[1],"color_rmse":self.rmse});
        if self.surface_tiles.is_some() {
            info["baked_surface"] = json!(["baseColor", "metallicRoughness", "normal"]);
        }
        if let Some(map) = &self.normal_map {
            info["normal_map"] = map.clone();
        }
        info
    }
    /// A fingerprint of all corners and triangles, without their surfaces.
    pub fn outline(&self) -> u128 {
        let mut print = theo_geom::Print::default();
        for (_, g) in &self.groups {
            print.word(g.data.len() as u64);
            for v in g.data.chunks_exact(g.stride) {
                let [x, y, z] = [0, 4, 8].map(|i| {
                    let bits: [u8; 4] = v[i..i + 4].try_into().unwrap();
                    u64::from(u32::from_le_bytes(bits))
                });
                print.word(x << 32 | y);
                print.word(z);
            }
            print.word(g.indices.len() as u64);
            for t in g.indices.chunks_exact(3) {
                print.word(u64::from(t[0]) << 32 | u64::from(t[1]));
                print.word(u64::from(t[2]));
            }
        }
        print.finish()
    }
    /// Raw vertex records, u32 working indices, and encoded texture payloads.
    pub fn payload(&self) -> usize {
        self.groups
            .iter()
            .map(|(_, g)| g.data.len() + 4 * g.indices.len())
            .sum::<usize>()
            + self.pngs.iter().map(|(_, p)| p.len()).sum::<usize>()
            + self
                .surface_tiles
                .as_ref()
                .map_or(0, |[a, b]| a.len() + b.len())
    }
}

/// A placement expressed in Theo metres (Z up), with a positive uniform scale.
pub struct LayoutNode {
    pub name: String,
    /// Stable one-based placement id, also used by the ID image pass.
    pub object_id: u32,
    pub mesh: usize,
    pub position: [f32; 3],
    pub degrees: f32,
    pub scale: f32,
}
/// An identity parent with one child per placement.
pub struct LayoutGroup {
    pub name: String,
    pub nodes: Vec<LayoutNode>,
}

/// A set of resource meshes reusable by many instances and camera snapshots.
#[derive(Default)]
pub struct Library {
    meshes: Vec<(String, Arc<JoinedMesh>)>,
}

#[derive(Default)]
struct Slots<'a> {
    slots: BTreeMap<(&'a [u8], bool), usize>,
    materials: Vec<Value>,
    textures: Vec<Value>,
    images: Vec<Value>,
    samplers: Vec<Value>,
}

impl<'a> Slots<'a> {
    fn material(&mut self, buffer: &mut Buffer, m: &'a JoinedMesh, id: usize) -> usize {
        let mut mat = m.materials[id].clone();
        if m.surface_tiles.is_some() {
            let pbr = &mut mat["pbrMetallicRoughness"];
            pbr["metallicFactor"] = json!(1.);
            pbr["roughnessFactor"] = json!(1.);
            pbr["metallicRoughnessTexture"] = json!({"index":2});
        }
        for path in [
            "/pbrMetallicRoughness/baseColorTexture",
            "/normalTexture",
            "/pbrMetallicRoughness/metallicRoughnessTexture",
        ] {
            let Some(texture) = mat.pointer_mut(path) else {
                continue;
            };
            let index = texture["index"].as_u64().unwrap() as usize;
            let (name, png) = match (&m.surface_tiles, index) {
                (Some([base, _]), 0) => ("BaseColor", base),
                (Some([_, mr]), 2) => ("MetallicRoughness", mr),
                _ => (m.pngs[index].0.as_str(), &m.pngs[index].1),
            };
            let slot = self
                .slots
                .entry((png.as_slice(), m.clamp))
                .or_insert_with(|| {
                    let start = buffer.data.len();
                    buffer.data.extend_from_slice(png);
                    let view = buffer.view(start, None, None);
                    // Tiles repeat and use mipmaps. The narrow gutters of an atlas do not allow them.
                    let (wrap, min) = if m.clamp {
                        (33071, 9729)
                    } else if m.spread {
                        (33071, 9987)
                    } else {
                        (10497, 9987)
                    };
                    let sampler = self
                        .samplers
                        .iter()
                        .position(|s| s["wrapS"] == wrap && s["minFilter"] == min)
                        .unwrap_or_else(|| {
                            self.samplers.push(
                                json!({"magFilter":9729,"minFilter":min,"wrapS":wrap,"wrapT":wrap}),
                            );
                            self.samplers.len() - 1
                        });
                    let slot = self.images.len();
                    self.textures.push(json!({"source":slot,"sampler":sampler}));
                    self.images
                        .push(json!({"name":name,"mimeType":"image/png","bufferView":view}));
                    slot
                });
            texture["index"] = json!(*slot);
        }
        self.materials.push(mat);
        self.materials.len() - 1
    }
}

impl Library {
    /// Append one mesh and return its index for use in placements.
    pub fn insert(&mut self, name: String, mesh: JoinedMesh) -> usize {
        self.meshes.push((name, Arc::new(mesh)));
        self.meshes.len() - 1
    }
    /// Append a mesh that others hold as well.
    pub fn share(&mut self, name: String, mesh: Arc<JoinedMesh>) {
        self.meshes.push((name, mesh));
    }
    /// Retain the immutable geometry of an unchanged level between scene edits,
    /// with a new name if its model has another number now.
    pub fn share_level(
        &mut self,
        other: &Self,
        index: usize,
        name: Option<String>,
    ) -> Option<(usize, usize)> {
        let (old, mesh) = other.meshes.get(index)?;
        let name = name.unwrap_or_else(|| old.clone());
        self.meshes.push((name, mesh.clone()));
        Some((self.meshes.len() - 1, mesh.payload()))
    }
    pub fn mesh(&self, index: usize) -> &JoinedMesh {
        &self.meshes[index].1
    }
    /// The same to hold on to it.
    pub fn shared(&self, index: usize) -> Arc<JoinedMesh> {
        self.meshes[index].1.clone()
    }
    /// Append a completed group in input order. Add the returned offset to
    /// that group's local mesh indices before creating any layout nodes.
    pub fn append(&mut self, other: Self) -> usize {
        let start = self.meshes.len();
        self.meshes.extend(other.meshes);
        start
    }
    /// Write every mesh once, untransformed, for consumers supporting dynamic LOD.
    pub fn write_prototypes(&self, out: impl Write) -> Result<Value> {
        self.write_first(self.meshes.len(), out)
    }
    /// The same for the first `n` meshes. Later ones only serve pictures.
    pub fn write_first(&self, n: usize, out: impl Write) -> Result<Value> {
        self.write_those(n, |_| true, out)
    }
    /// Those of the first `n` meshes that `keep` chooses.
    pub fn write_those(
        &self,
        n: usize,
        keep: impl Fn(usize) -> bool,
        out: impl Write,
    ) -> Result<Value> {
        let nodes = self.meshes[..n]
            .iter()
            .enumerate()
            .filter(|(i, _)| keep(*i))
            .map(|(i, (name, _))| LayoutNode {
                name: name.clone(),
                object_id: (i + 1) as u32,
                mesh: i,
                position: [0.; 3],
                degrees: 0.,
                scale: 1.,
            })
            .collect();
        self.write(
            &[LayoutGroup {
                name: "Prototypes".into(),
                nodes,
            }],
            out,
        )
    }
    /// Write exactly the meshes and textures referenced by the supplied layout.
    pub fn write(&self, groups: &[LayoutGroup], out: impl Write) -> Result<Value> {
        let mut selected = vec![None; self.meshes.len()];
        for item in groups.iter().flat_map(|g| &g.nodes) {
            if item.mesh >= selected.len()
                || !item.scale.is_finite()
                || item.scale <= 0.
                || !item.position.iter().all(|x| x.is_finite())
                || !item.degrees.is_finite()
            {
                return Err(Error::invalid("layout", "invalid mesh index or transform"));
            }
            selected[item.mesh] = Some(0);
        }
        let mut buffer = Buffer::default();
        let mut slots = Slots::default();
        let mut meshes = vec![];
        let mut stored = 0;
        let mut surfaces = 0;
        // Many models share a part, for example one finish of all their
        // sizes. Its corners are written once.
        let mut known = HashMap::<_, Vec<(&Group, Value)>, Quick>::default();
        let chosen = selected
            .iter()
            .zip(&self.meshes)
            .filter(|(s, _)| s.is_some());
        let all = chosen.flat_map(|(_, (_, m))| &m.groups);
        let bytes = all.map(|(_, g)| g.data.len() + 4 * g.indices.len());
        buffer.data.reserve(bytes.sum());
        for (slot, (name, m)) in selected.iter_mut().zip(&self.meshes) {
            if slot.is_none() {
                continue;
            }
            *slot = Some(meshes.len());
            let mut list = vec![];
            for (mat, group) in &m.groups {
                let material = slots.material(&mut buffer, m, *mat);
                let ends = [group.min, group.max].map(|p| p.map(f32::to_bits));
                let alike = known.entry((group.data.len(), group.indices.len(), ends));
                let alike = alike.or_default();
                let old = alike.iter().find(|(g, _)| g.same(group));
                list.push(if let Some((_, old)) = old {
                    let mut primitive = old.clone();
                    primitive["material"] = json!(material);
                    primitive
                } else {
                    let primitive = buffer.primitive(group, material);
                    alike.push((group, primitive.clone()));
                    primitive
                });
                stored += group.indices.len() / 3;
            }
            surfaces += list.len();
            meshes.push(json!({"name":name,"primitives":list}));
        }
        if meshes.is_empty() {
            return Err(Error::invalid("layout", "no placed geometry"));
        }
        let mut roots = vec![];
        let mut nodes = vec![];
        for g in groups.iter().filter(|g| !g.nodes.is_empty()) {
            let start = nodes.len();
            for node in &g.nodes {
                let [x, y, z] = node.position;
                let (s, c) = libm::sincos((node.degrees as f64).to_radians() * 0.5);
                nodes.push(json!({"mesh":selected[node.mesh].unwrap(),"name":node.name,"extras":{"theo_id":node.object_id},
                    "translation":[x,z,-y],"scale":([node.scale;3]),
                    "rotation":[0.,s as f32,0.,c as f32]}));
            }
            roots.push(nodes.len());
            nodes.push(json!({"name":g.name,"children":(start..nodes.len()).collect::<Vec<_>>()}));
        }
        let report = json!({"meshes":meshes.len(),"stored_triangles":stored,"surfaces":surfaces,
            "materials":slots.materials.len(),"images":slots.images.len(),"binary_bytes":buffer.data.len(),
            "nodes":nodes.len()-roots.len()});
        let mut doc = json!({"asset":{"version":"2.0","generator":concat!("Theo ",env!("CARGO_PKG_VERSION"))},"scene":0,"scenes":[{"nodes":roots}]});
        doc["nodes"] = Value::Array(nodes);
        doc["meshes"] = Value::Array(meshes);
        doc["materials"] = Value::Array(slots.materials);
        if !slots.images.is_empty() {
            doc["images"] = Value::Array(slots.images);
            doc["textures"] = Value::Array(slots.textures);
            doc["samplers"] = Value::Array(slots.samplers);
        }
        doc["bufferViews"] = Value::Array(buffer.views);
        doc["accessors"] = Value::Array(buffer.accessors);
        super::declare_material_extensions(&mut doc);
        write_gltf_container(doc, buffer.data, Format::Glb, out)?;
        Ok(report)
    }
}

impl Library {
    /// Diagnostic IDs for triangle positions and material/vertex payloads.
    /// These compare builds, not file authenticity. Sum the triangle codes
    /// inside each mesh so UV splits and cache reordering do not change the
    /// position ID. A material bake *should* change the second ID.
    pub fn review_ids(&self) -> [String; 2] {
        const START: u64 = 0xcbf29ce484222325;
        fn feed(id: u64, bytes: &[u8]) -> u64 {
            bytes
                .iter()
                .fold(id, |h, &v| (h ^ u64::from(v)).wrapping_mul(0x100000001b3))
        }
        let mut geometry = START;
        let mut shading = START;
        for (_, mesh) in &self.meshes {
            let mut triangles = 0u64;
            for (mat, g) in &mesh.groups {
                shading = feed(shading, mesh.materials[*mat].to_string().as_bytes());
                shading = feed(shading, &g.data);
                for face in g.indices.chunks_exact(3) {
                    let mut tri = START;
                    for &index in face {
                        let offset = index as usize * g.stride;
                        tri = feed(tri, &g.data[offset..offset + 12]);
                        shading = feed(shading, &index.to_le_bytes());
                    }
                    triangles = triangles.wrapping_add(tri);
                }
            }
            geometry = feed(geometry, &triangles.to_le_bytes());
            for (_, pixels) in &mesh.pngs {
                shading = feed(shading, pixels);
            }
            if let Some(tiles) = &mesh.surface_tiles {
                for png in tiles {
                    shading = feed(shading, png);
                }
            }
        }
        [format!("{geometry:016x}"), format!("{shading:016x}")]
    }
}
