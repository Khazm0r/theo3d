//! Heights depend on global integer grid samples. Neighbours evaluate the
//! identical arithmetic, including at the origin and at negative tile ids.
use super::relief::Relief;
use super::{
    Result,
    basin::Waters,
    craft::{Craft, hash, quad, v},
    range,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::Arc;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Terrain {
    pub tile: [i32; 2],
    pub cells: usize,
    pub size: f64,
    pub relief: f64,
    pub base: f64,
    #[serde(default)]
    pub plaza: f64,
    #[serde(default, skip_serializing_if = "Waters::is_empty")]
    pub water: Waters,
    /// Paths and hollows, all in metres of the world.
    #[serde(default, skip_serializing_if = "flat", with = "super::relief::shared")]
    pub shape: Arc<Relief>,
}
fn flat(r: &Relief) -> bool {
    r.is_flat()
}

fn smooth(t: f64) -> f64 {
    t * t * (3. - 2. * t)
}
fn noise(x: f64, y: f64, seed: u32) -> f64 {
    let i = x.floor() as i32;
    let j = y.floor() as i32;
    let f = |i: i32, j: i32| {
        let k = hash((i as u32).wrapping_mul(0x8029_db1d) ^ seed)
            ^ (j as u32).wrapping_mul(0x9e37_79b9);
        hash(k) as f64 / 4_294_967_296. - 0.5
    };
    let t = smooth(x - i as f64);
    let s = smooth(y - j as f64);
    let a = f(i, j) * (1. - t) + f(i + 1, j) * t;
    let b = f(i, j + 1) * (1. - t) + f(i + 1, j + 1) * t;
    a * (1. - s) + b * s
}

impl Terrain {
    pub fn check(&self) -> Result<()> {
        for &i in &self.tile {
            range("tile", i as f64, -2048., 2048.)?;
        }
        range("cells", self.cells as f64, 2., 128.)?;
        range("size", self.size, 0.5, 256.)?;
        range("relief", self.relief, 0., self.size)?;
        range("base", self.base, 0.01, 100.)?;
        range("plaza", self.plaza, 0., 4096.)?;
        self.shape.check()
    }

    /// Ground to stand on. The bed of a lake or river counts as ground.
    pub fn sample(&self, seed: u32, gx: i32, gy: i32) -> f64 {
        self.carve(self.relief(seed, gx, gy), gx, gy, true)
    }
    fn carve(&self, h: f64, gx: i32, gy: i32, walk: bool) -> f64 {
        if self.water.is_empty() {
            return h;
        }
        let step = self.size / self.cells as f64;
        let at = [gx, gy].map(|v| f64::from(v) * step);
        self.water.shape(h, at, step, self.relief, walk)
    }
    /// Collision heights in rows of growing Godot Z.
    pub(super) fn floor(&self, seed: u32) -> Option<Vec<f64>> {
        let n = self.cells as i32;
        let [x, y] = self.tile.map(|i| i * n);
        (!self.water.is_empty()).then(|| {
            (0..=n)
                .rev()
                .flat_map(|j| (0..=n).map(move |i| (x + i, y + j)))
                .map(|(i, j)| self.sample(seed, i, j))
                .collect()
        })
    }

    fn relief(&self, seed: u32, gx: i32, gy: i32) -> f64 {
        let x = gx as f64 / self.cells as f64;
        let y = gy as f64 / self.cells as f64;
        let fade = if self.plaza > 0. {
            smooth(
                ((libm::hypot(x, y) * self.size - self.plaza) / (self.size * 0.45)).clamp(0., 1.),
            )
        } else {
            1.
        };
        let signal = noise(x * 1.6, y * 1.6, seed) * 0.63
            + noise(x * 3.2, y * 3.2, hash(seed ^ 385)) * 0.26
            + noise(x * 7., y * 7., hash(seed ^ 712)) * 0.11;
        let h = signal * self.relief * fade;
        if self.shape.is_flat() {
            return h;
        }
        self.shape.shape(h, x * self.size, y * self.size)
    }

    pub(super) fn build(&self, c: &mut Craft, seed: u32) -> Result<Value> {
        self.check()?;
        let n = self.cells;
        let count = (n + 1) * (n + 1);
        let mut points = Vec::with_capacity(count + 4 * n + 1);
        let mut triangles = Vec::with_capacity(2 * n * n + 12 * n);
        let index = |x: usize, y: usize| (y * (n + 1) + x) as u32;
        let [ix, iy] = self.tile.map(|i| i * n as i32);
        let step = self.size / n as f64;
        for y in 0..=n {
            for x in 0..=n {
                let (gx, gy) = (ix + x as i32, iy + y as i32);
                points.push(v(
                    gx as f64 * step,
                    gy as f64 * step,
                    self.carve(self.relief(seed, gx, gy), gx, gy, false),
                ));
                if x < n && y < n {
                    quad(
                        &mut triangles,
                        index(x, y),
                        index(x + 1, y),
                        index(x + 1, y + 1),
                        index(x, y + 1),
                    );
                }
            }
        }
        let edges = [
            (0..=n).map(|i| index(0, i)).collect::<Vec<_>>(),
            (0..=n).map(|i| index(n, i)).collect(),
            (0..=n).map(|i| index(i, 0)).collect(),
            (0..=n).map(|i| index(i, n)).collect(),
        ];
        let [west, east, south, north] = edges.each_ref().map(|line| {
            line.iter()
                .map(|&i| points[i as usize].z)
                .collect::<Vec<_>>()
        });
        let mut perimeter = Vec::with_capacity(4 * n);
        perimeter.extend(edges[2].iter().take(n).copied());
        perimeter.extend(edges[1].iter().take(n).copied());
        perimeter.extend(edges[3].iter().rev().take(n).copied());
        perimeter.extend(edges[0].iter().rev().take(n).copied());
        let deep = self.water.0.iter().map(|w| {
            let b = &w.basin;
            1.6 * b.depth + b.drop + (-b.at[2]).max(0.) + 1.
        });
        let bottom = -self.base - 0.5 * self.relief - deep.fold(0., f64::max);
        let center = (count + perimeter.len()) as u32;
        for (i, &a) in perimeter.iter().enumerate() {
            let j = (i + 1) % perimeter.len();
            let b = perimeter[j];
            let u = (count + i) as u32;
            let w = (count + j) as u32;
            let p = points[a as usize];
            points.push(v(p.x, p.y, bottom));
            quad(&mut triangles, a, u, w, b);
            triangles.push([center, w, u]);
        }
        let mid = (points[0] + points[count - 1]) * 0.5;
        points.push(v(mid.x, mid.y, bottom));
        c.paint("Meadow", "89a459");
        c.mesh("ground", "Meadow", points, triangles);
        Ok(
            json!({"tile":self.tile,"size":self.size,"cells":n,"step":step,"bottom":bottom,
            "height_edges":{"west":west,"east":east,"south":south,"north":north}}),
        )
    }
}
