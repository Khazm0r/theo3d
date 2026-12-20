//! Exponential height fog with an analytic integral along straight segments.
//! The wisps redistribute the single-scattering albedo. They never alter
//! the integral of the extinction coefficient along the camera ray.
use crate::{Error, Result, Vec3, detail::noise_value};
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MistSpec {
    /// Metres where the density starts to fall off.
    pub height: f64,
    pub falloff: f64,
    /// Mix with a broad isotropic phase term.
    pub halo: f64,
    /// Wisp frequency in cells per metre.
    pub scale: f64,
    pub strength: f64,
    pub drift: [f64; 3],
    pub seed: u32,
}
impl Default for MistSpec {
    fn default() -> Self {
        Self {
            height: 0.,
            falloff: 0.,
            halo: 0.,
            scale: 0.6,
            strength: 0.,
            drift: [0.; 3],
            seed: 0,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Mist {
    pub height: f64,
    pub falloff: f64,
    pub halo: f64,
    pub scale: f64,
    pub strength: f64,
    pub offset: Vec3,
    pub seed: u32,
}
impl MistSpec {
    pub(crate) fn checked(&self, time: f64) -> Result<Mist> {
        for (k, v, min, max) in [
            ("height", self.height, -2e6, 2e6),
            ("falloff", self.falloff, 0., 20.),
            ("halo", self.halo, 0., 1.),
            ("scale", self.scale, 0.0001, 1000.),
            ("strength", self.strength, 0., 1.),
        ] {
            if !(min..=max).contains(&v) {
                return Err(Error::invalid(
                    format!("atmosphere.mist.{k}"),
                    format!("expected {min}..{max}"),
                ));
            }
        }
        if self.drift.iter().any(|v| !(-100.0..=100.).contains(v)) {
            return Err(Error::invalid(
                "atmosphere.mist.drift",
                "expected components in -100..100 m/s",
            ));
        }
        Ok(Mist {
            height: self.height,
            falloff: self.falloff,
            halo: self.halo,
            scale: self.scale,
            strength: self.strength,
            offset: Vec3::from_array(self.drift) * time,
            seed: self.seed,
        })
    }
}
impl Mist {
    pub fn profile(self, z: f64) -> f64 {
        libm::exp(-self.falloff * (z - self.height).max(0.))
    }
    /// Average relative density between two world heights, including a
    /// possible crossing of the constant lower layer. Symmetric in a and b.
    pub fn average(self, a: f64, b: f64) -> f64 {
        let lo = a.min(b) - self.height;
        let hi = a.max(b) - self.height;
        if hi <= 0. || self.falloff == 0. {
            return 1.;
        }
        let constant = if lo < 0. { -lo / (hi - lo) } else { 0. };
        let start = lo.max(0.);
        let x = (hi - start) * self.falloff;
        let ratio = if x < 1e-3 {
            1. - x * (0.5 - x / 6.)
        } else {
            (1. - libm::exp(-x)) / x
        };
        constant + (1. - constant) * libm::exp(-start * self.falloff) * ratio
    }
    pub fn albedo(self, point: Vec3) -> f64 {
        let p = (point - self.offset) * self.scale;
        if self.strength == 0. || !p.is_finite() || p.abs().max_element() > 1e7 {
            return 1.;
        }
        let a = noise_value(p, self.seed);
        let b = noise_value(p * 2.7 + Vec3::splat(a * 0.57), self.seed ^ 0xbce7);
        let c = noise_value(p * 7.9, self.seed ^ 0x7351);
        let u = (0.53 + 0.69 * a + 0.33 * b + 0.18 * c).clamp(0., 1.);
        1. - self.strength * (1. - u * u * (3. - 2. * u))
    }
}
