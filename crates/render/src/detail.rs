//! Analytic solid textures in metre coordinates. A value and its derivative
//! travel together, so bump shading does not require extra camera rays.
//! No UV islands, geometry displacement or scene-specific material names.
use crate::{Color, Error, Result, Vec3, brdf::Basis, sample::mix};
use serde::Deserialize;
mod age;
mod craft;
pub use age::AgeSpec;
pub(crate) use age::{Mark, NO_MARK, Site, marks};
pub(crate) use craft::mirrored;

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum FinishPattern {
    #[default]
    Stone,
    Bark,
    Oxide,
    Ripples,
    Fabric,
    Current,
    Root,
    Moss,
    Foliage,
    // Worked materials, see detail/craft.rs.
    Wood,
    Planks,
    Tiles,
    Blocks,
    Hewn,
    Plaster,
    Marble,
    Granite,
    Concrete,
    Metal,
    Weave,
    Plain,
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
    /// Fine pores and narrow fissures, layered over both substrate and deposits.
    pub grain: f64,
    pub contrast: f64,
    /// Signed variation around the underlying material's roughness.
    pub variation: f64,
    pub tint: Option<Color>,
    pub deposit: Option<DepositSpec>,
    #[serde(deserialize_with = "crate::strict::optional")]
    pub weather: Option<WeatherSpec>,
    #[serde(deserialize_with = "crate::strict::optional")]
    pub flow: Option<FlowSpec>,
    #[serde(deserialize_with = "crate::strict::optional")]
    pub age: Option<AgeSpec>,
}

impl Default for DetailSpec {
    fn default() -> Self {
        Self {
            pattern: FinishPattern::Stone,
            scale: 2.,
            axis: [0., 0., 1.],
            seed: 0,
            bump: 0.18,
            grain: 0.,
            contrast: 0.4,
            variation: 0.16,
            tint: None,
            deposit: None,
            weather: None,
            flow: None,
            age: None,
        }
    }
}
#[derive(Clone, Copy)]
pub(crate) struct Detail {
    pub(crate) kind: FinishPattern,
    pub(crate) scale: f64,
    pub(crate) basis: Basis,
    /// The grain runs along the longest side of each body.
    pub(crate) follow: bool,
    pub(crate) seed: u32,
    pub(crate) bump: f64,
    pub(crate) grain: f64,
    pub(crate) contrast: f64,
    pub(crate) variation: f64,
    pub(crate) tint: Option<Vec3>,
    pub(crate) deposit: Option<Deposit>,
    pub(crate) weather: Option<WeatherSpec>,
    pub(crate) flow: Option<Flow>,
    pub(crate) age: Option<AgeSpec>,
}

/// A shaded sample. `bare` is the share of metal that still lies open.
pub(crate) struct Layer {
    pub color: Vec3,
    pub normal: Vec3,
    pub rough: f64,
    pub foam: f64,
    pub bare: f64,
}

/// Eroded bevels and a capillary transition measured in world metres.
/// Wetness is strongest below the water line, with a noisy, finite dry edge.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WeatherSpec {
    pub waterline: Option<f64>,
    pub fade: f64,
    pub wetness: f64,
    pub wear: f64,
}
impl Default for WeatherSpec {
    fn default() -> Self {
        Self {
            waterline: None,
            fade: 0.36,
            wetness: 0.85,
            wear: 0.,
        }
    }
}
impl WeatherSpec {
    fn checked(self, path: &str) -> Result<Self> {
        for (k, v, min, max) in [
            ("waterline", self.waterline.unwrap_or(0.), -1e6, 1e6),
            ("fade", self.fade, 0.001, 10000.),
            ("wetness", self.wetness, 0., 1.),
            ("wear", self.wear, 0., 1.),
        ] {
            if !(min..=max).contains(&v) {
                return Err(Error::invalid(
                    format!("{path}.weather.{k}"),
                    format!("expected {min}..{max}"),
                ));
            }
        }
        Ok(self)
    }
    fn factors(self, p: Vec3, n: Vec3, seed: u32) -> (f64, f64) {
        if p.abs().max_element() > 1e6 {
            return (0., 0.);
        }
        let patch = lattice(p * 1.72, seed ^ 0x5ca7).f;
        let grain = lattice(p * 8.7, seed ^ 0xa56f).f;
        let z = n.z.abs().min(1.);
        let worn =
            self.wear * (4. * z * (1. - z)) * (0.62 + 0.65 * patch + 0.28 * grain).clamp(0., 1.);
        let wet = self.waterline.map_or(0., |h| {
            let t = (1. + (h - p.z) / self.fade + 0.29 * patch + 0.16 * grain).clamp(0., 1.);
            self.wetness * t * t * (3. - 2. * t)
        });
        (worn, wet)
    }
}

/// World-space current velocity in metres per second. Capillary detail and
/// wave propagation do not depend on camera position or object bounds.
#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FlowSpec {
    pub velocity: [f64; 3],
    /// Stretch fine foam and wave crests along the velocity vector.
    pub streaks: f64,
    pub foam: f64,
    pub color: Color,
    /// Foam where the bed, a stone or a wall is closer than this, in metres.
    pub shore: f64,
    /// Height in the world and fade in metres. Water above it turns white.
    pub crest: Option<[f64; 2]>,
    /// Engine exports move this water. The picture does not change.
    pub live: bool,
}
impl Default for FlowSpec {
    fn default() -> Self {
        Self {
            velocity: [0.; 3],
            streaks: 0.,
            foam: 0.,
            color: Color::Hex("def3f4".into()),
            shore: 0.,
            crest: None,
            live: false,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Flow {
    velocity: Vec3,
    pub direction: Vec3,
    pub streaks: f64,
    pub offset: Vec3,
    pub phase: Vec3,
    pub foam: f64,
    pub color: Vec3,
    pub shore: f64,
    pub crest: Option<[f64; 2]>,
}

impl Flow {
    // Symmetric transform. Its transpose also maps the analytic gradient.
    fn stretch(self, v: Vec3) -> Vec3 {
        v * (1. + 1.66 * self.streaks)
            - self.direction * (self.direction.dot(v) * 2.44 * self.streaks)
    }
}
impl FlowSpec {
    fn checked(&self, path: &str) -> Result<Flow> {
        if self.velocity.iter().any(|v| !(-100.0..=100.).contains(v)) {
            return Err(Error::invalid(
                format!("{path}.flow.velocity"),
                "expected components in -100..100 m/s",
            ));
        }
        if !(0.0..=1.).contains(&self.foam) {
            return Err(Error::invalid(format!("{path}.flow.foam"), "expected 0..1"));
        }
        if !(0.0..=1.).contains(&self.streaks) {
            return Err(Error::invalid(
                format!("{path}.flow.streaks"),
                "expected 0..1",
            ));
        }
        if !(self.shore == 0. || (0.001..=100.).contains(&self.shore)) {
            return Err(Error::invalid(
                format!("{path}.flow.shore"),
                "expected 0 or 0.001..100 metres",
            ));
        }
        let fits = |[level, fade]: [f64; 2]| level.abs() <= 1e6 && (0.001..=100.).contains(&fade);
        if self.crest.is_some_and(|c| !fits(c)) {
            return Err(Error::invalid(
                format!("{path}.flow.crest"),
                "expected a height and a fade of 0.001..100 metres",
            ));
        }
        let velocity = Vec3::from_array(self.velocity);
        Ok(Flow {
            velocity,
            direction: velocity.try_normalize().unwrap_or(Vec3::Y),
            streaks: self.streaks,
            foam: self.foam,
            color: self.color.read(&format!("{path}.flow.color"))?,
            shore: self.shore,
            crest: self.crest,
            offset: Vec3::ZERO,
            phase: Vec3::ZERO,
        })
    }
}

/// Share of white water for a pattern value and a strength of 0 to 1.
fn cover(pattern: f64, strength: f64) -> f64 {
    let v = (pattern + (strength - 0.64) * 3.2).clamp(0., 1.);
    v * v * (3. - 2. * v) * (strength * 5.).min(1.)
}
#[derive(Clone, Copy)]
pub(crate) struct Shore {
    pattern: f64,
    strength: f64,
    pub reach: f64,
    pub color: Vec3,
}
impl Shore {
    /// Additional white share beside something `distance` metres away.
    pub fn foam(self, distance: f64) -> f64 {
        let t = (1. - distance / self.reach).clamp(0., 1.);
        // Broken by the pattern even right at the edge.
        let near = self.strength + (0.8 - self.strength).max(0.) * t;
        let old = cover(self.pattern, self.strength);
        ((cover(self.pattern, near) - old) / (1. - old).max(1e-6)).clamp(0., 1.)
    }
}

#[derive(Clone, Copy)]
struct Field {
    f: f64,
    grad: Vec3,
}
impl Field {
    #[inline]
    fn shift(self, d: f64) -> Self {
        Self {
            f: self.f + d,
            ..self
        }
    }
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
            ("grain", s.grain, 0., 1.),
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
        let flow = if s.pattern == FinishPattern::Current {
            Some(s.flow.clone().unwrap_or_default().checked(path)?)
        } else if s.flow.is_some() {
            return Err(Error::invalid(
                format!("{path}.flow"),
                "flow requires pattern current",
            ));
        } else {
            None
        };
        Ok(Self {
            kind: s.pattern,
            flow,
            scale: s.scale,
            basis: Basis::new(axis),
            // Any other vector fixes the direction, [0,0,2] too.
            follow: matches!(s.pattern, FinishPattern::Wood | FinishPattern::Metal)
                && s.axis == [0., 0., 1.],
            seed: s.seed,
            bump: s.bump,
            grain: s.grain,
            contrast: s.contrast,
            variation: s.variation,
            tint: s
                .tint
                .as_ref()
                .map(|c| c.read(&format!("{path}.tint")))
                .transpose()?,
            deposit: s.deposit.as_ref().map(|d| d.checked(path)).transpose()?,
            weather: s.weather.map(|w| w.checked(path)).transpose()?,
            age: s.age.map(|a| a.checked(path)).transpose()?,
        })
    }
    pub fn set_time(&mut self, time: f64) {
        if let Some(flow) = &mut self.flow {
            flow.offset = flow.velocity * time;
            // Dispersion of the three wave bands, omega² = g |k|. Reduce
            // phases before f32 packing to keep long shots stable.
            flow.phase = Vec3::from_array([(1.72, 5.37), (-6.02, 11.26), (18.76, 15.74)].map(
                |(x, y)| {
                    let k = flow.stretch(self.basis.x * x + self.basis.y * y).length();
                    (time * (9.81 * self.scale * k).sqrt()).rem_euclid(std::f64::consts::TAU)
                },
            ));
        }
    }
    fn coordinates(&self, point: Vec3) -> Vec3 {
        let b = self.basis;
        let q = if let Some(flow) = self.flow {
            flow.stretch(point - flow.offset)
        } else {
            point
        };
        Vec3::new(q.dot(b.x), q.dot(b.y), q.dot(b.n)) * self.scale
    }
    /// The pattern of the foam and its strength at a height in the world.
    fn froth(&self, p: Vec3, height: f64) -> Option<(f64, f64)> {
        let flow = self
            .flow
            .filter(|f| f.foam > 0. || f.shore > 0. || f.crest.is_some())?;
        let strength = flow.crest.map_or(flow.foam, |[level, fade]| {
            let t = ((height - level) / fade).clamp(0., 1.);
            flow.foam + (1. - flow.foam) * t
        });
        // Broad whitewater breaks into cellular threads and small bubbles.
        let a = lattice(p * Vec3::new(1.37, 0.87, 1.08), self.seed ^ 0xb3d1).f;
        let b = lattice(p * Vec3::new(4.97, 3.37, 3.43), self.seed ^ 0x946d).f;
        let c = lattice(p * 14.75, self.seed ^ 0x36cb).f;
        let filaments = 1. / (1. + 70. * (b + 0.32 * a + 0.17 * c).powi(2));
        Some((a * 0.94 + b * 0.32 + c * 0.42 + filaments * 0.96, strength))
    }
    fn foam(&self, p: Vec3, height: f64) -> f64 {
        self.froth(p, height).map_or(0., |(f, s)| cover(f, s))
    }
    /// Pattern, strength, reach and colour for foam at the shore.
    pub fn shore(&self, point: Vec3) -> Option<Shore> {
        let flow = self.flow.filter(|f| f.shore > 0.)?;
        let p = self.coordinates(point);
        if !p.is_finite() || p.abs().max_element() > 1e7 {
            return None;
        }
        let (pattern, strength) = self.froth(p, point.z)?;
        Some(Shore {
            pattern,
            strength,
            reach: flow.shore,
            color: flow.color,
        })
    }
    pub fn foam_at(&self, point: Vec3) -> f64 {
        let p = self.coordinates(point);
        if p.is_finite() && p.abs().max_element() <= 1e14 {
            self.foam(p, point.z)
        } else {
            0.
        }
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
                let grit = noise(101., 4);
                let vein = (body + grain * 0.36 + sand * 0.09).ridge(340.);
                let h = body * 0.38
                    + grain * 0.22
                    + sand * 0.089
                    + fine * 0.026
                    + grit * 0.006
                    + vein * (-0.066);
                let v =
                    body.f * 0.54 + grain.f * 0.52 + sand.f * 0.83 + fine.f * 0.5 + grit.f * 0.36
                        - vein.f * 0.63;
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
            FinishPattern::Current => {
                let phase = self.flow.expect("current parameters").phase;
                let drift = noise(0.61, 0);
                let eddy = n(1., Vec3::new(2.56, 1.07, 1.84), 1);
                let fine = n(1., Vec3::new(7.7, 3.6, 4.78), 2);
                let a = (x * 1.72 + y * 5.37 + drift * 2.83 + eddy * 0.46)
                    .shift(-phase.x)
                    .wave();
                let b = (x * (-6.02) + y * 11.26 + drift * 5.37 + eddy * 1.86)
                    .shift(-phase.y)
                    .wave();
                let c = (x * 18.76 + y * 15.74 + eddy * 4.3 + fine * 0.72)
                    .shift(phase.z)
                    .wave();
                let h = a * 0.147 + b * 0.059 + c * 0.021 + fine * 0.033;
                (
                    h,
                    0.42 * a.f + 0.31 * b.f + 0.16 * c.f + 0.31 * fine.f,
                    (0.5 + drift.f * 0.74 + eddy.f * 0.2).clamp(0., 1.),
                )
            }
            FinishPattern::Root => {
                let long = Vec3::new(1., 1., 0.153);
                let twist = n(0.62, Vec3::new(0.71, 0.91, 0.48), 0);
                let trunk = n(1.12, long, 1) + twist * 0.63;
                let grain = n(3.43, long, 2) + n(8.13, long, 3) * 0.4;
                let veins = (trunk + grain * 0.23 + n(17.2, long, 4) * 0.043).ridge(94.);
                let fibres = (x * 13.4 + y * 7.9 + twist * 8.6 + grain * 1.47 + z * 0.53).wave();
                let dust = noise(23.8, 5);
                let h =
                    trunk * 0.56 + grain * 0.108 + fibres * 0.023 + veins * (-0.216) + dust * 0.014;
                (
                    h,
                    0.23 + grain.f * 0.35 + fibres.f * 0.21 + 0.39 * dust.f - veins.f * 1.31,
                    (0.32 + veins.f * 0.83 - trunk.f * 0.49).clamp(0., 1.),
                )
            }
            FinishPattern::Moss => {
                let bed = noise(0.87, 0);
                let lobes = noise(3.38, 1);
                let fluff = n(9.63, Vec3::new(1., 1., 0.48), 2);
                let tips = noise(24.61, 3);
                let pad = (lobes + bed * 0.46 + fluff * 0.18).ridge(12.);
                let h = bed * 0.43 + lobes * 0.19 + fluff * 0.087 + tips * 0.032 + pad * 0.109;
                (
                    h,
                    0.51 * bed.f + 0.47 * lobes.f + fluff.f * 0.78 + tips.f * 0.61 - 0.35 * pad.f,
                    (0.5 + fluff.f * 0.64 + lobes.f * 0.43).clamp(0., 1.),
                )
            }
            FinishPattern::Foliage => {
                let dye = noise(0.72, 0);
                let speck = noise(12.32, 1);
                let vein = (x * 3.13 + dye * 1.4 + z * 0.9).wave();
                let ribs = (y * 15.57 + vein * 5.64 + dye * 1.25).wave().ridge(18.);
                let mid = vein.ridge(94.);
                let h = mid * 0.047 + ribs * 0.012 + speck * 0.012 + dye * 0.18;
                (
                    h,
                    0.46 * dye.f + 0.59 * mid.f + 0.39 * ribs.f + 0.28 * speck.f,
                    (0.18 + 0.5 * dye.f + ribs.f * 0.39 + mid.f * 0.68).clamp(0., 1.),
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
            _ => unreachable!("worked patterns have their own samples"),
        }
    }

    // A band of fine pits and weathered cavities. Keep the high-frequency
    // colour signal separate from the base field's clipped contrast range.
    fn grain(&self, p: Vec3) -> (Vec3, f64) {
        let axis = match self.kind {
            FinishPattern::Root | FinishPattern::Bark => Vec3::new(1.33, 1.33, 0.42),
            _ => Vec3::ONE,
        };
        let noise = |k: f64, s: u32| {
            let f = axis * k;
            let v = lattice(p * f, self.seed ^ s);
            Field {
                f: v.f,
                grad: v.grad * f,
            }
        };
        let a = noise(5.83, 0x732f);
        let b = noise(16.79, 0xa345);
        let c = noise(46.43, 0x3e03);
        let cuts = (a + b * 0.52 + c * 0.24).ridge(97.);
        let h = a * 0.083 + b * 0.044 + c * 0.017 + cuts * (-0.013);
        let shade = (0.12 + 0.49 * a.f + 0.59 * b.f + 0.57 * c.f - 0.64 * cuts.f).clamp(-0.95, 1.);
        (h.grad, shade)
    }
    /// The field is sampled in world metres. Changing the cell frequency
    /// leaves the typical slope intact. Only the tangent component tilts N.
    #[cfg(test)]
    pub fn apply(&self, point: Vec3, n: Vec3, base: Vec3, rough: f64) -> (Vec3, Vec3, f64, f64) {
        let l = self.layer(point, n, base, rough, 0., &Site::still(point));
        (l.color, l.normal, l.rough, l.foam)
    }
    /// Whether the marks of a mesh change this surface.
    pub fn marked(&self) -> bool {
        self.age.is_some() || self.kind.pieces()
    }
    pub fn layer(
        &self,
        point: Vec3,
        n: Vec3,
        base: Vec3,
        rough: f64,
        metal: f64,
        site: &Site,
    ) -> Layer {
        let mut along = *self;
        if self.follow {
            along.basis = Basis::new(Vec3::AXES[(site.mark[3] * 3.).clamp(0., 2.) as usize]);
        }
        along.layer_on(point, n, base, rough, metal, site)
    }
    fn layer_on(
        &self,
        point: Vec3,
        n: Vec3,
        base: Vec3,
        rough: f64,
        metal: f64,
        site: &Site,
    ) -> Layer {
        let b = self.basis;
        let worked = self.kind.worked();
        let p = if !worked {
            self.coordinates(point)
        } else if self.kind.pieces() {
            self.coordinates(site.apart())
        } else {
            self.coordinates(site.local)
        };
        if !p.is_finite() || p.abs().max_element() > 1e14 {
            return Layer {
                color: base,
                normal: n,
                rough,
                foam: 0.,
                bare: 1.,
            };
        }
        let world = |g: Vec3| b.x * g.x + b.y * g.y + b.n * g.z;
        let (g, v, t, gloss, fill) = if worked {
            let m = site.inward(n);
            let m = Vec3::new(m.dot(b.x), m.dot(b.y), m.dot(b.n));
            let s = craft::craft(self.kind, p, m, self.seed, site.mark[3]);
            (
                site.outward(world(s.slope)),
                s.value,
                s.tint,
                s.gloss,
                s.fill,
            )
        } else {
            let (h, v, t) = self.fields(p);
            let g = world(h.grad);
            (self.flow.map_or(g, |flow| flow.stretch(g)), v, t, 0., 0.)
        };
        let tangent = g - n * g.dot(n);
        let mut slope = tangent * self.bump;
        let k = v.clamp(-1., 1.);
        let second = self
            .tint
            .or_else(|| worked.then(|| base * Vec3::from_array(self.kind.second())));
        let albedo = second.map_or(base, |other| base.lerp(other, t * self.contrast));
        let mut color = albedo * (1. + k * self.contrast);
        let mut roughness = (rough - self.variation * k + gloss).clamp(0., 1.);
        if let Some(d) = self.deposit {
            let (w, tint, extra) = d.sample(point, n, self.seed);
            color = color.lerp(tint, w);
            roughness += (d.roughness - roughness) * w;
            slope += extra;
        }
        if self.grain > 0. {
            let (grad, value) = self.grain(p);
            let dir = world(grad);
            let dir = if worked { site.outward(dir) } else { dir };
            let dir = self.flow.map_or(dir, |flow| flow.stretch(dir));
            slope += (dir - n * dir.dot(n)) * (self.grain * self.bump);
            color *= 1. + value * self.grain;
            roughness = (roughness - 0.15 * value * self.grain).clamp(0., 1.);
        }
        if let Some(weather) = self.weather {
            let (wear, wet) = weather.factors(point, n, self.seed);
            // Rubbed inclines expose the substrate. Damp pores absorb more
            // diffuse light and narrow the specular response.
            color = color.lerp(base * 1.18 + Vec3::splat(0.026), wear) * (1. - 0.49 * wet);
            roughness = roughness * (1. - 0.26 * wear) * (1. - wet) + 0.16 * wet;
            slope *= (1. - 0.55 * wear) * (1. - 0.28 * wet);
        }
        let mut bare = 1.;
        if let Some(age) = self.age {
            let s = age::ageing(
                age::Aged {
                    color,
                    slope: site.inward(slope),
                    under: base,
                    rough: roughness,
                    bare,
                    metal,
                },
                site.apart(),
                site.local.z,
                site.inward(n),
                [0, 1, 2, 3].map(|i| site.mark[i] * if i < 3 { site.scale } else { 1. }),
                age,
                fill,
                self.seed,
            );
            let g = site.outward(s.slope);
            slope = g - n * g.dot(n);
            (color, roughness, bare) = (s.color, s.rough.clamp(0., 1.), s.bare);
        }
        let foam = self.foam(p, point.z);
        if let Some(flow) = self.flow.filter(|_| foam > 0.) {
            color = color.lerp(flow.color, foam);
            roughness += (0.79 - roughness) * foam;
            slope *= 1. - 0.42 * foam;
        }
        let normal = (n - slope / (1. + slope.length_squared() * 0.32).sqrt()).normalize_or_zero();
        Layer {
            color: color.clamp(Vec3::ZERO, Vec3::ONE),
            normal,
            rough: roughness,
            foam,
            bare,
        }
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
    fn streaks_follow_velocity_with_a_symmetric_derivative() {
        let s = FlowSpec {
            velocity: [-1., 2., 3.],
            streaks: 1.,
            ..Default::default()
        };
        let flow = s.checked("water").unwrap();
        let d = flow.direction;
        assert!((flow.stretch(d).length() - 0.22).abs() < 1e-12);
        let x = d.cross(Vec3::Z).normalize();
        assert!((flow.stretch(x).length() - 2.66).abs() < 1e-12);
        let a = Vec3::new(0.35, -0.21, 0.17);
        let b = Vec3::new(0.15, 0.09, 0.58);
        assert!((flow.stretch(a).dot(b) - a.dot(flow.stretch(b))).abs() < 1e-12);
        let mut layer = Detail::new(
            &DetailSpec {
                pattern: FinishPattern::Current,
                flow: Some(s),
                grain: 0.7,
                ..Default::default()
            },
            "test",
        )
        .unwrap();
        layer.set_time(-0.2);
        let before = layer.coordinates(a);
        layer.set_time(0.8);
        let after = layer.coordinates(a + flow.velocity);
        assert!((before - after).length() < 1e-12);
    }
    #[test]
    fn every_pattern_is_repeatable_and_keeps_a_finite_outward_unit_normal() {
        for pattern in [
            FinishPattern::Stone,
            FinishPattern::Bark,
            FinishPattern::Oxide,
            FinishPattern::Ripples,
            FinishPattern::Fabric,
            FinishPattern::Current,
            FinishPattern::Root,
            FinishPattern::Moss,
            FinishPattern::Foliage,
            FinishPattern::Wood,
            FinishPattern::Planks,
            FinishPattern::Tiles,
            FinishPattern::Blocks,
            FinishPattern::Hewn,
            FinishPattern::Plaster,
            FinishPattern::Marble,
            FinishPattern::Granite,
            FinishPattern::Concrete,
            FinishPattern::Metal,
            FinishPattern::Weave,
            FinishPattern::Plain,
        ] {
            let spec = DetailSpec {
                pattern,
                grain: 1.,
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
                let (base, v, r, foam) = sample();
                assert_eq!((base, v, r, foam), sample());
                assert!(base.min_element() >= 0. && base.max_element() <= 1.);
                assert!(v.dot(n) > 0.42 && (v.length() - 1.).abs() < 1e-11);
                assert!((0.0..=1.).contains(&r));
            }
        }
    }
}
