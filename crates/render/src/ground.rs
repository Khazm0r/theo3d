//! Grounds made of several soils: grass, leaves, earth, stones, sand, snow.
//! One set of periodic tiles and one weight map serve the native renderer
//! and engine shaders alike, so both show the same colours and structure.
use crate::{Error, Result, Vec3, color, image, texture::Texture};
use serde::Deserialize;
use std::sync::{Arc, OnceLock};
mod soil;
pub use soil::Soil;

/// Texels along one side of every tile.
pub const TILE: usize = 512;
/// Turn between the two samples of a soil that hide its repetition.
pub const TURN: [f64; 2] = [0.8, 0.6];

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Season {
    #[default]
    Summer,
    Autumn,
    Winter,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Cover {
    #[default]
    Meadow,
    Forest,
    Earth,
    Gravel,
    Sand,
    Snow,
    Rock,
    Mud,
    Moor,
    Straw,
    Slabs,
    Cobbles,
    Dunes,
    Swamp,
    Coast,
    Ash,
}
pub const COVERS: [&str; 16] = [
    "meadow", "forest", "earth", "gravel", "sand", "snow", "rock", "mud", "moor", "straw", "slabs",
    "cobbles", "dunes", "swamp", "coast", "ash",
];

/// Share of blades per square metre, their height and the extras of a cover.
#[derive(Clone, Copy, Debug)]
pub struct Growth {
    pub grass: f64,
    pub height: f64,
    /// Share of the second soil and of its grass.
    pub patches: f64,
    pub patch_grass: f64,
    pub flowers: f64,
    /// Loose stones per square metre.
    pub stones: f64,
}

impl Cover {
    /// Main soil, patches and steep places.
    fn soils(self, season: Season) -> [Soil; 3] {
        use Soil::*;
        let winter = season == Season::Winter;
        match self {
            Self::Meadow if winter => [Snow, Turf, Earth],
            Self::Meadow => [Turf, Dry, Earth],
            Self::Forest if winter => [Snow, Litter, Earth],
            Self::Forest => [Litter, Moss, Earth],
            Self::Earth => [Earth, Dry, Rock],
            Self::Gravel => [Gravel, Earth, Rock],
            Self::Sand => [Sand, Shingle, Sand],
            Self::Snow => [Snow, Crust, Rock],
            Self::Rock => [Rock, Gravel, Rock],
            Self::Mud => [Mud, Earth, Earth],
            Self::Moor => [Heath, Mud, Rock],
            Self::Straw => [Straw, Earth, Earth],
            Self::Slabs => [Slabs, Earth, Slabs],
            Self::Cobbles => [Cobbles, Earth, Cobbles],
            Self::Dunes => [Sand, Shingle, Slip],
            Self::Swamp if winter => [Peat, Snow, Mud],
            Self::Swamp => [Peat, Moss, Mud],
            Self::Coast if winter => [Snow, Sand, Rock],
            Self::Coast => [Turf, Sand, Rock],
            Self::Ash => [Ash, Basalt, Scoria],
        }
    }
    pub fn growth(self, season: Season) -> Growth {
        let (grass, height, patches, patch_grass, flowers, stones) = match self {
            Self::Meadow => (1., 0.34, 0.34, 0.75, 0.5, 0.012),
            Self::Forest => (0.1, 0.24, 0.36, 0.34, 0.06, 0.03),
            Self::Earth => (0.03, 0.2, 0.2, 0.7, 0., 0.05),
            Self::Gravel => (0., 0.2, 0.26, 0.22, 0., 0.1),
            Self::Sand => (0.012, 0.42, 0.22, 0.02, 0., 0.02),
            Self::Snow => (0.004, 0.26, 0.3, 0.03, 0., 0.01),
            Self::Rock => (0.01, 0.18, 0.3, 0.16, 0., 0.16),
            Self::Mud => (0.02, 0.3, 0.36, 0.4, 0., 0.03),
            Self::Moor => (0.62, 0.46, 0.26, 0.12, 0.1, 0.02),
            Self::Dunes => (0.006, 0.38, 0.2, 0.03, 0., 0.008),
            Self::Swamp => (0.5, 0.5, 0.4, 0.3, 0.05, 0.004),
            Self::Coast => (0.85, 0.4, 0.3, 0.05, 0.4, 0.014),
            Self::Ash => (0., 0.24, 0.3, 0., 0., 0.12),
            Self::Straw | Self::Slabs | Self::Cobbles => (0., 0.12, 0.12, 0., 0., 0.),
        };
        let (dense, bloom) = match season {
            Season::Summer => (1., 1.),
            Season::Autumn => (0.9, 0.12),
            Season::Winter => (0.4, 0.),
        };
        Growth {
            grass: grass * dense,
            height,
            patches,
            patch_grass: patch_grass * dense,
            flowers: flowers * bloom,
            stones,
        }
    }
}

/// One soil with its colours for a season, all in linear light.
#[derive(Clone, Copy, Debug)]
pub struct Layer {
    pub soil: Soil,
    /// Colour ramp of the tile, its second colour and the drift over metres.
    pub low: Vec3,
    pub high: Vec3,
    pub accent: Vec3,
    pub drift: Vec3,
    /// Side of the tile in metres, slope of its relief, roughness of both
    /// colours and the share of the drift colour.
    pub metres: f64,
    pub relief: f64,
    pub rough: [f64; 2],
    pub drifting: f64,
}

/// Weights of the soils over an area, and what stands on it.
#[derive(Debug, Default)]
pub struct GroundMap {
    /// Corner with the smallest X and Y, and metres per texel.
    pub origin: [f64; 2],
    pub texel: f64,
    pub size: [usize; 2],
    /// Rows from -Y to +Y: patches, steep places, first and second path.
    pub weights: Vec<[u8; 4]>,
    /// Ground height at the texels, for the colour of blades.
    pub heights: Vec<f32>,
}
impl GroundMap {
    fn cell(&self, p: Vec3) -> ([usize; 4], [f64; 2]) {
        let [x, y] = [p.x - self.origin[0], p.y - self.origin[1]].map(|v| v / self.texel - 0.5);
        let [w, h] = self.size;
        let x = x.clamp(0., (w - 1) as f64);
        let y = y.clamp(0., (h - 1) as f64);
        let (i, j) = (x as usize, y as usize);
        let (k, l) = ((i + 1).min(w - 1), (j + 1).min(h - 1));
        (
            [j * w + i, j * w + k, l * w + i, l * w + k],
            [x - i as f64, y - j as f64],
        )
    }
    pub fn at(&self, p: Vec3) -> [f64; 4] {
        let (at, [u, v]) = self.cell(p);
        let [a, b, c, d] = at.map(|i| self.weights[i]);
        std::array::from_fn(|k| {
            let f = |t: [u8; 4]| f64::from(t[k]) / 255.;
            (f(a) * (1. - u) + f(b) * u) * (1. - v) + (f(c) * (1. - u) + f(d) * u) * v
        })
    }
    pub fn height(&self, p: Vec3) -> f64 {
        let (at, [u, v]) = self.cell(p);
        let [a, b, c, d] = at.map(|i| f64::from(self.heights[i]));
        (a * (1. - u) + b * u) * (1. - v) + (c * (1. - u) + d * u) * v
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GroundSpec {
    pub cover: Cover,
    pub season: Season,
    /// Steep places show rock instead of bare earth, as cliffs do.
    #[serde(skip)]
    pub rocky: bool,
    /// Soils of up to two kinds of paths.
    #[serde(skip)]
    pub paths: Vec<Soil>,
    #[serde(skip)]
    pub map: Option<Arc<GroundMap>>,
    /// Place in a larger world, so that patterns go on across a border.
    #[serde(skip)]
    pub shift: [f64; 2],
    /// Texels along one side of the plain picture for other viewers.
    #[serde(skip)]
    pub picture: u32,
    /// Height in metres of blades that take their colour from the ground.
    #[serde(skip)]
    pub blade: Option<f64>,
}
impl GroundSpec {
    pub fn layers(&self) -> Vec<Layer> {
        let mut soils = self.cover.soils(self.season);
        // Earth without a sky, on floors, has gravel instead of dry grass.
        if self.map.is_none() && self.cover == Cover::Earth {
            soils[1] = Soil::Gravel;
        }
        if self.rocky && soils[2] == Soil::Earth {
            soils[2] = Soil::Rock;
        }
        soils
            .iter()
            .chain(self.paths.iter().take(2))
            .map(|s| s.layer(self.season))
            .collect()
    }
}

/// Soils ready for shading.
#[derive(Debug)]
pub(crate) struct Ground {
    layers: Vec<(Layer, &'static [[u8; 4]])>,
    map: Option<Arc<GroundMap>>,
    blade: Option<f64>,
    patches: f64,
    shift: [f64; 2],
}

fn fetch(tile: &[[u8; 4]], u: f64, v: f64) -> [f64; 4] {
    let (x, y) = (u * TILE as f64 - 0.5, v * TILE as f64 - 0.5);
    let (i, j) = (x.floor(), y.floor());
    let (a, b) = (x - i, y - j);
    let mask = TILE - 1;
    let (i, j) = (i as i64 as usize & mask, j as i64 as usize & mask);
    let (k, l) = ((i + 1) & mask, (j + 1) & mask);
    let [p, q, r, s] = [j * TILE + i, j * TILE + k, l * TILE + i, l * TILE + k].map(|n| tile[n]);
    std::array::from_fn(|c| {
        let f = |t: [u8; 4]| f64::from(t[c]) / 255.;
        (f(p) * (1. - a) + f(q) * a) * (1. - b) + (f(r) * (1. - a) + f(s) * a) * b
    })
}
pub(crate) fn smooth(lo: f64, hi: f64, x: f64) -> f64 {
    let t = ((x - lo) / (hi - lo)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// Slow changes over many metres: two broad fields, then two finer ones.
pub fn broad(x: f64, y: f64) -> [f64; 4] {
    let tile = soil::tile(Soil::Broad);
    let a = fetch(tile, x / 67., y / 67.);
    let b = fetch(
        tile,
        (x * TURN[0] + y * TURN[1]) / 17.,
        (y * TURN[0] - x * TURN[1]) / 17.,
    );
    [a[0], a[1], b[2], b[3]]
}

/// Share of the second soil at a point. A lean of 0.1 makes it a good
/// deal more common, for example beside a path or in a hollow.
pub fn patch_share(far: &[f64; 4], patches: f64, lean: f64) -> f64 {
    let field = 0.4 * far[3] + 0.36 * far[2] + 0.24 * far[1] + lean;
    smooth(-0.2, 0.2, field - (0.86 - 0.8 * patches))
}

struct Sample {
    color: Vec3,
    tilt: [f64; 2],
    rough: f64,
    tone: f64,
}
impl Ground {
    pub fn new(spec: &GroundSpec) -> Self {
        let layers = spec.layers();
        soil::prepare(layers.iter().map(|l| l.soil).chain([Soil::Broad]));
        Self {
            layers: layers
                .into_iter()
                .map(|l| (l, soil::tile(l.soil)))
                .collect(),
            map: spec.map.clone(),
            blade: spec.blade,
            patches: spec.cover.growth(spec.season).patches,
            shift: spec.shift,
        }
    }
    /// Blades of grass, not the ground itself.
    pub fn grows(&self) -> bool {
        self.blade.is_some()
    }
    #[cfg(feature = "gpu")]
    pub fn shift(&self) -> [f64; 2] {
        self.shift
    }
    pub fn covers_area(&self) -> bool {
        self.map.is_some() && !self.grows()
    }
    fn layer(&self, i: usize, x: f64, y: f64, far: &[f64; 4]) -> Sample {
        let (l, tile) = &self.layers[i];
        let (u, v) = (x / l.metres, y / l.metres);
        let [c, s] = TURN;
        let a = fetch(tile, u, v);
        let b = fetch(
            tile,
            (u * c + v * s) * 0.83 + 0.37,
            (v * c - u * s) * 0.83 + 0.61,
        );
        // Soils laid by hand keep one direction.
        let k = if l.soil.laid() {
            0.
        } else {
            smooth(0.42, 0.58, far[2])
        };
        let mix = |i: usize| a[i] * (1. - k) + b[i] * k;
        let (tone, second) = (mix(0), mix(1));
        let [ax, ay, bx, by] = [a[2], a[3], b[2], b[3]].map(|t| 2. * t - 1.);
        let tilt = [
            (ax * (1. - k) + (bx * c - by * s) * k) * l.relief,
            (ay * (1. - k) + (by * c + bx * s) * k) * l.relief,
        ];
        let wide = l.drifting * smooth(0.35, 0.7, far[1]);
        let low = l.low.lerp(l.drift * 0.45, wide);
        let high = l.high.lerp(l.drift, wide);
        let color = low
            .lerp(high, tone)
            .lerp(l.accent * (0.55 + 0.75 * tone), second);
        Sample {
            color,
            tilt,
            rough: l.rough[0] * (1. - second) + l.rough[1] * second,
            tone,
        }
    }
    /// Shares of the soils at a point.
    fn shares(&self, p: Vec3, far: &[f64; 4]) -> [f64; 5] {
        let [b, c, d, e] = match &self.map {
            Some(map) => map.at(p),
            None => [patch_share(far, self.patches, 0.), 0., 0., 0.],
        };
        let path = (1. - d) * (1. - e);
        let rest = (1. - c) * path;
        [(1. - b) * rest, b * rest, c * path, d * (1. - e), e]
    }
    fn blend(&self, x: f64, y: f64, p: Vec3) -> Sample {
        let far = broad(x, y);
        let w = self.shares(p, &far);
        let n = self.layers.len();
        let mut first = 0;
        for i in 1..n {
            if w[i] > w[first] {
                first = i;
            }
        }
        let mut second = usize::from(first == 0);
        for i in 0..n {
            if i != first && w[i] > w[second] {
                second = i;
            }
        }
        let mut a = self.layer(first, x, y, &far);
        let lead = w[second] - w[first];
        if lead > -0.62 {
            let b = self.layer(second, x, y, &far);
            let t = smooth(-0.3, 0.3, lead + 0.62 * (b.tone - a.tone) * (1. + lead));
            a.color = a.color.lerp(b.color, t);
            a.rough += (b.rough - a.rough) * t;
            for i in 0..2 {
                a.tilt[i] += (b.tilt[i] - a.tilt[i]) * t;
            }
        }
        a.color *= 0.74 + 0.52 * far[0];
        a
    }
    /// Colour, normal and roughness at a point in world metres.
    pub fn apply(&self, p: Vec3, n: Vec3) -> (Vec3, Vec3, f64) {
        if let (Some(tall), Some(map)) = (self.blade, &self.map) {
            // Blades grow out of the colour below them and get lighter. Real
            // shadows between them take more than an engine without them, so
            // they start brighter here than in grass.gdshader.
            let far = broad(p.x + self.shift[0], p.y + self.shift[1]);
            let w = self.shares(p, &far);
            let up = ((p.z - map.height(p)) / tall).clamp(0., 1.2);
            let mut color = Vec3::ZERO;
            for (i, share) in [w[0], w[1]].into_iter().enumerate() {
                color += blade_color(&self.layers[i].0, &far) * share;
            }
            color /= (w[0] + w[1]).max(1e-6);
            let color = color * (0.74 + 0.52 * far[0]) * (0.84 + 0.84 * up);
            let normal = (n * 0.5 + Vec3::Z * 0.9).try_normalize().unwrap_or(n);
            return (color.clamp(Vec3::ZERO, Vec3::ONE), normal, 0.72);
        }
        let axis = n.abs();
        let q = p + Vec3::new(self.shift[0], self.shift[1], 0.);
        let (x, y, u, v) = if axis.z >= 0.5 {
            (q.x, q.y, Vec3::X, Vec3::Y)
        } else if axis.x >= axis.y {
            (q.y, q.z, Vec3::Y, Vec3::Z)
        } else {
            (q.x, q.z, Vec3::X, Vec3::Z)
        };
        let s = self.blend(x, y, p);
        let normal = (n + u * s.tilt[0] + v * s.tilt[1]).normalize();
        (s.color.clamp(Vec3::ZERO, Vec3::ONE), normal, s.rough)
    }

    /// Plain colours for viewers without a ground shader, `side` texels over
    /// the given area. Without an area it is one repeating tile.
    pub fn picture(&self, side: u32, area: Option<[f64; 4]>) -> Texture {
        let n = side as usize;
        let metres = self.layers[0].0.metres;
        let [x0, y0, x1, y1] = area.unwrap_or([0., 0., metres, metres]);
        const GRID: usize = 3;
        let mut pixels = vec![0; n * n * 3];
        let work = theo_geom::worker_budget().clamp(1, 32);
        let rows = n.div_ceil(work);
        std::thread::scope(|scope| {
            for (part, out) in pixels.chunks_mut(rows * n * 3).enumerate() {
                scope.spawn(move || {
                    for (i, rgb) in out.chunks_exact_mut(3).enumerate() {
                        let (col, row) = (i % n, part * rows + i / n);
                        let mut sum = Vec3::ZERO;
                        for k in 0..GRID * GRID {
                            let u = (col as f64 + ((k % GRID) as f64 + 0.5) / GRID as f64)
                                / side as f64;
                            let v = (row as f64 + ((k / GRID) as f64 + 0.5) / GRID as f64)
                                / side as f64;
                            let (x, y) = (x0 + (x1 - x0) * u, y1 - (y1 - y0) * v);
                            sum += if area.is_some() {
                                self.blend(
                                    x + self.shift[0],
                                    y + self.shift[1],
                                    Vec3::new(x, y, 0.),
                                )
                                .color
                            } else {
                                self.layer(0, x, y, &[0.5, 0., 0., 0.]).color
                            };
                        }
                        rgb.copy_from_slice(&color::encode(sum / (GRID * GRID) as f64));
                    }
                });
            }
        });
        Texture {
            size: side,
            metres: area.is_none().then_some(metres),
            pixels,
        }
    }
}

/// Colour in the middle of a blade that grows on a soil.
fn blade_color(l: &Layer, far: &[f64; 4]) -> Vec3 {
    let (low, high) = l.soil.blade(l);
    let wide = l.drifting * smooth(0.35, 0.7, far[1]);
    low.lerp(high, 0.35 + 0.5 * far[3])
        .lerp(l.drift, 0.8 * wide)
}
/// The two ends of the colour of blades on a soil, for engine shaders.
pub fn blade_colors(l: &Layer) -> [Vec3; 2] {
    let (a, b) = l.soil.blade(l);
    [a, b]
}

/// All tiles of a ground below each other, the slow changes last. Tone,
/// second colour and the two slopes of the relief, not gamma coded.
pub fn tiles_png(layers: &[Layer]) -> Result<Vec<u8>> {
    let mut data = Vec::with_capacity((layers.len() + 1) * TILE * TILE * 4);
    for soil in layers.iter().map(|l| l.soil).chain([Soil::Broad]) {
        // Rows of an engine texture run along -Y of the ground.
        data.extend(soil::tile(soil).iter().flatten());
    }
    raw_png(
        &data,
        [TILE, TILE * (layers.len() + 1)],
        png::ColorType::Rgba,
    )
}
/// A picture of plain numbers with one or four channels.
pub fn numbers_png(data: &[u8], size: [usize; 2]) -> Result<Vec<u8>> {
    let kind = if data.len() == size[0] * size[1] {
        png::ColorType::Grayscale
    } else {
        png::ColorType::Rgba
    };
    raw_png(data, size, kind)
}
fn raw_png(data: &[u8], size: [usize; 2], kind: png::ColorType) -> Result<Vec<u8>> {
    let mut out = vec![];
    image::encode(
        &mut out,
        size.map(|n| n as u32),
        kind,
        png::BitDepth::Eight,
        false,
        data,
    )?;
    Ok(out)
}

/// The slow changes, for the Vulkan renderer.
#[cfg(feature = "gpu")]
pub(crate) fn broad_tile() -> &'static [[u8; 4]] {
    soil::tile(Soil::Broad)
}
#[cfg(feature = "gpu")]
impl Ground {
    pub fn layers(&self) -> &[(Layer, &'static [[u8; 4]])] {
        &self.layers
    }
    pub fn map(&self) -> Option<&GroundMap> {
        self.map.as_deref()
    }
    pub fn blade(&self) -> Option<f64> {
        self.blade
    }
    pub fn patches(&self) -> f64 {
        self.patches
    }
}

/// Grounds are heavy to prepare and used by many models of a scene.
pub(crate) fn shared(spec: &GroundSpec, path: &str) -> Result<Arc<Ground>> {
    if spec
        .map
        .as_ref()
        .is_some_and(|m| m.size.contains(&0) || m.weights.len() != m.size[0] * m.size[1])
    {
        return Err(Error::invalid(path, "the ground map does not fit its size"));
    }
    if spec.map.is_none() && spec.paths.is_empty() {
        static PLAIN: [[OnceLock<Arc<Ground>>; 3]; COVERS.len()] =
            [const { [const { OnceLock::new() }; 3] }; COVERS.len()];
        let slot = &PLAIN[spec.cover as usize][spec.season as usize];
        return Ok(slot.get_or_init(|| Arc::new(Ground::new(spec))).clone());
    }
    Ok(Arc::new(Ground::new(spec)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_cover_has_finite_colours_and_upright_normals() {
        for name in COVERS {
            for season in ["summer", "autumn", "winter"] {
                let text = format!(r#"{{"cover":"{name}","season":"{season}"}}"#);
                let spec: GroundSpec = serde_json::from_str(&text).unwrap();
                let g = Ground::new(&spec);
                for i in 0..60 {
                    let p = Vec3::new(0.731 * i as f64, -1.37 * i as f64, 0.);
                    let (c, n, r) = g.apply(p, Vec3::Z);
                    assert!(c.min_element() >= 0. && c.max_element() <= 1., "{name}");
                    assert!(n.z > 0.35 && (n.length() - 1.).abs() < 1e-9, "{name} {n}");
                    assert!((0.05..=1.).contains(&r), "{name} {r}");
                }
            }
        }
    }
    #[test]
    fn tiles_repeat_without_a_seam() {
        // The step across the border is no larger than steps inside.
        for soil in soil::ALL {
            let t = soil::tile(soil);
            let step = |a: usize, b: usize| {
                (0..TILE)
                    .map(|y| f64::from(t[y * TILE + a][0].abs_diff(t[y * TILE + b][0])))
                    .sum::<f64>()
                    / TILE as f64
            };
            let inside = (0..8).map(|k| step(k * 61, k * 61 + 1)).fold(0., f64::max);
            assert!(step(TILE - 1, 0) <= inside * 1.35 + 1., "{soil:?}");
        }
    }
}
