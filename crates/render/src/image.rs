//! PNG output and deterministic sampling. Each pixel has one owner and a
//! fixed accumulation order, independent of the worker count and scheduling.
use super::{
    Camera, Error, Look, Ray, Result, Vec3,
    color::byte,
    sample::{Samples, Stream},
};
use png::{BitDepth, ColorType};
use serde::Deserialize;
use std::{io::Write, thread};

pub const MAX_PIXELS: usize = 16_777_216;
pub const MAX_SIDE: usize = 8192;
pub const MAX_SAMPLES: usize = 512;
pub const MAX_RAYS: usize = 268_435_456;
pub const MAX_WORKERS: usize = 64;
const MAX_QUERIES: usize = 3 * 1024 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Pass {
    /// Lit, exposure adjusted sRGB output.
    Beauty,
    /// Unlit base colour in sRGB. Alpha is coverage.
    Albedo,
    /// Geometric coverage. Linear grayscale 8.
    Mask,
    /// Linear view depth from white near to black far, plus coverage, 16 bits each.
    Depth,
    /// World-space shading normal remapped to 0..1. Alpha is coverage.
    Normal,
    /// One-based part id at the pixel centre, zero for background.
    Id,
}

impl Pass {
    pub fn name(self) -> &'static str {
        match self {
            Self::Beauty => "beauty",
            Self::Albedo => "albedo",
            Self::Mask => "mask",
            Self::Depth => "depth",
            Self::Normal => "normal",
            Self::Id => "id",
        }
    }

    pub(crate) fn format(self) -> (ColorType, BitDepth, usize) {
        use BitDepth::*;
        use ColorType::*;
        match self {
            Self::Mask => (Grayscale, Eight, 1),
            Self::Depth => (GrayscaleAlpha, Sixteen, 4),
            Self::Id => (Grayscale, Sixteen, 2),
            Self::Beauty | Self::Normal | Self::Albedo => (Rgba, Eight, 4),
        }
    }
}

impl std::str::FromStr for Pass {
    type Err = Error;
    fn from_str(s: &str) -> Result<Self> {
        Self::all()
            .into_iter()
            .find(|p| p.name() == s)
            .ok_or_else(|| Error::invalid("pass", "unknown image pass"))
    }
}
impl Pass {
    fn all() -> [Self; 6] {
        [
            Self::Mask,
            Self::Depth,
            Self::Normal,
            Self::Id,
            Self::Albedo,
            Self::Beauty,
        ]
    }
}

#[derive(Debug)]
pub struct Image {
    pub(crate) renderer: serde_json::Value,
    pub(crate) size: [u32; 2],
    pub(crate) pass: Pass,
    pub(crate) pixels: Vec<u8>,
    pub(crate) camera: Camera,
    pub(crate) samples: u32,
    pub(crate) workers: usize,
}

impl Image {
    /// Actual compute backend, including the fallback reason in automatic mode.
    pub fn renderer(&self) -> &serde_json::Value {
        &self.renderer
    }
    /// Interleaved rows from the top left. 16-bit integers are big-endian.
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }
    pub fn size(&self) -> [u32; 2] {
        self.size
    }
    pub fn pass(&self) -> Pass {
        self.pass
    }
    pub fn camera(&self) -> Camera {
        self.camera
    }
    pub fn samples(&self) -> u32 {
        self.samples
    }
    pub fn workers(&self) -> usize {
        self.workers
    }

    pub fn write_png(&self, out: impl Write) -> Result<()> {
        let (kind, depth, _) = self.pass.format();
        encode(
            out,
            self.size,
            kind,
            depth,
            matches!(self.pass, Pass::Albedo | Pass::Beauty),
            &self.pixels,
        )
    }
}

/// Write rows of 8-bit sRGB with alpha, for example an annotated `Image`.
pub fn write_rgba(size: [u32; 2], pixels: &[u8], out: impl Write) -> Result<()> {
    if pixels.len() != size[0] as usize * size[1] as usize * 4 {
        return Err(Error::invalid("pixels", "expected four bytes per pixel"));
    }
    encode(out, size, ColorType::Rgba, BitDepth::Eight, true, pixels)
}

pub(crate) fn encode(
    out: impl Write,
    size: [u32; 2],
    kind: ColorType,
    bits: BitDepth,
    srgb: bool,
    bytes: &[u8],
) -> Result<()> {
    encode_with(out, size, kind, bits, srgb, bytes, png::Compression::Fast)
}
pub(crate) fn encode_with(
    out: impl Write,
    size: [u32; 2],
    kind: ColorType,
    bits: BitDepth,
    srgb: bool,
    bytes: &[u8],
    compression: png::Compression,
) -> Result<()> {
    let mut enc = png::Encoder::new(out, size[0], size[1]);
    enc.set_color(kind);
    enc.set_depth(bits);
    if srgb {
        enc.set_source_srgb(png::SrgbRenderingIntent::RelativeColorimetric);
    }
    enc.set_compression(compression);
    let mut writer = enc.write_header()?;
    writer.write_image_data(bytes)?;
    writer.finish()?;
    Ok(())
}

pub(crate) fn limits(look: &Look) -> Result<()> {
    studio_limits(look, Some(look.device))
}

// Before a preview is requested the device is still undecided. Validate
// against the largest supported budget. Every actual render calls limits()
// with the selected device, including the stricter budget for CPU fallback.
pub(crate) fn studio_limits(look: &Look, device: Option<crate::Device>) -> Result<()> {
    if let Some(b) = &look.bloom {
        b.check()?;
    }
    if !(0.0..=1e6).contains(&look.indirect_limit) {
        return Err(Error::invalid("indirect_limit", "expected 0..1000000"));
    }
    let light_queries = look
        .caustics
        .map(crate::CausticsSpec::queries)
        .transpose()?
        .unwrap_or(0);
    let [width, height] = look.size.map(|v| v as usize);
    if width == 0 || height == 0 {
        return Err(Error::invalid("size", "expected nonzero width and height"));
    }
    if width.max(height) > MAX_SIDE {
        return Err(Error::Limit {
            resource: "image side",
            max: MAX_SIDE,
        });
    }
    if width * height > MAX_PIXELS {
        return Err(Error::Limit {
            resource: "pixels",
            max: MAX_PIXELS,
        });
    }
    if !(1..=MAX_SAMPLES).contains(&(look.samples as usize)) {
        return Err(Error::invalid(
            "samples",
            format!("expected 1..{MAX_SAMPLES}"),
        ));
    }
    if width * height > MAX_RAYS / look.sample_count() as usize {
        return Err(Error::Limit {
            resource: "primary rays",
            max: MAX_RAYS,
        });
    }
    if look.pass == Pass::Beauty {
        if (look.denoise || look.reconstruct()) && width * height > crate::filter::MAX_FILTERED {
            return Err(Error::Limit {
                resource: "denoised pixels",
                max: crate::filter::MAX_FILTERED,
            });
        }
        let per_primary = look.paths();
        // The explicit GPU route runs bounded strips. Auto retains the
        // original ceiling so that CPU fallback never exceeds its budget.
        let max_queries = if matches!(device, None | Some(crate::Device::Gpu)) {
            24u64 * 1024 * 1024 * 1024
        } else {
            MAX_QUERIES as u64
        };
        if (width * height * look.samples as usize) as u64
            > max_queries.saturating_sub(light_queries) / per_primary as u64
        {
            return Err(Error::Limit {
                resource: "ray queries",
                max: usize::try_from(max_queries).unwrap_or(usize::MAX),
            });
        }
    }
    if look
        .threads
        .is_some_and(|n| !(1..=MAX_WORKERS).contains(&n))
    {
        return Err(Error::invalid(
            "threads",
            format!("expected 1..{MAX_WORKERS}"),
        ));
    }
    Ok(())
}

/// Ray queries that take a processor with 16 cores about a second.
const LONG: u64 = 60_000_000;

impl Look {
    pub(crate) fn reconstruct(&self) -> bool {
        (self.denoise && self.samples > 1) || self.bloom.as_ref().is_some_and(|b| b.strength > 0.)
    }
    /// Ray queries of one sample of a finished picture.
    fn paths(&self) -> usize {
        // Share the primary hit and its shadows. Each additional path spends
        // a full secondary traversal and direct lighting budget per bounce.
        let steps = (self.bounces as usize)
            .saturating_mul(self.indirect.paths.max(1) as usize)
            .saturating_add(1);
        let scattering = self
            .atmosphere
            .as_ref()
            .filter(|a| a.density > 0.)
            .map_or(0, |a| {
                (a.steps as usize)
                    .saturating_mul(self.lights.iter().filter(|l| l.volume > 0.).count())
            });
        steps
            .saturating_mul(crate::world::lamp_rays(self) + 1)
            .saturating_add(scattering)
            .saturating_add(usize::from(self.indirect.sky_exit) * self.indirect.paths as usize)
            .saturating_add(usize::from(self.bounces == 0 && self.occlusion > 0.))
    }
    /// Let a graphics card draw a picture that takes a processor long. It
    /// needs about half a second to start, so short ones stay where they are.
    pub fn hand_over(&mut self) {
        let [w, h] = self.size.map(u64::from);
        let rays = w
            .saturating_mul(h)
            .saturating_mul(u64::from(self.samples))
            .saturating_mul(self.paths() as u64);
        if self.pass == Pass::Beauty && self.device == crate::Device::Cpu && rays >= LONG {
            self.device = crate::Device::Auto;
        }
    }
    pub(crate) fn sample_count(&self) -> u32 {
        if self.pass == Pass::Id {
            1
        } else {
            self.samples
        }
    }
}

fn word(x: f64) -> [u8; 2] {
    ((65535. * x.clamp(0., 1.) + 0.5) as u16).to_be_bytes()
}

pub(crate) fn store(
    pass: Pass,
    output: &mut [u8],
    sum: Vec3,
    hits: u32,
    samples: u32,
    world: &crate::world::World,
) {
    if hits == 0 && (pass != Pass::Beauty || world.background.is_none()) {
        return;
    }
    let mean = sum / hits.max(1) as f64;
    let coverage = hits as f64 / samples as f64;
    match pass {
        Pass::Beauty => {
            let value = world.display(mean * world.exposure);
            let (rgb, alpha) = match world.background {
                Some(bg) => (bg.lerp(value, coverage), 255),
                None => (value, byte(coverage)),
            };
            output[..3].copy_from_slice(&crate::color::encode(rgb));
            output[3] = alpha;
        }
        Pass::Albedo => {
            output[..3].copy_from_slice(&crate::color::encode(mean));
            output[3] = byte(coverage);
        }
        Pass::Mask => output[0] = byte(coverage),
        // The picture has 16 bits. An object behind them counts as none.
        Pass::Id => {
            let id = u16::try_from(mean.x as u32).unwrap_or(0);
            output.copy_from_slice(&id.to_be_bytes());
        }
        Pass::Depth => {
            output[..2].copy_from_slice(&word(mean.x));
            output[2..].copy_from_slice(&word(coverage));
        }
        Pass::Normal => {
            let value = mean.normalize_or_zero() * 0.5 + Vec3::splat(0.5);
            output[..3].copy_from_slice(&value.to_array().map(byte));
            output[3] = byte(coverage);
        }
    }
}

pub(crate) fn rows<T: Send>(
    pixels: &mut [T],
    pitch: usize,
    workers: usize,
    row: impl Fn(usize, &mut [T]) + Sync,
) -> Result<()> {
    if workers == 1 {
        for (y, r) in pixels.chunks_exact_mut(pitch).enumerate() {
            row(y, r)
        }
    } else {
        // Round-robin rows avoid assigning the entire central object to a
        // small subset of threads. Buckets own disjoint mutable slices.
        let mut jobs: Vec<Vec<_>> = (0..workers).map(|_| vec![]).collect();
        for (y, r) in pixels.chunks_exact_mut(pitch).enumerate() {
            jobs[y % workers].push((y, r));
        }
        thread::scope(|scope| -> std::io::Result<()> {
            for rows in jobs {
                let row = &row;
                thread::Builder::new().spawn_scoped(scope, move || {
                    for (y, r) in rows {
                        row(y, r)
                    }
                })?;
            }
            Ok(())
        })?;
    }
    Ok(())
}

pub(crate) fn workers(look: &Look) -> usize {
    look.threads
        .unwrap_or_else(|| {
            thread::available_parallelism()
                .map_or(1, usize::from)
                .min(32)
        })
        .min(look.size[1] as usize)
}

pub(crate) fn raster(
    look: &Look,
    camera: Camera,
    world: &crate::world::World,
    shader: impl Fn(Ray, &mut Stream<'_>) -> Option<Vec3> + Sync,
) -> Result<Image> {
    let [w, h] = look.size.map(|n| n as usize);
    let workers = workers(look);
    let samples = look.sample_count();
    let seq = Samples::for_look(look);
    let stride = look.pass.format().2;
    let pitch = w * stride;
    let mut pixels = vec![0u8; pitch * h];
    let row = |y: usize, buf: &mut [u8]| {
        for (x, pixel) in buf.chunks_exact_mut(stride).enumerate() {
            let mut color = Vec3::ZERO;
            let mut hits = 0;
            for (s, &[a, b]) in seq.offsets().iter().enumerate() {
                let mut stream = seq.stream((y * w + x) as u32, s);
                let ray = camera.path_ray(
                    (x as f64 + a) / w as f64,
                    (y as f64 + b) / h as f64,
                    look.pass,
                    &mut stream,
                );
                if let Some(value) = shader(ray, &mut stream) {
                    hits += 1;
                    color += value;
                }
            }
            store(look.pass, pixel, color, hits, samples, world);
        }
    };
    rows(&mut pixels, pitch, workers, row)?;
    Ok(Image {
        renderer: crate::backend::cpu_report(),
        size: look.size,
        pass: look.pass,
        pixels,
        camera,
        samples,
        workers,
    })
}
