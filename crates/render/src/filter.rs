//! Optional spatial reconstruction in linear radiance. Keep the unfiltered
//! first-hit guide immutable and never change coverage, part boundaries or
//! data passes. Independent samples are accumulated before any neighbour read.
use super::{
    Camera, Image, Look, Pass, Result, Vec3, image,
    lighting::{Lighting, Shading, ShadingPoint},
    sample::Samples,
};

pub(crate) const MAX_FILTERED: usize = 8_388_608;
const MIXED: u32 = u32::MAX;
const LUMA: Vec3 = Vec3::new(0.2126, 0.7152, 0.0722);

#[derive(Clone, Copy, Default)]
struct Signal {
    rgb: [f32; 3],
    variance: f32,
}
impl Signal {
    fn new(rgb: Vec3, variance: f64) -> Self {
        Self {
            rgb: rgb.to_array().map(|x| x.min(1e30) as f32),
            variance: variance.clamp(0., 1e30) as f32,
        }
    }
    fn value(self) -> Vec3 {
        Vec3::from_array(self.rgb.map(f64::from))
    }
}

#[derive(Clone, Copy, Default)]
struct Pixel {
    signal: Signal,
    position: [f32; 3],
    normal: [f32; 3],
    gain: [f32; 3],
    footprint: f32,
    part: u32,
    hits: u16,
}

fn sample_pixel<T: Shading>(
    stage: &Lighting<'_, T>,
    camera: Camera,
    seq: &Samples,
    [w, h]: [usize; 2],
    x: usize,
    y: usize,
) -> Pixel {
    let mut first: Option<ShadingPoint> = None;
    let mut mixed = false;
    let mut base = Vec3::ZERO;
    let mut sum = Vec3::ZERO;
    let mut second = 0.;
    let mut hits = 0;
    for (s, &[a, b]) in seq.offsets().iter().enumerate() {
        let ray = camera.ray((x as f64 + a) / w as f64, (y as f64 + b) / h as f64);
        let mut stream = seq.stream((y * w + x) as u32, s);
        if let Some((radiance, point)) = stage.sample(ray, &mut stream) {
            if let Some(prev) = first {
                if prev.part != point.part || prev.guide.dot(point.guide) < 0.975 {
                    mixed = true;
                }
            } else {
                first = Some(point);
            }
            hits += 1;
            base += point.base;
            sum += radiance;
            second += radiance.dot(LUMA).powi(2);
        } else {
            mixed = true;
        }
    }
    let Some(point) = first else {
        return Pixel {
            part: MIXED,
            ..Pixel::default()
        };
    };
    let n = hits as f64;
    let mean = sum / n;
    let gain = Vec3::splat(0.16) + base * (0.84 / n);
    let variance =
        (second / n - mean.dot(LUMA).powi(2)).max(0.) / ((n - 1.).max(1.) * gain.dot(LUMA).powi(2));
    let distance = if camera.fov_radians.is_some() {
        camera.depth(point.p) / camera.space.unit
    } else {
        1.
    };
    Pixel {
        signal: Signal::new(mean / gain, variance),
        position: point.p.to_array().map(|x| x as f32),
        normal: point.guide.to_array().map(|x| x as f32),
        gain: gain.to_array().map(|x| x as f32),
        footprint: (2. * camera.half * distance / h as f64) as f32,
        hits,
        part: if mixed { MIXED } else { point.part },
    }
}

fn reconstruct(pixels: &[Pixel], w: usize, h: usize, i: usize, step: usize) -> Signal {
    let c = pixels[i];
    if c.part == MIXED {
        return c.signal;
    }
    let x = i % w;
    let y = i / w;
    let n = Vec3::from_array(c.normal.map(f64::from));
    let pos = Vec3::from_array(c.position.map(f64::from));
    let radius = c.footprint as f64 * step as f64;
    let rgb = c.signal.value();
    let mut sum = rgb * 4.;
    let mut weight = 4.;
    let mut variance = 16. * c.signal.variance as f64;
    let local = (0.008 + 0.018 * rgb.dot(LUMA)).powi(2);
    for dy in [-1, 0, 1] {
        let row = y.wrapping_add_signed(dy * step as isize);
        if row >= h {
            continue;
        }
        for dx in [-1, 0, 1] {
            let col = x.wrapping_add_signed(dx * step as isize);
            if col >= w || (dx == 0 && dy == 0) {
                continue;
            }
            let q = pixels[row * w + col];
            if q.part != c.part {
                continue;
            }
            let delta = Vec3::from_array(q.position.map(f64::from)) - pos;
            // Accept sloped coplanar faces. Reject a second layer even
            // when it uses the same material and belongs to the same part.
            if delta.dot(n).abs() > radius * 0.65 || delta.length_squared() > radius * radius * 64.
            {
                continue;
            }
            let cosine = n.dot(Vec3::from_array(q.normal.map(f64::from))).min(1.);
            if cosine < 0.92 {
                continue;
            }
            let v = q.signal.value();
            let diff = (v - rgb).length_squared() / 3.;
            let noise = (q.signal.variance as f64 + c.signal.variance as f64) * 3. + local;
            let position = if dx == 0 || dy == 0 { 2. } else { 1. };
            let k = position * cosine.powi(48) * noise / (noise + diff);
            sum += v * k;
            weight += k;
            variance += k * k * q.signal.variance as f64;
        }
    }
    Signal::new(sum / weight, variance / (weight * weight))
}

pub(crate) fn render<T: Shading>(
    stage: &Lighting<'_, T>,
    camera: Camera,
    look: &Look,
) -> Result<Image> {
    let [w, h] = look.size.map(|x| x as usize);
    let workers = image::workers(look);
    let samples = look.samples;
    let seq = Samples::new(samples, look.seed);
    let mut frame = vec![Pixel::default(); w * h];
    image::rows(&mut frame, w, workers, |y, row| {
        for (x, p) in row.iter_mut().enumerate() {
            *p = sample_pixel(stage, camera, &seq, [w, h], x, y);
        }
    })?;
    if look.denoise && look.samples > 1 {
        let mut next = vec![Signal::default(); w * h];
        for step in [1, 2, 4] {
            image::rows(&mut next, w, workers, |y, row| {
                for (x, s) in row.iter_mut().enumerate() {
                    *s = reconstruct(&frame, w, h, y * w + x, step);
                }
            })?;
            for (p, s) in frame.iter_mut().zip(&next) {
                p.signal = *s;
            }
        }
    }
    let halo = look.bloom.as_ref().filter(|b| b.strength > 0.).map(|b| {
        crate::bloom::Halo::build(w, h, b, |i| {
            let p = frame[i];
            let gain = Vec3::from_array(p.gain.map(f64::from));
            p.signal.value() * gain * (p.hits as f64 / samples as f64 * stage.world.exposure)
        })
    });
    let mut pixels = vec![0; 4 * w * h];
    image::rows(&mut pixels, w * 4, workers, |y, row| {
        for (x, (pixel, p)) in row.chunks_exact_mut(4).zip(&frame[y * w..]).enumerate() {
            let gain = Vec3::from_array(p.gain.map(f64::from));
            let mut sum = p.signal.value() * gain * p.hits as f64;
            if let Some(b) = &halo {
                let extra = b.at(x, y);
                sum += extra * (p.hits as f64 / stage.world.exposure);
                if p.hits == 0 {
                    if let Some(bg) = stage.world.background {
                        let color = stage.world.display(bg + extra);
                        pixel[..3].copy_from_slice(&crate::color::encode(color));
                        pixel[3] = 255;
                        continue;
                    }
                }
            }
            image::store(
                Pass::Beauty,
                pixel,
                sum,
                p.hits as u32,
                samples,
                stage.world,
            );
        }
    })?;
    Ok(Image {
        size: look.size,
        pass: Pass::Beauty,
        pixels,
        camera,
        samples,
        workers,
    })
}
