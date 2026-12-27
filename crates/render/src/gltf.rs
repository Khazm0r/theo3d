//! Styled glTF 2.0. Attribute splits happen only in this encoder. The
//! model's f64 positions, signed shell roles and face ordering are preserved.
mod game;
mod library;
use super::{
    Camera, Error, Look, Result, Vec3,
    detail::Mark,
    image,
    material::{Finish, Palette},
    mesh::Geometry,
    surface::{Corner, Surface},
    world::{Kind, World},
};
pub use game::{GameMaterials, GameStats, write_game_glb};
pub use library::{
    Contact, Face, JoinedMesh, LayoutGroup, LayoutNode, Library, Loose, Probe, Swatches,
};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::Write;
use theo_geom::Quick;
use theo_io::{Format, Scene, write_gltf_container};

#[derive(Default)]
struct Buffer {
    data: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}
#[derive(Clone, Copy, Hash, Eq, PartialEq)]
struct Key {
    vertex: u32,
    normal: [u32; 3],
    uv: [u32; 2],
    tangent: [u32; 4],
    mark: [u32; 4],
}

fn bits(x: f32) -> u32 {
    if x == 0. { 0 } else { x.to_bits() }
}
fn xyz(p: Vec3) -> [f32; 3] {
    [p.x as f32, p.z as f32, -(p.y as f32)]
}

/// One material and vertex format. Attribute seams survive joining solids.
struct Group {
    data: Vec<u8>,
    stride: usize,
    /// Edge distances and the body number close each record.
    marked: bool,
    indices: Vec<u32>,
    min: [f32; 3],
    max: [f32; 3],
}
impl Group {
    fn new() -> Self {
        Self {
            data: vec![],
            stride: 0,
            marked: false,
            indices: vec![],
            min: [f32::INFINITY; 3],
            max: [f32::NEG_INFINITY; 3],
        }
    }
    /// Whether both have the same corners in the same triangles.
    fn same(&self, other: &Self) -> bool {
        (self.stride, self.marked) == (other.stride, other.marked)
            && self.indices == other.indices
            && self.data == other.data
    }
    fn append(
        &mut self,
        scene: &Scene,
        part: usize,
        corners: &[[Corner; 3]],
        textured: bool,
        tangents: Option<&[crate::atlas::Frame]>,
        marks: Option<&[[Mark; 3]]>,
    ) {
        let p = &scene.parts()[part];
        let mesh = p.solid.mesh();
        let stride = if tangents.is_some() {
            48
        } else if textured {
            32
        } else {
            24
        } + if marks.is_some() { 16 } else { 0 };
        self.marked = marks.is_some();
        debug_assert!(self.stride == 0 || self.stride == stride);
        self.stride = stride;
        let base = (self.data.len() / stride) as u32;
        let mut used = HashMap::<Key, u32, Quick>::default();
        self.indices.reserve(corners.len() * 3);
        for (f, (&raw, cs)) in mesh.triangles.iter().zip(corners).enumerate() {
            for (k, (vertex, c)) in scene.oriented(part, raw).into_iter().zip(cs).enumerate() {
                let tangent = tangents.map_or([0.; 4], |t| t[f][k]);
                let mark = marks.map_or([0.; 4], |m| m[f][k]);
                let key = Key {
                    vertex,
                    normal: c.normal.map(bits),
                    uv: c.uv.map(bits),
                    tangent: tangent.map(bits),
                    mark: mark.map(bits),
                };
                let next = base + used.len() as u32;
                // Hashing is lookup-only. First use in face order assigns the id.
                let id = *used.entry(key).or_insert_with(|| {
                    let pos = xyz(mesh.vertices[vertex as usize]);
                    for k in 0..3 {
                        self.min[k] = self.min[k].min(pos[k]);
                        self.max[k] = self.max[k].max(pos[k]);
                        self.data.extend(pos[k].to_le_bytes());
                    }
                    let [x, y, z] = c.normal;
                    for v in [x, z, -y] {
                        self.data.extend(v.to_le_bytes());
                    }
                    if textured {
                        for v in c.uv {
                            self.data.extend(v.to_le_bytes());
                        }
                    }
                    if tangents.is_some() {
                        let [x, y, z, w] = tangent;
                        for v in [x, z, -y, w] {
                            self.data.extend(v.to_le_bytes());
                        }
                    }
                    if marks.is_some() {
                        for v in mark {
                            self.data.extend(v.to_le_bytes());
                        }
                    }
                    next
                });
                self.indices.push(id);
            }
        }
    }
}

impl Buffer {
    fn view(&mut self, offset: usize, target: Option<u32>, stride: Option<usize>) -> usize {
        let mut v = json!({"buffer":0,"byteOffset":offset,"byteLength":self.data.len()-offset});
        if let Some(t) = target {
            v["target"] = json!(t);
        }
        if let Some(s) = stride {
            v["byteStride"] = json!(s);
        }
        self.views.push(v);
        self.data.resize(self.data.len().next_multiple_of(4), 0);
        self.views.len() - 1
    }
    fn accessor(&mut self, v: Value) -> usize {
        self.accessors.push(v);
        self.accessors.len() - 1
    }
    #[allow(clippy::too_many_arguments)]
    fn mesh(
        &mut self,
        scene: &Scene,
        part: usize,
        corners: &[[Corner; 3]],
        material: usize,
        textured: bool,
        tangents: Option<&[crate::atlas::Frame]>,
        marks: Option<&[[Mark; 3]]>,
    ) -> Value {
        let mut group = Group::new();
        group.append(scene, part, corners, textured, tangents, marks);
        json!({"name":scene.parts()[part].id,"primitives":[self.primitive(&group,material)]})
    }

    fn primitive(&mut self, group: &Group, material: usize) -> Value {
        let start = self.data.len();
        self.data.extend_from_slice(&group.data);
        let stride = group.stride;
        let count = group.data.len() / stride;
        let (min, max) = (group.min, group.max);
        let indices = &group.indices;
        let plain = stride - if group.marked { 16 } else { 0 };
        let textured = plain >= 32;
        let v = self.view(start, Some(34962), Some(stride));
        let position=self.accessor(json!({"bufferView":v,"byteOffset":0,"componentType":5126,"count":count,"type":"VEC3","min":min,"max":max}));
        let normal=self.accessor(json!({"bufferView":v,"byteOffset":12,"componentType":5126,"count":count,"type":"VEC3"}));
        let mut attributes = json!({"POSITION":position,"NORMAL":normal});
        if textured {
            attributes["TEXCOORD_0"]=json!(self.accessor(json!({"bufferView":v,"byteOffset":24,"componentType":5126,"count":count,"type":"VEC2"})));
        }
        if plain == 48 {
            attributes["TANGENT"]=json!(self.accessor(json!({"bufferView":v,"byteOffset":32,"componentType":5126,"count":count,"type":"VEC4"})));
        }
        // Theo's own surface shader reads these, others ignore them.
        for i in 0..if group.marked { 2 } else { 0 } {
            let key = format!("TEXCOORD_{}", i + usize::from(textured));
            attributes[key]=json!(self.accessor(json!({"bufferView":v,"byteOffset":plain+8*i,"componentType":5126,"count":count,"type":"VEC2"})));
        }
        let start = self.data.len();
        let component = if count <= u16::MAX as usize {
            for id in indices {
                self.data.extend((*id as u16).to_le_bytes());
            }
            5123
        } else {
            for id in indices {
                self.data.extend(id.to_le_bytes());
            }
            5125
        };
        let v = self.view(start, Some(34963), None);
        let elements = self.accessor(
            json!({"bufferView":v,"componentType":component,"count":indices.len(),"type":"SCALAR"}),
        );
        json!({"attributes":attributes,"indices":elements,"mode":4,"material":material})
    }

    fn materials(&mut self, doc: &mut Value, finishes: &[Finish]) -> Result<()> {
        let mut materials = vec![];
        let mut textures = vec![];
        let mut images = vec![];
        for m in finishes {
            let mut pbr = json!({"metallicFactor":m.metal,"roughnessFactor":m.roughness});
            if let Some(t) = &m.texture {
                let start = self.data.len();
                image::encode(
                    &mut self.data,
                    [t.size, t.size],
                    png::ColorType::Rgb,
                    png::BitDepth::Eight,
                    true,
                    &t.pixels,
                )?;
                let v = self.view(start, None, None);
                let idx = images.len();
                images.push(json!({"name":m.name,"mimeType":"image/png","bufferView":v}));
                textures.push(json!({"source":idx,"sampler":0}));
                pbr["baseColorTexture"] = json!({"index":idx});
            } else {
                pbr["baseColorFactor"] = json!([m.base.x, m.base.y, m.base.z, 1.0]);
            }
            materials.push(
                m.effects
                    .record(json!({"name":m.name,"pbrMetallicRoughness":pbr})),
            );
        }
        doc["materials"] = Value::Array(materials);
        if !textures.is_empty() {
            doc["textures"] = Value::Array(textures);
            doc["images"] = Value::Array(images);
            doc["samplers"] =
                json!([{"magFilter":9729,"minFilter":9987,"wrapS":10497,"wrapT":10497}]);
        }
        Ok(())
    }
}

fn matrix(right: Vec3, up: Vec3, back: Vec3, pos: Vec3) -> Result<Value> {
    let mut m = [0f64; 16];
    for (i, p) in [right, up, back, pos].into_iter().enumerate() {
        if !xyz(p).iter().all(|v| v.is_finite()) {
            return Err(Error::invalid(
                "matrix",
                "glTF transform exceeds float precision",
            ));
        }
        m[i * 4..i * 4 + 3].copy_from_slice(&[p.x, p.z, -p.y]);
    }
    m[15] = 1.;
    Ok(json!(m))
}

fn setup(doc: &mut Value, nodes: &mut Vec<Value>, cam: Camera, world: &World) -> Result<()> {
    let (near, far) = (cam.near, cam.far);
    let valid = |f: f64| (f as f32).is_finite() && f as f32 > 0.;
    if !valid(near) || !valid(far) || near as f32 >= far as f32 {
        return Err(Error::invalid(
            "camera",
            "glTF cannot represent the clipping interval",
        ));
    }
    let camera = if let Some(yfov) = cam.fov_radians {
        json!({"type":"perspective","perspective":{"yfov":yfov,"aspectRatio":cam.aspect,"znear":near,"zfar":far}})
    } else {
        let y = cam.half * cam.space.unit;
        if !valid(y) || !valid(y * cam.aspect) {
            return Err(Error::invalid(
                "camera.height",
                "orthographic scale exceeds glTF precision",
            ));
        }
        json!({"type":"orthographic","orthographic":{"xmag":y*cam.aspect,"ymag":y,"znear":near,"zfar":far}})
    };
    doc["cameras"] = json!([camera]);
    nodes.push(json!({"name":"Theo Camera","camera":0,"matrix":matrix(cam.right,cam.up,cam.back,cam.position())?}));
    let mut lamps = vec![];
    for (i, light) in world.lights.iter().enumerate() {
        let mut node = json!({"name":format!("Theo Light {}",i+1),"extensions":{"KHR_lights_punctual":{"light":i}}});
        let kind = match light.kind {
            Kind::Point { position } => {
                let pos = xyz(cam.space.world(position));
                if !pos.iter().all(|v| v.is_finite()) {
                    return Err(Error::invalid(
                        "lights",
                        "glTF cannot represent light position",
                    ));
                }
                if let Some(cone) = light.cone {
                    let back = crate::brdf::Basis::new(-cone.frame.n);
                    node["matrix"] = matrix(back.x, back.y, back.n, cam.space.world(position))?;
                    "spot"
                } else {
                    node["translation"] = json!(pos);
                    "point"
                }
            }
            Kind::Sun { frame, .. } => {
                // glTF shines along local -Z.
                node["matrix"] = matrix(frame.x, frame.y, frame.n, Vec3::ZERO)?;
                "directional"
            }
        };
        nodes.push(node);
        let mut data = json!({"type":kind,"color":light.color.to_array(),"intensity":light.power});
        if let Some(cone) = light.cone {
            data["spot"] = json!({"innerConeAngle":cone.inner,"outerConeAngle":cone.outer});
        }
        if let Some(range) = light.range {
            data["range"] = json!(range);
        }
        lamps.push(data);
    }
    if !lamps.is_empty() {
        doc["extensionsUsed"] = json!(["KHR_lights_punctual"]);
        doc["extensions"] = json!({"KHR_lights_punctual":{"lights":lamps}});
    }
    Ok(())
}

/// Write an embedded glTF or GLB with the same mesh attributes and camera as
/// the render. The studio floor and indirect lighting are preview-only.
pub fn write_gltf(scene: &Scene, look: &Look, format: Format, out: impl Write) -> Result<()> {
    if !matches!(format, Format::Glb | Format::Gltf) {
        return Err(Error::invalid("format", "expected glb or gltf"));
    }
    image::limits(look)?;
    scene.check_output(format)?;
    let cam = Camera::new(scene, &look.camera, look.size)?;
    let world = World::new(scene, cam.space, look)?;
    let palette = Palette::new(scene, look, true)?;
    let geom = Geometry::new(scene, cam.space)?;
    let surface = Surface::new(&geom, scene, cam.space, &palette, true);
    drop(geom);
    let mut buffer = Buffer::default();
    let mut doc = json!({"asset":{"version":"2.0","generator":concat!("Theo ",env!("CARGO_PKG_VERSION"))},"scene":0});
    let mut nodes = vec![];
    let mut meshes = vec![];
    let mut first = 0;
    for (i, p) in scene.parts().iter().enumerate() {
        let end = first + p.solid.mesh().triangles.len();
        let m = palette.indices[i];
        let textured = palette.materials[m].texture.is_some();
        let marks = palette.marks(m, &surface, first..end);
        meshes.push(buffer.mesh(
            scene,
            i,
            &surface.corners[first..end],
            m,
            textured,
            None,
            marks,
        ));
        let mut node = json!({"name":p.id,"mesh":i});
        if let Some(role) = scene.role(i) {
            node["extras"] = json!({"component":role.component,"cavity":role.cavity});
        }
        nodes.push(node);
        first = end;
    }
    drop(surface);
    setup(&mut doc, &mut nodes, cam, &world)?;
    buffer.materials(&mut doc, &palette.materials)?;
    doc["scenes"] = json!([{"nodes":(0..nodes.len()).collect::<Vec<_>>()}]);
    doc["nodes"] = Value::Array(nodes);
    doc["meshes"] = Value::Array(meshes);
    doc["bufferViews"] = Value::Array(buffer.views);
    doc["accessors"] = Value::Array(buffer.accessors);
    declare_material_extensions(&mut doc);
    write_gltf_container(doc, buffer.data, format, out)?;
    Ok(())
}
fn declare_material_extensions(doc: &mut Value) {
    let mut names = std::collections::BTreeSet::new();
    if let Some(materials) = doc["materials"].as_array() {
        for m in materials {
            if let Some(ext) = m["extensions"].as_object() {
                names.extend(ext.keys().cloned());
            }
        }
    }
    if !names.is_empty() {
        let used = doc["extensionsUsed"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        doc["extensionsUsed"] = Value::Array(
            used.into_iter()
                .chain(names.into_iter().map(Value::String))
                .collect(),
        );
    }
}
