//! Ploughed soil that lies on uneven ground: a ridge for each row of plants.
use super::super::{Result, invalid, range};
use super::kit::*;
use super::{Grown, Plant, Season, full};
use serde::{Deserialize, Serialize};
use theo_geom::Vec3;

/// A piece of a field around its middle. Ridges run along Y.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Furrows {
    pub rows: usize,
    /// Metres between two rows.
    pub spacing: f64,
    /// Steps along the rows and their length.
    pub steps: usize,
    pub step: f64,
    /// Height of a ridge above its furrows.
    pub ridge: f64,
    /// Sides where the field ends: -X, X, -Y, Y.
    pub ends: [bool; 4],
    /// Ground at every furrow and every ridge, from -X to X, then along Y.
    pub heights: Vec<f64>,
    #[serde(default)]
    pub season: Season,
    /// See `Plant`.
    #[serde(default = "full")]
    pub detail: f64,
}
/// Furrows lie this much above the ground, so that it never shows.
const ABOVE: f64 = 0.035;
/// Across a row: place and share of the height.
const FINE: [[f64; 2]; 5] = [[0., 0.], [0.2, 0.55], [0.42, 1.], [0.6, 0.97], [0.82, 0.5]];
const PLAIN: [[f64; 2]; 2] = [[0., 0.], [0.5, 1.]];

impl Furrows {
    pub(crate) fn columns(&self) -> usize {
        2 * self.rows + 1
    }
    fn check(&self) -> Result<()> {
        range("rows", self.rows as f64, 1., 128.)?;
        range("steps", self.steps as f64, 1., 128.)?;
        range("spacing", self.spacing, 0.2, 8.)?;
        range("step", self.step, 0.2, 8.)?;
        range("ridge", self.ridge, 0.02, 0.6)?;
        range("detail", self.detail, 0.2, 1.)?;
        if self.heights.len() != self.columns() * (self.steps + 1)
            || self.heights.iter().any(|h| h.is_nan() || h.abs() > 1000.)
        {
            return Err(invalid(
                "heights",
                "expected (2 * rows + 1) * (steps + 1) heights within 1000 m",
            ));
        }
        Ok(())
    }
    /// Ground at a place across the rows, counted in rows.
    fn ground(&self, x: f64, j: usize) -> f64 {
        let n = self.columns();
        let x = (2. * x).clamp(0., (n - 1) as f64);
        let i = (x as usize).min(n - 2);
        let at = |i: usize| self.heights[j * n + i];
        at(i) + (at(i + 1) - at(i)) * (x - i as f64)
    }
    pub(crate) fn distances(&self) -> [f64; 2] {
        [14., 45.]
    }
    pub(in crate::generate) fn grow(&self, seed: u32, level: usize) -> Result<Grown> {
        self.check()?;
        let plant = Plant {
            kind: String::new(),
            height: 1.,
            season: self.season,
            detail: self.detail,
            form: None,
            color: None,
        };
        let mut kit = Kit::new(&plant, seed, level, false);
        let k = &mut kit;
        let earth = k.season().pick("5a4431", "513d2c", "5d4a3a");
        let soil = k.paint(Skin::Soil, earth);
        let clod = k.paint(Skin::Soil, "6b523b");
        let across: &[[f64; 2]] = if level == 0 && self.detail > 0.5 {
            &FINE
        } else {
            &PLAIN
        };
        // Far away every other step is enough.
        let every = if level == 2 { 2 } else { 1 };
        let mut along: Vec<usize> = (0..self.steps).step_by(every).collect();
        along.push(self.steps);
        let c = across.len();
        let wide = self.rows * c + 1;
        let place = |x: f64, j: usize, z: f64| {
            v(
                (x - 0.5 * self.rows as f64) * self.spacing,
                (j as f64 - 0.5 * self.steps as f64) * self.step,
                self.ground(x, j) + z,
            )
        };
        let edge = |col: usize, j: usize| {
            let [w, e, s, n] = self.ends;
            w && col == 0 || e && col == wide - 1 || s && j == 0 || n && j == self.steps
        };
        k.stream(1);
        let mut p: Vec<Vec3> = vec![];
        for &j in &along {
            for col in 0..wide {
                let [f, share] = across[col % c];
                let x = (col / c) as f64 + f;
                // Pieces meet without a gap, only their inside is uneven.
                let inner = level == 0 && col % c > 0 && j > 0 && j < self.steps;
                let rough = if inner {
                    k.r(-0.13, 0.13) * self.ridge
                } else {
                    0.
                };
                let z = ABOVE + self.ridge * share + rough;
                p.push(place(x, j, if edge(col, j) { -0.05 } else { z }));
            }
        }
        // A plain underside closes the body.
        let low = p.len();
        for &j in &along {
            p.extend((0..=self.rows).map(|i| place(i as f64, j, -0.3)));
        }
        let top = |col: usize, m: usize| (m * wide + col) as u32;
        let under = |i: usize, m: usize| (low + m * (self.rows + 1) + i) as u32;
        let mut t: Vec<[u32; 3]> = vec![];
        let last = along.len() - 1;
        for m in 0..last {
            for col in 0..wide - 1 {
                let [a, b] = [top(col, m), top(col + 1, m)];
                let [d, e] = [top(col, m + 1), top(col + 1, m + 1)];
                t.extend([[a, b, e], [a, e, d]]);
            }
            for i in 0..self.rows {
                let [a, b] = [under(i, m), under(i + 1, m)];
                let [d, e] = [under(i, m + 1), under(i + 1, m + 1)];
                t.extend([[a, e, b], [a, d, e]]);
            }
            for (col, i, flip) in [(0, 0, false), (wide - 1, self.rows, true)] {
                let [a, b] = [top(col, m), top(col, m + 1)];
                let [d, e] = [under(i, m), under(i, m + 1)];
                let both = [[a, b, e], [a, e, d]];
                t.extend(both.map(|[x, y, z]| if flip { [x, z, y] } else { [x, y, z] }));
            }
        }
        for (m, flip) in [(0, false), (last, true)] {
            for i in 0..self.rows {
                let foot = under(i, m);
                let mut side: Vec<[u32; 3]> = (0..c)
                    .map(|n| [foot, top(i * c + n + 1, m), top(i * c + n, m)])
                    .collect();
                side.push([foot, under(i + 1, m), top((i + 1) * c, m)]);
                t.extend(
                    side.iter()
                        .map(|&[x, y, z]| if flip { [x, z, y] } else { [x, y, z] }),
                );
            }
        }
        k.shell(soil, &p, &t);
        // Loose clods beside the ridges.
        k.stream(2);
        for _ in 0..k.few([3 * self.rows * self.steps / 2, 0, 0]).min(260) {
            let x = k.r(0.1, self.rows as f64 - 0.1);
            let j = (k.r(0., self.steps as f64) as usize).clamp(1, self.steps.max(2) - 1);
            if j >= self.steps {
                break;
            }
            let share = 1. - (2. * x.fract() - 1.).abs();
            let at = place(x, j, ABOVE + 0.85 * self.ridge * share);
            let s = k.r(0.018, 0.05);
            let off = Vec3::Y * k.r(-0.45, 0.45) * self.step;
            k.ball(clod, at + off, v(1.2 * s, s, 0.7 * s), 5, 0.2);
        }
        Ok(kit.finish(seed))
    }
}
