//! Bidirectional, part-matched projection of a high-resolution surface onto
//! the low mesh's actual binary32 UVs and tangent frames. No lighting is baked.
#[cfg(test)]
mod tests;
use super::{
    Frame,
    bake::{Baker, closest},
};
use crate::{
    Error, Ray, Result, Vec3,
    bvh::Index,
    camera::Space,
    detail::Site,
    image,
    material::Palette,
    mesh::{Geometry, Hit, Projection},
    surface::Surface,
};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use theo_io::Scene;

/// Face ids are below 2^20. The high bit denotes an index into the same
/// texture, pointing directly to a seed pixel for this island's gutter.
pub(super) const PAD: u32 = 1 << 31;
pub(crate) struct Map {
    pub png: Vec<u8>,
    pub report: Value,
}

pub(super) struct Painted {
    pub tiles: [Vec<u8>; 2],
    pub normals: Option<Map>,
}
pub(crate) struct Projector {
    high: Geometry,
    surface: Surface,
    index: Index,
    space: Space,
    distances: Vec<f64>,
    workers: usize,
    time: f64,
}

fn encode(v: Vec3) -> [u8; 3] {
    v.to_array()
        .map(|x| ((0.5 + 0.5 * x.clamp(-1., 1.)) * 255. + 0.5 + 1e-10) as u8)
}

/// A consistent orthogonal tangent frame after barycentric interpolation.
/// glTF uses B = sign * cross(N,T), including mirrored charts.
fn local_normal(n: Vec3, frame: Frame, bary: Vec3, high: Vec3) -> Option<Vec3> {
    let [a, b, c] = frame.map(|t| Vec3::new(t[0] as f64, t[1] as f64, t[2] as f64));
    let v = a * bary.x + b * bary.y + c * bary.z;
    let t = (v - n * v.dot(n)).try_normalize()?;
    let b = n.cross(t) * frame[0][3] as f64;
    let normal = Vec3::new(high.dot(t), high.dot(b), high.dot(n));
    (normal.z > 0.).then_some(normal)
}

impl Projector {
    pub(crate) fn new(
        scene: &Scene,
        ids: &[String],
        palette: &Palette,
        cage: Option<f64>,
        workers: usize,
        time: f64,
    ) -> Result<Self> {
        if cage.is_some_and(|x| !(1e-12..=1e12).contains(&x)) {
            return Err(Error::invalid(
                "bake.cage",
                "expected a projection distance of 1e-12..1e12 metres",
            ));
        }
        let missing =
            || Error::invalid("bake.high", "source and target must have the same part ids");
        if scene.parts().len() != ids.len() {
            return Err(missing());
        }
        let space = Space::new(scene);
        let mut high = Geometry::new(scene, space)?;
        let mut distances = vec![0.; ids.len()];
        let order = scene
            .parts()
            .iter()
            .map(|part| {
                let part_id = ids
                    .iter()
                    .position(|id| *id == part.id)
                    .ok_or_else(missing)?;
                let bounds = part.solid.metrics().bounds;
                let limit = cage.unwrap_or_else(|| (bounds.max - bounds.min).length() * 0.1);
                distances[part_id] = limit / space.unit;
                Ok(part_id as u32)
            })
            .collect::<Result<Vec<_>>>()?;
        for f in &mut high.faces {
            f.part = order[f.part as usize];
        }
        let surface = Surface::for_bake(&high, space.unit, palette);
        let index = Index::new(&high);
        Ok(Self {
            high,
            surface,
            index,
            space,
            distances,
            workers,
            time,
        })
    }

    /// The closest equally oriented surface of the same named part wins.
    /// Offset by just enough to see an exact surface match at distance zero.
    fn project(&self, point: Vec3, n: Vec3, part: u32, work: &mut usize) -> Option<Hit> {
        let limit = self.distances[part as usize];
        let bias = (128. * f64::EPSILON).min(limit * 0.25);
        let mut best: Option<Hit> = None;
        let mut distance = limit;
        for dir in [n, -n] {
            let ray = Ray {
                origin: point - dir * bias,
                dir,
            };
            let projection = Projection::new(ray);
            let hit = self.index.visit::<false>(ray, distance + bias, |f, far| {
                *work += 1;
                if self.high.faces[f as usize].part != part
                    || self.high.normals[f as usize].dot(n) <= 0.
                {
                    return None;
                }
                projection.test(&self.high, f, far)
            });
            if let Some(h) = hit {
                let d = (h.t - bias).abs();
                if d <= limit
                    && best.is_none_or(|old| d < distance || (d == distance && h.face < old.face))
                {
                    distance = d;
                    best = Some(h);
                }
            }
        }
        best
    }

    fn pixel(
        &self,
        low: &Baker<'_>,
        frame: Frame,
        hit: Hit,
        space: Space,
        work: &mut usize,
    ) -> Option<[u8; 3]> {
        let n = low.source.normal(hit);
        let part = low.g.faces[hit.face as usize].part;
        let point = self.space.local(space.world(low.g.point(hit)));
        let target = self.project(point, n, part, work)?;
        let mut sampled = self.surface.normal(target);
        let m = low.palette.get(part);
        if let Some(mut detail) = m.effects.detail {
            detail.set_time(self.time);
            let pos = self.space.world(self.high.point(target));
            let site = Site::still(pos).with(self.surface.marks(target), target.bary);
            let finish = [m.roughness, m.metal];
            sampled = detail
                .layer(pos, sampled, m.base, finish[0], finish[1], &site)
                .normal;
        }
        local_normal(n, frame, hit.bary, sampled).map(encode)
    }

    /// Evaluate static material layers once in prototype metres with the
    /// same chart owner and dilated padding as the normal map.
    pub(super) fn paint(
        &self,
        low: &Baker<'_>,
        frame: &[Frame],
        sites: &[u32],
        space: Space,
    ) -> Result<Painted> {
        // With identical positions, part ids and winding, the corresponding
        // face is known. A second projection through the BVH would evaluate
        // the same procedural fields again and could hit an adjacent seam.
        let direct = self.space.center == space.center
            && self.space.unit == space.unit
            && self.high.vertices == low.g.vertices
            && self.high.faces.len() == low.g.faces.len()
            && self
                .high
                .faces
                .iter()
                .zip(&low.g.faces)
                .all(|(a, b)| a.part == b.part && a.indices == b.indices);
        let tested = AtomicUsize::new(0);
        let missed = AtomicUsize::new(0);
        let n = low.side;
        let mut pixels = vec![[0u8; 9]; n * n];
        image::rows(&mut pixels, n, self.workers.min(n), |y, row| {
            let (mut count, mut misses) = (0, 0);
            for (x, rgb) in row.iter_mut().enumerate() {
                rgb[6..].copy_from_slice(&[128, 128, 255]);
                let face = sites[y * n + x];
                if face & PAD != 0 {
                    continue;
                }
                let tri = low.uv[face as usize].map(|p| p.map(|a| a * n as f64 - 0.5));
                let (weights, _) = closest(tri, [x as f64, y as f64]);
                let hit = Hit {
                    face,
                    bary: Vec3::from_array(weights),
                    t: 0.,
                    instance: 0,
                };
                let m = low.palette.get(low.g.faces[face as usize].part);
                let mut color = low.sample(face as usize, weights);
                let normal = low.source.normal(hit);
                let mut perturbed = normal;
                let mut rough = m.roughness;
                let mut metal = m.metal;
                if let Some(mut d) = m.effects.detail {
                    d.set_time(self.time);
                    let pos = space.world(low.g.point(hit));
                    let site = Site::still(pos).with(low.source.marks(hit), hit.bary);
                    let l = d.layer(pos, normal, color, rough, metal, &site);
                    (color, perturbed, rough) = (l.color, l.normal, l.rough);
                    metal *= l.bare;
                }
                if direct {
                    count += 1;
                    if let Some(v) = local_normal(normal, frame[face as usize], hit.bary, perturbed)
                    {
                        rgb[6..].copy_from_slice(&encode(v));
                    } else {
                        misses += 1;
                    }
                }
                rgb[..3].copy_from_slice(&crate::color::encode(color));
                rgb[3] = 255;
                rgb[4] = (rough.clamp(0., 1.) * 255.).round() as u8;
                rgb[5] = (metal.clamp(0., 1.) * 255.).round() as u8;
            }
            tested.fetch_add(count, Relaxed);
            missed.fetch_add(misses, Relaxed);
        })?;
        for (i, &site) in sites.iter().enumerate() {
            if site != u32::MAX && site & PAD != 0 {
                pixels[i] = pixels[(site & !PAD) as usize];
            }
        }
        let mut out = [Vec::new(), Vec::new()];
        for (i, png) in out.iter_mut().enumerate() {
            let mut raw = Vec::with_capacity(n * n * 3);
            for v in &pixels {
                raw.extend_from_slice(&v[i * 3..i * 3 + 3]);
            }
            image::encode_with(
                png,
                [n as u32; 2],
                png::ColorType::Rgb,
                png::BitDepth::Eight,
                i == 0,
                &raw,
                png::Compression::Balanced,
            )?;
        }
        let normals = if direct {
            let mut raw = Vec::with_capacity(n * n * 3);
            for texel in &pixels {
                raw.extend_from_slice(&texel[6..]);
            }
            let mut map = self.finish(
                n,
                &raw,
                tested.into_inner(),
                missed.into_inner(),
                png::Compression::Balanced,
            )?;
            map.report["method"] = json!("corresponding_face");
            Some(map)
        } else {
            None
        };
        Ok(Painted {
            tiles: out,
            normals,
        })
    }
    pub(super) fn bake(
        &self,
        low: &Baker<'_>,
        frame: &[Frame],
        sites: &[u32],
        space: Space,
    ) -> Result<Map> {
        // Bound pathological stacks of shells. Count actual BVH candidates,
        // never published timings, so thread scheduling cannot alter a bake.
        const LIMIT: usize = 512_000_000;
        let tested = AtomicUsize::new(0);
        let missed = AtomicUsize::new(0);
        let work = AtomicUsize::new(0);
        let side = low.side;
        let mut pixels = vec![0u8; side * side * 3];
        image::rows(&mut pixels, side * 3, self.workers.min(side), |y, row| {
            let mut count = 0;
            let mut misses = 0;
            let mut visits = 0;
            for (x, rgb) in row.chunks_exact_mut(3).enumerate() {
                if visits > LIMIT || work.load(Relaxed) > LIMIT {
                    break;
                }
                rgb.copy_from_slice(&[128, 128, 255]);
                let f = sites[y * side + x];
                if f & PAD != 0 {
                    continue;
                }
                let tri = low.uv[f as usize].map(|p| p.map(|a| a * side as f64 - 0.5));
                let (weights, _) = closest(tri, [x as f64, y as f64]);
                let hit = Hit {
                    t: 0.,
                    instance: 0,
                    face: f,
                    // A clamped gutter tap may land exactly on a silhouette.
                    // Aim just inside its own triangle to keep a perpendicular
                    // neighbouring face from winning a zero-distance tie.
                    bary: Vec3::from_array(weights).lerp(Vec3::splat(1. / 3.), 1e-8),
                };
                count += 1;
                if let Some(v) = self.pixel(low, frame[f as usize], hit, space, &mut visits) {
                    rgb.copy_from_slice(&v);
                } else {
                    misses += 1;
                }
                if visits >= 16384 {
                    work.fetch_add(visits, Relaxed);
                    visits = 0;
                }
            }
            work.fetch_add(visits, Relaxed);
            tested.fetch_add(count, Relaxed);
            missed.fetch_add(misses, Relaxed);
        })?;
        if work.into_inner() > LIMIT {
            return Err(Error::Limit {
                resource: "normal bake candidates",
                max: LIMIT,
            });
        }
        for (i, &site) in sites.iter().enumerate() {
            if site != u32::MAX && site & PAD != 0 {
                let start = (site & !PAD) as usize * 3;
                pixels.copy_within(start..start + 3, i * 3);
            }
        }
        self.finish(
            side,
            &pixels,
            tested.into_inner(),
            missed.into_inner(),
            png::Compression::Fast,
        )
    }
    fn finish(
        &self,
        side: usize,
        pixels: &[u8],
        tested: usize,
        missed: usize,
        compression: png::Compression,
    ) -> Result<Map> {
        if tested == 0 {
            return Err(Error::invalid("bake", "no mapped texels"));
        }
        let mut png = Vec::new();
        image::encode_with(
            &mut png,
            [side as u32; 2],
            png::ColorType::Rgb,
            png::BitDepth::Eight,
            false,
            pixels,
            compression,
        )?;
        let report = json!({"space":"tangent","encoding":"linear_rgb8","green":"+Y",
            "source_triangles":self.high.faces.len(),"size":side,
            "tested":tested,"hits":tested-missed,"missed":missed,
            "miss_rate":missed as f64/tested as f64,
            "cage_m":self.distances.iter().map(|d|d*self.space.unit).collect::<Vec<_>>(),
            "time":self.time,"bytes":png.len()});
        Ok(Map { png, report })
    }
}
