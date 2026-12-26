//! Dielectric boundaries. Directions use the outward geometric normal
//! to decide whether the ray is entering or leaving a closed medium.
use crate::{
    Color, Error, Result, Vec3,
    detail::{Detail, Site},
    material::MaterialSpec,
};
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Transmission {
    pub amount: f64,
    pub ior: f64,
    pub attenuation: Color,
    /// Tint of the entry irradiance scattered within the absorbing medium.
    pub scatter: Color,
    pub distance: f64,
    /// Approximate wall thickness in exported materials. Native rays measure
    /// the actual distance to the next intersection instead.
    pub thickness: f64,
}
impl Default for Transmission {
    fn default() -> Self {
        Self {
            amount: 1.,
            ior: 1.5,
            attenuation: Color::Linear([1.; 3]),
            scatter: Color::Linear([0.; 3]),
            distance: 1.,
            thickness: 0.1,
        }
    }
}
/// Transparent dielectric over a base material. Both layers share the
/// shading normal, with independent perceptual roughness.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CoatSpec {
    pub weight: f64,
    pub roughness: f64,
}
impl CoatSpec {
    fn checked(self, path: &str) -> Result<Self> {
        if !(0.0..=1.).contains(&self.weight) || !(0.0..=1.).contains(&self.roughness) {
            return Err(Error::invalid(
                format!("{path}.coat"),
                "expected weight and roughness in 0..1",
            ));
        }
        Ok(self)
    }
    pub(crate) fn share(self, cosine: f64) -> f64 {
        let t = 1. - cosine.clamp(0., 1.);
        self.weight * (0.04 + 0.96 * t * t * t * t * t)
    }
}
#[derive(Clone, Default)]
pub(crate) struct Effects {
    pub detail: Option<Detail>,
    pub ground: Option<std::sync::Arc<crate::ground::Ground>>,
    pub optics: Optics,
}
#[derive(Clone, Copy, Default)]
pub(crate) struct Optics {
    pub water: bool,
    pub sheen: Vec3,
    pub emission: Vec3,
    pub glass: Option<Glass>,
    pub coat: Option<CoatSpec>,
    pub shore: Option<crate::detail::Shore>,
}
#[derive(Clone, Copy)]
pub(crate) struct Glass {
    pub amount: f64,
    pub ior: f64,
    pub attenuation: Vec3,
    pub scatter: Vec3,
    pub distance: f64,
    pub thickness: f64,
    pub(crate) absorption: Vec3,
}
pub(crate) struct Interface {
    pub reflection: Vec3,
    pub transmitted: Option<Vec3>,
    pub fresnel: f64,
}
impl Glass {
    pub fn new(s: &Transmission, path: &str) -> Result<Self> {
        for (key, val, min, max) in [
            ("amount", s.amount, 0.0001, 1.),
            ("ior", s.ior, 1., 3.),
            ("distance", s.distance, 1e-6, 1e6),
            ("thickness", s.thickness, 1e-6, 1e6),
        ] {
            if !(min..=max).contains(&val) {
                return Err(Error::invalid(
                    format!("{path}.{key}"),
                    format!("expected {min}..{max}"),
                ));
            }
        }
        let attenuation = s.attenuation.read(&format!("{path}.attenuation"))?;
        let absorption = Vec3::from_array(
            attenuation
                .to_array()
                .map(|x| -libm::log(x.max(1e-30)) / s.distance),
        );
        Ok(Self {
            amount: s.amount,
            ior: s.ior,
            attenuation,
            scatter: s.scatter.read(&format!("{path}.scatter"))?,
            distance: s.distance,
            thickness: s.thickness,
            absorption,
        })
    }
    pub fn absorb(&self, metres: f64) -> Vec3 {
        Vec3::from_array(
            self.absorption
                .to_array()
                .map(|k| if k == 0. { 1. } else { libm::exp(-k * metres) }),
        )
    }
    pub fn reflectance(&self) -> f64 {
        ((self.ior - 1.) / (self.ior + 1.)).powi(2)
    }
    pub fn boundary(&self, incoming: Vec3, n: Vec3, entering: bool) -> Interface {
        // n faces the incident medium. Compute unpolarised Fresnel using
        // both polarizations and preserve total internal reflection.
        let cos_i = (-incoming.dot(n)).clamp(0., 1.);
        let reflection = incoming + 2. * cos_i * n;
        if self.ior == 1. {
            return Interface {
                reflection,
                transmitted: Some(incoming),
                fresnel: 0.,
            };
        }
        let eta = if entering { self.ior.recip() } else { self.ior };
        let disc = 1. - eta * eta * (1. - cos_i * cos_i);
        if disc <= 0. {
            return Interface {
                reflection,
                transmitted: None,
                fresnel: 1.,
            };
        }
        let cos_t = disc.sqrt();
        let transmitted = eta * incoming + (eta * cos_i - cos_t) * n;
        let s = (eta * cos_i - cos_t) / (eta * cos_i + cos_t);
        let p = (cos_i - eta * cos_t) / (cos_i + eta * cos_t);
        Interface {
            reflection,
            transmitted: Some(transmitted),
            fresnel: 0.5 * (s * s + p * p),
        }
    }
}

impl Effects {
    pub fn new(s: &MaterialSpec, path: &str) -> Result<Self> {
        if s.emission.iter().any(|e| !(0.0..=1e5).contains(e)) {
            return Err(Error::invalid(
                format!("{path}.emission"),
                "expected linear radiance in 0..100000",
            ));
        }
        if s.transmission.is_some() && s.metal != 0. {
            return Err(Error::invalid(
                format!("{path}.transmission"),
                "transmission requires a dielectric with metal=0",
            ));
        }
        Ok(Self {
            detail: s
                .detail
                .as_ref()
                .map(|d| Detail::new(d, &format!("{path}.detail")))
                .transpose()?,
            ground: s
                .ground
                .as_ref()
                .map(|g| crate::ground::shared(g, &format!("{path}.ground")))
                .transpose()?,
            optics: Optics {
                shore: None,
                water: s
                    .detail
                    .as_ref()
                    .is_some_and(|d| d.pattern == crate::FinishPattern::Current),
                sheen: s.sheen.read(&format!("{path}.sheen"))?,
                emission: Vec3::from_array(s.emission),
                coat: s
                    .coat
                    .map(|c| c.checked(path))
                    .transpose()?
                    .filter(|c| c.weight > 0.),
                glass: s
                    .transmission
                    .as_ref()
                    .map(|t| Glass::new(t, &format!("{path}.transmission")))
                    .transpose()?,
            },
        })
    }
    /// Set once for each rendered view, including reused library meshes.
    pub fn set_time(&mut self, time: f64) {
        if let Some(detail) = &mut self.detail {
            detail.set_time(time);
        }
    }

    /// The same foam fraction occludes straight shadow connections.
    pub fn shadow_glass(&self, point: Vec3) -> Option<Glass> {
        let mut g = self.optics.glass?;
        if let Some(d) = self
            .detail
            .filter(|d| d.flow.is_some_and(|f| f.foam > 0. || f.crest.is_some()))
        {
            g.amount *= 1. - d.foam_at(point);
        }
        (g.amount > 0.).then_some(g)
    }

    /// Keep a bumped normal on the visible side of the geometric surface.
    /// The branch without a detail layer preserves the original arithmetic.
    /// `finish` is roughness and metalness.
    #[allow(clippy::too_many_arguments)]
    pub fn surface(
        &self,
        p: Vec3,
        n: Vec3,
        base: Vec3,
        finish: [f64; 2],
        ng: Vec3,
        v: Vec3,
        site: &Site,
    ) -> (Vec3, Vec3, [f64; 2], Optics) {
        let [rough, metal] = finish;
        let mut optics = self.optics;
        if let Some(ground) = &self.ground {
            let (c, b, r) = ground.apply(p, n);
            let hidden = b.dot(ng) < 0.02 || b.dot(v) <= 1e-8;
            return (c, if hidden { n } else { b }, [r, metal], optics);
        }
        if let Some(detail) = &self.detail {
            let l = detail.layer(p, n, base, rough, metal, site);
            let (b, foam) = (l.normal, l.foam);
            optics.shore = detail.shore(p);
            let opposite = b.dot(ng) < 0.02 || b.dot(v) <= 1e-8;
            if foam > 0. {
                if let Some(mut g) = optics.glass {
                    g.amount *= 1. - foam;
                    optics.glass = (g.amount > 0.).then_some(g);
                }
                // On lava the foam is a cold skin.
                optics.emission *= 1. - foam;
            }
            let b = if opposite { n } else { b };
            // The rest keeps its highlights, so the colour makes up for it.
            let metal = metal * l.bare;
            let room = metal * crate::detail::mirrored(b, v, l.rough);
            let color = (l.color / (1. - room)).min(Vec3::ONE);
            (color, b, [l.rough, metal - room], optics)
        } else {
            (base, n, finish, optics)
        }
    }
    pub fn record(&self, mut material: serde_json::Value) -> serde_json::Value {
        use serde_json::json;
        let e = self.optics.emission;
        if self.optics.sheen != Vec3::ZERO {
            material["extensions"]["KHR_materials_sheen"] = json!({
                "sheenColorFactor":self.optics.sheen.to_array(),
                "sheenRoughnessFactor":std::f64::consts::FRAC_1_SQRT_2
            });
        }
        if let Some(c) = self.optics.coat {
            material["extensions"]["KHR_materials_clearcoat"] =
                json!({"clearcoatFactor":c.weight,"clearcoatRoughnessFactor":c.roughness});
        }
        if e.max_element() > 0. {
            let scale = e.max_element().max(1.);
            material["emissiveFactor"] = json!((e / scale).to_array());
            if scale > 1. {
                material["extensions"]["KHR_materials_emissive_strength"] =
                    json!({"emissiveStrength":scale});
            }
        }
        if let Some(g) = self.optics.glass {
            let ext = &mut material["extensions"];
            ext["KHR_materials_ior"] = json!({"ior":g.ior});
            ext["KHR_materials_transmission"] = json!({"transmissionFactor":g.amount});
            ext["KHR_materials_volume"] = json!({"thicknessFactor":g.thickness,"attenuationColor":g.attenuation.to_array(),"attenuationDistance":g.distance});
        }
        material
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn water() -> Glass {
        Glass::new(
            &Transmission {
                ior: 4. / 3.,
                attenuation: Color::Linear([0.25, 0.5, 1.]),
                distance: 2.,
                ..Default::default()
            },
            "test",
        )
        .unwrap()
    }
    #[test]
    fn ray_crosses_a_parallel_slab_and_obeys_snell() {
        let g = water();
        let incoming = Vec3::new(0.6, 0., -0.8);
        let hit = g.boundary(incoming, Vec3::Z, true);
        let inside = hit.transmitted.unwrap();
        assert!((inside.x - 0.45).abs() < 1e-12 && (inside.length() - 1.).abs() < 1e-12);
        assert!(hit.reflection.distance(Vec3::new(0.6, 0., 0.8)) < 1e-12);
        let outgoing = g.boundary(inside, Vec3::Z, false).transmitted.unwrap();
        assert!(incoming.distance(outgoing) < 1e-12);
        assert!((g.boundary(-Vec3::Z, Vec3::Z, true).fresnel - 1. / 49.).abs() < 1e-13);
    }
    #[test]
    fn total_internal_reflection_and_absorption_are_bounded() {
        let g = water();
        let critical = g.boundary(Vec3::new(0.8, 0., -0.6), Vec3::Z, false);
        assert_eq!(critical.fresnel, 1.);
        assert!(critical.transmitted.is_none());
        assert_eq!(g.absorb(0.), Vec3::ONE);
        assert!((g.absorb(2.) - g.attenuation).length() < 1e-14);
        assert!((g.absorb(4.) - g.attenuation * g.attenuation).length() < 1e-14);
    }
}
