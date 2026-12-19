//! Engine assets have no studio lights or cameras. The scene keeps one
//! named node per part even when the underlying mesh is shared.
use super::{
    Buffer, Corner, Format, Geometry, Look, Palette, Result, Scene, Surface, Value, Vec3, Write,
    image, json, write_gltf_container, xyz,
};
use crate::camera::Space;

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
    image::limits(look)?;
    scene.check_output(Format::Glb)?;
    let space = Space::new(scene);
    let palette = Palette::new(scene, look, true)?;
    let geom = Geometry::new(scene, space)?;
    let surface = Surface::new(&geom, scene, space, &palette, true);
    drop(geom);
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
        let same = originals.iter().enumerate().find_map(|(id, &other)| {
            if palette.indices[other] != m || corners(i).len() != corners(other).len() {
                return None;
            }
            equivalent(scene, other, i, corners(other), corners(i), textured).map(|d| (id, d))
        });
        let (index, delta) = same.unwrap_or_else(|| {
            originals.push(i);
            meshes.push(buffer.mesh(scene, i, corners(i), m, textured));
            (meshes.len() - 1, Vec3::ZERO)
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
    drop(surface);
    buffer.materials(&mut doc, &palette.materials)?;
    let bytes = |target: Option<u64>| {
        buffer
            .views
            .iter()
            .filter(|v| v.get("target").and_then(Value::as_u64) == target)
            .map(|v| v["byteLength"].as_u64().unwrap() as usize)
            .sum()
    };
    let stats = GameStats {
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
        bindings: palette.indices,
        mesh_indices,
    };
    doc["scenes"] = json!([{"nodes":(0..nodes.len()).collect::<Vec<_>>()}]);
    doc["nodes"] = Value::Array(nodes);
    doc["meshes"] = Value::Array(meshes);
    doc["bufferViews"] = Value::Array(buffer.views);
    doc["accessors"] = Value::Array(buffer.accessors);
    write_gltf_container(doc, buffer.data, Format::Glb, out)?;
    Ok(stats)
}
