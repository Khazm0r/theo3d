//! Shared world geometry. Only materials with matching bindings can share a
//! primitive. Selected scenes do not store invisible levels or their images.
mod cache;
mod preview;
use super::{Buffer, Error, Format, Group, Result, Value, Write, json, write_gltf_container};
use std::collections::BTreeMap;

/// An already validated level of one prototype. Each surface is a separate
/// indexed triangle list containing one or more original parts.
pub struct JoinedMesh {
    pub(super) effects: Vec<crate::optics::Effects>,
    pub(super) groups: Vec<(usize, Group)>,
    pub(super) materials: Vec<Value>,
    pub(super) pngs: Vec<(String, Vec<u8>)>,
    pub(super) clamp: bool,
    pub(super) misses: [usize; 2],
    pub(super) rmse: f64,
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
        let images: usize = self.pngs.iter().map(|(_, png)| png.len()).sum();
        json!({"vertices":vertices,"triangles":triangles,"vertex_bytes":attrs,"index_bytes":indices,
            "image_bytes":images,"surfaces":bindings,"lru16_before":self.misses[0],"lru16_after":self.misses[1],"color_rmse":self.rmse})
    }
    /// Raw vertex records, u32 working indices, and encoded texture payloads.
    pub fn payload(&self) -> usize {
        self.groups
            .iter()
            .map(|(_, g)| g.data.len() + 4 * g.indices.len())
            .sum::<usize>()
            + self.pngs.iter().map(|(_, p)| p.len()).sum::<usize>()
    }
}

/// A placement expressed in Theo metres (Z up), with a positive uniform scale.
pub struct LayoutNode {
    pub name: String,
    /// Stable one-based placement id, also used by the ID image pass.
    pub object_id: u16,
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
    meshes: Vec<(String, JoinedMesh)>,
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
        if let Some(texture) = mat["pbrMetallicRoughness"].get_mut("baseColorTexture") {
            let (name, png) = &m.pngs[texture["index"].as_u64().unwrap() as usize];
            let slot=self.slots.entry((png.as_slice(),m.clamp)).or_insert_with(||{
                let start=buffer.data.len();
                buffer.data.extend_from_slice(png);
                let view=buffer.view(start,None,None);
                let wrap=if m.clamp{33071}else{10497};
                let sampler=self.samplers.iter().position(|s|s["wrapS"]==wrap).unwrap_or_else(||{
                    self.samplers.push(json!({"magFilter":9729,"minFilter":9729,"wrapS":wrap,"wrapT":wrap}));
                    self.samplers.len()-1
                });
                let slot=self.images.len();
                self.textures.push(json!({"source":slot,"sampler":sampler}));
                self.images.push(json!({"name":name,"mimeType":"image/png","bufferView":view}));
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
        self.meshes.push((name, mesh));
        self.meshes.len() - 1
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
        let nodes = self
            .meshes
            .iter()
            .enumerate()
            .map(|(i, (name, _))| LayoutNode {
                name: name.clone(),
                object_id: (i + 1) as u16,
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
        for (slot, (name, m)) in selected.iter_mut().zip(&self.meshes) {
            if slot.is_none() {
                continue;
            }
            *slot = Some(meshes.len());
            let mut list = vec![];
            for (mat, group) in &m.groups {
                let material = slots.material(&mut buffer, m, *mat);
                list.push(buffer.primitive(group, material));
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
