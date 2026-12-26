//! Vegetables and crops of a field. Rows run along Y.
use super::Season;
use super::kit::*;
use std::f64::consts::{PI, TAU};
use theo_geom::Vec3;

pub(super) fn cabbage(k: &mut Kit<'_>, h: f64) {
    let tones = k.greens(["4f7550", "7a9c72", "a9c08c"]);
    k.stream(1);
    let r = 0.42 * h;
    let mid = UP * 0.5 * h;
    k.ball(tones[2], mid, v(r, r, 0.88 * r), k.at([10, 7, 5]), 0.03);
    let turn = k.r(0., TAU);
    // Leaves wrap the head, the outer ones lie open.
    let rings: &[(usize, f64, f64)] = match k.level {
        0 => &[(6, 0.22, 1.), (7, 0.75, 1.3), (8, 1.25, 1.6)],
        1 => &[(4, 0.45, 1.3), (6, 1.2, 1.6)],
        _ => &[(5, 1., 1.7)],
    };
    for (j, &(n, open, long)) in rings.iter().enumerate() {
        for i in 0..n {
            let a = turn + j as f64 * 0.5 + i as f64 * TAU / n as f64 + k.r(-0.1, 0.1);
            let out = around(a);
            let len = r * long * k.r(0.9, 1.12);
            let foot = out * 0.3 * r + UP * 0.03 * h;
            let (s, c) = libm::sincos(open);
            let side = out * (0.55 + 0.45 * s) * len + UP * (0.28 + 0.5 * c) * len;
            let belly = foot + side * 0.62 + out * 0.2 * r;
            let edge = foot + out * (0.35 + 0.85 * s) * len + UP * (0.18 + 1.05 * c) * len;
            let wide = 2.6 * len * (PI / n as f64).sin().max(0.36);
            let face = unit(UP * s - out * c * 0.6 + UP * 0.05);
            let tone = tones[if j + 1 == rings.len() {
                i % 2
            } else {
                1 + (i + j) % 2
            }];
            let mid = foot.lerp(belly, 0.5) - UP * 0.03 * len;
            let line = [foot, mid, belly, belly.lerp(edge, 0.62), edge];
            k.blade(tone, &line, &[0.55 * wide, wide, 0.72 * wide], face, 0.06);
        }
    }
}

pub(super) fn pumpkin(k: &mut Kit<'_>, h: f64) {
    let color = k.accent(&["d9731f", "e08a2a", "c9601c"]);
    let skin = k.paint(Skin::Fruit, &color);
    let stem = k.paint(Skin::Bark, "6d7440");
    let tones = k.greens(k.season().pick(
        ["3d5e2c", "5b7f3b", "84a04f"],
        ["6b6a2c", "8f8436", "ab9a4a"],
        ["6f5c3a", "8a7448", "a08a5a"],
    ));
    k.stream(1);
    let one = |k: &mut Kit<'_>, at: Vec3, h: f64, main: bool| {
        let ribs = 10;
        let fine = main && k.level == 0;
        let sides = if fine { 20 } else { k.at([10, 9, 6]) };
        let r = 0.62 * h * k.r(0.92, 1.12);
        let axis = unit(UP + around(k.r(0., TAU)) * k.r(0., 0.25));
        // The top sinks in around the stem.
        let full = [
            [0., 0.02 * h],
            [0.5 * r, 0.],
            [0.86 * r, 0.17 * h],
            [r, 0.42 * h],
            [0.9 * r, 0.68 * h],
            [0.58 * r, 0.85 * h],
            [0.24 * r, 0.83 * h],
            [0., 0.77 * h],
        ];
        let plain = [
            [0., 0.],
            [0.8 * r, 0.1 * h],
            [r, 0.45 * h],
            [0.62 * r, 0.83 * h],
            [0., 0.78 * h],
        ];
        let rows: &[[f64; 2]] = if fine { &full } else { &plain };
        k.turn(skin, at - UP * 0.02 * h, axis, rows, sides, |a| {
            if fine {
                1. - 0.075 * (0.5 - 0.5 * (a * ribs as f64).cos())
            } else {
                0.97
            }
        });
        if k.level < 2 {
            let p = at + axis * 0.74 * h;
            let x = around(k.r(0., TAU));
            let line = [
                (p, 0.085 * h),
                (p + axis * 0.15 * h, 0.05 * h),
                (p + axis * 0.25 * h + x * 0.1 * h, 0.058 * h),
            ];
            k.tube(stem, &line, 5);
        }
    };
    one(k, O, h, true);
    let a = k.r(0., TAU);
    if k.r(0., 1.) < 0.6 {
        one(k, around(a) * 1.15 * h, 0.6 * h, false);
    }
    // A vine on the ground with leaves on short stalks.
    let mut p = O + UP * 0.05 * h;
    let mut way = around(a + 2.);
    let mut line = vec![(p, 0.03 * h)];
    for _ in 0..5 {
        way = turned(way, k.r(-0.7, 0.7));
        p += way * 0.5 * h;
        line.push((v(p.x, p.y, 0.05 * h), 0.022 * h));
    }
    if k.level < 2 {
        k.tube(stem, &line, 3);
    }
    let n = k.few([8, 6, 5]);
    for i in 0..n {
        let t = i as f64 / n as f64 * 4.99;
        let on = line[t as usize].0.lerp(line[t as usize + 1].0, t.fract());
        let out = around(i as f64 * GOLDEN);
        let from = on + out * 0.12 * h + UP * h * k.r(0.25, 0.5);
        let len = h * k.r(0.5, 0.75);
        if k.level == 0 {
            k.leaf(stem, on, from + out * 0.02, 0.03 * h, out, 0.5);
        }
        if k.level < 2 {
            k.lobed(tones[i % 3], from, out, UP + out * 0.25, 0.62 * len);
        } else {
            let line = [
                from,
                from + out * 0.4 * len + UP * 0.1 * len,
                from + out * len,
            ];
            k.blade(tones[i % 3], &line, &[1.05 * len], UP, 0.12);
        }
    }
}

pub(super) fn carrot(k: &mut Kit<'_>, h: f64) {
    let color = k.accent(&["dd7420"]);
    let root = k.paint(Skin::Fruit, &color);
    let tones = k.greens(["436b2c", "5f8c39", "85ab4d"]);
    k.stream(1);
    let r = 0.075 * h;
    if k.level < 2 {
        let profile = [
            [0., -0.3 * h],
            [0.8 * r, -0.05 * h],
            [r, 0.04 * h],
            [0.6 * r, 0.085 * h],
            [0., 0.09 * h],
        ];
        k.turn(root, O, UP, &profile, k.at([8, 5, 3]), |_| 1.);
    }
    let n = k.few([10, 7, 5]);
    for i in 0..n {
        let out = around(i as f64 * GOLDEN);
        let far = h * k.r(0.2, 0.55);
        let tall = h * k.r(0.7, 0.98);
        let at = |t: f64| out * far * t * t + UP * (0.08 * h + tall * (t - 0.18 * t * t));
        let tone = tones[i % 3];
        if k.level == 2 {
            k.blade(tone, &[at(0.), at(0.7), at(1.)], &[0.3 * h], UP + out, 0.2);
            continue;
        }
        k.blade(tone, &[at(0.), at(0.5), at(1.)], &[0.018 * h], out, 0.6);
        // Fine feathers along the upper half.
        let side = UP.cross(out);
        let pairs = k.at([5, 2, 0]);
        for j in 0..pairs {
            let t = 0.4 + 0.55 * j as f64 / pairs as f64;
            let p = at(t);
            let len = 0.27 * h * (1.25 - t);
            for s in [-1., 1.] {
                let to = p + (side * s * 0.85 + out * 0.3 + UP * 0.45) * len;
                k.leaf(tone, p, to, k.at([0.36, 0.7, 0.]) * len, UP + out, 0.2);
            }
        }
    }
}

pub(super) fn tomato(k: &mut Kit<'_>, h: f64) {
    let color = k.accent(&["c92f1c"]);
    let red = k.paint(Skin::Fruit, &color);
    let young = k.paint(Skin::Fruit, "8a9a3a");
    let pole = k.still(Skin::Bark, "8f744e");
    let stem = k.paint(Skin::Leaf, "6a8a45");
    let tones = k.greens(["35562a", "517a38", "7a9c4e"]);
    k.stream(1);
    k.tube(
        pole,
        &[(-UP * 0.05, 0.012), (UP * h * 0.55, 0.011), (UP * h, 0.01)],
        k.at([5, 4, 3]),
    );
    let n = 9;
    let line: Vec<_> = (0..=n)
        .map(|i| {
            let t = i as f64 / n as f64;
            (
                around(t * 7.) * 0.028 + UP * t * h * 0.93,
                0.009 * (1.3 - t),
            )
        })
        .collect();
    if k.level == 0 {
        k.tube(stem, &line, 3);
    }
    let n = k.few([12, 10, 8]);
    for i in 0..n {
        let t = 0.1 + 0.85 * i as f64 / n as f64;
        let p = UP * t * h * 0.95;
        let out = around(i as f64 * GOLDEN);
        let len = h * (0.29 - 0.13 * t) * k.r(0.85, 1.15);
        let at = |t: f64| p + out * len * t + UP * len * (0.42 * t - 0.75 * t * t);
        let tone = tones[(i + usize::from(t > 0.6)) % 3];
        if k.level == 2 {
            k.blade(tone, &[at(0.), at(0.55), at(1.1)], &[0.62 * len], UP, 0.15);
            continue;
        }
        let side = UP.cross(out);
        k.leaf(stem, p, at(0.75), 0.05 * len, UP, 0.4);
        k.leaf(tone, at(0.62), at(1.12), 0.5 * len, UP, 0.2);
        for (t, s) in [(0.62, 1.), (0.62, -1.), (0.32, 1.), (0.32, -1.)] {
            if k.level == 1 && t < 0.5 {
                continue;
            }
            let to = at(t) + (side * s * 0.46 + out * 0.24 - UP * 0.08) * len;
            k.leaf(tone, at(t), to, 0.42 * len, UP, 0.2);
        }
    }
    k.stream(2);
    for i in 0..k.at([9, 6, 3]) {
        let t = 0.16 + 0.055 * i as f64;
        let ripe = i < 7;
        let r = 0.026 * h * if ripe { k.r(0.85, 1.15) } else { 0.6 };
        let out = around((i / 2) as f64 * 2.3 + 0.5 * (i % 2) as f64);
        let p = out * 0.075 * h + UP * t * h;
        let mat = if ripe { red } else { young };
        if k.level == 0 {
            k.ball(mat, p, v(r, r, 0.86 * r), 6, 0.);
        } else {
            k.bead(mat, p, v(r, r, 0.9 * r) * 1.2);
        }
    }
}

pub(super) fn corn(k: &mut Kit<'_>, h: f64) {
    let dry = k.season() != Season::Summer;
    let tones = k.greens(if dry {
        ["8a7a42", "ab9655", "c4b070"]
    } else {
        ["3f6a2a", "5c8a37", "86a94c"]
    });
    let silk = k.paint(Skin::Petal, if dry { "9a7a48" } else { "cbb064" });
    let ear = k.paint(Skin::Fruit, "e3b43c");
    k.stream(1);
    let lean = around(k.r(0., TAU)) * h * k.r(0., 0.05);
    let at = |t: f64| lean * t * t + UP * h * 0.86 * t;
    let r = 0.0105 * h;
    let line = [(at(-0.02), 1.15 * r), (at(0.5), r), (at(1.), 0.5 * r)];
    k.tube(tones[1], &line, k.at([6, 4, 3]));
    let turn = k.r(0., TAU);
    let n = k.few([11, 8, 6]);
    for i in 0..n {
        let t = 0.1 + 0.84 * i as f64 / n as f64;
        // Leaves stand in two rows, one opposite to the other.
        let out = around(turn + PI * (i % 2) as f64 + k.r(-0.4, 0.4));
        let len = h * (0.24 + 0.2 * libm::sin(PI * (0.15 + 0.8 * t))) * k.r(0.88, 1.12);
        let p = at(t);
        let bow = |s: f64| p + out * len * (0.92 * s) + UP * len * (0.95 * s - 1.18 * s * s);
        let wide = 0.044 * h * k.at([1., 1.3, 1.9]);
        let tone = tones[(i * 2 + 1) % 3];
        let full = [bow(0.), bow(0.24), bow(0.5), bow(0.78), bow(1.)];
        if k.level == 0 {
            k.blade(tone, &full, &[0.9 * wide, wide, 0.7 * wide], UP, 0.22);
        } else {
            k.blade(tone, &[full[0], full[2], full[4]], &[wide], UP, 0.22);
        }
    }
    for i in 0..k.at([2, 2, 0]) {
        let out = around(turn + 0.5 + PI * i as f64);
        let p = at(0.42 + 0.1 * i as f64) + out * r;
        let axis = unit(out * 0.38 + UP);
        let l = 0.115 * h;
        let husk = [
            [0., 0.],
            [0.2 * l, 0.25 * l],
            [0.17 * l, 0.72 * l],
            [0., 1.02 * l],
        ];
        k.turn(tones[2], p, axis, &husk, k.at([6, 4, 3]), |_| 1.);
        if k.level == 0 {
            let tip = [[0.13 * l, 0.7 * l], [0.1 * l, 1.02 * l], [0., 1.14 * l]];
            k.turn(ear, p + out * 0.02 * l, axis, &tip, 6, |_| 1.);
            let top = p + axis * 1.05 * l;
            k.leaf(
                silk,
                top,
                top + (out + UP * 0.2) * 0.32 * l,
                0.12 * l,
                UP,
                0.4,
            );
        }
    }
    let top = at(1.);
    for i in 0..k.at([7, 4, 2]) {
        let out = around(i as f64 * GOLDEN);
        let open = if i == 0 { 0.05 } else { 0.55 };
        let to = top + (out * open + UP) * h * 0.13;
        k.leaf(
            silk,
            top - UP * 0.01 * h,
            to,
            k.at([0.008, 0.013, 0.03]) * h,
            out,
            0.6,
        );
    }
}

/// A piece of a dense row, 0.7 m long and 0.6 m wide.
pub(super) fn wheat(k: &mut Kit<'_>, h: f64) {
    let ripe = k.season() != Season::Winter;
    let colors = if ripe {
        ["a8883e", "c7a552", "dcbf6c"]
    } else {
        ["5a7a35", "7a9a45", "95b25a"]
    };
    let tones = k.greens(colors);
    let ear = k.paint(Skin::Petal, if ripe { "d8b25a" } else { "8aa850" });
    k.stream(1);
    let n = k.few([39, 30, 13]);
    for i in 0..n {
        // Even over the piece: a sequence that fills every gap.
        let (a, b) = (
            (i as f64 * 0.754_877_67 + 0.2).fract(),
            (i as f64 * 0.569_840_29 + 0.6).fract(),
        );
        let foot = v((a - 0.5) * 0.62, (b - 0.5) * 0.72, -0.02);
        let tall = h * k.r(0.8, 1.02);
        let lean = v(k.r(-1., 1.) + 0.35, k.r(-1., 1.), 0.) * 0.085 * h;
        let top = foot + lean + UP * tall * 0.86;
        let l = tall * 0.125;
        if k.level == 2 {
            // Several stalks become one broad sheaf.
            let mid = foot.lerp(top, 0.62);
            let wide = 0.1;
            let face = around(i as f64 * GOLDEN);
            k.blade(tones[i % 2], &[foot, mid, top], &[wide], face, 0.3);
            k.leaf(ear, mid, top + UP * l, 0.6 * wide, face, 0.3);
            continue;
        }
        let w = 0.0065 * k.at([1., 1.9, 1.]);
        k.leaf(
            tones[i % 3],
            foot,
            top + lean * 0.05,
            w,
            lean + UP * 0.01,
            0.8,
        );
        let axis = unit(lean * 1.6 + UP * h * 0.3);
        let x = axis.any_orthonormal_vector();
        let s = l * k.at([0.1, 0.23, 0.]);
        if k.level == 0 && k.plant.detail > 0.5 {
            // Ears with their awns.
            k.bead(ear, top + axis * 0.42 * l, v(s, s, 0.55 * l));
            for m in 0..usize::from(i % 2 == 0) {
                let way = unit(axis + x * (0.3 - 0.5 * m as f64));
                k.leaf(
                    ear,
                    top + axis * 0.5 * l,
                    top + axis * 0.6 * l + way * l,
                    0.1 * s + 0.002,
                    x,
                    0.9,
                );
            }
        } else {
            k.leaf(ear, top - axis * 0.1 * l, top + axis * l, 2.3 * s, x, 0.5);
        }
        if i % 4 == 0 {
            let p = foot.lerp(top, k.r(0.35, 0.6));
            let out = around(i as f64 * GOLDEN);
            let to = p + (out * 0.7 + UP * k.r(-0.1, 0.5)) * 0.2 * h;
            k.leaf(
                tones[1 + i % 2],
                p,
                to,
                0.013 * k.at([1., 1.8, 1.]),
                UP,
                0.2,
            );
        }
    }
}

/// Two metres of a trellis: a post, wires, one old stem and its shoots.
pub(super) fn vine(k: &mut Kit<'_>, h: f64) {
    let post = k.still(Skin::Bark, "8b7a64");
    let old = k.paint(Skin::Bark, "4b3a2d");
    let shoot = k.paint(Skin::Bark, "8a6a40");
    let wire = k.still(Skin::Flesh, "8d8f8e");
    let color = k.accent(&["4a2f5e", "4a2f5e", "a4b04e"]);
    let grape = k.paint(Skin::Fruit, &color);
    let tones = k.greens(k.season().pick(
        ["37552a", "557c36", "86a34a"],
        ["8a4a22", "bf7e2a", "d9a83e"],
        ["37552a", "557c36", "86a34a"],
    ));
    let half = 1.;
    k.stream(1);
    let tilt = v(k.r(-0.02, 0.02), k.r(-0.02, 0.02), 0.);
    let top = v(0., -half, h) + tilt;
    k.tube(
        post,
        &[(v(0., -half, -0.12), 0.045), (top, 0.04)],
        k.at([8, 5, 4]),
    );
    let wires = if k.level < 2 {
        &[0.45, 0.68, 0.9][..]
    } else {
        &[]
    };
    for &z in wires {
        // They meet those of the next piece at the post there.
        let line = [
            (v(0.03, -half, z * h), 0.003),
            (v(0.03, half, z * h), 0.003),
        ];
        k.tube(wire, &line, 3);
    }
    k.stream(2);
    let r = 0.028;
    let foot = v(k.r(-0.05, 0.05), k.r(-0.08, 0.08), -0.05);
    let fork = v(0., 0., 0.43 * h);
    let bend = v(k.r(-0.05, 0.05), k.r(-0.09, 0.09), 0.2 * h);
    let sides = k.at([7, 5, 3]);
    k.tube(
        old,
        &[(foot, 1.35 * r), (bend, r), (fork + UP * 0.04, 0.95 * r)],
        sides,
    );
    let arm = |s: f64, t: f64| fork + v(0., s * t * half * 0.94, 0.04 * libm::sin(t * PI));
    for s in [-1., 1.] {
        let line = [
            (fork, 0.8 * r),
            (arm(s, 0.5), 0.6 * r),
            (arm(s, 1.), 0.32 * r),
        ];
        k.tube(old, &line, k.at([6, 4, 3]));
    }
    let bare = k.season() == Season::Winter;
    let mut shoots = vec![];
    let n = 12;
    for i in 0..n {
        let t = (i as f64 + 0.5) / n as f64 * 2. - 1.;
        let p = arm(t.signum(), t.abs());
        let lean = v(k.r(-0.1, 0.1), k.r(-0.09, 0.09), 0.);
        let end = p + lean + UP * h * k.r(0.46, 0.6);
        if k.level < 2 || bare {
            let w = 0.006 * k.at([1., 1.3, 2.]);
            k.tube(
                shoot,
                &[(p, w), (p.lerp(end, 0.5) + lean * 0.3, 0.8 * w), (end, 0.)],
                3,
            );
        }
        shoots.push([p, end]);
    }
    if bare {
        return;
    }
    k.stream(3);
    let n = k.few([430, 120, 40]);
    let size = 0.125 * k.at([1., 1.7, 2.8]);
    for i in 0..n {
        let [a, b] = shoots[i % shoots.len()];
        let t = k.r(-0.08, 1.04);
        let s = if k.r(0., 1.) < 0.5 { -1. } else { 1. };
        let out = v(s, k.r(-0.5, 0.5), k.r(-0.1, 0.4));
        let p = a.lerp(b, t) + unit(out) * k.r(0.03, 0.15) + Vec3::Y * k.r(-0.07, 0.07);
        let len = size * k.r(0.7, 1.15);
        let way = unit(v(s * 0.35, k.r(-0.7, 0.7), -k.r(0.2, 1.)));
        let tone = tones[if t > 0.75 {
            2
        } else {
            usize::from(k.r(0., 1.) < 0.65)
        }];
        k.leaf(tone, p, p + way * len, 0.98 * len, out + UP * 0.4, -0.16);
    }
    k.stream(4);
    let bunches = k.at([9, 7, 4]);
    for i in 0..bunches {
        let t = (i as f64 + 0.5) / bunches as f64 * 2. - 1.;
        let s = if i % 2 == 0 { -1. } else { 1. };
        let p = arm(t.signum(), t.abs()) + v(s * k.r(0.06, 0.11), 0., k.r(-0.02, 0.12));
        if k.level == 0 {
            for j in 0..13 {
                let f = j as f64 / 13.;
                let far = 0.034 * (1. - f * 0.85);
                let at = p + around(j as f64 * GOLDEN) * far - UP * 0.15 * f;
                k.bead(grape, at, Vec3::splat(0.0165));
            }
        } else {
            let b = v(0.045, 0.045, 0.09) * k.at([1., 1., 1.4]);
            k.bead(grape, p - UP * 0.07, b);
        }
    }
}
