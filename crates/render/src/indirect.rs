//! Direction sampling for indirect illumination. A guide is an aperture
//! proposal, never a light. Every sampled direction is still traced.
use crate::{Color, Error, Result, Vec3, brdf::Basis, camera::Space};
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkySpec {
    pub zenith: Color,
    pub horizon: Color,
    pub ground: Color,
}

#[derive(Clone, Copy)]
pub(crate) struct Sky {
    pub zenith: Vec3,
    pub horizon: Vec3,
    pub ground: Vec3,
}

impl SkySpec {
    pub(crate) fn checked(&self) -> Result<Sky> {
        Ok(Sky {
            zenith: self.zenith.read("sky.zenith")?,
            horizon: self.horizon.read("sky.horizon")?,
            ground: self.ground.read("sky.ground")?,
        })
    }
}
impl Sky {
    pub(crate) fn radiance(self, d: Vec3) -> Vec3 {
        let c = if d.z >= 0. { self.zenith } else { self.ground };
        self.horizon.lerp(c, d.z.abs().min(1.).sqrt())
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GuideSpec {
    pub target: [f64; 3],
    pub radius: f64,
    pub weight: f64,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct IndirectSpec {
    pub paths: u32,
    #[serde(deserialize_with = "crate::strict::optional")]
    pub guide: Option<GuideSpec>,
    /// Up to four alternative apertures. The best visible hemisphere match
    /// is selected again at every diffuse hit, including secondary surfaces.
    pub guides: Vec<GuideSpec>,
    /// One final, occlusion-tested environment sample from an opaque hit.
    pub sky_exit: bool,
}
impl Default for IndirectSpec {
    fn default() -> Self {
        Self {
            paths: 1,
            guide: None,
            guides: vec![],
            sky_exit: false,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Guide {
    pub target: Vec3,
    pub radius: f64,
    pub weight: f64,
}
#[derive(Clone, Copy)]
pub(crate) struct Cone {
    pub frame: Basis,
    pub cosine: f64,
    pub weight: f64,
}

impl IndirectSpec {
    pub(crate) fn checked(&self, space: Space, bounces: u32) -> Result<Vec<Guide>> {
        if !(1..=4).contains(&self.paths) {
            return Err(Error::invalid("indirect.paths", "expected 1..4"));
        }
        if bounces == 0
            && (self.paths != 1 || self.guide.is_some() || !self.guides.is_empty() || self.sky_exit)
        {
            return Err(Error::invalid(
                "indirect",
                "set bounces to at least 1 for secondary paths",
            ));
        }
        if self.guides.len() > 4 || (!self.guides.is_empty() && self.guide.is_some()) {
            return Err(Error::invalid(
                "indirect.guides",
                "choose one guide or up to four guides",
            ));
        }
        let mut result = Vec::new();
        for g in self.guide.iter().chain(&self.guides) {
            if let Some(guide) = g.checked(space)? {
                result.push(guide)
            }
        }
        Ok(result)
    }
}
impl GuideSpec {
    fn checked(&self, space: Space) -> Result<Option<Guide>> {
        let g = self;
        let target = Vec3::from_array(g.target);
        if !target.is_finite() || target.abs().max_element() > 1e8 {
            return Err(Error::invalid(
                "indirect.guide.target",
                "expected coordinates within ±100000000 metres",
            ));
        }
        if !(1e-5..=1e6).contains(&g.radius) {
            return Err(Error::invalid(
                "indirect.guide.radius",
                "expected 0.00001..1000000 metres",
            ));
        }
        if !(0.0..=0.85).contains(&g.weight) {
            return Err(Error::invalid("indirect.guide.weight", "expected 0..0.85"));
        }
        let target = space.local(target);
        let radius = g.radius / space.unit;
        if !target.is_finite() || !radius.is_finite() {
            return Err(Error::invalid(
                "indirect.guide",
                "guide outside scene coordinate range",
            ));
        }
        Ok((g.weight > 0.).then_some(Guide {
            target,
            radius,
            weight: g.weight,
        }))
    }
}

impl Guide {
    /// Directions subtended by a sphere around the proposed opening. Keep
    /// part of the original BRDF density everywhere. Disable an ill-conditioned
    /// cap when the point lies inside it, behind it or very far away.
    pub(crate) fn cone(self, point: Vec3, n: Vec3) -> Option<Cone> {
        let delta = self.target - point;
        let distance = delta.length();
        if distance <= self.radius {
            return None;
        }
        let s = self.radius / distance;
        let axis = delta / distance;
        if s < 0.02 || axis.dot(n) <= -s {
            return None;
        }
        let cosine = (1. - s * s).max(0.).sqrt();
        Some(Cone {
            frame: Basis::new(axis),
            cosine,
            weight: self.weight,
        })
    }
}
/// Choose before sampling the BRDF. Each cone includes the full local lobe
/// in its PDF, so this selection changes variance, not the energy estimate.
pub(crate) fn proposal(guides: &[Guide], p: Vec3, n: Vec3) -> Option<Cone> {
    let mut best = None;
    let mut score = 0.;
    for g in guides {
        if let Some(cone) = g.cone(p, n) {
            let next = cone.weight * (1. - cone.cosine) * (0.06 + cone.frame.n.dot(n).max(0.));
            if next > score {
                best = Some(cone);
                score = next;
            }
        }
    }
    best
}
impl Cone {
    pub(crate) fn sample(self, [u, v]: [f64; 2]) -> Vec3 {
        self.frame.azimuth(1. - u * (1. - self.cosine), v)
    }
    pub(crate) fn pdf(self, d: Vec3) -> f64 {
        if self.frame.n.dot(d) < self.cosine {
            0.
        } else {
            1. / (std::f64::consts::TAU * (1. - self.cosine))
        }
    }
}
