//! Heights depend on global integer grid samples. Neighbours evaluate the
//! identical arithmetic, including at the origin and at negative tile ids.
use super::net::{Patches, Surface, turf};
use super::plots::Plots;
use super::relief::Relief;
use super::{
    Result,
    basin::Waters,
    craft::{Craft, hash, quad, v},
    range,
};
use crate::game::collision::HeightField;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::Arc;
use theo_geom::Mesh;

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
    /// Cells between the middle of a larger world and this ground. Only the
    /// hills know it, everything else counts from the ground itself.
    #[serde(default, skip_serializing_if = "central")]
    pub origin: [i32; 2],
    #[serde(default, skip_serializing_if = "Waters::is_empty")]
    pub water: Waters,
    /// Level ground for buildings.
    #[serde(default, skip_serializing_if = "Plots::is_empty")]
    pub plots: Plots,
    /// Paths and hollows, all in metres of the world.
    #[serde(default, skip_serializing_if = "flat", with = "super::relief::shared")]
    pub shape: Arc<Relief>,
}
fn flat(r: &Relief) -> bool {
    r.is_flat()
}

fn central(origin: &[i32; 2]) -> bool {
    *origin == [0; 2]
}
fn smooth(t: f64) -> f64 {
    t * t * (3. - 2. * t)
}
pub(super) fn noise(x: f64, y: f64, seed: u32) -> f64 {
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
        for i in self.origin {
            range("origin", i.into(), -1e8, 1e8)?;
        }
        range("cells", self.cells as f64, 2., 128.)?;
        range("size", self.size, 0.5, 256.)?;
        range("relief", self.relief, 0., self.size)?;
        range("base", self.base, 0.01, 100.)?;
        range("plaza", self.plaza, 0., 4096.)?;
        self.plots.check()?;
        self.shape.check()
    }

    /// Everything that the surface of this tile follows from. Houses and paths
    /// far away change nothing in it.
    pub fn print(&self, seed: u32) -> u128 {
        let step = self.size / self.cells as f64;
        let [x, y] = self.tile.map(|i| f64::from(i) * self.size);
        let edge = 3. * step;
        let rect = [
            x - edge,
            y - edge,
            x + self.size + edge,
            y + self.size + edge,
        ];
        let mut near = self.clone();
        // Water may lower the ground by any amount, and nobody knows how far
        // anything else reaches that is not in this list.
        let known = |v: serde_json::Result<serde_json::Value>, names: &[&str]| {
            let v = v.expect("a terrain");
            let all = v.as_object().expect("an object");
            all.keys().all(|k| names.contains(&k.as_str()))
        };
        let plain = known(
            serde_json::to_value(self),
            &[
                "tile", "cells", "size", "relief", "base", "plaza", "origin", "plots", "shape",
            ],
        );
        if plain
            && known(
                serde_json::to_value(&*self.shape),
                &["hills", "beds", "dips"],
            )
        {
            let span = self.shape.span(0.5 * self.relief);
            near.plots = self.plots.within(rect, step, span);
            near.shape = Arc::new(self.shape.within(rect));
        }
        let mut print = theo_geom::Print::default();
        print.text(&format!("{near:?}"));
        print.word(u64::from(seed));
        print.numbers(&self.plots.levels());
        // Without any house or path all cells are whole.
        print.word(u64::from(self.plain()));
        print.word(u64::from(self.shape.is_flat()));
        print.finish()
    }

    /// The same tile without the houses and paths that `print` leaves out.
    pub(super) fn near(&self) -> Self {
        let step = self.size / self.cells as f64;
        let [x, y] = self.tile.map(|i| f64::from(i) * self.size);
        let [a, b] = [-3. * step, self.size + 3. * step];
        let rect = [x + a, y + a, x + b, y + b];
        let mut near = self.clone();
        // Water may lower the ground by any amount.
        if self.water.is_empty() {
            let span = self.shape.span(0.5 * self.relief);
            let (plots, shape) = (self.plots.within(rect, step, span), self.shape.within(rect));
            // One without any is made in another way.
            if !plots.is_empty() {
                near.plots = plots;
            }
            if !shape.is_flat() {
                near.shape = Arc::new(shape);
            }
        }
        near
    }

    /// Ground to stand on. The bed of a lake or river counts as ground.
    pub fn sample(&self, seed: u32, gx: i32, gy: i32) -> f64 {
        self.height(seed, f64::from(gx), f64::from(gy), true)
    }
    /// The same between the samples, or below the bed for the mesh.
    pub fn height(&self, seed: u32, gx: f64, gy: f64, walk: bool) -> f64 {
        let mut h = self.relief(seed, gx, gy);
        let step = self.size / self.cells as f64;
        let at = [gx, gy].map(|v| v * step);
        if !self.water.is_empty() {
            h = self.water.shape(h, at, step, self.relief, walk);
        }
        if !self.plots.is_empty() {
            h = self.plots.shape(h, at, step, &self.water);
        }
        h
    }
    /// Whether all cells are whole.
    pub fn plain(&self) -> bool {
        self.plots.is_empty() && !self.water.split(self.size / self.cells as f64)
    }
    /// How often a cell of the whole ground splits.
    pub(super) fn power(&self, x: i32, y: i32, walk: bool) -> u8 {
        let step = self.size / self.cells as f64;
        let [x, y] = [x, y].map(|v| (f64::from(v) + 0.5) * step);
        self.plots
            .power(x, y, step)
            .max(self.water.power(x, y, step, walk))
    }
    /// Collision of a ground with buildings. Their cellars change the mesh.
    pub(super) fn field(&self, seed: u32) -> Option<HeightField> {
        let n = self.cells as i32;
        let [x, y] = self.tile.map(|i| i * n);
        let rows = (0..=n).rev().flat_map(|j| (0..=n).map(move |i| (i, j)));
        let mid = self.tile.map(|i| (f64::from(i) + 0.5) * self.size);
        (!self.plain()).then(|| HeightField {
            side: self.cells + 1,
            step: self.size / self.cells as f64,
            center: v(mid[0], mid[1], 0.),
            heights: rows.map(|(i, j)| self.sample(seed, x + i, y + j)).collect(),
            patches: Patches::new(self, seed),
            turf: {
                let k = turf(self.size / self.cells as f64) as i32;
                let at = |v: i32| f64::from(v) / f64::from(k);
                let rows = (0..=n * k).rev();
                let list = rows.flat_map(|j| (0..=n * k).map(move |i| (i, j)));
                list.map(|(i, j)| {
                    self.height(seed, f64::from(x) + at(i), f64::from(y) + at(j), true)
                })
                .collect()
            },
        })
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

    fn relief(&self, seed: u32, gx: f64, gy: f64) -> f64 {
        let x = gx / self.cells as f64;
        let y = gy / self.cells as f64;
        if let Some(land) = &self.shape.land {
            let [x, y] = [x, y].map(|v| v * self.size);
            let h = land.height(x, y, self.size / self.cells as f64);
            return self.shape.shape(h, x, y);
        }
        let at = [x, y];
        let fade = if self.plaza > 0. {
            smooth(
                ((libm::hypot(x, y) * self.size - self.plaza) / (self.size * 0.45)).clamp(0., 1.),
            )
        } else {
            1.
        };
        let [x, y] = [gx, gy];
        // The same sum on both sides of a border gives the same height.
        let x = (x + f64::from(self.origin[0])) / self.cells as f64;
        let y = (y + f64::from(self.origin[1])) / self.cells as f64;
        let signal = noise(x * 1.6, y * 1.6, seed) * 0.63
            + noise(x * 3.2, y * 3.2, hash(seed ^ 385)) * 0.26
            + noise(x * 7., y * 7., hash(seed ^ 712)) * 0.11;
        let h = signal * self.relief * fade;
        if self.shape.is_flat() {
            return h;
        }
        self.shape.shape(h, at[0] * self.size, at[1] * self.size)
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
                let [gx, gy] = [gx, gy].map(f64::from);
                points.push(v(gx * step, gy * step, self.height(seed, gx, gy, false)));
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
        let sunk = self.shape.hills.iter().map(|h| -h.level);
        let bottom =
            -self.base - 0.5 * self.relief - deep.fold(0., f64::max) - sunk.fold(0., f64::max);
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
        let meshes = if self.plain() {
            vec![Mesh {
                vertices: points,
                triangles,
            }]
        } else {
            let pieces = Surface::new(self, seed, false).pieces().into_iter();
            pieces
                .map(|s| s.body(&self.plots, 1.45 * step, bottom))
                .collect()
        };
        c.paint("Meadow", "89a459");
        for (i, mesh) in meshes.into_iter().enumerate() {
            let id = match i {
                0 => "ground".into(),
                _ => format!("ground{i}"),
            };
            c.mesh(&id, "Meadow", mesh.vertices, mesh.triangles);
        }
        Ok(
            json!({"tile":self.tile,"size":self.size,"cells":n,"step":step,"bottom":bottom,
            "height_edges":{"west":west,"east":east,"south":south,"north":north}}),
        )
    }
}
