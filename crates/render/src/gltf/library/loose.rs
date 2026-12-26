//! Many small closed bodies that may cross each other, such as blades of
//! grass. They only serve native pictures and are never exported.
use super::{Group, JoinedMesh, Library};
use crate::{GroundSpec, Result, Vec3, optics::Effects};
use serde_json::json;
use std::sync::Arc;

/// Triangles of one colour, or with colours out of the ground below.
#[derive(Default)]
pub struct Loose {
    pub points: Vec<Vec3>,
    pub faces: Vec<[u32; 3]>,
    pub color: [u8; 3],
    pub ground: Option<GroundSpec>,
}

impl Library {
    /// The fingerprint of a stored mesh, see `JoinedMesh::outline`.
    pub fn outline(&self, mesh: usize) -> u128 {
        self.meshes[mesh].1.outline()
    }
    /// Add a mesh for pictures. Its index follows all meshes before it.
    pub fn insert_loose(&mut self, name: &str, parts: &[Loose]) -> Result<usize> {
        let mut mesh = JoinedMesh {
            effects: vec![],
            groups: vec![],
            materials: vec![],
            pngs: vec![],
            clamp: false,
            spread: false,
            misses: [0, 0],
            rmse: 0.,
            normal_map: None,
            surface_tiles: None,
        };
        for (i, p) in parts.iter().filter(|p| !p.faces.is_empty()).enumerate() {
            let mut normals = vec![Vec3::ZERO; p.points.len()];
            for f in &p.faces {
                let [a, b, c] = f.map(|i| p.points[i as usize]);
                let n = (b - a).cross(c - a);
                for &i in f {
                    normals[i as usize] += n;
                }
            }
            let mut group = Group::new();
            group.stride = 24;
            for (at, n) in p.points.iter().zip(&normals) {
                let n = n.try_normalize().unwrap_or(Vec3::Z);
                for v in [at.x, at.z, -at.y, n.x, n.z, -n.y] {
                    group.data.extend((v as f32).to_le_bytes());
                }
            }
            group.indices = p.faces.iter().flatten().copied().collect();
            mesh.groups.push((i, group));
            mesh.effects.push(Effects {
                ground: p
                    .ground
                    .as_ref()
                    .map(|g| crate::ground::shared(g, "ground"))
                    .transpose()?,
                ..Default::default()
            });
            let [r, g, b] = crate::color::decode(p.color).to_array();
            mesh.materials
                .push(json!({"name":name,"pbrMetallicRoughness":{
                "baseColorFactor":[r,g,b,1.],"metallicFactor":0.,"roughnessFactor":0.75}}));
        }
        self.meshes.push((name.into(), Arc::new(mesh)));
        Ok(self.meshes.len() - 1)
    }
}
