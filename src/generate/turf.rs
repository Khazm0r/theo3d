//! Small things on a ground: tufts of grass, flowers, loose stones, boards.
use super::craft::{Craft, UP, ZERO, radial, v};
use super::{Diagnostic, Result};
use serde_json::{Value, json};
use std::f64::consts::TAU;
use theo_geom::Primitive;
use theo_render::Loose;

/// Closed three-sided blades on a square and the colours of its flowers.
pub(crate) fn tuft(
    seed: u32,
    blades: usize,
    side: f64,
    height: f64,
    wide: f64,
    flowers: usize,
) -> Vec<Loose> {
    let mut c = Craft::new(seed);
    let mut grass = Loose::default();
    let mut heads = [[232, 230, 218], [226, 185, 58], [154, 124, 192]].map(|color| Loose {
        color,
        ..Default::default()
    });
    for i in 0..blades + flowers {
        let blooms = i >= blades;
        let tall = height
            * if blooms {
                c.rand(1., 1.3)
            } else {
                c.rand(0.45, 1.1)
            };
        let w = wide * if blooms { 0.5 } else { c.rand(0.75, 1.25) };
        let root = v(c.rand(-0.5, 0.5) * side, c.rand(-0.5, 0.5) * side, 0.);
        let lean = radial(tall * c.rand(0.12, 0.62), c.rand(0., TAU), 0.);
        let turn = c.rand(0., TAU);
        let first = grass.points.len() as u32;
        // The root reaches below the ground of a slope.
        for (z, w) in [(-0.02 - 0.25 * side, w), (0.55 * tall, 0.7 * w)] {
            let bow = (z / tall).max(0.);
            let at = root + lean * bow * bow + UP * z;
            for (angle, reach) in [(0., 0.14), (TAU / 3., 0.52), (TAU / 1.5, 0.52)] {
                grass.points.push(at + radial(reach * w, turn + angle, 0.));
            }
        }
        let tip = root + lean + UP * tall * 0.93;
        grass.points.push(tip);
        grass.faces.push([first, first + 2, first + 1]);
        for i in 0..3 {
            let (a, b) = (first + i, first + (i + 1) % 3);
            let top = [a + 3, b + 3, first + 6];
            grass.faces.extend([[a, b, b + 3], [a, b + 3, a + 3], top]);
        }
        if blooms {
            let head = &mut heads[(seed as usize + i / 2) % 3];
            let r = c.rand(0.012, 0.02) * (wide / 0.008).sqrt();
            let base = head.points.len() as u32;
            for k in 0..6 {
                let q = if k % 2 == 0 { r } else { 0.62 * r };
                let rim = tip + radial(q, turn + TAU * k as f64 / 6., 0.004);
                head.points.push(rim);
                let (a, b) = (base + k, base + (k + 1) % 6);
                head.faces.extend([[a, b, base + 6], [b, a, base + 7]]);
            }
            head.points.extend([tip + UP * 0.007, tip - UP * 0.006]);
        }
    }
    std::iter::once(grass).chain(heads).collect()
}

/// A few loose stones, half sunk into the ground.
pub(crate) fn stones(seed: u32, color: &str) -> Result<(Value, Value)> {
    let mut c = Craft::new(seed);
    c.paint("Pebble", color);
    let n = 2 + (seed % 4) as usize;
    for i in 0..n {
        let r = if i == 0 {
            c.rand(0.07, 0.14)
        } else {
            c.rand(0.02, 0.06)
        };
        let at = if i == 0 {
            ZERO
        } else {
            let a = c.rand(0., TAU);
            radial(c.rand(0.14, 0.42), a, 0.)
        };
        let mut blob = Primitive::Icosphere {
            radius: 1.,
            level: 2,
        }
        .mesh()
        .map_err(Diagnostic::construction)?;
        // Flat faces from a few random cuts.
        let cuts: Vec<_> = (0..7)
            .map(|_| {
                let a = c.rand(0., TAU);
                (
                    radial(1., a, c.rand(-0.7, 1.2)).normalize(),
                    c.rand(0.6, 0.86),
                )
            })
            .collect();
        let size = v(r, r * c.rand(0.62, 0.95), r * c.rand(0.5, 0.75));
        let turn = c.rand(0., TAU);
        for p in &mut blob.vertices {
            for (n, d) in &cuts {
                let over = p.dot(*n) - d;
                if over > 0. {
                    *p -= *n * over * 0.9;
                }
            }
            let q = *p * size;
            *p = at + radial(q.x, turn, 0.) + radial(q.y, turn + TAU / 4., q.z + 0.35 * size.z);
        }
        c.mesh(
            &format!("stone{i}"),
            "Pebble",
            blob.vertices,
            blob.triangles,
        );
    }
    let (doc, mut look) = c.finish(seed);
    for m in look["materials"].as_array_mut().unwrap() {
        m["smooth"] = json!(32.);
        m["roughness"] = json!(0.88);
        m["detail"] = json!({"pattern":"stone","scale":9.,"bump":0.12,"contrast":0.4});
    }
    Ok((doc, look))
}

/// One board of a way, `long` from side to side, on its two bearers.
pub(crate) fn board(seed: u32, long: f64, deep: f64, step: f64) -> (Value, Value) {
    let mut c = Craft::new(seed);
    c.tile("Board", "8d7355", "4f3c29", "grain");
    c.paint("Bearer", "4b3a2a");
    let shift = c.rand(-0.03, 0.03);
    let wide = long * c.rand(0.97, 1.);
    let tilt = v(c.rand(-0.5, 0.5), 0., c.rand(-0.8, 0.8));
    c.rotated(
        "board",
        "Board",
        v(deep, wide, 0.045),
        tilt,
        v(0., shift, 0.),
    );
    for (i, y) in [-0.34, 0.34].into_iter().enumerate() {
        c.block(
            &format!("bearer{i}"),
            "Bearer",
            v(step * 1.04, 0.09, 0.1),
            v(0., y * long, -0.07),
        );
    }
    let (doc, mut look) = c.finish(seed);
    for m in look["materials"].as_array_mut().unwrap() {
        if let Some(t) = m.get_mut("texture") {
            // The grain runs from side to side.
            t["rotate"] = json!(90);
            t["size"] = json!(256);
        }
    }
    (doc, look)
}
