use super::super::{Buffer, Value, json};
use crate::{Error, Result, Vec3, color, image, material::Palette, texture::Texture};

fn shrink(t: &Texture, size: usize) -> Texture {
    let n = t.size as usize;
    let block = n / size;
    let mut pixels = Vec::with_capacity(size * size * 3);
    let lookup: [f64; 256] = std::array::from_fn(|i| color::linear(i as f64 / 255.));
    for y in 0..size {
        for x in 0..size {
            let mut sum = Vec3::ZERO;
            for dy in 0..block {
                let base = ((y * block + dy) * n + x * block) * 3;
                for rgb in t.pixels[base..base + block * 3].chunks_exact(3) {
                    sum += Vec3::from_array(std::array::from_fn(|k| lookup[rgb[k] as usize]));
                }
            }
            pixels.extend(color::encode(sum / ((block * block) as f64)));
        }
    }
    Texture {
        metres: t.metres,
        size: size as u32,
        pixels,
    }
}

fn measure(a: &Texture, b: &Texture) -> (f64, f64, usize) {
    let n = a.size as usize;
    let mut err = 0.;
    let mut peak = 0f64;
    let mut count = 0;
    for y in 0..n {
        for x in 0..n {
            let rgb = color::encode(b.at([x, y].map(|u| (u as f64 + 0.5) / n as f64)));
            for (i, c) in rgb.iter().enumerate() {
                let e = (*c as f64 - a.pixels[(y * n + x) * 3 + i] as f64) / 255.;
                err += e * e;
                peak = peak.max(e.abs());
                count += 1;
            }
        }
    }
    (err, peak, count)
}

#[derive(Default)]
pub(super) struct Resources {
    pngs: Vec<(String, Vec<u8>)>,
    binding: Vec<Option<usize>>,
    pub source_images: usize,
    pub source_texels: usize,
    pub output_texels: usize,
    pub rmse: f64,
    pub peak: f64,
    pub samples: usize,
}
impl Resources {
    pub fn new(palette: &Palette, limit: Option<u32>, atlas: bool) -> Result<Self> {
        if let Some(size) = limit {
            if !(16..=1024).contains(&size) || !size.is_power_of_two() || atlas {
                return Err(Error::invalid(
                    "texture_size",
                    "expected a power of two in 16..1024 without atlas",
                ));
            }
        }
        let mut r = Resources::default();
        let mut sum = 0.;
        let mut count = 0;
        for m in &palette.materials {
            let Some(t) = &m.texture else {
                r.binding.push(None);
                continue;
            };
            r.source_images += 1;
            r.source_texels += (t.size * t.size) as usize;
            if atlas {
                continue;
            }
            let mut png = Vec::new();
            let target = limit.filter(|&s| s < t.size).map(|s| shrink(t, s as usize));
            let out = target.as_ref().unwrap_or(t);
            if target.is_some() {
                let (e, peak, n) = measure(t, out);
                sum += e;
                r.peak = r.peak.max(peak);
                count += n;
            }
            image::encode(
                &mut png,
                [out.size, out.size],
                png::ColorType::Rgb,
                png::BitDepth::Eight,
                true,
                &out.pixels,
            )?;
            let id = r
                .pngs
                .iter()
                .position(|(_, p)| p == &png)
                .unwrap_or_else(|| {
                    r.pngs.push((m.name.clone(), png));
                    r.output_texels += (out.size * out.size) as usize;
                    r.pngs.len() - 1
                });
            r.binding.push(Some(id));
        }
        if count > 0 {
            r.rmse = (sum / count as f64).sqrt();
            r.samples = count / 3;
        }
        Ok(r)
    }
    pub(super) fn records(&self, palette: &Palette, baked: bool, normal: bool) -> Vec<Value> {
        let mut materials = vec![];
        for (i, m) in palette.materials.iter().enumerate() {
            let mut pbr = json!({"metallicFactor":m.metal,"roughnessFactor":m.roughness});
            let binding = if baked { Some(0) } else { self.binding[i] };
            if let Some(slot) = binding {
                pbr["baseColorTexture"] = json!({"index":slot});
            } else {
                pbr["baseColorFactor"] = json!([m.base.x, m.base.y, m.base.z, 1.]);
            }
            let mut record = m
                .effects
                .record(json!({"name":m.name,"pbrMetallicRoughness":pbr}));
            if normal {
                record["normalTexture"] = json!({"index":1});
            }
            materials.push(record);
        }

        materials
    }
    pub(super) fn pngs(&self) -> Vec<(String, Vec<u8>)> {
        self.pngs.clone()
    }
    pub fn attach(
        &self,
        buffer: &mut Buffer,
        doc: &mut Value,
        palette: &Palette,
        atlas: Option<&crate::atlas::Atlas>,
    ) {
        let mut images = vec![];
        let mut textures = vec![];
        let mut add = |name: &str, png: &[u8]| {
            let start = buffer.data.len();
            buffer.data.extend(png);
            let view = buffer.view(start, None, None);
            textures.push(json!({"source":images.len(),"sampler":0}));
            images.push(json!({"name":name,"mimeType":"image/png","bufferView":view}));
        };
        if let Some(image) = atlas {
            add("BaseColor", &image.png);
            if let Some(map) = &image.normal {
                add("Normal", &map.png);
            }
        } else {
            for (name, png) in &self.pngs {
                add(name, png);
            }
        }
        doc["materials"] = Value::Array(self.records(
            palette,
            atlas.is_some(),
            atlas.is_some_and(|a| a.normal.is_some()),
        ));
        if !textures.is_empty() {
            doc["images"] = Value::Array(images);
            doc["textures"] = Value::Array(textures);
            let (wrap, min) = if atlas.is_some() {
                (33071, 9729)
            } else {
                (10497, 9987)
            };
            doc["samplers"] = json!([{"magFilter":9729,"minFilter":min,"wrapS":wrap,"wrapT":wrap}]);
        }
    }
}
