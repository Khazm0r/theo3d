//! Soft highlights from pre-display, scene-linear radiance. Keep the
//! original coverage and all data passes intact. A quarter-size buffer
//! limits auxiliary storage even on large render targets.
use crate::{Error, Result, Vec3};
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BloomSpec {
    pub threshold: f64,
    pub strength: f64,
    /// Approximate blur radius as a fraction of image height.
    pub radius: f64,
}
impl Default for BloomSpec {
    fn default() -> Self {
        Self {
            threshold: 1.,
            strength: 0.14,
            radius: 0.026,
        }
    }
}
impl BloomSpec {
    pub(crate) fn check(&self) -> Result<()> {
        for (field, val, min, max) in [
            ("threshold", self.threshold, 0., 1e4),
            ("strength", self.strength, 0., 2.),
            ("radius", self.radius, 0.001, 0.25),
        ] {
            if !(min..=max).contains(&val) {
                return Err(Error::invalid(
                    format!("bloom.{field}"),
                    format!("expected {min}..{max}"),
                ));
            }
        }
        Ok(())
    }
}

pub(super) struct Halo {
    w: usize,
    h: usize,
    values: Vec<Vec3>,
}
const STEP: usize = 4;
impl Halo {
    pub(super) fn build<F: Fn(usize) -> Vec3>(
        width: usize,
        height: usize,
        s: &BloomSpec,
        radiance: F,
    ) -> Self {
        let w = width.div_ceil(STEP);
        let h = height.div_ceil(STEP);
        let mut values = vec![Vec3::ZERO; w * h];
        for y in 0..height {
            for x in 0..width {
                let rgb = radiance(y * width + x);
                let peak = rgb.max_element();
                if peak > s.threshold {
                    // Limit the bloom contribution of a single extremely
                    // bright path without clipping the underlying highlight.
                    let k = (peak - s.threshold).min(48.) / peak;
                    values[y / STEP * w + x / STEP] += rgb * k;
                }
            }
        }
        for y in 0..h {
            for x in 0..w {
                let n = (width - x * STEP).min(STEP) * (height - y * STEP).min(STEP);
                values[y * w + x] *= s.strength / n as f64;
            }
        }
        let mut tmp = vec![Vec3::ZERO; w * h];
        let r = (s.radius * height as f64 / STEP as f64).round().max(1.) as usize;
        for radius in [r.div_ceil(2), r, r] {
            for y in 0..h {
                blur(&values, &mut tmp, y * w, 1, w, radius);
            }
            for x in 0..w {
                blur(&tmp, &mut values, x, w, h, radius);
            }
        }
        Self { w, h, values }
    }

    pub(super) fn at(&self, x: usize, y: usize) -> Vec3 {
        let axis = |coord: usize, n: usize| {
            let u = ((coord as f64 + 0.5) / STEP as f64 - 0.5).clamp(0., (n - 1) as f64);
            let a = u as usize;
            (a, (a + 1).min(n - 1), u - a as f64)
        };
        let (a, b, u) = axis(x, self.w);
        let (c, d, v) = axis(y, self.h);
        let row = |i: usize| self.values[i * self.w + a].lerp(self.values[i * self.w + b], u);
        row(c).lerp(row(d), v).max(Vec3::ZERO)
    }
}
fn blur(src: &[Vec3], dst: &mut [Vec3], offset: usize, stride: usize, n: usize, r: usize) {
    let sample = |i: usize| src[offset + stride * i.min(n - 1)];
    let mut sum = sample(0) * (r + 1) as f64;
    for i in 1..=r {
        sum += sample(i)
    }
    for i in 0..n {
        dst[offset + stride * i] = sum / (2 * r + 1) as f64;
        sum += sample(i + r + 1) - sample(i.saturating_sub(r));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn odd_dimensions_and_tiny_constant_images_preserve_dc() {
        for (w, h) in [(1, 1), (3, 7), (131, 67), (2, 401)] {
            let s = BloomSpec {
                threshold: 1.,
                strength: 0.5,
                radius: 0.21,
            };
            let b = Halo::build(w, h, &s, |_| Vec3::splat(2.));
            for p in [(0, 0), (w / 2, h / 2), (w - 1, h - 1)] {
                assert!((b.at(p.0, p.1).x - 0.5).abs() < 1e-8)
            }
        }
    }
}
