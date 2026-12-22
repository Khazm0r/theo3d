//! All shading, filtering and sample accumulation use linear-light RGB.
use super::{Error, Result, Vec3};
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub enum Color {
    /// Exactly six sRGB hex digits with an optional leading '#'.
    Hex(String),
    /// Unit-range linear RGB.
    Linear([f64; 3]),
}

impl Color {
    /// Linear colour. `path` names the setting in an error.
    pub fn read(&self, path: &str) -> Result<Vec3> {
        match self {
            Self::Linear(v) if v.iter().all(|c| (0.0..=1.).contains(c)) => Ok(Vec3::from_array(*v)),
            Self::Hex(s) => {
                let text = s.strip_prefix('#').unwrap_or(s);
                if text.len() == 6 && text.bytes().all(|b| b.is_ascii_hexdigit()) {
                    let rgb = u32::from_str_radix(text, 16).expect("six hex digits");
                    return Ok(decode([(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8]));
                }
                Err(Error::invalid(path, "expected six sRGB hex digits"))
            }
            _ => Err(Error::invalid(path, "expected linear RGB channels in 0..1")),
        }
    }
}

pub(crate) fn linear(value: f64) -> f64 {
    if value <= 0.04045 {
        value / 12.92
    } else {
        libm::pow((value + 0.055) / 1.055, 2.4)
    }
}
pub(crate) fn srgb(value: f64) -> f64 {
    if value <= 0.0031308 {
        value * 12.92
    } else {
        1.055 * libm::pow(value, 1. / 2.4) - 0.055
    }
}
#[inline]
pub(crate) fn byte(x: f64) -> u8 {
    (255. * x.clamp(0., 1.) + 0.5) as u8
}

pub(crate) fn decode(rgb: [u8; 3]) -> Vec3 {
    Vec3::from_array(rgb.map(|x| linear(x as f64 / 255.)))
}
pub(crate) fn encode(value: Vec3) -> [u8; 3] {
    value.to_array().map(|x| byte(srgb(x.clamp(0., 1.))))
}

/// Linear up to the shoulder. Roll off a common peak to preserve hue
/// and approach a neutral white only for progressively brighter highlights.
pub(crate) fn display(value: Vec3) -> Vec3 {
    let v = value.max(Vec3::ZERO);
    let peak = v.max_element();
    let shoulder = 0.68;
    if peak <= shoulder {
        return v;
    }
    let excess = peak - shoulder;
    let y = shoulder + excess / (1. + excess / (1. - shoulder));
    (v * (y / peak)).lerp(Vec3::splat(y), excess / (excess + 5.))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_srgb_roundtrip_and_known_linear_samples() {
        for (x, y) in [
            (0., 0.),
            (0.04045, 0.003130804954),
            (0.5, 0.21404114048),
            (1., 1.),
        ] {
            assert!((linear(x) - y).abs() < 1e-10);
        }
        for i in 0..=255 {
            let input = [i, 255 - i, i / 2];
            assert_eq!(encode(decode(input)), input);
        }
        assert_eq!(
            encode(Color::Hex("#0Afdb4".into()).read("color").unwrap()),
            [10, 253, 180]
        );
        for bad in ["#fff", "0xffff", "ffé12", "#ff00gl", "++1234", ""] {
            assert!(Color::Hex(bad.into()).read("color").is_err());
        }
    }
    #[test]
    fn neutral_values_stay_neutral_and_monotonic() {
        let mut last = 0.;
        for i in 0..2000 {
            let v = display(Vec3::splat(i as f64 / 100.));
            assert!(v.x >= last && v.x <= 1. && v.x == v.y && v.z == v.x);
            last = v.x;
        }
    }
}
