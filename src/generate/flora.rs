//! Seeded, low-poly plant and stone construction. Branches join the trunk
//! as distinct solids. All lengths are in metres, with roots at z = 0.
use super::{
    Diagnostic, Result,
    craft::{Craft, UP, ZERO, radial, v},
    range,
};
use serde_json::{Value, json};
use std::f64::consts::TAU;
use theo_geom::{Primitive, Vec3};

/// An irregular convex-looking cluster made by displacing the vertices of
/// an icosphere along rays from its center. Normalize vertical support.
fn clump(c: &mut Craft, id: &str, mat: &str, center: Vec3, radii: Vec3, level: u32) -> Result<()> {
    let mut blob = Primitive::Icosphere { radius: 1., level }
        .mesh()
        .map_err(Diagnostic::construction)?;
    for p in &mut blob.vertices {
        *p *= c.rand(0.86, 1.14);
    }
    let lo = blob
        .vertices
        .iter()
        .map(|p| p.z)
        .fold(f64::INFINITY, f64::min);
    let hi = blob
        .vertices
        .iter()
        .map(|p| p.z)
        .fold(f64::NEG_INFINITY, f64::max);
    for p in &mut blob.vertices {
        p.z = (p.z - lo) / (hi - lo) * 2. - 1.;
        *p = center + *p * radii;
    }
    c.mesh(id, mat, blob.vertices, blob.triangles);
    Ok(())
}
fn wood(c: &mut Craft) {
    c.tile("Bark", "79452e", "432919", "grain");
}
fn roots(c: &mut Craft, h: f64, n: usize) {
    let shift = c.rand(0., TAU);
    for i in 0..n {
        let a = shift + i as f64 * TAU / n as f64;
        let r = c.rand(0.064, 0.10);
        let b = radial(r, a, 0.008) * h;
        c.column(
            &format!("root{i}"),
            "Bark",
            [h * 0.022, h * 0.007],
            [UP * h * 0.064, b],
            6,
        );
    }
}
pub(super) fn pine(c: &mut Craft, h: f64, tiers: usize, snow: bool) -> Result<Value> {
    range("height", h, 0.3, 60.)?;
    range("tiers", tiers as f64, 3., 9.)?;
    wood(c);
    c.paint("FirShade", "174946");
    c.paint("Fir", "187064");
    c.paint("FirTips", "47936a");
    c.paint("Snow", "e1f3fc");
    c.column(
        "trunk",
        "Bark",
        [0.035 * h, 0.011 * h],
        [ZERO, UP * h * 0.91],
        10,
    );
    roots(c, h, 5);
    let start = c.rand(0., TAU);
    let width = c.rand(0.205, 0.277);
    for j in 0..tiers {
        let t = j as f64 / (tiers - 1) as f64;
        let a = start + j as f64 * 2.399963;
        let z = 0.19 + t * 0.52;
        let tall = (0.405 - 0.115 * t).min(1. - z);
        let radius = width * (1. - t * 0.64) * c.rand(0.92, 1.08);
        let n = 24;
        let offset = radial(0.009, a, 0.);
        let mid = offset + UP * z;
        let high = mid + radial(0.017, a + 0.9, tall);
        let mut points = vec![];
        let mut snowline = vec![];
        let slots = (0..n)
            .map(|k| {
                let angle = a + TAU * (k as f64 + c.rand(-0.15, 0.15)) / n as f64;
                let tooth = if k % 2 == 0 { 1. } else { 0.77 };
                let r = tooth * c.rand(0.88, 1.11);
                let sag = if k % 2 == 0 {
                    c.rand(-0.035, 0.0)
                } else {
                    c.rand(0.01, 0.038)
                };
                (angle, r, sag)
            })
            .collect::<Vec<_>>();
        for (f, scale) in [(0.01, 0.65), (0.115, 1.), (0.47, 0.58), (0.78, 0.23)] {
            for &(angle, r, sag) in &slots {
                let p = mid.lerp(high, f) + radial(radius * r * scale, angle, sag * scale);
                points.push(p * h);
            }
        }
        let mat = if t < 0.24 {
            "FirShade"
        } else if t < 0.72 {
            "Fir"
        } else {
            "FirTips"
        };
        c.rings(
            &format!("needles{j}"),
            mat,
            n,
            points,
            mid * h - UP * 0.024 * h,
            high * h,
        );
        if snow {
            for (f, s) in [(0.30, 0.869), (0.5, 0.66), (0.84, 0.226)] {
                for &(angle, r, sag) in &slots {
                    let p = mid.lerp(high, f) + radial(radius * r * s, angle, sag * s * 0.6);
                    snowline.push(p * h);
                }
            }
            c.rings(
                &format!("snow{j}"),
                "Snow",
                n,
                snowline,
                mid.lerp(high, 0.23) * h,
                high * h + UP * ((1. - t) * 0.004 * h),
            );
        }
    }
    Ok(json!({"root":[0,0,0],"height":h,"tiers":tiers,"snow":snow}))
}
pub(super) fn oak(c: &mut Craft, h: f64, n: usize, autumn: bool) -> Result<Value> {
    range("height", h, 0.3, 45.)?;
    range("branches", n as f64, 3., 14.)?;
    wood(c);
    let colors = if autumn {
        ["a13722", "d65f27", "ec9628", "f6c749"]
    } else {
        ["235c3e", "407943", "77a637", "a9c954"]
    };
    for (i, col) in colors.iter().enumerate() {
        c.paint(["Shade", "Leaves", "Gold", "Sunlit"][i], col);
    }
    let a = c.rand(0., TAU);
    let lean = radial(c.rand(0.014, 0.045), a, 0.);
    let middle = (UP * 0.32 + lean) * h;
    let top = (UP * 0.79 + lean * 0.65) * h;
    c.column(
        "stump",
        "Bark",
        [h * 0.068, h * 0.058],
        [ZERO, UP * h * 0.093],
        10,
    );
    c.column(
        "trunk",
        "Bark",
        [0.061 * h, 0.043 * h],
        [UP * h * 0.072, middle],
        10,
    );
    c.column(
        "stem",
        "Bark",
        [0.046 * h, 0.016 * h],
        [middle - UP * 0.012 * h, top],
        9,
    );
    roots(c, h, 6);
    for i in 0..n {
        let phase = a + i as f64 * 2.399963 + c.rand(-0.17, 0.17);
        let t = i as f64 / (n - 1) as f64;
        let reach = c.rand(0.185, 0.32) * (1. - t * 0.25);
        let pivot = middle.lerp(top, t * 0.75);
        let elbow = pivot + radial(reach * 0.61, phase + 0.13, c.rand(0.05, 0.115)) * h;
        let end = radial(reach, phase, 0.55 + 0.21 * t + c.rand(-0.02, 0.02)) * h;
        c.column(
            &format!("branch{i}"),
            "Bark",
            [0.025 * h, 0.018 * h],
            [pivot, elbow],
            7,
        );
        c.column(
            &format!("fork{i}"),
            "Bark",
            [0.019 * h, 0.010 * h],
            [elbow, end],
            7,
        );
        let leaf = if i % 3 == 0 { "Shade" } else { "Leaves" };
        let radius = c.rand(0.159, 0.222) * h;
        clump(
            c,
            &format!("leaves{i}"),
            leaf,
            end,
            v(radius, radius * 0.92, radius * 0.71),
            1,
        )?;
        let tip = end + radial(radius * 0.27, phase + 0.3, radius * 0.52);
        clump(
            c,
            &format!("tips{i}"),
            if i % 3 == 1 { "Sunlit" } else { "Gold" },
            tip,
            v(radius * 0.82, radius * 0.86, radius * 0.44),
            1,
        )?;
    }
    clump(c, "crown", "Gold", top, v(0.23, 0.25, 0.18) * h, 2)?;
    clump(
        c,
        "crown_light",
        "Sunlit",
        v(0., 0., 0.9) * h + lean * h,
        v(0.17, 0.16, 0.1) * h,
        1,
    )?;
    Ok(json!({"root":[0,0,0],"height":h,"branches":n,"autumn":autumn}))
}
pub(super) fn grass(c: &mut Craft, h: f64, n: usize, flowers: bool) -> Result<Value> {
    range("height", h, 0.04, 3.)?;
    range("blades", n as f64, 3., 96.)?;
    c.paint("Deep", "4d7429");
    c.paint("Grass", "88ab33");
    c.paint("Tips", "b9d34c");
    c.paint("Petal", "fff1b1");
    c.paint("Pollen", "f5a823");
    let phase = c.rand(0., TAU);
    for i in 0..n {
        let a = phase + i as f64 * 2.399963 + c.rand(-0.15, 0.15);
        let spread = (i as f64 / n as f64).sqrt();
        let base = radial(0.38 * spread, a, 0.);
        let len = if i == 0 {
            1.
        } else {
            (1. - 0.42 * spread) * c.rand(0.61, 1.)
        };
        let lean = radial(c.rand(0.18, 0.57) * spread, a, 0.) + v(0.08, 0., 0.);
        let width = c.rand(0.022, 0.065);
        let mut points = vec![];
        for (z, w) in [(0., 0.72), (0.45, 1.), (0.77, 0.57)] {
            let center = base + lean * z * z + UP * len * z;
            let side = radial(w * width, a + TAU * 0.25, 0.);
            let back = radial(width * 0.35 * w, a, 0.);
            points.extend(
                [center + back, center + side, center - back, center - side].map(|p| p * h),
            );
        }
        let mat = ["Grass", "Deep", "Tips", "Grass"][i % 4];
        c.rings(
            &format!("blade{i}"),
            mat,
            4,
            points,
            base * h,
            (base + lean + UP * len) * h,
        );
    }
    if flowers {
        for i in 0..5 {
            let a = phase + TAU * i as f64 / 5.;
            let p = radial(0.36, a, c.rand(0.68, 0.904)) * h;
            c.column(
                &format!("stem{i}"),
                "Deep",
                [0.013 * h, 0.009 * h],
                [radial(0.36, a, 0.) * h, p],
                5,
            );
            clump(
                c,
                &format!("petals{i}"),
                "Petal",
                p,
                v(0.089, 0.089, 0.041) * h,
                0,
            )?;
            clump(
                c,
                &format!("center{i}"),
                "Pollen",
                p + UP * 0.035 * h,
                v(0.047, 0.047, 0.037) * h,
                0,
            )?;
        }
    }
    Ok(json!({"root":[0,0,0],"height":h,"blades":n,"flowers":flowers}))
}
pub(super) fn rock(c: &mut Craft, size: f64, moss: bool) -> Result<Value> {
    range("size", size, 0.05, 80.)?;
    c.tile("Shale", "78808d", "4d5161", "stone");
    c.paint("Moss", "7c9c40");
    let h = size * c.rand(0.47, 0.76);
    let width = size * c.rand(0.34, 0.49);
    clump(
        c,
        "stone",
        "Shale",
        UP * h * 0.5,
        v(0.48 * size, width, h * 0.5),
        1,
    )?;
    if moss {
        for i in 0..5 {
            let p = radial(size * c.rand(0.04, 0.205), i as f64 * 2.4, h * 0.912);
            let r = size * c.rand(0.141, 0.214);
            clump(
                c,
                &format!("moss{i}"),
                "Moss",
                p,
                v(r, r * 0.87, h * 0.161),
                1,
            )?;
        }
    }
    Ok(json!({"base":[0,0,0],"stone_height":h,"nominal_size":size,"moss":moss}))
}
