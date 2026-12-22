//! Engine assets have no studio lights or cameras. The scene keeps one
//! named node per part even when the underlying mesh is shared.
use super::{
    Buffer, Corner, Format, Geometry, Look, Palette, Result, Scene, Surface, Value, Vec3, Write,
    image, json, write_gltf_container, xyz,
};
use crate::{
    Error,
    atlas::{self, AtlasOptions},
    camera::Space,
};
mod resources;
use resources::Resources;

/// Counts refer to stored data, before any engine-side conversions.
#[derive(Debug)]
pub struct GameStats {
    pub meshes: usize,
    pub vertices: usize,
    pub index_bytes: usize,
    pub vertex_bytes: usize,
    pub image_bytes: usize,
    pub images: usize,
    pub materials: Vec<String>,
    pub bindings: Vec<usize>,
    pub mesh_indices: Vec<usize>,
    pub atlas_png: Option<Vec<u8>>,
    pub normal_png: Option<Vec<u8>>,
    pub normal_map: Option<Value>,
    pub atlas: Value,
    pub color_rmse: f64,
    pub textures: Value,
}

fn equivalent(
    scene: &Scene,
    a: usize,
    b: usize,
    ca: &[[Corner; 3]],
    cb: &[[Corner; 3]],
    textured: bool,
) -> Option<Vec3> {
    if scene.role(a).is_some_and(|s| s.cavity) != scene.role(b).is_some_and(|s| s.cavity) {
        return None;
    }
    let ma = scene.parts()[a].solid.mesh();
    let mb = scene.parts()[b].solid.mesh();
    if ma.vertices.len() != mb.vertices.len() || ma.triangles != mb.triangles {
        return None;
    }
    let delta = mb.vertices[0] - ma.vertices[0];
    let d = delta.as_vec3();
    // Exactly reproduce the checked binary32 positions under the node transform.
    if !d.is_finite()
        || !ma
            .vertices
            .iter()
            .zip(&mb.vertices)
            .all(|(p, q)| p.as_vec3() + d == q.as_vec3())
    {
        return None;
    }
    if !ca.iter().flatten().zip(cb.iter().flatten()).all(|(x, y)| {
        (!textured || x.uv == y.uv)
            && x.normal
                .iter()
                .zip(y.normal)
                .all(|(n, m)| (n - m).abs() <= 1e-6)
    }) {
        return None;
    }
    Some(d.as_dvec3())
}

/// Emit a self-contained, engine-ready GLB. The same geometry with a
/// different material, face orientation or mapping is never aliased.
pub fn write_game_glb(scene: &Scene, look: &Look, out: impl Write) -> Result<GameStats> {
    GameMaterials::new(scene, look, None, None)?.write(scene, out)
}

/// Compile a palette and its texture tiles once for a sequence of detail levels.
/// Reuse is only permitted for the exact same ordered part identifiers.
pub struct GameMaterials {
    palette: Palette,
    ids: Vec<String>,
    atlas: Option<AtlasOptions>,
    resources: Resources,
    projection: Option<atlas::Projector>,
    workers: usize,
    time: f64,
}

impl GameMaterials {
    pub fn new(
        scene: &Scene,
        look: &Look,
        atlas: Option<AtlasOptions>,
        texture_size: Option<u32>,
    ) -> Result<Self> {
        image::limits(look)?;
        let palette = Palette::new(scene, look, true)?;
        let resources = Resources::new(&palette, texture_size, atlas.is_some())?;
        let ids = scene.parts().iter().map(|p| p.id.clone()).collect();
        Ok(Self {
            palette,
            ids,
            atlas,
            resources,
            projection: None,
            workers: image::workers(look),
            time: look.time,
        })
    }

    /// Build a projection index once, shared by every target detail level.
    /// Source and target match by name, never by nearest unlabelled surface.
    pub fn with_normal_bake(mut self, high: &Scene, cage: Option<f64>) -> Result<Self> {
        if self.atlas.is_none() {
            return Err(Error::invalid("bake", "normal baking requires an atlas"));
        }
        self.projection = Some(atlas::Projector::new(
            high,
            &self.ids,
            &self.palette,
            cage,
            self.workers,
            self.time,
        )?);
        Ok(self)
    }

    /// Join all parts per material for instanced scenes, preserving seams,
    /// signed shells and material assignments. The source remains editable.
    pub fn join(&self, scene: &Scene) -> Result<super::JoinedMesh> {
        self.join_impl(scene, false)
    }
    /// Export procedural colour, roughness and metalness alongside the
    /// tangent-space normal map. Native shading keeps its analytic inputs.
    pub fn join_surface(&self, scene: &Scene) -> Result<super::JoinedMesh> {
        if self.projection.is_none() {
            return Err(Error::invalid(
                "bake",
                "surface baking requires a normal atlas",
            ));
        }
        self.join_impl(scene, true)
    }
    fn join_impl(&self, scene: &Scene, paint: bool) -> Result<super::JoinedMesh> {
        if scene.parts().iter().map(|p| &p.id).ne(&self.ids) {
            return Err(Error::invalid(
                "game.parts",
                "material palette part ids changed",
            ));
        }
        scene.check_output(Format::Glb)?;
        let space = Space::new(scene);
        let geom = Geometry::new(scene, space)?;
        let mut surface = Surface::new(&geom, scene, space, &self.palette, true);
        let mut atlas = self
            .atlas
            .map(|opts| {
                atlas::build(
                    &geom,
                    &mut surface,
                    &self.palette,
                    &vec![true; self.ids.len()],
                    opts,
                    self.projection.as_ref().map(|p| (p, space, paint)),
                )
            })
            .transpose()?;
        drop(geom);
        Ok(self.joined(scene, surface, atlas.as_mut(), std::mem::take))
    }
    fn joined(
        &self,
        scene: &Scene,
        surface: Surface,
        atlas: Option<&mut atlas::Atlas>,
        image: impl Fn(&mut Vec<u8>) -> Vec<u8>,
    ) -> super::JoinedMesh {
        let mut groups = std::collections::BTreeMap::new();
        let mut start = 0;
        for (i, p) in scene.parts().iter().enumerate() {
            let mat = self.palette.indices[i];
            let end = start + p.solid.mesh().triangles.len();
            let textured = atlas.is_some() || self.palette.materials[mat].texture.is_some();
            groups.entry(mat).or_insert_with(super::Group::new).append(
                scene,
                i,
                &surface.corners[start..end],
                textured,
                atlas.as_ref().map(|a| &a.tangents[start..end]),
                self.palette.marks(mat, &surface, start..end),
            );
            start = end;
        }
        drop(surface);
        let mut atlas = atlas;
        let mut mesh = super::JoinedMesh {
            surface_tiles: atlas.as_mut().and_then(|a| a.surface.take()),
            effects: self
                .palette
                .materials
                .iter()
                .map(|m| m.effects.clone())
                .collect(),
            groups: groups.into_iter().collect(),
            materials: self.resources.records(
                &self.palette,
                atlas.is_some(),
                self.projection.is_some(),
            ),
            normal_map: atlas
                .as_ref()
                .and_then(|a| a.normal.as_ref())
                .map(|m| m.report.clone()),
            clamp: atlas.is_some(),
            spread: self.palette.materials.iter().any(|m| {
                let ground = m.effects.ground.as_ref();
                ground.is_some_and(|g| g.covers_area())
            }),
            misses: [0, 0],
            rmse: atlas.as_ref().map_or(self.resources.rmse, |a| a.rmse),
            pngs: atlas
                .map(|a| {
                    let mut images = vec![("BaseColor".into(), image(&mut a.png))];
                    if let Some(map) = a.normal.as_mut() {
                        images.push(("Normal".into(), image(&mut map.png)));
                    }
                    images
                })
                .unwrap_or_else(|| self.resources.pngs()),
        };
        mesh.optimize();
        mesh
    }
    pub fn write(&self, scene: &Scene, out: impl Write) -> Result<GameStats> {
        self.write_with_preview(scene, out, None).map(|p| p.0)
    }

    /// The optional preview uses exactly the packed UVs, tangents and both
    /// textures of this level. Projection is performed only once.
    pub fn write_with_preview(
        &self,
        scene: &Scene,
        out: impl Write,
        preview: Option<&Look>,
    ) -> Result<(GameStats, Option<crate::Image>)> {
        if let Some(look) = preview {
            image::limits(look)?;
        }
        if scene.parts().iter().map(|p| &p.id).ne(&self.ids) {
            return Err(Error::invalid(
                "game.parts",
                "material palette part ids changed",
            ));
        }
        scene.check_output(Format::Glb)?;
        let space = Space::new(scene);
        let palette = &self.palette;
        let geom = Geometry::new(scene, space)?;
        let mut surface = Surface::new(&geom, scene, space, palette, true);
        let mut buffer = Buffer::default();
        let mut doc = json!({"asset":{"version":"2.0","generator":concat!("Theo ",env!("CARGO_PKG_VERSION"))},"scene":0});
        let mut nodes = vec![];
        let mut meshes = vec![];
        let mut starts = vec![0];
        for p in scene.parts() {
            starts.push(starts.last().unwrap() + p.solid.mesh().triangles.len());
        }
        let corners = |i: usize| &surface.corners[starts[i]..starts[i + 1]];
        let mut originals: Vec<usize> = vec![];
        let mut mesh_indices = Vec::with_capacity(scene.parts().len());
        for (i, p) in scene.parts().iter().enumerate() {
            let m = palette.indices[i];
            let textured = palette.materials[m].texture.is_some();
            // Translated low meshes may see completely different high details.
            let same = originals
                .iter()
                .take(if self.projection.is_some() {
                    0
                } else {
                    originals.len()
                })
                .enumerate()
                .find_map(|(id, &other)| {
                    if palette.indices[other] != m || corners(i).len() != corners(other).len() {
                        return None;
                    }
                    equivalent(scene, other, i, corners(other), corners(i), textured)
                        .map(|d| (id, d))
                });
            let (index, delta) = same.unwrap_or_else(|| {
                originals.push(i);
                (originals.len() - 1, Vec3::ZERO)
            });
            mesh_indices.push(index);
            let mut node = json!({"name":p.id,"mesh":index});
            if delta != Vec3::ZERO {
                node["translation"] = json!(xyz(delta));
            }
            if let Some(role) = scene.role(i) {
                node["extras"] = json!({"component":role.component,"cavity":role.cavity});
            }
            nodes.push(node);
        }
        let mut store = vec![false; scene.parts().len()];
        for &i in &originals {
            store[i] = true;
        }
        let mut atlas = self
            .atlas
            .map(|opts| {
                atlas::build(
                    &geom,
                    &mut surface,
                    palette,
                    &store,
                    opts,
                    self.projection.as_ref().map(|p| (p, space, false)),
                )
            })
            .transpose()?;
        drop(geom);
        for &i in &originals {
            let m = palette.indices[i];
            let range = starts[i]..starts[i + 1];
            meshes.push(buffer.mesh(
                scene,
                i,
                &surface.corners[range.clone()],
                m,
                atlas.is_some() || palette.materials[m].texture.is_some(),
                atlas.as_ref().map(|a| &a.tangents[range.clone()]),
                // An atlas already holds all traces.
                if atlas.is_some() {
                    None
                } else {
                    palette.marks(m, &surface, range)
                },
            ));
        }
        let packed = if self.projection.is_some()
            && preview.is_some_and(|p| {
                matches!(
                    p.pass,
                    crate::Pass::Beauty | crate::Pass::Normal | crate::Pass::Albedo
                )
            }) {
            Some(self.joined(scene, surface, atlas.as_mut(), |p| p.clone()))
        } else {
            drop(surface);
            None
        };
        let resources = &self.resources;
        resources.attach(&mut buffer, &mut doc, palette, atlas.as_ref());
        let output_texels = self.atlas.map_or(resources.output_texels, |opt| {
            (opt.size * opt.size) as usize * (1 + usize::from(self.projection.is_some()))
        });
        let color_rmse = atlas.as_ref().map_or(resources.rmse, |a| a.rmse);
        let bytes = |target: Option<u64>| {
            buffer
                .views
                .iter()
                .filter(|v| v.get("target").and_then(Value::as_u64) == target)
                .map(|v| v["byteLength"].as_u64().unwrap() as usize)
                .sum()
        };
        let (normal_map, normal_png) = atlas
            .as_mut()
            .and_then(|a| a.normal.take())
            .map_or((None, None), |map| (Some(map.report), Some(map.png)));
        let stats = GameStats {
            normal_map,
            normal_png,
            meshes: meshes.len(),
            vertices: meshes
                .iter()
                .map(|m| {
                    let a = m["primitives"][0]["attributes"]["POSITION"]
                        .as_u64()
                        .unwrap() as usize;
                    buffer.accessors[a]["count"].as_u64().unwrap() as usize
                })
                .sum(),
            index_bytes: bytes(Some(34963)),
            vertex_bytes: bytes(Some(34962)),
            image_bytes: bytes(None),
            images: doc
                .get("images")
                .and_then(Value::as_array)
                .map_or(0, Vec::len),
            materials: palette.materials.iter().map(|m| m.name.clone()).collect(),
            bindings: palette.indices.clone(),
            mesh_indices,
            color_rmse,
            textures: json!({"source_images":resources.source_images,"source_texels":resources.source_texels,
            "output_texels":output_texels,"tile_rmse":resources.rmse,"tile_peak":resources.peak,
            "tile_samples":resources.samples}),
            atlas: atlas.as_ref().map(|a| a.report.clone()).unwrap_or_default(),
            atlas_png: atlas.map(|a| a.png),
        };
        doc["scenes"] = json!([{"nodes":(0..nodes.len()).collect::<Vec<_>>()}]);
        doc["nodes"] = Value::Array(nodes);
        doc["meshes"] = Value::Array(meshes);
        doc["bufferViews"] = Value::Array(buffer.views);
        doc["accessors"] = Value::Array(buffer.accessors);
        super::declare_material_extensions(&mut doc);
        write_gltf_container(doc, buffer.data, Format::Glb, out)?;
        let image = match (preview, packed) {
            (Some(look), Some(model)) => {
                let mut lib = super::Library::default();
                let mesh = lib.insert("Asset".into(), model);
                let groups = [super::LayoutGroup {
                    name: "Asset".into(),
                    nodes: vec![super::LayoutNode {
                        mesh,
                        name: "Asset".into(),
                        object_id: 1,
                        position: [0.; 3],
                        scale: 1.,
                        degrees: 0.,
                    }],
                }];
                let camera = crate::Camera::new(scene, &look.camera, look.size)?;
                Some(lib.render_camera(&groups, scene.bounds(), look, camera)?)
            }
            (Some(look), None) => Some(crate::render(scene, look)?),
            (None, _) => None,
        };
        Ok((stats, image))
    }
}
