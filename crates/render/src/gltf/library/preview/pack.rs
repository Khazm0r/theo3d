use super::Layout;
use crate::{Result, gpu::Packed, surface::Corner};
impl Layout {
    /// Mesh definitions are uploaded once, including per-corner attributes.
    pub(super) fn pack_gpu(&self) -> Result<Packed> {
        let mut data = Packed::default();
        let mut finishes = self.objects.iter().flat_map(|o| &o.materials);
        crate::ground::cpu_only(finishes.any(|m| m.effects.ground.is_some()))?;
        // Equal textures of several meshes are one upload.
        let mut known = vec![];
        for obj in &self.objects {
            let first = data.first_material();
            let tiles = obj
                .textures
                .iter()
                .map(|t| {
                    let key = (std::sync::Arc::as_ptr(t), obj.clamp);
                    let old = known.iter().position(|(k, _)| *k == key);
                    let i = old.unwrap_or_else(|| {
                        known.push((key, data.texture(t, obj.clamp)));
                        known.len() - 1
                    });
                    known[i].1
                })
                .collect::<Vec<_>>();
            for (i, m) in obj.materials.iter().enumerate() {
                data.material(
                    i,
                    m.base,
                    m.rough,
                    m.metal,
                    m.effects.clone(),
                    m.tile.map(|id| &tiles[id]),
                );
            }
            if !obj.tangents.is_empty() {
                data.normal_map(first, tiles.last().unwrap(), &obj.geom, &obj.tangents);
            }
            if !obj.marks.is_empty() {
                let all = obj.geom.faces.iter();
                data.marks(
                    first,
                    all.map(|f| f.indices.map(|id| obj.marks[id as usize])),
                );
            }
            data.mesh(&obj.geom, first, |i| {
                obj.geom.faces[i].indices.map(|id| {
                    let a = &obj.attributes[id as usize];
                    Corner {
                        normal: a.normal.to_array().map(|n| n as f32),
                        uv: a.uv.map(|n| n as f32),
                    }
                })
            })?;
        }
        for p in &self.placements {
            data.instance(p.mesh, p.center, p.zoom, p.s, p.c, p.object_id)?;
            let [x, y, z] = p.origin.to_array().map(|v| v as f32);
            data.origins.push([x, y, z, p.scale as f32]);
        }
        Ok(data)
    }
}
