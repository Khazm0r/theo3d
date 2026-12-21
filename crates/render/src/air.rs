//! Camera-segment single scattering. Each sample has an independent shadow
//! ray. Clip the integration domain to the actual cone and first surface so
//! a narrow shaft remains visible even with a small number of strata.
use crate::{
    Color, Error, Ray, Result, Vec3,
    brdf::Basis,
    camera::{Space, direction},
    lighting::{Lighting, Shading},
    sample::Stream,
    world::Kind,
};
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AtmosphereSpec {
    /// Extinction in inverse metres.
    pub density: f64,
    pub color: Color,
    pub distance: f64,
    pub start: f64,
    pub anisotropy: f64,
    pub steps: u32,
    #[serde(deserialize_with = "crate::strict::optional")]
    pub mist: Option<crate::MistSpec>,
}
impl Default for AtmosphereSpec {
    fn default() -> Self {
        Self {
            density: 0.015,
            color: Color::Hex("b8cade".into()),
            distance: 150.,
            start: 0.,
            anisotropy: 0.25,
            steps: 4,
            mist: None,
        }
    }
}
#[derive(Clone, Copy)]
pub(crate) struct Atmosphere {
    pub density: f64,
    pub color: Vec3,
    pub distance: f64,
    pub(crate) start: f64,
    pub(crate) g: f64,
    pub(crate) steps: u32,
    pub(crate) mist: Option<crate::mist::Mist>,
    center: Vec3,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpotSpec {
    pub target: [f64; 3],
    pub inner: f64,
    pub outer: f64,
    #[serde(default)]
    pub breakup: f64,
    #[serde(default)]
    pub seed: u32,
    #[serde(default, deserialize_with = "crate::strict::optional")]
    pub gobo: Option<GoboSpec>,
}

/// Angular mask on the source plane. Both surfaces and air see the same
/// projected pattern, even when the camera or the mist moves.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GoboSpec {
    pub scale: [f64; 2],
    pub rotate: f64,
    pub cutoff: f64,
    pub softness: f64,
}
impl Default for GoboSpec {
    fn default() -> Self {
        Self {
            scale: [1.; 2],
            rotate: 0.,
            cutoff: 0.,
            softness: 1.,
        }
    }
}
#[derive(Clone, Copy)]
pub(crate) struct Gobo {
    pub axes: [f64; 4],
    pub offset: f64,
    pub slope: f64,
}
impl GoboSpec {
    fn checked(self, path: &str) -> Result<Gobo> {
        for (key, value, lo, hi) in [
            ("scale[0]", self.scale[0], 0.05, 16.),
            ("scale[1]", self.scale[1], 0.05, 16.),
            ("rotate", self.rotate, -360., 360.),
            ("cutoff", self.cutoff, -1., 1.),
            ("softness", self.softness, 0.02, 2.),
        ] {
            if !(lo..=hi).contains(&value) {
                return Err(Error::invalid(
                    format!("{path}.spot.gobo.{key}"),
                    format!("expected {lo}..{hi}"),
                ));
            }
        }
        let (s, c) = libm::sincos(self.rotate.to_radians());
        let [a, b] = self.scale;
        let slope = 1.53 / self.softness;
        Ok(Gobo {
            axes: [a * c, a * s, -b * s, b * c],
            offset: 0.44 - self.cutoff * slope,
            slope,
        })
    }
}
#[derive(Clone, Copy)]
pub(crate) struct Cone {
    pub(crate) mask: Gobo,
    pub frame: Basis,
    pub inner: f64,
    pub outer: f64,
    pub(crate) cosine: f64,
    pub(crate) feather: f64,
    pub(crate) stretch: f64,
    pub(crate) breakup: f64,
    pub(crate) seed: u32,
}
impl Cone {
    pub fn new(s: &SpotSpec, space: Space, p: Vec3, path: &str) -> Result<Self> {
        if !(0.1..=89.).contains(&s.outer)
            || !(0.0..s.outer).contains(&s.inner)
            || s.outer - s.inner < 1e-4
        {
            return Err(Error::invalid(
                format!("{path}.spot"),
                "expected 0 <= inner < outer, outer 0.1..89 degrees and a gap >= 0.0001",
            ));
        }
        if !(0.0..=1.).contains(&s.breakup) {
            return Err(Error::invalid(
                format!("{path}.spot.breakup"),
                "expected 0..1",
            ));
        }
        let target = space.local(Vec3::from_array(s.target));
        let axis = direction(target - p, &format!("{path}.spot.target"))?;
        let outer = s.outer.to_radians();
        let inner = s.inner.to_radians();
        let cosine = libm::cos(outer);
        Ok(Self {
            frame: Basis::new(axis),
            mask: s.gobo.unwrap_or_default().checked(path)?,
            inner,
            outer,
            cosine,
            feather: (libm::cos(inner) - cosine).recip(),
            stretch: cosine / libm::sin(outer),
            breakup: s.breakup,
            seed: s.seed,
        })
    }

    /// The aperture pattern is fixed to the light, not the camera. A point on
    /// any ray from the source receives the same modulation at every depth.
    pub fn gain(&self, out: Vec3) -> f64 {
        let z = out.dot(self.frame.n);
        if z <= self.cosine {
            return 0.;
        }
        let u = ((z - self.cosine) * self.feather).min(1.);
        let mut gain = u * u * (3. - 2. * u);
        if self.breakup > 0. {
            let uv =
                Vec3::new(out.dot(self.frame.x), out.dot(self.frame.y), 0.17) * (self.stretch / z);
            let [a, b, c, d] = self.mask.axes;
            let uv = Vec3::new(a * uv.x + b * uv.y, c * uv.x + d * uv.y, uv.z);
            let f = crate::detail::noise_value(uv * 5., self.seed)
                + 0.48 * crate::detail::noise_value(uv * 13., self.seed ^ 0x7261)
                + 0.27 * crate::detail::noise_value(uv * 28., self.seed ^ 0xfabc);
            let k = (self.mask.offset + f * self.mask.slope).clamp(0., 1.);
            gain *= 1. - self.breakup * (1. - k * k * (3. - 2. * k));
        }
        gain
    }

    /// Intersection of the positive nappe of an infinite cone with a segment.
    fn interval(&self, origin: Vec3, dir: Vec3, start: f64, end: f64) -> Option<(f64, f64)> {
        let a = origin.dot(self.frame.n);
        let b = dir.dot(self.frame.n);
        let mut lo = start;
        let mut hi = end;
        if b > 0. {
            lo = lo.max(-a / b)
        } else if b < 0. {
            hi = hi.min(-a / b)
        } else if a <= 0. {
            return None;
        }
        if lo >= hi {
            return None;
        }
        let k = self.cosine * self.cosine;
        let qa = b * b - k * dir.length_squared();
        let qb = a * b - k * origin.dot(dir);
        let qc = a * a - k * origin.length_squared();
        let mut cuts = [lo, hi, hi, hi];
        if qa == 0. {
            if qb != 0. {
                cuts[2] = (-qc / (2. * qb)).clamp(lo, hi)
            }
        } else {
            let disc = qb * qb - qa * qc;
            if disc >= 0. {
                let q = -qb - disc.sqrt().copysign(qb);
                if q != 0. {
                    cuts[2] = (q / qa).clamp(lo, hi);
                    cuts[3] = (qc / q).clamp(lo, hi);
                } else {
                    cuts[2] = (-qb / qa).clamp(lo, hi)
                }
            }
        }
        cuts.sort_unstable_by(f64::total_cmp);
        for span in cuts.windows(2) {
            if span[0] >= span[1] {
                continue;
            }
            let t = 0.5 * (span[0] + span[1]);
            if (qa * t + 2. * qb) * t + qc > 0. {
                return Some((span[0], span[1]));
            }
        }
        None
    }
}
impl Atmosphere {
    pub fn new(s: &AtmosphereSpec, center: Vec3, time: f64) -> Result<Self> {
        for (field, val, lo, hi) in [
            ("density", s.density, 0., 20.),
            ("distance", s.distance, 1e-4, 2e6),
            ("anisotropy", s.anisotropy, -0.95, 0.95),
        ] {
            if !(lo..=hi).contains(&val) {
                return Err(Error::invalid(
                    format!("atmosphere.{field}"),
                    format!("expected {lo}..{hi}"),
                ));
            }
        }
        if !(0.0..s.distance).contains(&s.start) {
            return Err(Error::invalid(
                "atmosphere.start",
                "expected 0 <= start < distance",
            ));
        }
        if !(1..=24).contains(&s.steps) {
            return Err(Error::invalid("atmosphere.steps", "expected 1..24"));
        }
        Ok(Self {
            center,
            mist: s.mist.as_ref().map(|m| m.checked(time)).transpose()?,
            density: s.density,
            color: s.color.read("atmosphere.color")?,
            distance: s.distance,
            start: s.start,
            g: s.anisotropy,
            steps: s.steps,
        })
    }

    fn phase(self, cosine: f64) -> f64 {
        let d = 1. + self.g * self.g - 2. * self.g * cosine.clamp(-1., 1.);
        let hg = (1. - self.g * self.g) / (4. * std::f64::consts::PI * d * d.sqrt());
        self.mist.map_or(hg, |m| {
            hg + m.halo * (0.25 * std::f64::consts::FRAC_1_PI - hg)
        })
    }

    pub fn segment<T: Shading>(
        self,
        stage: &Lighting<'_, T>,
        ray: Ray,
        depth: f64,
        color: Vec3,
        stream: &mut Stream<'_>,
    ) -> Vec3 {
        let unit = stage.world.unit;
        let metres = (depth * unit).min(self.distance);
        if metres <= self.start || self.density == 0. {
            return color;
        }
        let lo = self.start / unit;
        let hi = metres / unit;
        let origin_z = ray.origin.z * unit + self.center.z;
        let start_z = origin_z + ray.dir.z * self.start;
        let fog = self
            .mist
            .map_or(1., |m| m.average(start_z, origin_z + ray.dir.z * metres));
        let through = libm::exp(-self.density * (metres - self.start) * fog);
        let mut incoming = self.color.lerp(color, through);
        for light in &stage.world.lights {
            if light.volume == 0. || light.power == 0. {
                continue;
            }
            let (start, end) =
                if let (Some(cone), Kind::Point { position }) = (light.cone, light.kind) {
                    let Some(span) = cone.interval(ray.origin - position, ray.dir, lo, hi) else {
                        continue;
                    };
                    span
                } else {
                    (lo, hi)
                };
            // Restrict strata to the illuminated sphere as well as the
            // cone, so a nearby fill light cannot disappear between steps.
            let (start, end) =
                if let (Some(range), Kind::Point { position }) = (light.range, light.kind) {
                    let v = position - ray.origin;
                    let mid = v.dot(ray.dir);
                    let extent = light.area.map_or(0., |a| (a.x + a.y).length() * 0.5);
                    let half_squared =
                        (range / unit + extent).powi(2) - (v - mid * ray.dir).length_squared();
                    if half_squared <= 0. {
                        continue;
                    }
                    let half = half_squared.sqrt();
                    let span = (start.max(mid - half), end.min(mid + half));
                    if span.0 >= span.1 {
                        continue;
                    }
                    span
                } else {
                    (start, end)
                };
            let step = (end - start) / self.steps as f64;
            let jitter = stream.next();
            for i in 0..self.steps {
                let t = start + step * (i as f64 + jitter);
                let p = ray.origin + t * ray.dir;
                let Some((l, intensity, distance)) = light.sample(p, unit, stream) else {
                    continue;
                };
                let shadow = Ray { origin: p, dir: l };
                let visibility = stage.trace.visibility(shadow, distance, 0.);
                if visibility == Vec3::ZERO
                    || stage.floor(shadow).is_some_and(|(z, _)| z < distance)
                {
                    continue;
                }
                let camera_distance = t * unit - self.start;
                let lamp_distance = if distance.is_finite() {
                    distance * unit
                } else {
                    0.
                };
                let (path, local) = if let Some(m) = self.mist {
                    let pos = p * unit + self.center;
                    (
                        camera_distance * m.average(start_z, pos.z)
                            + lamp_distance * m.average(pos.z, pos.z + lamp_distance * l.z),
                        m.profile(pos.z) * m.albedo(pos),
                    )
                } else {
                    (camera_distance + lamp_distance, 1.)
                };
                let transmittance = libm::exp(-self.density * path) * local;
                // Regularise the inverse-square singularity inside 5 cm of a
                // point source. Surface lighting uses the original falloff.
                let cap = if distance.is_finite() {
                    (distance * unit / 0.05).min(1.).powi(2)
                } else {
                    1.
                };
                let weight = light.volume
                    * self.phase(ray.dir.dot(l))
                    * self.density
                    * step
                    * unit
                    * transmittance
                    * cap;
                incoming += intensity * weight * visibility;
            }
        }
        incoming
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cone() -> Cone {
        let space = Space::from_bounds(theo_geom::Bounds {
            min: -Vec3::ONE,
            max: Vec3::ONE,
        });
        Cone::new(
            &SpotSpec {
                target: [0., 0., 1.],
                inner: 20.,
                outer: 45.,
                breakup: 0.,
                seed: 0,
                gobo: None,
            },
            space,
            Vec3::ZERO,
            "test",
        )
        .unwrap()
    }
    #[test]
    fn gobo_moves_with_the_source_and_can_only_remove_radiance() {
        let plain = cone();
        let mut a = plain;
        a.breakup = 0.93;
        a.seed = 728;
        a.mask = GoboSpec {
            scale: [0.18, 2.1],
            rotate: 26.,
            cutoff: 0.1,
            softness: 0.62,
        }
        .checked("test")
        .unwrap();
        let mut b = a;
        b.mask = GoboSpec {
            scale: [0.18, 2.1],
            rotate: 116.,
            cutoff: 0.1,
            softness: 0.62,
        }
        .checked("test")
        .unwrap();
        let mut changed = 0;
        for i in -12..=12 {
            for j in -12..=12 {
                let v = Vec3::new(i as f64, j as f64, 14.);
                let gain = a.gain(v.normalize());
                assert!(gain >= 0. && gain <= plain.gain(v.normalize()));
                assert!((gain - a.gain((v * 3.57).normalize())).abs() < 1e-10);
                if (b.gain(v.normalize()) - gain).abs() > 0.15 {
                    changed += 1;
                }
            }
        }
        assert!(changed > 50);
    }
    #[test]
    fn finite_cone_clips_both_roots_excludes_back_and_stops_at_occluder() {
        let c = cone();
        let o = Vec3::new(-3., 0., 1.);
        let (a, b) = c.interval(o, Vec3::X, 0., 6.).unwrap();
        assert!((a - 2.).abs() < 1e-12 && (b - 4.).abs() < 1e-12);
        assert_eq!(c.interval(o, Vec3::X, 0., 1.9), None);
        assert_eq!(c.interval(o, Vec3::X, 2.1, 3.8), Some((2.1, 3.8)));
        assert_eq!(c.interval(-o, -Vec3::X, 0., 6.), None);
        assert_eq!(c.interval(-Vec3::Z, Vec3::Z, 0., 4.), Some((1., 4.)));
        assert_eq!(c.gain(Vec3::Z), 1.);
        assert_eq!(c.gain(-Vec3::Z), 0.);
    }
    #[test]
    fn cone_intervals_agree_with_dense_independent_membership() {
        let c = cone();
        for i in 0..77 {
            let v = |p: f64| libm::sin((i as f64 + 0.189) * p);
            let d = Vec3::new(v(7.), v(17.), v(31.)).normalize();
            let o = Vec3::new(v(2.), v(11.), v(3.)) * 2.;
            let span = c.interval(o, d, 0.03, 5.);
            for j in 0..250 {
                let t = 0.03 + (j as f64 + 0.5) * 4.97 / 250.;
                let p = o + t * d;
                let inside = p.z > 0. && p.z * p.z > p.x * p.x + p.y * p.y;
                assert_eq!(inside, span.is_some_and(|(a, b)| a < t && t < b));
            }
        }
    }
}
