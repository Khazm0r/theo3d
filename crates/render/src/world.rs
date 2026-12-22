//! Finite studio rig. XYZ and point-light positions are in Theo metres.
//! 'from' points to the light, i.e. opposite to the travel direction.
use super::{
    Color, Error, Look, Result, Vec3,
    brdf::Basis,
    camera::{Space, direction},
    sample::Stream,
};
use serde::Deserialize;
use theo_io::Scene;

/// The GPU keeps them in a uniform buffer of at most 64 KiB, see types.wgsl.
pub const MAX_LIGHTS: usize = 256;
/// Up to this many lamps every one casts a shadow ray per surface point. Of
/// more lamps each point picks as many at random, by their expected light.
pub(crate) const PICKS: usize = 8;
pub(crate) const MAX_BOUNCES: usize = 6;

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LightSpec {
    pub from: Option<[f64; 3]>,
    pub at: Option<[f64; 3]>,
    pub color: Color,
    pub power: f64,
    /// Angular radius in degrees, directional lights only. Zero is punctual.
    pub angle: f64,
    pub radius: f64,
    pub range: Option<f64>,
    /// Metres around a point or spot source where nothing blocks its light,
    /// such as its own flame or glass.
    pub clear: f64,
    #[serde(deserialize_with = "crate::strict::optional")]
    pub spot: Option<crate::SpotSpec>,
    pub volume: f64,
    #[serde(deserialize_with = "crate::strict::optional")]
    pub area: Option<crate::AreaSpec>,
}
impl Default for LightSpec {
    fn default() -> Self {
        Self {
            from: None,
            at: None,
            color: Color::Linear([1.; 3]),
            power: 1.,
            angle: 0.,
            radius: 0.,
            range: None,
            clear: 0.,
            volume: 0.,
            area: None,
            spot: None,
        }
    }
}
pub(crate) fn studio() -> Vec<LightSpec> {
    let lamp = |from, power, angle, rgb: &str| LightSpec {
        from: Some(from),
        power,
        angle,
        color: Color::Hex(rgb.into()),
        ..LightSpec::default()
    };
    vec![
        lamp([-0.95, -0.65, 1.5], 2.65, 5.0, "fff0dd"),
        lamp([1., -0.42, 0.65], 0.85, 9.0, "d3e6ff"),
        lamp([-0.28, 1., 0.87], 1.7, 6.0, "e4edff"),
    ]
}

/// Shadow rays towards lamps per surface point at most.
pub(crate) fn lamp_rays(look: &Look) -> usize {
    let suns = look.lights.iter().filter(|l| l.at.is_none()).count();
    look.lights.len().min(suns + PICKS)
}

#[derive(Clone, Copy)]
pub(crate) enum Kind {
    Sun { frame: Basis, spread: f64 },
    Point { position: Vec3 },
}
pub(crate) struct Light {
    pub(crate) radius: f64,
    pub range: Option<f64>,
    pub clear: f64,
    pub volume: f64,
    pub cone: Option<crate::air::Cone>,
    pub area: Option<crate::studio::Area>,
    pub kind: Kind,
    pub color: Vec3,
    pub power: f64,
}

impl Light {
    fn new(spec: &LightSpec, space: Space, i: usize) -> Result<Self> {
        let path = format!("lights[{i}]");
        let color = spec.color.read(&format!("{path}.color"))?;
        if !(0.0..=1e8).contains(&spec.power) {
            return Err(Error::invalid(
                format!("{path}.power"),
                "expected 0..100000000",
            ));
        }
        if !(0.0..=60.).contains(&spec.angle) {
            return Err(Error::invalid(
                format!("{path}.angle"),
                "expected 0..60 degrees",
            ));
        }
        let kind = match (spec.from, spec.at) {
            (Some(d), None) => {
                let axis = direction(Vec3::from_array(d), &format!("{path}.from"))?;
                Kind::Sun {
                    frame: Basis::new(axis),
                    spread: 1. - libm::cos(spec.angle.to_radians()),
                }
            }
            (None, Some(at)) => {
                if spec.angle != 0. {
                    return Err(Error::invalid(
                        format!("{path}.angle"),
                        "angle is only for directional lights",
                    ));
                }
                let position = space.local(Vec3::from_array(at));
                if !position.is_finite() || position.abs().max_element() > 1e9 {
                    return Err(Error::invalid(
                        format!("{path}.at"),
                        "point light too distant for this scene",
                    ));
                }
                Kind::Point { position }
            }
            _ => {
                return Err(Error::invalid(
                    path,
                    "use exactly one of from (direction) or at (position)",
                ));
            }
        };
        if !(0.0..=1e5).contains(&spec.radius) || (spec.radius > 0. && spec.at.is_none()) {
            return Err(Error::invalid(
                format!("{path}.radius"),
                "radius in metres requires a point or spot source and 0..100000",
            ));
        }
        if spec
            .range
            .is_some_and(|r| !(1e-6..=2e6).contains(&r) || spec.at.is_none())
        {
            return Err(Error::invalid(
                format!("{path}.range"),
                "range requires a point or spot source and 0.000001..2000000 metres",
            ));
        }
        if !(0.0..=1e5).contains(&spec.clear) || (spec.clear > 0. && spec.at.is_none()) {
            return Err(Error::invalid(
                format!("{path}.clear"),
                "clear in metres requires a point or spot source and 0..100000",
            ));
        }
        if !(0.0..=100.).contains(&spec.volume) {
            return Err(Error::invalid(format!("{path}.volume"), "expected 0..100"));
        }
        let cone = match (kind, &spec.spot) {
            (Kind::Point { position }, Some(s)) => {
                Some(crate::air::Cone::new(s, space, position, &path)?)
            }
            (Kind::Sun { .. }, Some(_)) => {
                return Err(Error::invalid(
                    format!("{path}.spot"),
                    "spot needs a point source at a position",
                ));
            }
            (_, None) => None,
        };
        let area = match (kind, spec.area) {
            (_, None) => None,
            (Kind::Point { position }, Some(s)) if cone.is_none() && spec.radius == 0. => {
                Some(crate::studio::Area::new(s, position, space, &path)?)
            }
            _ => {
                return Err(Error::invalid(
                    format!("{path}.area"),
                    "area requires at without radius or spot",
                ));
            }
        };
        Ok(Self {
            area,
            radius: spec.radius,
            range: spec.range,
            clear: spec.clear,
            volume: spec.volume,
            cone,
            color,
            kind,
            power: spec.power,
        })
    }
    /// Expected light on a surface without its shadow. Zero only where no
    /// sample can reach the front. Lamps are picked in this proportion.
    fn promise(&self, p: Vec3, n: Vec3, ng: Vec3, unit: f64) -> f64 {
        let Kind::Point { position } = self.kind else {
            return 0.;
        };
        let delta = position - p;
        let dist = delta.length();
        if dist < 1e-12 {
            return 0.;
        }
        let metres = dist * unit;
        let d2 = metres * metres + self.radius * self.radius;
        let mut gain = 1.;
        let mut facing = 0.5;
        if self.area.is_none() {
            if let Some(range) = self.range {
                if metres >= range {
                    return 0.;
                }
                gain = 1. - (metres / range).powi(4);
            }
            let edge = -self.radius / d2.sqrt() - 1e-4;
            let front = n.dot(delta) / dist;
            if front <= edge || ng.dot(delta) / dist <= edge {
                return 0.;
            }
            facing = 0.2 + 0.8 * front.max(0.);
            if let Some(c) = self.cone {
                let z = -delta.dot(c.frame.n) / dist;
                if z <= c.cosine {
                    return 0.;
                }
                gain *= 0.05 + 0.95 * ((z - c.cosine) * c.feather).min(1.);
            }
        }
        let bright = self.color.dot(Vec3::new(0.2126, 0.7152, 0.0722));
        self.power * bright * gain * facing / d2.max(1e-6)
    }
    #[inline]
    pub fn sample(&self, p: Vec3, unit: f64, stream: &mut Stream<'_>) -> Option<(Vec3, Vec3, f64)> {
        match self.kind {
            Kind::Sun { frame, spread } => {
                let dir = if spread > 0. {
                    frame.azimuth(1. - spread * stream.next(), stream.next())
                } else {
                    frame.n
                };
                // Uniform solid-angle disk. Its integral equals the selected
                // illuminance on a plane perpendicular to the centre ray.
                Some((
                    dir,
                    self.color * (self.power / (1. - spread * 0.5)),
                    f64::INFINITY,
                ))
            }
            Kind::Point { position } => {
                let delta = position - p;
                if self.area.is_some_and(|a| delta.dot(a.axis) >= 0.) {
                    return None;
                }
                let d = if let Some(area) = self.area {
                    delta + area.offset(stream)
                } else {
                    delta
                };
                let distance = d.length();
                if distance < 1e-12 {
                    return None;
                }
                let metres = unit * distance;
                let unit_dir = d / distance;
                // Smooth fourth-power distance cutoff, KHR_lights_punctual.
                let fade = if let Some(range) = self.range {
                    if metres >= range {
                        return None;
                    }
                    1. - (metres / range).powi(4)
                } else {
                    1.
                };
                let projection = self.area.map_or(1., |a| a.axis.dot(-unit_dir).max(0.));
                let gain = self.cone.map_or(1., |c| c.gain(-unit_dir)) * fade * projection;
                if gain <= 0. {
                    return None;
                }
                if self.radius > 0. {
                    // Uniform solid angle subtended by a disk facing the sample.
                    // Conserve normal illuminance and soften close singularities.
                    let d2 = metres * metres + self.radius * self.radius;
                    let edge = metres / d2.sqrt();
                    let z = 1. - (1. - edge) * stream.next();
                    let dir = Basis::new(unit_dir).azimuth(z, stream.next());
                    Some((
                        dir,
                        self.color * (self.power * gain / (d2 * (0.5 + 0.5 * edge)).max(1e-40)),
                        distance / z.max(1e-12),
                    ))
                } else {
                    Some((
                        unit_dir,
                        self.color * (self.power * gain / (metres * metres).max(1e-40)),
                        distance,
                    ))
                }
            }
        }
    }
}

pub(crate) struct World {
    pub caustics: Option<crate::caustics::Field>,
    pub sky_gradient: Option<crate::indirect::Sky>,
    pub guides: Vec<crate::indirect::Guide>,
    pub sky_exit: bool,
    pub paths: u32,
    pub film: Option<crate::FilmSpec>,
    pub direct_limit: f64,
    pub indirect_limit: f64,
    pub atmosphere: Option<crate::air::Atmosphere>,
    pub unit: f64,
    pub lights: Vec<Light>,
    pub environment: f64,
    pub ground: Option<(f64, Vec3)>,
    pub background: Option<Vec3>,
    pub exposure: f64,
    pub contrast: f64,
    pub bounces: u32,
    pub occlusion: f64,
}

impl World {
    /// Call `each` with every lamp that lights a surface point and its
    /// weight. Few lamps all count. Of many, every sun and PICKS others.
    #[inline]
    pub fn lamps<'a>(
        &self,
        p: Vec3,
        [n, ng]: [Vec3; 2],
        stream: &mut Stream<'a>,
        mut each: impl FnMut(usize, f64, &mut Stream<'a>),
    ) {
        if self.lights.len() <= PICKS {
            for i in 0..self.lights.len() {
                each(i, 1., stream);
            }
            return;
        }
        let mut weights = [0.; MAX_LIGHTS];
        let mut total = 0.;
        let mut near = 0;
        for (i, light) in self.lights.iter().enumerate() {
            if matches!(light.kind, Kind::Sun { .. }) {
                each(i, 1., stream);
                continue;
            }
            weights[i] = light.promise(p, n, ng, self.unit);
            total += weights[i];
            near += usize::from(weights[i] > 0.);
        }
        if near == 0 {
            return;
        }
        let every = near <= PICKS;
        // Even steps through the summed weights with one common offset.
        let step = total / PICKS as f64;
        let mut next = if every { 0. } else { step * stream.next() };
        let mut sum = 0.;
        for (i, &w) in weights[..self.lights.len()].iter().enumerate() {
            if w <= 0. {
                continue;
            }
            let mut share = 1.;
            if !every {
                sum += w;
                if next >= sum {
                    continue;
                }
                let hits = ((sum - next) / step).floor() + 1.;
                next += hits * step;
                share = hits * step / w;
            }
            each(i, share, stream);
        }
    }
    pub fn new(scene: &Scene, space: Space, look: &Look) -> Result<Self> {
        Self::in_bounds(scene.bounds(), space, look)
    }
    pub fn in_bounds(bounds: theo_geom::Bounds, space: Space, look: &Look) -> Result<Self> {
        if look.lights.len() > MAX_LIGHTS {
            return Err(Error::Limit {
                resource: "lights",
                max: MAX_LIGHTS,
            });
        }
        if look.bounces as usize > MAX_BOUNCES {
            return Err(Error::Limit {
                resource: "bounces",
                max: MAX_BOUNCES,
            });
        }
        let mut lights = vec![];
        for (i, spec) in look.lights.iter().enumerate() {
            lights.push(Light::new(spec, space, i)?);
        }
        for (key, value, lo, hi) in [
            ("time", look.time, -86400., 86400.),
            ("direct_limit", look.direct_limit, 0., 1e6),
            ("exposure", look.exposure, -24., 24.),
            ("contrast", look.contrast, 0.25, 4.),
            ("environment", look.environment, 0., 64.),
            ("occlusion", look.occlusion, 0., 1.),
        ] {
            if !(lo..=hi).contains(&value) {
                return Err(Error::invalid(key, format!("expected {lo}..{hi}")));
            }
        }
        let bg = look.background.read("background")?;
        let ground = look
            .ground
            .as_ref()
            .map(|c| c.read("ground"))
            .transpose()?
            .map(|c| (space.local(bounds.min).z - 2e-6, c));
        Ok(Self {
            caustics: crate::caustics::Field::new(look, space, &lights)?,
            sky_gradient: look.sky.as_ref().map(crate::SkySpec::checked).transpose()?,
            guides: look.indirect.checked(space, look.bounces)?,
            sky_exit: look.indirect.sky_exit,
            paths: look.indirect.paths,
            atmosphere: look
                .atmosphere
                .as_ref()
                .map(|s| crate::air::Atmosphere::new(s, space.center, look.time))
                .transpose()?
                .filter(|a| a.density > 0.),
            film: look.film.map(crate::FilmSpec::checked).transpose()?,
            direct_limit: look.direct_limit,
            unit: space.unit,
            indirect_limit: look.indirect_limit,
            lights,
            ground,
            background: (!look.transparent).then_some(bg),
            exposure: libm::exp2(look.exposure),
            contrast: look.contrast,
            environment: look.environment,
            bounces: look.bounces,
            occlusion: look.occlusion,
        })
    }

    /// Adjust log luminance around 18% grey before highlight compression.
    /// Use one multiplier rather than a power on each colour channel.
    pub fn display(&self, value: Vec3) -> Vec3 {
        let map = |v| {
            if let Some(film) = self.film {
                film.map(v)
            } else {
                crate::color::display(v)
            }
        };
        if self.contrast == 1. {
            return map(value);
        }
        let lum = value
            .dot(Vec3::new(0.2126, 0.7152, 0.0722))
            .clamp(1e-20, 1e15);
        map(value * libm::pow(lum / 0.18, self.contrast - 1.))
    }

    /// Compact studio environment. The two broad lobes are part of the
    /// incoming sky, separate from the direct lights. They are blurred
    /// analytically for the fast preview only.
    #[inline]
    pub fn sky(&self, d: Vec3, blur: f64) -> Vec3 {
        if self.environment == 0. {
            return Vec3::ZERO;
        }
        if let Some(sky) = self.sky_gradient {
            return sky.radiance(d) * self.environment;
        }
        let up = (d.z * 0.5 + 0.5).clamp(0., 1.);
        let sky = Vec3::new(0.13, 0.16, 0.22).lerp(Vec3::new(0.76, 0.84, 0.96), up * up);
        let panel = |axis: Vec3, k: f64| {
            let width = 1. + k * blur * blur * 0.18;
            let x = (1. - d.dot(axis).clamp(-1., 1.)) * k;
            let w = width + x;
            width / (w * w)
        };
        let warm = panel(Vec3::new(-0.88, 0.21, 0.43).normalize(), 14.);
        let cold = panel(Vec3::new(0.48, 0.81, 0.34).normalize(), 17.);
        (sky + Vec3::new(3.2, 2.85, 2.5) * warm + Vec3::new(2.3, 2.7, 3.2) * cold)
            * self.environment
    }
}
