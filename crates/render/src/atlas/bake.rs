//! Bake the actual input material in linear colour space, through the
//! original per-corner mapping. Dilate each island within its own rectangle.
use super::{
    Error, Geometry, Result, Surface, Vec3,
    charts::{Chart, P, Tri, cross},
};
use crate::{color, material::Palette, texture::Texture};
use std::collections::VecDeque;

type Weights = [f64; 3];

fn lerp(t: Tri, w: Weights) -> P {
    std::array::from_fn(|i| w[0] * t[0][i] + w[1] * t[1][i] + w[2] * t[2][i])
}

pub(super) fn closest(t: Tri, p: P) -> (Weights, f64) {
    let det = cross(t[0], t[1], t[2]);
    let bary = std::array::from_fn(|i| cross(t[(i + 1) % 3], t[(i + 2) % 3], p) / det);
    if bary.iter().all(|&b| b >= 0.) {
        return (bary, 0.);
    }
    let mut best = ([0.; 3], f64::INFINITY);
    for i in 0..3 {
        let j = (i + 1) % 3;
        let x = t[j][0] - t[i][0];
        let y = t[j][1] - t[i][1];
        let dx = p[0] - t[i][0];
        let dy = p[1] - t[i][1];
        let u = ((dx * x + dy * y) / (x * x + y * y)).clamp(0., 1.);
        let d = (dx - u * x).powi(2) + (dy - u * y).powi(2);
        if d < best.1 {
            let mut w = [0.; 3];
            w[i] = 1. - u;
            w[j] = u;
            best = (w, d);
        }
    }
    best
}

pub(super) struct Baker<'a> {
    pub g: &'a Geometry,
    pub palette: &'a Palette,
    pub source: &'a Surface,
    pub uv: &'a [Tri],
    pub side: usize,
}

impl Baker<'_> {
    pub(super) fn sample(&self, f: usize, w: Weights) -> Vec3 {
        let m = self.palette.get(self.g.faces[f].part);
        let t = self.source.corners[f].map(|c| c.uv.map(f64::from));
        m.color(lerp(t, w))
    }
    pub fn bake(&self, charts: &[Chart], mut sites: Option<&mut [u32]>) -> Result<Texture> {
        let mut pixels = vec![0u8; self.side * self.side * 3];
        let mut visits = 0usize;
        for chart in charts {
            let [x0, y0] = chart.origin;
            let [w, h] = chart.size;
            let mut dist = vec![f32::INFINITY; w * h];
            let mut fill = VecDeque::new();
            for &f in &chart.faces {
                let t = self.uv[f].map(|[u, v]| {
                    [
                        u * self.side as f64 - x0 as f64 - 0.5,
                        v * self.side as f64 - y0 as f64 - 0.5,
                    ]
                });
                let range = |axis: usize, limit: usize| {
                    let a = t.iter().map(|p| p[axis]).fold(f64::INFINITY, f64::min);
                    let b = t.iter().map(|p| p[axis]).fold(f64::NEG_INFINITY, f64::max);
                    (a.floor() as usize).saturating_sub(1)..(b.ceil() as usize + 2).min(limit)
                };
                let xs = range(0, w);
                let ys = range(1, h);
                visits += xs.len() * ys.len();
                if visits > 128_000_000 {
                    return Err(Error::Limit {
                        resource: "atlas pixel visits",
                        max: 128_000_000,
                    });
                }
                for y in ys {
                    for x in xs.clone() {
                        let k = y * w + x;
                        if dist[k] == 0. {
                            continue;
                        }
                        let (weights, d) = closest(t, [x as f64, y as f64]);
                        if d > 2.25 || d as f32 >= dist[k] {
                            continue;
                        }
                        if dist[k].is_infinite() {
                            fill.push_back(k);
                        }
                        dist[k] = d as f32;
                        let pos = ((y + y0) * self.side + x + x0) * 3;
                        if let Some(s) = sites.as_deref_mut() {
                            s[pos / 3] = f as u32;
                        }
                        pixels[pos..pos + 3]
                            .copy_from_slice(&color::encode(self.sample(f, weights)));
                    }
                }
            }
            if fill.is_empty() {
                return Err(Error::invalid("atlas", "invisible texture island"));
            }
            let offset = |k: usize| ((y0 + k / w) * self.side + x0 + k % w) * 3;
            while let Some(k) = fill.pop_front() {
                let mut visit = |n: usize| {
                    if !dist[n].is_finite() {
                        dist[n] = 0.;
                        let p = offset(k);
                        pixels.copy_within(p..p + 3, offset(n));
                        if let Some(s) = sites.as_deref_mut() {
                            // Each dilated texel points to its original owner,
                            // never to another pad or to a different UV island.
                            let origin = p / 3;
                            s[offset(n) / 3] = if s[origin] & super::normal::PAD != 0 {
                                s[origin]
                            } else {
                                super::normal::PAD | origin as u32
                            };
                        }
                        fill.push_back(n);
                    }
                };
                if k % w > 0 {
                    visit(k - 1);
                }
                if k % w + 1 < w {
                    visit(k + 1);
                }
                if k >= w {
                    visit(k - w);
                }
                if k + w < w * h {
                    visit(k + w);
                }
            }
        }
        Ok(Texture {
            metres: None,
            size: self.side as u32,
            pixels,
        })
    }
    pub fn errors(&self, charts: &[Chart], atlas: &Texture) -> (f64, f64, usize) {
        let mut sq = 0.;
        let mut total = 0.;
        let mut max = 0f64;
        let mut samples = 0;
        for chart in charts {
            for &f in &chart.faces {
                let [a, b, c] = self.g.triangle(f as u32);
                let weight = (b - a).cross(c - a).length();
                for bary in [
                    [1. / 3.; 3],
                    [0.6, 0.2, 0.2],
                    [0.2, 0.6, 0.2],
                    [0.2, 0.2, 0.6],
                ] {
                    let expected = color::encode(self.sample(f, bary));
                    let actual = color::encode(atlas.at(lerp(self.uv[f], bary)));
                    for (a, b) in expected.iter().zip(actual) {
                        let error = (*a as f64 - b as f64) / 255.;
                        sq += error * error * weight;
                        total += weight;
                        max = max.max(error.abs());
                    }
                    samples += 1;
                }
            }
        }
        ((sq / total).sqrt(), max, samples)
    }
}
