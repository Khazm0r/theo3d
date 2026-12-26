//! Ferns, flowers, mushrooms, plants of the shore and ivy.
use super::kit::*;
use std::f64::consts::{PI, TAU};
use theo_geom::Vec3;

/// A line that leaves the ground and bends over: `far` out, `h` high at its
/// top, with the tip lower by `droop`.
fn arch(out: Vec3, far: f64, h: f64, droop: f64, t: f64) -> Vec3 {
    let rise = libm::sin(t * PI * 0.5);
    out * far * t.powf(1.25) + UP * (h * rise - droop * t.powi(4))
}

pub(super) fn fern(k: &mut Kit<'_>, h: f64) {
    let colors = k.season().pick(
        ["3a5c26", "557f34", "7ba047"],
        ["6a4a22", "9a6a2c", "bd8d3e"],
        ["5c4a30", "7d6440", "937a50"],
    );
    let tones = k.greens(colors);
    k.stream(1);
    let n = k.few([7, 7, 6]);
    let turn = k.r(0., TAU);
    for i in 0..n {
        let a = turn + (i as f64 + k.r(-0.25, 0.25)) * TAU / n as f64;
        let out = around(a);
        let size = k.r(0.78, 1.1);
        let (far, high) = (h * size * k.r(0.85, 1.15), h * size * k.r(0.75, 0.98));
        let droop = high * k.r(0.3, 0.6);
        let curl = k.r(-0.12, 0.12);
        let line = move |t: f64| {
            let p = arch(out, far, high, droop, t);
            turned(p, curl * t)
        };
        let side = UP.cross(out);
        let tone = tones[i % 2 + usize::from(size > 0.98)];
        if k.level == 2 {
            let w = 0.3 * h * size;
            k.blade(tone, &[line(0.), line(0.5), line(1.)], &[w], UP, -0.15);
            continue;
        }
        let spine = [line(0.), line(0.38), line(0.72), line(1.)];
        k.blade(tone, &spine, &[0.022 * h, 0.014 * h], UP, 0.8);
        // Leaflets grow longer up to a third of the frond, then shorter.
        let pairs = k.few([17, 10, 0]);
        for j in 0..pairs {
            let t = 0.17 + 0.8 * (j as f64 + 0.3) / pairs as f64;
            let p = line(t);
            let ahead = unit(line((t + 0.05).min(1.)) - p);
            let len = h * size * 0.34 * libm::sin(PI * (0.2 + 0.78 * t).powf(1.1)).max(0.12);
            let gap = 0.86 * (far + 0.5 * high) / pairs as f64;
            let wide = ahead * gap * k.at([0.8, 0.9, 1.]);
            let tips = [-1., 1.].map(|s| {
                let way = unit(side * s - UP * 0.2);
                p + way * len * k.r(0.88, 1.1) + wide * 0.45
            });
            k.wings(tone, p, tips, wide);
        }
    }
}

/// One blossom on its stem with leaves.
fn stalk(k: &mut Kit<'_>, form: &str, color: &str, foot: Vec3, h: f64) {
    let green = k.paint(Skin::Leaf, "4f7a35");
    let pale = k.paint(Skin::Leaf, "7a9d4c");
    let petal = k.paint(Skin::Petal, color);
    let lean = around(k.r(0., TAU)) * h * k.r(0.02, 0.14);
    let top = foot + lean + UP * h * 0.94;
    let axis = unit(lean * 1.6 + UP * h * 0.8);
    let r = h * if form == "sunflower" { 0.011 } else { 0.012 };
    if k.level < 2 {
        let mid = foot + lean * 0.3 + UP * h * 0.5;
        let line = [(foot - UP * 0.02, r), (mid, r), (top, r * 0.8)];
        k.tube(green, &line, 3);
    } else {
        k.leaf(green, foot, top, r * 3., lean + Vec3::X * 0.01, 0.4);
    }
    let detail = k.level == 0;
    let leaves = |k: &mut Kit<'_>, n: usize, len: f64, wide: f64, from: f64, open: f64| {
        let turn = k.r(0., TAU);
        for i in 0..n {
            let a = turn + i as f64 * GOLDEN;
            let t = from * i as f64 / n.max(2) as f64;
            let p = foot + lean * t * t + UP * h * 0.94 * t;
            let len = len * k.r(0.8, 1.15);
            let way = around(a) * open;
            let mid = p + (way * 0.5 + UP * 0.55) * len;
            let to = p + (way * 1.05 + UP * 0.62) * len;
            let mat = if i % 2 == 0 { green } else { pale };
            k.blade(mat, &[p, mid, to], &[wide], UP + way, 0.12);
        }
    };
    match form {
        "tulip" => {
            leaves(k, k.at([3, 2, 0]), 0.62 * h, 0.085 * h, 0.05, 0.42);
            let s = 0.12 * h;
            // Six petals that stand around a hollow, three of them outside.
            for i in 0..k.at([6, 3, 0]) {
                let a = i as f64 * TAU / 6. + if i % 2 == 0 { 0. } else { 0.1 };
                let x = around(a);
                let out = s * if i % 2 == 0 { 0.5 } else { 0.42 };
                let line = [
                    top - axis * 0.12 * s,
                    top + x * out * 1.15 + axis * 0.6 * s,
                    top + x * out * 0.8 + axis * 1.55 * s,
                ];
                k.blade(petal, &line, &[0.78 * s], x, 0.16);
            }
            if !detail {
                k.bead(petal, top + axis * 0.7 * s, v(0.55, 0.55, 0.9) * s);
            }
        }
        "daisy" => {
            leaves(k, k.at([4, 2, 0]), 0.3 * h, 0.07 * h, 0.25, 0.8);
            let heart = k.paint(Skin::Petal, "eab02f");
            let s = 0.1 * h * k.at([1., 1.1, 1.35]);
            k.blossom(petal, top, axis, s, k.at([11, 6, 4]), 0.1);
            if k.level < 2 {
                k.bead(heart, top + axis * 0.05 * s, v(0.32, 0.32, 0.24) * s);
            }
        }
        "poppy" => {
            leaves(k, k.at([4, 2, 0]), 0.34 * h, 0.06 * h, 0.35, 0.75);
            let heart = k.paint(Skin::Petal, "2c2530");
            let s = 0.125 * h * k.at([1., 1.05, 1.2]);
            if detail {
                for i in 0..4 {
                    let x = around(k.r(-0.1, 0.1) + i as f64 * PI * 0.5);
                    let low = if i % 2 == 0 { 0. } else { 0.06 };
                    let line = [
                        top + axis * low * s,
                        top + x * 0.62 * s + axis * (0.28 + low) * s,
                        top + x * 1.02 * s + axis * (0.72 + low) * s,
                    ];
                    k.blade(petal, &line, &[1.25 * s], axis - x * 0.6, 0.1);
                }
                k.bead(heart, top + axis * 0.2 * s, v(0.2, 0.2, 0.24) * s);
            } else {
                k.blossom(petal, top, axis, s, 4, 0.55);
            }
        }
        "bellflower" => {
            leaves(k, k.at([4, 2, 0]), 0.28 * h, 0.06 * h, 0.5, 0.6);
            let n = if k.plant.kind == "flower_bed" { 4 } else { 6 };
            let n = k.at([n, n - 2, 2]);
            for i in 0..n {
                let t = 0.42 + 0.55 * i as f64 / n as f64;
                let p = foot + lean * t * t + UP * h * 0.94 * t;
                let x = around(i as f64 * GOLDEN);
                let s = h * 0.085 * (1.15 - 0.5 * t) * k.at([1., 1.2, 1.7]);
                let axis = unit(x + UP * (0.7 * t - 0.45));
                let profile = [
                    [0., 0.],
                    [0.3 * s, 0.22 * s],
                    [0.4 * s, 0.75 * s],
                    [0.62 * s, 1.1 * s],
                    [0., 0.72 * s],
                ];
                if detail {
                    k.turn(petal, p, axis, &profile, 4, |_| 1.);
                } else {
                    k.bead(petal, p + axis * 0.55 * s, Vec3::splat(0.5 * s));
                }
            }
        }
        _ => {
            // Sunflower: a heavy head that looks to the side.
            let heart = k.paint(Skin::Bark, "4a3018");
            let n = k.at([7, 4, 2]);
            for i in 0..n {
                let t = 0.18 + 0.62 * i as f64 / n as f64;
                let p = foot + lean * t * t + UP * h * 0.94 * t;
                let x = around(i as f64 * GOLDEN);
                let len = h * 0.17 * (1.25 - 0.6 * t) * k.at([1., 1.2, 1.6]);
                let line = [
                    p,
                    p + (x * 0.6 + UP * 0.22) * len,
                    p + (x * 1.15 - UP * 0.02) * len,
                ];
                k.blade(green, &line, &[0.62 * len], UP, 0.1);
            }
            let face = unit(axis * 0.35 + unit(lean) * 0.9);
            let s = 0.085 * h;
            k.blossom(petal, top, face, 1.65 * s, k.at([14, 8, 5]), 0.12);
            let profile = [
                [0., -0.22 * s],
                [0.75 * s, -0.1 * s],
                [0.8 * s, 0.14 * s],
                [0., 0.24 * s],
            ];
            k.turn(heart, top, face, &profile, k.at([10, 6, 4]), |_| 1.);
        }
    }
}
fn shades(form: &str) -> &'static [&'static str] {
    match form {
        "tulip" => &["c8283c", "e9b92e", "e07ba0", "f0ead8", "7a3a86"],
        "daisy" => &["f4f1e6"],
        "poppy" => &["cf3322"],
        "bellflower" => &["6a63b8", "8a6cc0"],
        _ => &["eeb01f"],
    }
}

pub(super) fn flower(k: &mut Kit<'_>, h: f64) {
    let form = k.form(&["tulip", "daisy", "poppy", "bellflower"]);
    let color = k.accent(shades(form));
    k.stream(1);
    if form == "sunflower" {
        stalk(k, form, &color, O, 4. * h);
        return;
    }
    let n = match form {
        "daisy" | "bellflower" => 3,
        _ => 2,
    };
    for i in 0..n {
        let foot = around(i as f64 * 2.1 + k.r(0., 0.8)) * h * k.r(0.08, 0.2);
        let tall = h * if i == 0 { 1. } else { k.r(0.66, 0.92) };
        stalk(k, form, &color, foot, tall);
    }
}

/// A round bed: a low hill of soil, a mat of leaves, blossoms in rings.
pub(super) fn bed(k: &mut Kit<'_>, h: f64) {
    let soil = k.still(Skin::Soil, "4d3a2a");
    let low = k.greens(["3c5d2b", "567c38", "7c9c4b"]);
    let r = 1.7 * h;
    k.stream(1);
    let n = k.sides(20);
    let edge: Vec<f64> = (0..n).map(|_| k.r(0.93, 1.07)).collect();
    let profile = [
        [r, -0.06],
        [0.98 * r, 0.03],
        [0.8 * r, 0.085],
        [0.42 * r, 0.12],
        [0., 0.13],
    ];
    k.turn(soil, O, UP, &profile, n, |a| {
        edge[((a / TAU * n as f64).round() as usize) % n]
    });
    let forms: &[(&str, f64, f64)] = &[
        ("tulip", 0., 1.),
        ("daisy", 0.47, 0.72),
        ("bellflower", 0.76, 0.6),
    ];
    for (ring, &(form, far, tall)) in forms.iter().enumerate() {
        k.stream(20 + ring as u32);
        let all = shades(form);
        let first = k.r(0., all.len() as f64) as usize;
        let own = k.plant.color.clone();
        let counts = [[7, 6, 5], [11, 9, 6], [14, 11, 8]][ring];
        let n = k.few(counts);
        for i in 0..n {
            let a = i as f64 * TAU / n as f64 + k.r(-0.12, 0.12);
            let d = if ring == 0 {
                k.r(0.05, 0.3)
            } else {
                far + k.r(-0.05, 0.05)
            };
            let foot = around(a) * r * d + UP * 0.1 * (1. - d * d * 0.6);
            let color = match &own {
                Some(c) if ring == 0 => c.as_str(),
                _ => all[(first + i % 2) % all.len()],
            };
            let tall = h * tall * k.r(0.85, 1.1);
            stalk(k, form, color, foot, tall);
        }
    }
    k.stream(9);
    let n = k.few([250, 80, 30]);
    for i in 0..n {
        let d = ((i as f64 + 0.5) / n as f64).sqrt() * 0.94;
        let a = i as f64 * GOLDEN;
        let p = around(a) * r * d + UP * 0.1 * (1. - d * d * 0.7);
        let len = h * 0.27 * k.r(0.7, 1.25) * k.at([1., 1.6, 2.6]);
        let way = unit(around(k.r(0., TAU)) + UP * k.r(0.3, 1.1));
        k.leaf(low[i % 3], p, p + way * len, 0.42 * len, UP, 0.2);
    }
}

pub(super) fn mushrooms(k: &mut Kit<'_>, h: f64) {
    let form = k.form(&["brown", "brown", "red"]);
    let red = form == "red";
    let color = k.accent(if red {
        &["b02a1c"]
    } else {
        &["7a4f2c", "94683c"]
    });
    let cap = k.paint(Skin::Fruit, &color);
    let stem = k.paint(Skin::Flesh, "e2d6bd");
    let gills = k.paint(Skin::Flesh, if red { "efe7d6" } else { "c3ab7c" });
    k.stream(1);
    let n = if red { 3 } else { 5 };
    for i in 0..n {
        let s = h * [1., 0.72, 0.5, 0.84, 0.4][i] * k.r(0.88, 1.08);
        let foot = around(i as f64 * GOLDEN + 0.4) * h * [0., 0.62, 0.68, 0.85, 0.5][i];
        let lean = around(i as f64 * GOLDEN) * s * k.r(0.04, 0.2);
        let axis = unit(lean * 0.6 + UP * s);
        let top = foot + lean + UP * s * 0.66;
        let thick = s * if red { 0.085 } else { 0.13 };
        let line = [
            (foot - UP * 0.02, thick * 1.35),
            (foot + lean * 0.3 + UP * s * 0.25, thick),
            (top + axis * 0.05 * s, thick * 0.85),
        ];
        let sides = k.at([5, 4, 3]);
        k.tube(stem, &line, sides);
        let w = s * if red { 0.47 } else { 0.4 } * k.r(0.88, 1.1);
        let tall = s * 0.36;
        let sides = k.at([9, 6, 4]);
        let dome = [
            [0.9 * w, 0.],
            [w, 0.12 * tall],
            [0.8 * w, 0.62 * tall],
            [0.4 * w, 0.93 * tall],
            [0., tall],
        ];
        let plain = [[w, 0.], [0.66 * w, 0.74 * tall], [0., tall]];
        let profile: &[[f64; 2]] = if k.level == 0 { &dome } else { &plain };
        k.turn(cap, top, axis, profile, sides, |_| 1.);
        if k.level == 0 {
            k.turn(
                gills,
                top,
                axis,
                &[[0., -0.09 * s], [0.84 * w, 0.004]],
                sides,
                |_| 1.,
            );
            let ring = [
                [0.4 * w, -0.2 * s],
                [thick * 0.8, -0.15 * s],
                [0., -0.1 * s],
            ];
            if red && i < 2 {
                k.turn(stem, top, axis, &ring, 6, |_| 1.);
            }
            for j in 0..if red && i < 2 { 7 } else { 0 } {
                let a = j as f64 * GOLDEN;
                let t = 0.25 + 0.6 * j as f64 / 7.;
                let x = axis.any_orthonormal_vector();
                let d = x * libm::cos(a) + axis.cross(x) * libm::sin(a);
                let on = top + d * w * t * 0.98 + axis * tall * (1. - t * t * 0.72);
                let s = w * k.r(0.8, 1.3);
                k.bead(stem, on, v(0.08, 0.08, 0.05) * s);
            }
        }
    }
}

/// Long leaves that stand and bend at their tips.
fn blades(k: &mut Kit<'_>, tones: [Paint; 3], n: usize, h: f64, r: f64, wide: f64) {
    for i in 0..n {
        let a = i as f64 * GOLDEN;
        let foot = around(a) * r * ((i as f64 + 0.5) / n as f64).sqrt();
        let out = around(a + k.r(-0.6, 0.6));
        let tall = h * k.r(0.6, 1.);
        let bend = tall * k.r(0.08, 0.34);
        let line = [
            foot - UP * 0.03,
            foot + out * bend * 0.22 + UP * tall * 0.55,
            foot + out * bend + UP * tall * k.r(0.86, 1.),
        ];
        let w = wide * k.r(0.8, 1.2) * k.at([1., 1.5, 2.6]);
        k.blade(tones[i % 3], &line, &[w], out, 0.12);
    }
}

pub(super) fn reeds(k: &mut Kit<'_>, h: f64) {
    let colors = k.season().pick(
        ["5c6d30", "7a8a40", "a09a58"],
        ["8a7a3c", "a8924c", "bda766"],
        ["a08c5c", "b8a272", "c9b688"],
    );
    let tones = k.greens(colors);
    let plume = k.paint(Skin::Petal, k.season().pick("8a7458", "a08a6a", "b8a68a"));
    k.stream(1);
    let r = 0.17 * h;
    let n = k.few([11, 8, 5]);
    for i in 0..n {
        let a = i as f64 * GOLDEN;
        let foot = around(a) * r * ((i as f64 + 0.5) / n as f64).sqrt();
        let tall = h * k.r(0.72, 1.);
        let out = around(a + k.r(-0.8, 0.8));
        let lean = out * tall * k.r(0.03, 0.13);
        let top = foot + lean + UP * tall * 0.86;
        let thick = 0.0055 * h.max(0.8) * k.at([1., 1.6, 3.]);
        k.leaf(
            tones[1 + i % 2],
            foot - UP * 0.03,
            top,
            thick * 2.,
            out,
            0.6,
        );
        // The plume nods to one side.
        let s = tall * k.at([0.17, 0.19, 0.22]);
        let tufts = k.at([6, 2, 1]);
        for j in 0..tufts {
            let t = j as f64 / tufts as f64;
            let side = around(a + j as f64 * GOLDEN) * 0.34 * s * (1.1 - t);
            let p = top + UP * (0.45 * t - 0.12) * s;
            let to = p + side + out * (0.2 + 0.4 * t) * s + UP * 0.6 * s;
            k.leaf(plume, p, to, s * k.at([0.13, 0.2, 0.3]), out, 0.3);
        }
        for j in 0..k.at([2, 1, 0]) {
            let t = 0.3 + 0.28 * j as f64 + k.r(0., 0.1);
            let p = foot + lean * t + UP * tall * 0.86 * t;
            let x = around(a + j as f64 * PI + k.r(-0.5, 0.5));
            let len = tall * 0.32;
            let line = [
                p,
                p + (x * 0.4 + UP * 0.42) * len,
                p + (x * 0.95 + UP * k.r(0.1, 0.5)) * len,
            ];
            k.blade(
                tones[j % 3],
                &line,
                &[0.012 * h * k.at([1., 1.7, 1.])],
                UP,
                0.15,
            );
        }
    }
    k.stream(2);
    let n = k.few([13, 8, 5]);
    blades(k, tones, n, 0.62 * h, 1.1 * r, 0.013 * h);
}

pub(super) fn cattails(k: &mut Kit<'_>, h: f64) {
    let colors = k.season().pick(
        ["476029", "607d38", "86994f"],
        ["7a6c34", "9a8644", "b39d5c"],
        ["94805a", "ac9870", "bfae86"],
    );
    let tones = k.greens(colors);
    let head = k.paint(Skin::Bark, "5a3520");
    k.stream(1);
    let r = 0.13 * h;
    let n = k.few([6, 5, 4]);
    for i in 0..n {
        let a = i as f64 * GOLDEN + 0.7;
        let foot = around(a) * r * ((i as f64 + 0.3) / n as f64).sqrt();
        let tall = h * k.r(0.78, 1.);
        let lean = around(a) * tall * k.r(0.01, 0.07);
        let axis = unit(lean + UP * tall);
        let top = foot + axis * tall * 0.8;
        let thin = 0.0045 * h;
        if k.level < 2 {
            k.leaf(tones[1], foot - UP * 0.03, top, thin * 2.4, lean, 0.6);
        }
        let l = 0.13 * h;
        let w = 0.0135 * h * k.at([1., 1.2, 1.8]);
        let profile = [[0., -0.02 * l], [w, 0.06 * l], [w, 0.92 * l], [0., l]];
        k.turn(head, top, axis, &profile, k.at([7, 4, 3]), |_| 1.);
        if k.level == 0 {
            let up = top + axis * l * 0.98;
            k.leaf(tones[2], up, up + axis * 0.5 * l, thin * 1.6, lean, 0.6);
        }
    }
    k.stream(2);
    let n = k.few([42, 16, 8]);
    blades(k, tones, n, 0.92 * h, 1.15 * r, 0.013 * h);
}

/// Climbs a wall behind it. The front is -Y, the wall stands at y = 0.
pub(super) fn ivy(k: &mut Kit<'_>, h: f64) {
    let stem = k.paint(Skin::Bark, "5a4735");
    let colors = k.season().pick(
        ["24421f", "3b5f2c", "648746"],
        ["4a3a20", "8a3f26", "b0622e"],
        ["243a20", "35532a", "57743f"],
    );
    let tones = k.greens(colors);
    k.stream(1);
    let mut lines: Vec<Vec<Vec3>> = vec![];
    let n = 6;
    for i in 0..n {
        let mut p = v(
            (i as f64 - 2.5) * 0.09 * h + k.r(-0.03, 0.03) * h,
            -0.02,
            -0.03,
        );
        let slope = (i as f64 - 2.5) * 0.17 + k.r(-0.1, 0.1);
        let tall = h * (1. - 0.075 * (i as f64 - 2.5).abs()) * k.r(0.78, 1.);
        let mut line = vec![p];
        for _ in 0..7 {
            p += v(slope * tall / 7. + k.r(-0.05, 0.05) * h, 0., tall / 7.);
            line.push(v(p.x, -0.02, p.z));
        }
        lines.push(line);
    }
    // Side shoots.
    for i in 0..4 * n {
        let from = &lines[i % n];
        let start = from[1 + i % 5];
        let s = if i % 2 == 0 { 1. } else { -1. };
        let len = h * k.r(0.12, 0.26);
        let line = (0..4).map(|j| {
            let t = j as f64 / 3.;
            start + v(s * len * t, 0., len * (0.75 * t - 0.2 * t * t))
        });
        lines.push(line.collect());
    }
    if k.level < 2 {
        for (i, line) in lines.iter().enumerate() {
            let r = h * if i < n { 0.006 } else { 0.0035 };
            let last = line.len() - 1;
            let at = |j: usize| (line[j], r * (1. - 0.8 * j as f64 / last as f64));
            let every = k.at([1, 3, 3]);
            let mut path: Vec<_> = (0..last).step_by(every).map(at).collect();
            path.push(at(last));
            k.tube(stem, &path, 3);
        }
    }
    k.stream(2);
    let count = k.few([690, 180, 56]);
    let size = 0.082 * h.sqrt() * k.at([1., 1.8, 3.1]);
    let mut lens = vec![0.];
    for l in &lines {
        let share = l[0].distance(l[l.len() - 1]);
        lens.push(lens[lens.len() - 1] + share);
    }
    let whole = lens[lens.len() - 1];
    for i in 0..count {
        let at = whole * (i as f64 + k.r(0., 1.)) / count as f64;
        let j = lens.partition_point(|l| *l <= at).clamp(1, lines.len()) - 1;
        let line = &lines[j];
        let t = (at - lens[j]) / (lens[j + 1] - lens[j]) * (line.len() - 1) as f64;
        let m = (t as usize).min(line.len() - 2);
        let p = line[m].lerp(line[m + 1], (t - m as f64).clamp(0., 1.));
        // Leaves lie like tiles, tips down, a little away from the wall.
        let s = size * k.r(0.62, 1.2);
        let off = v(
            k.r(-1., 1.) * 1.1 * size,
            -k.r(0.02, 0.07),
            k.r(-0.6, 0.8) * size,
        );
        let from = p + off + UP * 0.4 * s;
        let way = v(k.r(-0.55, 0.55), -k.r(0.12, 0.4), -1.);
        let to = from + unit(way) * s;
        let face = v(k.r(-0.3, 0.3), -1., 0.35);
        let tone = [1, 1, 2, 0][(k.r(0., 3.99)) as usize];
        k.leaf(tones[tone], from, to, 0.88 * s, face, -0.13);
    }
}
