//! Optional camera, light and display controls. Distances are in metres
//! at the public boundary and in the common normalised frame internally.
use crate::{
    Error, Result, Vec3,
    camera::{Space, direction},
    sample::Stream,
};
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LensSpec {
    /// Aperture radius, not diameter or f-number.
    pub radius: f64,
    /// Axial distance to the in-focus plane.
    pub focus: f64,
}
impl LensSpec {
    pub(crate) fn checked(self, space: Space, perspective: bool) -> Result<[f64; 2]> {
        let r = self.radius / space.unit;
        let f = self.focus / space.unit;
        if !perspective
            || !(1e-8..=100.).contains(&self.radius)
            || !(1e-6..=2e6).contains(&self.focus)
            || !(1e-12..=1e6).contains(&r)
            || !(1e-12..=1e9).contains(&f)
            || self.radius >= self.focus
        {
            return Err(Error::invalid(
                "camera.lens",
                "expected perspective, radius 1e-8..100 m below focus 1e-6..2000000 m and representable scene scale",
            ));
        }
        Ok([r, f])
    }
}

/// A rectangular Lambertian light. Power is the on-axis intensity in
/// the far field. The positive normal points from the centre to target.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AreaSpec {
    pub target: [f64; 3],
    pub size: [f64; 2],
    pub up: Option<[f64; 3]>,
}
#[derive(Clone, Copy)]
pub(crate) struct Area {
    pub x: Vec3,
    pub y: Vec3,
    pub axis: Vec3,
}
impl Area {
    pub(crate) fn new(spec: AreaSpec, p: Vec3, space: Space, path: &str) -> Result<Self> {
        let at = format!("{path}.area");
        let axis = direction(
            space.local(Vec3::from_array(spec.target)) - p,
            &format!("{at}.target"),
        )?;
        let default_up = if axis.z.abs() < 0.95 {
            Vec3::Z
        } else {
            Vec3::Y
        };
        let up = direction(
            spec.up.map_or(default_up, Vec3::from_array),
            &format!("{at}.up"),
        )?;
        let cross = up.cross(axis);
        if cross.length_squared() < 1e-12 {
            return Err(Error::invalid(
                format!("{at}.up"),
                "up must not be parallel to the light axis",
            ));
        }
        if !spec
            .size
            .iter()
            .all(|v| (1e-5..=100000.).contains(v) && (1e-10..=1e9).contains(&(*v / space.unit)))
        {
            return Err(Error::invalid(
                format!("{at}.size"),
                "expected two dimensions 0.00001..100000 m at representable scale",
            ));
        }
        let x = cross.normalize();
        let y = axis.cross(x);
        Ok(Self {
            x: x * spec.size[0] / space.unit,
            y: y * spec.size[1] / space.unit,
            axis,
        })
    }
    pub fn offset(self, stream: &mut Stream<'_>) -> Vec3 {
        let [u, v] = stream.pair();
        self.x * (u - 0.5) + self.y * (v - 0.5)
    }
}

/// Exposure and contrast precede a smooth toe, a luminance-preserving
/// saturation control and a shoulder on the strongest channel.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FilmSpec {
    pub toe: f64,
    pub shoulder: f64,
    pub saturation: f64,
    pub bleach: f64,
}
impl Default for FilmSpec {
    fn default() -> Self {
        Self {
            toe: 0.012,
            shoulder: 0.32,
            saturation: 1.,
            bleach: 0.65,
        }
    }
}
impl FilmSpec {
    pub(crate) fn checked(self) -> Result<Self> {
        for (k, v, lo, hi) in [
            ("toe", self.toe, 0., 0.15),
            ("shoulder", self.shoulder, 0.18, 0.95),
            ("saturation", self.saturation, 0., 2.),
            ("bleach", self.bleach, 0., 1.),
        ] {
            if !(lo..=hi).contains(&v) {
                return Err(Error::invalid(
                    format!("film.{k}"),
                    format!("expected {lo}..{hi}"),
                ));
            }
        }
        Ok(self)
    }
    pub(crate) fn map(self, input: Vec3) -> Vec3 {
        let v = input.max(Vec3::ZERO);
        let y = v.dot(Vec3::new(0.2126, 0.7152, 0.0722));
        if y <= 1e-30 {
            return Vec3::ZERO;
        }
        // Preserve the neutral mid-grey anchor, including with a soft toe.
        let toe = y / (y + self.toe) * ((0.18 + self.toe) / 0.18);
        let sat = Vec3::splat(y).lerp(v, self.saturation).max(Vec3::ZERO) * toe;
        let peak = sat.max_element();
        let k = self.shoulder;
        if peak <= k {
            return sat;
        }
        let d = (peak - k) / (1. - k);
        let rolled = k + (1. - k) * d / (1. + d);
        let white = self.bleach * d / (d + 2.);
        (sat * (rolled / peak)).lerp(Vec3::splat(rolled), white)
    }
}
