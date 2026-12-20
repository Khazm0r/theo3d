//! Isotropic metallic/roughness lighting. Directions point away from the
//! surface. Evaluation includes the cosine of incidence. See docs/render.md
//! for conventions, the energy check and sampling references.
use super::Vec3;
use std::f64::consts::{FRAC_1_PI, PI, TAU};

#[derive(Clone, Copy)]
pub(crate) struct Basis {
    pub n: Vec3,
    pub x: Vec3,
    pub y: Vec3,
}
impl Basis {
    #[inline]
    pub fn new(n: Vec3) -> Self {
        let helper = if n.z.abs() < 0.95 { Vec3::Z } else { Vec3::Y };
        let x = helper.cross(n).normalize();
        Self {
            n,
            x,
            y: n.cross(x),
        }
    }
    #[inline]
    pub fn azimuth(&self, z: f64, turn: f64) -> Vec3 {
        let r = ((1. - z) * (1. + z)).max(0.).sqrt();
        let (s, c) = libm::sincos(turn * TAU);
        self.n * z + (self.x * c + self.y * s) * r
    }
    #[inline]
    pub fn cosine(&self, [u, v]: [f64; 2]) -> Vec3 {
        self.azimuth((1. - u).sqrt(), v)
    }
}

#[inline]
fn schlick_weight(cos: f64) -> f64 {
    let t = (1. - cos).clamp(0., 1.);
    let sq = t * t;
    sq * sq * t
}
#[inline]
fn transmit(cos: f64) -> f64 {
    0.96 * (1. - schlick_weight(cos))
}

#[derive(Clone, Copy)]
pub(crate) struct Brdf {
    pub f0: Vec3,
    pub diffuse: Vec3,
    pub sheen: Vec3,
    pub roughness: f64,
    pub n: Vec3,
    pub v: Vec3,
    pub nv: f64,
    alpha: f64,
    alpha2: f64,
    smith_v: f64,
}
impl Brdf {
    #[inline]
    pub fn new(base: Vec3, metal: f64, roughness: f64, n: Vec3, v: Vec3) -> Self {
        let f0 = Vec3::splat(0.04).lerp(base, metal);
        let nv = n.dot(v).clamp(1e-8, 1.);
        let diffuse = base * ((1. - metal) * transmit(nv));
        // Guard the delta limit at a finite GGX width. Preserve the
        // requested roughness in glTF.
        let alpha = (roughness * roughness).max(0.0016);
        let alpha2 = alpha * alpha;
        let smith_v = (alpha2 + (1. - alpha2) * nv * nv).sqrt();
        Self {
            f0,
            diffuse,
            sheen: Vec3::ZERO,
            roughness,
            n,
            v,
            nv,
            alpha,
            alpha2,
            smith_v,
        }
    }

    #[inline]
    pub fn fresnel(&self, cos: f64) -> Vec3 {
        self.f0.lerp(Vec3::ONE, schlick_weight(cos))
    }

    /// BRDF times N.L and corresponding GGX visible reflection density
    /// per steradian. Correlated Smith visibility is G/(4 N.V N.L).
    #[inline]
    fn lobes(&self, l: Vec3, nl: f64) -> (Vec3, f64) {
        let h = (self.v + l).normalize_or_zero();
        let nh = self.n.dot(h).clamp(0., 1.);
        let d = 1. + (self.alpha2 - 1.) * nh * nh;
        let distribution = self.alpha2 / (PI * d * d);
        let smith_l = (self.alpha2 + (1. - self.alpha2) * nl * nl).sqrt();
        let visibility = 0.5 / (self.nv * smith_l + nl * self.smith_v);
        let spec = self.fresnel(self.v.dot(h)) * (distribution * visibility);
        let mut value = self.diffuse * (transmit(nl) * FRAC_1_PI) + spec;
        if self.sheen != Vec3::ZERO {
            // Charlie with alpha 1/2 and Neubelt visibility. D * V * nl
            // cannot exceed 1/(2 pi), so a convex mixture stays bounded.
            let d = (2. * FRAC_1_PI) * (1. - nh * nh);
            let v = 0.25 / (nl + self.nv - nl * self.nv);
            value = value * (1. - self.sheen.max_element()) + self.sheen * (d * v);
        }
        (value * nl, distribution / (2. * (self.nv + self.smith_v)))
    }
    #[inline]
    pub fn eval(&self, l: Vec3) -> Vec3 {
        let nl = self.n.dot(l);
        if nl <= 0. {
            return Vec3::ZERO;
        }
        self.lobes(l, nl.min(1.)).0
    }

    /// Importance-sample a mixture of cosine diffuse and visible GGX
    /// reflection. Sample the visible normals of the stretched hemisphere
    /// via a spherical cap (Dupuy and Benyoub, 2023).
    pub fn scatter(&self, choice: f64, uv: [f64; 2]) -> Option<(Vec3, Vec3)> {
        self.sample(choice, uv, None)
    }
    pub fn sample(
        &self,
        choice: f64,
        uv: [f64; 2],
        guide: Option<crate::indirect::Cone>,
    ) -> Option<(Vec3, Vec3)> {
        let kd = self
            .diffuse
            .max_element()
            .max(self.sheen.max_element() * 0.5);
        let ks = self.fresnel(self.nv).max_element();
        let p = if kd <= 0. {
            1.
        } else {
            (ks / (ks + kd)).clamp(0.09, 0.92)
        };
        let frame = Basis::new(self.n);
        let guide = guide.filter(|_| kd > 0.);
        let w = guide.map_or(0., |g| g.weight);
        let l = if let Some(cone) = guide.filter(|_| choice < w) {
            cone.sample(uv)
        } else if choice < w + (1. - w) * p {
            let stretch = |d: Vec3| {
                (d * self.alpha + self.n * ((1. - self.alpha) * self.n.dot(d))).normalize_or_zero()
            };
            let wo = stretch(self.v);
            let z = 1. - uv[0] * (1. + wo.dot(self.n));
            let micro = stretch(wo + frame.azimuth(z, uv[1]));
            micro * (2. * self.v.dot(micro)) - self.v
        } else {
            frame.cosine(uv)
        };
        let nl = self.n.dot(l).min(1.);
        if nl <= 0. {
            return None;
        }
        let (value, pdf_spec) = self.lobes(l, nl);
        let local = p * pdf_spec + (1. - p) * nl * FRAC_1_PI;
        let pdf = guide.map_or(local, |g| local * (1. - w) + w * g.pdf(l));
        Some((l, value / pdf))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn view(nv: f64, metal: f64, r: f64) -> Brdf {
        Brdf::new(
            Vec3::ONE,
            metal,
            r,
            Vec3::Z,
            Vec3::new((1. - nv * nv).sqrt(), 0., nv),
        )
    }
    #[test]
    fn metal_has_no_diffuse_and_dielectric_starts_at_four_percent() {
        let a = view(1., 0., 1.);
        assert_eq!(a.fresnel(1.), Vec3::splat(0.04));
        assert_eq!(a.fresnel(0.), Vec3::ONE);
        let b = view(1., 1., 1.);
        assert_eq!(b.diffuse, Vec3::ZERO);
        assert!((b.eval(Vec3::Z).x - 0.25 / PI).abs() < 1e-12);
        assert!((a.eval(Vec3::Z).x - (0.96 * 0.96 + 0.01) / PI).abs() < 1e-12);
        assert_eq!(a.eval(-Vec3::Z), Vec3::ZERO);
    }
    #[test]
    fn reciprocal_brdf_in_linear_radiance() {
        let base = Vec3::new(0.78, 0.22, 0.04);
        let n = Vec3::new(1., -0.5, 2.).normalize();
        let l = Vec3::new(0., 1., 1.).normalize();
        let v = Vec3::new(-1., 0.4, 1.).normalize();
        let a = Brdf::new(base, 0.6, 0.37, n, v).eval(l) / n.dot(l);
        let b = Brdf::new(base, 0.6, 0.37, n, l).eval(v) / n.dot(v);
        assert!((a - b).length() < 1e-12);
    }

    // Midpoint quadrature in theta and phi. Includes the sin(theta)
    // measure and deliberately does not use the scattering sampler.
    fn integrate(b: Brdf, steps: usize) -> f64 {
        let mut sum = 0.;
        let d = PI / (2. * steps as f64);
        let turns: Vec<_> = (0..2 * steps)
            .map(|i| libm::sincos((i as f64 + 0.5) * d))
            .collect();
        for j in 0..steps {
            let (s, c) = libm::sincos((j as f64 + 0.5) * d);
            let mut row = 0.;
            for &(y, x) in &turns {
                row += b.eval(Vec3::new(x * s, y * s, c)).x;
            }
            // Reflection symmetry about the plane of the outgoing ray.
            sum += row * s;
        }
        2. * sum * d * d
    }
    #[test]
    fn white_furnace_stays_within_energy_budget() {
        let profile = std::env::var_os("THEO_ENERGY_PROFILE").is_some();
        let steps = if profile { 768 } else { 128 };
        for nv in [1., 0.65, 0.25, 0.1] {
            for r in [0.25, 0.5, 0.75, 1.] {
                let a = integrate(view(nv, 0., r), steps);
                let b = integrate(view(nv, 1., r), steps);
                for metal in [0., 0.25, 0.5, 0.75, 1.] {
                    let v = a * (1. - metal) + b * metal;
                    assert!(
                        (0.20..=1.005).contains(&v),
                        "nv={nv} rough={r} metal={metal} value={v}"
                    );
                }
                if profile {
                    println!("nv={nv:.2},r={r:.2},dielectric={a:.8},metal={b:.8}");
                }
            }
        }
    }

    #[test]
    fn importance_samples_agree_with_independent_quadrature() {
        use crate::sample::Samples;
        for (nv, metal, r) in [
            (0.8, 0., 0.5),
            (1., 1., 0.28),
            (0.5, 0.5, 0.6),
            (0.25, 1., 0.9),
        ] {
            let b = view(nv, metal, r);
            let expected = integrate(b, 96);
            let seq = Samples::new(256, 0);
            let mut sum = 0.;
            for p in 0..32 {
                for i in 0..256 {
                    let mut stream = seq.stream(p, i);
                    if let Some((l, weight)) = b.scatter(stream.next(), stream.pair()) {
                        assert!((l.length() - 1.).abs() < 1e-10 && weight.is_finite());
                        sum += weight.x;
                    }
                }
            }
            let actual = sum / 8192.;
            assert!(
                (actual - expected).abs() < 0.012,
                "{nv} {metal} {r} {actual} vs {expected}"
            );
        }
    }
}
