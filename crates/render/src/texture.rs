//! Periodic tiles. The renderer samples the actual quantised sRGB texels
//! that go into the glTF, with repeat and linear-light bilinear filtering.
use super::{
    Color, Error, Result, Vec3, color,
    sample::{mix, uniform},
};
use serde::Deserialize;
use std::f64::consts::TAU;

pub(crate) const MAX_TEXELS: usize = 4 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Pattern {
    #[default]
    Checker,
    Grain,
    Stone,
    Brushed,
    Weave,
    /// Running bond. The other colour is the mortar. The tile is laid out in
    /// metres, 8 bricks wide and 24 courses high, so that every part gets
    /// bricks of the same size.
    Brick,
}
impl Pattern {
    /// Side of one tile in metres. Other patterns span the part.
    pub(crate) fn metres(self) -> Option<f64> {
        (self == Self::Brick).then_some(2.)
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TextureSpec {
    pub pattern: Pattern,
    /// Second endpoint in the colour ramp. Default is a darker base.
    pub other: Option<Color>,
    pub seed: Option<u32>,
    pub size: u32,
    pub scale: [f64; 2],
    pub rotate: f64,
    /// Stable UV translation per part id, even if the assembly is reordered.
    pub vary: bool,
}

impl Default for TextureSpec {
    fn default() -> Self {
        Self {
            pattern: Pattern::Checker,
            other: None,
            seed: None,
            size: 256,
            scale: [1., 1.],
            rotate: 0.,
            vary: false,
        }
    }
}
impl TextureSpec {
    pub(crate) fn validate(&self, path: &str) -> Result<usize> {
        if self.size < 16 || self.size > 1024 || !self.size.is_power_of_two() {
            return Err(Error::invalid(
                format!("{path}.size"),
                "expected a power of two from 16 to 1024",
            ));
        }
        if !self.scale.iter().all(|v| (0.001..=1024.).contains(v)) {
            return Err(Error::invalid(
                format!("{path}.scale"),
                "expected two scales in 0.001..1024",
            ));
        }
        if !(-36000.0..=36000.).contains(&self.rotate) {
            return Err(Error::invalid(
                format!("{path}.rotate"),
                "expected degrees in -36000..36000",
            ));
        }
        if let Some(other) = &self.other {
            other.read(&format!("{path}.other"))?;
        }
        Ok((self.size * self.size) as usize)
    }
}

fn fade(t: f64) -> f64 {
    t * t * (3. - 2. * t)
}
fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
fn noise(seed: u32, u: f64, v: f64, w: i32, h: i32) -> f64 {
    let x = u * w as f64;
    let y = v * h as f64;
    let i = x.floor() as i32;
    let j = y.floor() as i32;
    let a = fade(x - i as f64);
    let b = fade(y - j as f64);
    let at = |p: i32, q: i32| {
        uniform(seed ^ mix((p.rem_euclid(w) as u32) << 16 | q.rem_euclid(h) as u32))
    };
    lerp(
        lerp(at(i, j), at(i + 1, j), a),
        lerp(at(i, j + 1), at(i + 1, j + 1), a),
        b,
    )
}

fn weight(pattern: Pattern, seed: u32, u: f64, v: f64) -> f64 {
    let n = |s, x, y| noise(seed ^ s, u, v, x, y);
    match pattern {
        Pattern::Checker => {
            if (u < 0.5) == (v < 0.5) {
                0.
            } else {
                1.
            }
        }
        Pattern::Grain => {
            let bend = 0.11 * (n(1, 3, 3) - 0.5)
                + 0.029 * (n(2, 7, 9) - 0.5)
                + 0.003 * (n(3, 12, 23) - 0.5);
            let z = v + bend;
            let rings = 0.5 + 0.5 * libm::cos(TAU * (11. * z + 0.43 * n(4, 3, 8)));
            let fibres = noise(seed ^ 5, u, z, 6, 127);
            0.06 + 0.35 * rings.powi(4) + 0.24 * n(6, 5, 21) + 0.27 * fibres + 0.08 * n(7, 86, 129)
        }
        Pattern::Brushed => {
            0.04 + 0.39 * n(1, 4, 191)
                + 0.25 * n(2, 9, 83)
                + 0.13 * n(3, 27, 191)
                + 0.19 * n(4, 199, 211)
        }
        Pattern::Stone => {
            let field = 0.48 * n(1, 3, 3)
                + 0.26 * n(2, 6, 6)
                + 0.15 * n(3, 13, 13)
                + 0.08 * n(4, 29, 29)
                + 0.03 * n(5, 69, 69);
            let vein = (1. - (field - 0.44).abs() * 30.).max(0.);
            (field * 0.68 + 0.36 * vein + 0.12 * n(6, 181, 181)).clamp(0., 1.)
        }
        Pattern::Weave => {
            let (x, y) = (u * 12., v * 12.);
            let a = libm::sin(std::f64::consts::PI * x);
            let b = libm::sin(std::f64::consts::PI * y);
            // A hard sign test flips the visible thread when a multiple
            // of pi lands on different sides of zero in adjacent tiles.
            let over = fade((0.5 + 3. * a * b).clamp(0., 1.));
            let warp = lerp(b.abs(), a.abs(), over);
            0.8 * (1. - warp) + 0.2 * n(1, 183, 181)
        }
        Pattern::Brick => {
            let y = v * 24.;
            let row = y.floor().rem_euclid(24.);
            let x = u * 8. + if row as i32 % 2 == 0 { 0. } else { 0.5 };
            let (i, j) = ((x.floor() as i32).rem_euclid(8), row as i32);
            // Distance to the closest joint in thirds of a brick length, so
            // that upright and level joints are equally thick.
            let side = |f: f64| (f - f.floor()).min(f.ceil() - f);
            let edge = (3. * side(x)).min(side(y)) + 0.05 * (n(1, 97, 101) - 0.5);
            let joint = 1. - fade(((edge - 0.045) / 0.05).clamp(0., 1.));
            let tone = uniform(seed ^ mix((i as u32) << 16 | j as u32));
            let face = 0.3 * tone * tone + 0.1 * n(2, 61, 67);
            joint + (1. - joint) * face
        }
    }
}

/// The last large tiles. A building repeats the same bricks in many models.
struct Kept {
    pattern: Pattern,
    size: u32,
    seed: u32,
    colors: [Vec3; 2],
    pixels: Vec<u8>,
}
static KEPT: std::sync::Mutex<Vec<Kept>> = std::sync::Mutex::new(vec![]);

pub(crate) struct Texture {
    pub size: u32,
    /// Side in metres of a tile that keeps its size on every part.
    pub metres: Option<f64>,
    pub pixels: Vec<u8>,
}
impl Texture {
    pub fn bake(spec: &TextureSpec, base: Vec3, seed: u32) -> Result<Self> {
        let size = spec.size;
        let mut pixels = Vec::with_capacity((size * size * 3) as usize);
        let other = spec
            .other
            .as_ref()
            .map(|s| s.read("texture.other"))
            .transpose()?
            .unwrap_or(base * 0.24);
        let seed = spec.seed.unwrap_or(seed);
        let colors = [base, other];
        let metres = spec.pattern.metres();
        if size >= 256 {
            let kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(k) = kept.iter().find(|k| {
                (k.pattern, k.size, k.seed) == (spec.pattern, size, seed) && k.colors == colors
            }) {
                return Ok(Self {
                    size,
                    metres,
                    pixels: k.pixels.clone(),
                });
            }
        }
        for y in 0..size {
            let v = (y as f64 + 0.5) / size as f64;
            for x in 0..size {
                let u = (x as f64 + 0.5) / size as f64;
                let w = weight(spec.pattern, seed, u, v);
                pixels.extend_from_slice(&color::encode(base.lerp(other, w)));
            }
        }
        if size >= 256 {
            let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
            if kept.len() == 4 {
                kept.remove(0);
            }
            kept.push(Kept {
                pattern: spec.pattern,
                size,
                seed,
                colors,
                pixels: pixels.clone(),
            });
        }
        Ok(Self {
            size,
            metres,
            pixels,
        })
    }
    pub fn at(&self, [u, v]: [f64; 2]) -> Vec3 {
        static LINEAR: std::sync::LazyLock<[f64; 256]> =
            std::sync::LazyLock::new(|| std::array::from_fn(|i| color::linear(i as f64 / 255.)));
        self.bilinear([u, v], &LINEAR)
    }

    /// Normal textures are linear data. Never apply the colour transfer curve.
    pub(crate) fn tangent(&self, uv: [f64; 2]) -> Vec3 {
        static SIGNED: std::sync::LazyLock<[f64; 256]> =
            std::sync::LazyLock::new(|| std::array::from_fn(|i| i as f64 * (2. / 255.) - 1.));
        self.bilinear(uv, &SIGNED)
    }

    fn bilinear(&self, [u, v]: [f64; 2], table: &[f64; 256]) -> Vec3 {
        let coord = |f: f64| {
            let x = f * self.size as f64 - 0.5;
            let i = x.floor() as i32;
            let mask = self.size as usize - 1;
            (i as usize & mask, (i + 1) as usize & mask, x - i as f64)
        };
        let (x, x1, a) = coord(u);
        let (y, y1, b) = coord(v);
        let texel = |i: usize, j: usize| {
            let k = (i + j * self.size as usize) * 3;
            Vec3::new(
                table[self.pixels[k] as usize],
                table[self.pixels[k + 1] as usize],
                table[self.pixels[k + 2] as usize],
            )
        };
        texel(x, y)
            .lerp(texel(x1, y), a)
            .lerp(texel(x, y1).lerp(texel(x1, y1), a), b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn periodic_families_repeat_and_respond_to_seed() {
        for p in [
            Pattern::Grain,
            Pattern::Stone,
            Pattern::Brushed,
            Pattern::Weave,
            Pattern::Brick,
        ] {
            for i in 1..16 {
                let x = i as f64 / 16.;
                let w = weight(p, 42, x, 0.371);
                assert!(
                    (weight(p, 42, x + 1., 1.371) - w).abs() < 1e-10,
                    "{p:?} u={x}: {w} != {}",
                    weight(p, 42, x + 1., 1.371)
                );
                assert!((0.0..=1.).contains(&w));
            }
            let spec = TextureSpec {
                pattern: p,
                size: 32,
                ..TextureSpec::default()
            };
            let tile = Texture::bake(&spec, Vec3::ONE, 75).unwrap();
            assert_eq!(
                tile.pixels,
                Texture::bake(&spec, Vec3::ONE, 75).unwrap().pixels
            );
            assert_ne!(
                tile.pixels,
                Texture::bake(&spec, Vec3::ONE, 76).unwrap().pixels
            );
            assert_eq!(tile.at([0.0, 0.25]), tile.at([1.0, -0.75]));
        }
    }
    #[test]
    fn black_white_boundary_is_linear_and_seamless() {
        let tile = Texture::bake(
            &TextureSpec {
                size: 16,
                other: Some(Color::Linear([0.; 3])),
                ..TextureSpec::default()
            },
            Vec3::ONE,
            0,
        )
        .unwrap();
        assert_eq!(tile.at([0.25, 0.25]), Vec3::ONE);
        assert_eq!(tile.at([0.75, 0.25]), Vec3::ZERO);
        for x in [0., 0.5, 1.] {
            assert_eq!(color::encode(tile.at([x, 0.25])), [188; 3]);
        }
    }
}
