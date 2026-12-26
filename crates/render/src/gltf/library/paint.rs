//! One surface instead of many, for things so far away that a pattern is only
//! its mean colour. Each corner carries the colour and the roughness.
use super::super::Group;
use super::faces::{Face, RECORD, Swatches, engine};
use super::{JoinedMesh, json};
use crate::detail::Site;
use std::collections::HashMap;
use theo_geom::Vec3;

/// Name of the painted material. A game engine reads its colours from the two
/// texture coordinates: red and green, then blue and roughness, all linear.
const NAME: &str = "ThFar";
/// Most samples of a pattern on one face, and square metres for each.
const MOST: usize = 28;
const SHARE: f64 = 0.03;

/// Points spread evenly over a triangle.
fn spread(i: usize, n: usize) -> Vec3 {
    let u = (i as f64 + 0.5) / n as f64;
    let v = (i as f64 * 0.618_033_988_749_894_9 + 0.31).fract();
    let r = u.sqrt();
    Vec3::new(1. - r, r * (1. - v), r * v)
}

impl Swatches {
    fn glows(&self, material: usize) -> bool {
        self.effects[material].optics.emission != Vec3::ZERO
    }
    /// Mean colour and roughness of a face.
    fn mean(&self, f: &Face) -> [f64; 4] {
        let pbr = &self.materials[f.material]["pbrMetallicRoughness"];
        let base = pbr["baseColorFactor"].as_array().map_or(Vec3::ONE, |c| {
            Vec3::from_array([0, 1, 2].map(|i| c[i].as_f64().unwrap_or(1.)))
        });
        let [rough, metal] = ["roughnessFactor", "metallicFactor"].map(|k| {
            pbr[k]
                .as_f64()
                .unwrap_or(if k.starts_with('r') { 1. } else { 0. })
        });
        // The sky in a metal is darker than its colour.
        let shown = |c: Vec3, metal: f64| c * (1. - 0.45 * metal);
        let Some(detail) = &self.effects[f.material].detail else {
            let c = shown(base, metal);
            return [c.x, c.y, c.z, rough];
        };
        let [a, b, c] = f.corners.map(|p| Vec3::from_array(p.map(f64::from)));
        let cross = (b - a).cross(c - a);
        let n = cross.normalize_or(Vec3::Z);
        let count = ((0.5 * cross.length() / SHARE).ceil() as usize).clamp(3, MOST);
        let mut sum = [0.; 4];
        for i in 0..count {
            let w = spread(i, count);
            let mut site = Site::still(a * w.x + b * w.y + c * w.z);
            site.mark[3] = f.body.into();
            let l = detail.layer(site.local, n, base, rough, metal, &site);
            let c = shown(l.color, metal * l.bare);
            for (s, v) in sum.iter_mut().zip([c.x, c.y, c.z, l.rough]) {
                *s += v / count as f64;
            }
        }
        sum
    }
}

impl JoinedMesh {
    /// All faces as one surface, only what glows keeps its material.
    pub fn painted(palette: &Swatches, faces: &[Face]) -> Self {
        let glow: Vec<_> = (faces.iter().copied())
            .filter(|f| palette.glows(f.material))
            .collect();
        let mut mesh = Self::from_faces(palette, &glow);
        let faces: Vec<_> = (faces.iter())
            .filter(|f| !palette.glows(f.material))
            .collect();
        // Faces of one material share the colour of a corner.
        type Key = (usize, [u32; 3], [u32; 3]);
        let bits = |v: [f32; 3]| v.map(|v| (v + 0.).to_bits());
        let key =
            |f: &Face, k: usize| -> Key { (f.material, bits(f.corners[k]), bits(f.normals[k])) };
        let mut colors = HashMap::<Key, ([f64; 4], f64)>::new();
        for f in &faces {
            let [a, b, c] = f.corners.map(|p| Vec3::from_array(p.map(f64::from)));
            let area = (b - a).cross(c - a).length().max(1e-9);
            let mean = palette.mean(f);
            for k in 0..3 {
                let e = colors.entry(key(f, k)).or_default();
                for (s, v) in e.0.iter_mut().zip(mean) {
                    *s += v * area;
                }
                e.1 += area;
            }
        }
        let mut g = Group::new();
        g.stride = RECORD + 16;
        g.marked = true;
        let mut known = HashMap::<Vec<u8>, u32>::new();
        for f in &faces {
            for k in 0..3 {
                let (sum, area) = colors[&key(f, k)];
                let p = engine(f.corners[k]);
                // Steps of an eighth bit are finer than a screen shows.
                let color = sum.map(|v| ((v / area * 1024.).round() / 1024.) as f32);
                let record: Vec<u8> = (p.into_iter().chain(engine(f.normals[k])).chain(color))
                    .flat_map(|v| (v + 0.).to_le_bytes())
                    .collect();
                let next = known.len() as u32;
                let i = *known.entry(record).or_insert_with_key(|r| {
                    g.data.extend(r);
                    next
                });
                g.indices.push(i);
                for k in 0..3 {
                    g.min[k] = g.min[k].min(p[k]);
                    g.max[k] = g.max[k].max(p[k]);
                }
            }
        }
        if !faces.is_empty() {
            mesh.groups.insert(0, (mesh.materials.len(), g));
            mesh.materials.push(json!({"name":NAME,"doubleSided":true,
                "pbrMetallicRoughness":{"metallicFactor":0.,"roughnessFactor":0.9}}));
            mesh.effects.push(Default::default());
        }
        mesh.optimize();
        mesh
    }
}
