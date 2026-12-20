//! Analytic solid textures in metre coordinates. A value and its derivative
//! travel together, so bump shading does not require extra camera rays.
//! No UV islands, geometry displacement or scene-specific material names.
use crate::{Color, Error, Result, Vec3, brdf::Basis, sample::mix};
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum FinishPattern {
    #[default]
    Stone,
    Bark,
    Oxide,
    Ripples,
    Fabric,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DetailSpec {
    pub pattern: FinishPattern,
    /// Number of pattern cells per metre.
    pub scale: f64,
    pub axis: [f64; 3],
    pub seed: u32,
    pub bump: f64,
    pub contrast: f64,
    /// Signed variation around the underlying material's roughness.
    pub variation: f64,
    pub tint: Option<Color>,
    pub deposit: Option<DepositSpec>,
}

impl Default for DetailSpec {
    fn default() -> Self {
        Self {
            pattern: FinishPattern::Stone,
            scale: 2.,
            axis: [0., 0., 1.],
            seed: 0,
            bump: 0.18,
            contrast: 0.4,
            variation: 0.16,
            tint: None,
            deposit: None,
        }
    }
}
#[derive(Clone, Copy)]
pub(crate) struct Detail {
    pub(crate) kind: FinishPattern,
    pub(crate) scale: f64,
    pub(crate) basis: Basis,
    pub(crate) seed: u32,
    pub(crate) bump: f64,
    pub(crate) contrast: f64,
    pub(crate) variation: f64,
    pub(crate) tint: Option<Vec3>,
    pub(crate) deposit: Option<Deposit>,
}

#[derive(Clone, Copy)]
struct Field {
    f: f64,
    grad: Vec3,
}
impl Field {
    #[inline]
    fn wave(self) -> Self {
        let (s, c) = libm::sincos(self.f);
        Self {
            f: s,
            grad: self.grad * c,
        }
    }
    #[inline]
    fn ridge(self, sharp: f64) -> Self {
        // Smooth inverse ridge. No singular gradient at the centre.
        let v = 1. / (1. + self.f * self.f * sharp);
        Self {
            f: v,
            grad: self.grad * (-2. * self.f * sharp * v * v),
        }
    }
}
impl std::ops::Add for Field {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self {
            f: self.f + rhs.f,
            grad: self.grad + rhs.grad,
        }
    }
}
impl std::ops::Mul<f64> for Field {
    type Output = Self;
    fn mul(self, rhs: f64) -> Self {
        Self {
            f: self.f * rhs,
            grad: self.grad * rhs,
        }
    }
}

fn lattice(p: Vec3, seed: u32) -> Field {
    // Quintic interpolation between eight signed lattice values.
    let cell = p.floor();
    let t = p - cell;
    let u = t * t * t * (t * (t * 6. - Vec3::splat(15.)) + Vec3::splat(10.));
    let du = t * t * (t - Vec3::ONE) * (t - Vec3::ONE) * 30.;
    let [x, y, z] = cell.to_array().map(|q| q as i64 as u32);
    let at = |i: u32, j: u32, k: u32| {
        let key = x.wrapping_add(i).wrapping_mul(0x9e3779b1)
            ^ y.wrapping_add(j).wrapping_mul(0x85ebca77)
            ^ z.wrapping_add(k).wrapping_mul(0xc2b2ae3d)
            ^ seed;
        mix(key) as f64 * (2. / 4294967295.) - 1.
    };
    let a = at(0, 0, 0);
    let b = at(1, 0, 0) - a;
    let c = at(0, 1, 0) - a;
    let d = at(0, 0, 1) - a;
    let e = at(1, 1, 0) - a - b - c;
    let f = at(1, 0, 1) - a - b - d;
    let g = at(0, 1, 1) - a - c - d;
    let h = at(1, 1, 1) - a - b - c - d - e - f - g;
    let [i, j, k] = u.to_array();
    Field {
        f: a + b * i + c * j + d * k + e * i * j + f * i * k + g * j * k + h * i * j * k,
        grad: du
            * Vec3::new(
                b + e * j + f * k + h * j * k,
                c + e * i + g * k + h * i * k,
                d + f * i + g * j + h * i * j,
            ),
    }
}
/// A second, patchy pigment layer in world metres. Positive slope bias
/// favours sky-facing surfaces, negative bias favours undersides. Specular
/// clearcoat, metalness and transmission are properties of the whole finish.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DepositSpec {
    pub color: Color,
    pub scale: f64,
    pub coverage: f64,
    pub roughness: f64,
    #[serde(default)]
    pub slope: f64,
    #[serde(default)]
    pub bump: f64,
}
#[derive(Clone, Copy)]
pub(crate) struct Deposit {
    pub color: Vec3,
    pub scale: f64,
    pub coverage: f64,
    pub roughness: f64,
    pub slope: f64,
    pub bump: f64,
}
impl DepositSpec {
    fn checked(&self, path: &str) -> Result<Deposit> {
        for (k, v, min, max) in [
            ("scale", self.scale, 0.0001, 10000.),
            ("coverage", self.coverage, 0., 1.),
            ("roughness", self.roughness, 0., 1.),
            ("bump", self.bump, 0., 2.),
            ("slope", self.slope, -1., 1.),
        ] {
            if !(min..=max).contains(&v) {
                return Err(Error::invalid(
                    format!("{path}.deposit.{k}"),
                    format!("expected {min}..{max}"),
                ));
            }
        }
        Ok(Deposit {
            color: self.color.read(&format!("{path}.deposit.color"))?,
            scale: self.scale,
            coverage: self.coverage,
            roughness: self.roughness,
            slope: self.slope,
            bump: self.bump,
        })
    }
}
impl Deposit {
    fn sample(self, point: Vec3, n: Vec3, seed: u32) -> (f64, Vec3, Vec3) {
        let p = point * self.scale;
        if self.coverage == 0. || !p.is_finite() || p.abs().max_element() > 1e14 {
            return (0., self.color, Vec3::ZERO);
        }
        let a = lattice(p, seed ^ 0x74ef);
        let b = lattice(p * 3.71, seed ^ 0xb2ab);
        let c = lattice(p * 13.9, seed ^ 0x51d5);
        let d = lattice(p * 46.3, seed ^ 0x92cc);
        let noise = a.f + 0.52 * b.f + 0.31 * c.f + 0.24 * d.f;
        let bias = self.slope * n.z - self.slope.abs() * 0.5;
        let edge = 0.5 + (self.coverage - 0.5) * 6. + noise * 1.76 + bias * 1.89;
        let t = if self.coverage == 1. {
            1.
        } else {
            edge.clamp(0., 1.)
        };
        let coverage = t * t * (3. - 2. * t);
        let tint = self.color * (1. + 0.26 * b.f + 0.38 * c.f + 0.54 * d.f).max(0.);
        let ridge = (b.grad * 0.19 + c.grad * 0.48 + d.grad * 0.86) * self.bump;
        (coverage, tint, (ridge - n * n.dot(ridge)) * coverage)
    }
}

impl Detail {
    pub fn new(s: &DetailSpec, path: &str) -> Result<Self> {
        for (key, val, min, max) in [
            ("scale", s.scale, 0.0001, 10000.),
            ("bump", s.bump, 0., 2.),
            ("contrast", s.contrast, 0., 1.),
            ("variation", s.variation, -1., 1.),
        ] {
            if !(min..=max).contains(&val) {
                return Err(Error::invalid(
                    format!("{path}.{key}"),
                    format!("expected {min}..{max}"),
                ));
            }
        }
        let axis = crate::camera::direction(Vec3::from_array(s.axis), &format!("{path}.axis"))?;
        Ok(Self {
            kind: s.pattern,
            scale: s.scale,
            basis: Basis::new(axis),
            seed: s.seed,
            bump: s.bump,
            contrast: s.contrast,
            variation: s.variation,
            tint: s
                .tint
                .as_ref()
                .map(|c| c.read(&format!("{path}.tint")))
                .transpose()?,
            deposit: s.deposit.as_ref().map(|d| d.checked(path)).transpose()?,
        })
    }
    fn fields(&self, p: Vec3) -> (Field, f64, f64) {
        let n = |s: f64, stretch: Vec3, oct: u32| {
            let v = stretch * s;
            let q = lattice(p * v, self.seed.wrapping_add(oct.wrapping_mul(991)));
            Field {
                f: q.f,
                grad: q.grad * v,
            }
        };
        let noise = |s, oct| n(s, Vec3::ONE, oct);
        let x = Field {
            f: p.x,
            grad: Vec3::X,
        };
        let y = Field {
            f: p.y,
            grad: Vec3::Y,
        };
        let z = Field {
            f: p.z,
            grad: Vec3::Z,
        };
        match self.kind {
            FinishPattern::Stone => {
                let body = noise(1., 0);
                let grain = noise(3.21, 1);
                let sand = noise(10.41, 2);
                let fine = noise(32.75, 3);
                let vein = (body + grain * 0.36 + sand * 0.09).ridge(340.);
                let h = body * 0.38 + grain * 0.22 + sand * 0.089 + fine * 0.026 + vein * (-0.066);
                let v =
                    body.f * 0.54 + grain.f * 0.52 + sand.f * 0.83 + fine.f * 0.5 - vein.f * 0.63;
                (h, v, (0.32 - body.f * 0.72 + grain.f * 0.4).clamp(0., 1.))
            }
            FinishPattern::Bark => {
                let long = Vec3::new(1., 1., 0.197);
                let fibres = n(1., long, 0) + n(2.6, long, 1) * 0.46 + n(6.11, long, 2) * 0.12;
                let cuts = (fibres + n(12., long, 3) * 0.035).ridge(83.);
                let dust = noise(11., 4);
                let h = fibres * 0.55 + cuts * (-0.215) + dust * 0.047 + n(21., long, 5) * 0.027;
                (
                    h,
                    0.22 + fibres.f * 0.38 + dust.f * 0.6 - cuts.f * 1.32,
                    (cuts.f + 0.38 * dust.f).clamp(0., 1.),
                )
            }
            FinishPattern::Oxide => {
                let field = noise(1., 0) + noise(3., 1) * 0.54 + noise(9., 2) * 0.34;
                let speck = noise(28., 3);
                let edge = (field + speck * 0.14).ridge(116.);
                let patch = (0.44 + field.f * 1.46 + speck.f * 0.36).clamp(0., 1.);
                let h = field * 0.136 + edge * 0.045 + speck * 0.039;
                (
                    h,
                    field.f * 0.64 + speck.f * 0.88 - edge.f * 0.56,
                    patch * patch * (3. - 2. * patch),
                )
            }
            FinishPattern::Ripples => {
                // Phase modulation breaks the repetition of simple sine waves.
                let drift = noise(0.52, 0);
                let eddy = noise(1.63, 1);
                let a = (x * 5.7 + y * 2.15 + z * 0.87 + drift * 4.1).wave();
                let b = (y * 11.77 + x * (-2.6) + z * 3.1 + eddy * 2.7).wave();
                let c = (x * 17.42 + y * (-8.17) + z * 1.83 + eddy * 4.2).wave();
                let h = a * 0.153 + b * 0.086 + c * 0.04 + noise(6.2, 3) * 0.071;
                (
                    h,
                    0.42 * a.f + 0.25 * b.f + 0.33 * eddy.f,
                    (0.5 + 0.53 * drift.f).clamp(0., 1.),
                )
            }
            FinishPattern::Fabric => {
                let dye = noise(0.34, 0);
                let a = (x * 16. + y * 4. + z * 7. + dye).wave();
                let b = (y * 16. + z * (-6.) + x * 3.).wave();
                let h = a * 0.044 + b * 0.044 + noise(7., 1) * 0.049;
                (
                    h,
                    0.41 * a.f + 0.36 * b.f + dye.f * 0.7,
                    (0.5 + dye.f).clamp(0., 1.),
                )
            }
        }
    }

    /// The field is sampled in world metres. Changing the cell frequency
    /// leaves the typical slope intact. Only the tangent component tilts N.
    pub fn apply(&self, point: Vec3, n: Vec3, base: Vec3, rough: f64) -> (Vec3, Vec3, f64) {
        let b = self.basis;
        let p = Vec3::new(point.dot(b.x), point.dot(b.y), point.dot(b.n)) * self.scale;
        if !p.is_finite() || p.abs().max_element() > 1e14 {
            return (base, n, rough);
        }
        let (h, v, t) = self.fields(p);
        let g = b.x * h.grad.x + b.y * h.grad.y + b.n * h.grad.z;
        let tangent = g - n * g.dot(n);
        let mut slope = tangent * self.bump;
        let k = v.clamp(-1., 1.);
        let albedo = self
            .tint
            .map_or(base, |other| base.lerp(other, t * self.contrast));
        let mut color = albedo * (1. + k * self.contrast);
        let mut roughness = (rough - self.variation * k).clamp(0., 1.);
        if let Some(d) = self.deposit {
            let (w, tint, extra) = d.sample(point, n, self.seed);
            color = color.lerp(tint, w);
            roughness += (d.roughness - roughness) * w;
            slope += extra;
        }
        let normal = (n - slope / (1. + slope.length_squared() * 0.32).sqrt()).normalize_or_zero();
        (color.clamp(Vec3::ZERO, Vec3::ONE), normal, roughness)
    }
}

pub(crate) fn noise_value(p: Vec3, seed: u32) -> f64 {
    lattice(p, seed).f
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn noise_derivative_matches_central_difference_and_is_continuous() {
        for seed in [0, 2026, u32::MAX] {
            for p in [
                Vec3::new(1.3, 1.9, -4.75),
                Vec3::new(0., 2.037, 0.5),
                Vec3::splat(-0.2),
            ] {
                let field = lattice(p, seed);
                for i in 0..3 {
                    let delta = Vec3::AXES[i] * 1e-5;
                    let approx = (lattice(p + delta, seed).f - lattice(p - delta, seed).f) / 2e-5;
                    assert!((approx - field.grad[i]).abs() < 1e-6);
                }
            }
        }
    }
    #[test]
    fn every_pattern_is_repeatable_and_keeps_a_finite_outward_unit_normal() {
        for pattern in [
            FinishPattern::Stone,
            FinishPattern::Bark,
            FinishPattern::Oxide,
            FinishPattern::Ripples,
            FinishPattern::Fabric,
        ] {
            let spec = DetailSpec {
                pattern,
                bump: 2.,
                contrast: 1.,
                variation: -1.,
                ..Default::default()
            };
            let d = Detail::new(&spec, "test").unwrap();
            let n = Vec3::new(0.1, -0.2, 0.9).normalize();
            for offset in 0..40 {
                let p = Vec3::new(0.453, 0.827, -0.54) * offset as f64;
                let sample = || d.apply(p, n, Vec3::splat(0.87), 0.4);
                let (base, v, r) = sample();
                assert_eq!((base, v, r), sample());
                assert!(base.min_element() >= 0. && base.max_element() <= 1.);
                assert!(v.dot(n) > 0.42 && (v.length() - 1.).abs() < 1e-11);
                assert!((0.0..=1.).contains(&r));
            }
        }
    }
}
