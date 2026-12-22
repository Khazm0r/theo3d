//! Lines and short labels on check pictures. Never part of an export.
use crate::Result;
use std::fs::File;
use std::path::Path;
use theo_render::write_rgba;

pub(crate) const OUTLINE: [u8; 3] = [24, 20, 18];
pub(crate) const PAPER: [u8; 3] = [22, 26, 32];

/// Capital letters, digits and a few signs on a grid of 3 by 5 dots.
fn glyph(c: char) -> [u8; 5] {
    match c {
        '0' => [7, 5, 5, 5, 7],
        '1' => [2, 6, 2, 2, 7],
        '2' => [7, 1, 7, 4, 7],
        '3' => [7, 1, 3, 1, 7],
        '4' => [5, 5, 7, 1, 1],
        '5' => [7, 4, 7, 1, 7],
        '6' => [7, 4, 7, 5, 7],
        '7' => [7, 1, 2, 2, 2],
        '8' => [7, 5, 7, 5, 7],
        '9' => [7, 5, 7, 1, 7],
        'A' => [2, 5, 7, 5, 5],
        'B' => [6, 5, 6, 5, 6],
        'C' => [3, 4, 4, 4, 3],
        'D' => [6, 5, 5, 5, 6],
        'E' => [7, 4, 6, 4, 7],
        'F' => [7, 4, 6, 4, 4],
        'G' => [3, 4, 5, 5, 3],
        'H' => [5, 5, 7, 5, 5],
        'I' => [7, 2, 2, 2, 7],
        'J' => [1, 1, 1, 5, 2],
        'K' => [5, 5, 6, 5, 5],
        'L' => [4, 4, 4, 4, 7],
        'M' => [5, 7, 7, 5, 5],
        'N' => [6, 5, 5, 5, 5],
        'O' => [7, 5, 5, 5, 7],
        'P' => [6, 5, 6, 4, 4],
        'Q' => [2, 5, 5, 6, 3],
        'R' => [6, 5, 6, 5, 5],
        'S' => [3, 4, 2, 1, 6],
        'T' => [7, 2, 2, 2, 2],
        'U' => [5, 5, 5, 5, 7],
        'V' => [5, 5, 5, 5, 2],
        'W' => [5, 5, 7, 7, 5],
        'X' => [5, 5, 2, 5, 5],
        'Y' => [5, 5, 2, 2, 2],
        'Z' => [7, 1, 2, 4, 7],
        '+' => [0, 2, 7, 2, 0],
        '-' => [0, 0, 7, 0, 0],
        '.' => [0, 0, 0, 0, 2],
        '?' => [7, 1, 2, 0, 2],
        _ => [0; 5],
    }
}

pub(crate) struct Canvas {
    pub size: [u32; 2],
    pub pixels: Vec<u8>,
}
impl Canvas {
    pub fn blend(&mut self, x: i64, y: i64, color: [u8; 3], amount: f64) {
        let [w, h] = self.size.map(i64::from);
        if !(0..w).contains(&x) || !(0..h).contains(&y) {
            return;
        }
        let i = 4 * (y * w + x) as usize;
        for (old, new) in self.pixels[i..i + 3].iter_mut().zip(color) {
            *old = (f64::from(*old) * (1. - amount) + f64::from(new) * amount).round() as u8;
        }
        let alpha = f64::from(self.pixels[i + 3]);
        self.pixels[i + 3] = (alpha + (255. - alpha) * amount).round() as u8;
    }
    pub fn line(&mut self, a: [f64; 2], b: [f64; 2], width: f64, dash: f64, color: [u8; 3]) {
        let d = [b[0] - a[0], b[1] - a[1]];
        let length = d[0].hypot(d[1]).max(1e-9);
        let [w, h] = self.size.map(f64::from);
        let lo = |k: usize| (a[k].min(b[k]) - width).floor().max(0.) as i64;
        let hi = |k: usize, max: f64| (a[k].max(b[k]) + width).ceil().min(max - 1.) as i64;
        for y in lo(1)..=hi(1, h) {
            for x in lo(0)..=hi(0, w) {
                let p = [x as f64 + 0.5 - a[0], y as f64 + 0.5 - a[1]];
                let t = ((p[0] * d[0] + p[1] * d[1]) / length).clamp(0., length);
                if dash > 0. && (t / dash) as i64 % 2 == 1 {
                    continue;
                }
                let far = (p[0] - t * d[0] / length).hypot(p[1] - t * d[1] / length);
                let cover = (0.5 * width + 0.5 - far).clamp(0., 1.);
                if cover > 0. {
                    self.blend(x, y, color, cover);
                }
            }
        }
    }
    pub fn dot(&mut self, [x, y]: [f64; 2], radius: f64, color: [u8; 3]) {
        self.line([x, y], [x, y], 2. * radius + 3., 0., OUTLINE);
        self.line([x, y], [x, y], 2. * radius, 0., color);
    }
    /// Text on a dark plate, centred at a position but kept in the picture.
    pub fn text(&mut self, [x, y]: [f64; 2], text: &str, dot: i64, color: [u8; 3]) {
        let [w, h] = self.size.map(i64::from);
        let wide = (text.chars().count() as i64 * 4 - 1) * dot;
        let tall = 5 * dot;
        let pad = dot + 1;
        let left = (x as i64 - wide / 2).min(w - wide - pad).max(pad);
        let top = (y as i64 - tall / 2).min(h - tall - pad).max(pad);
        for py in top - pad..top + tall + pad {
            for px in left - pad..left + wide + pad {
                self.blend(px, py, PAPER, 0.8);
            }
        }
        for (i, c) in text.chars().enumerate() {
            for (row, bits) in glyph(c).into_iter().enumerate() {
                for column in 0..3 {
                    if bits >> (2 - column) & 1 == 0 {
                        continue;
                    }
                    for k in 0..dot * dot {
                        let px = left + (i as i64 * 4 + column) * dot + k % dot;
                        self.blend(px, top + row as i64 * dot + k / dot, color, 1.);
                    }
                }
            }
        }
    }
    pub fn write(&self, dir: &Path, name: &str) -> Result<()> {
        write_rgba(self.size, &self.pixels, File::create(dir.join(name))?)?;
        Ok(())
    }
}

pub(crate) fn metres(x: f64) -> String {
    if x < 9.95 && (x - x.round()).abs() > 0.05 {
        format!("{x:.1} M")
    } else {
        format!("{x:.0} M")
    }
}
