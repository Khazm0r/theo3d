//! Palms, birch, willow, dead trees and stumps.
use super::Season;
use super::kit::*;
use std::f64::consts::{PI, TAU};
use theo_geom::Vec3;

/// A feathered leaf of a palm that leaves the crown in the direction `out`
/// at the angle `rise` and bends down under its weight.
struct Frond {
    out: Vec3,
    rise: f64,
    len: f64,
    /// How far it bends, in radians along its length.
    bend: f64,
    pairs: [usize; 3],
    leaf: f64,
    /// How much the leaflets hang, 0 is stiff.
    hang: f64,
}
fn frond(k: &mut Kit<'_>, at: Vec3, f: &Frond, green: Paint, rib: Paint) {
    let steps = 8;
    let mut line = vec![at];
    let twist = k.r(-0.1, 0.1);
    for i in 0..steps {
        let t = (i as f64 + 0.5) / steps as f64;
        let a = f.rise - f.bend * t.powf(1.3);
        let out = turned(f.out, twist * t);
        let step = out * libm::cos(a) + UP * libm::sin(a);
        line.push(line[i] + step * f.len / steps as f64);
    }
    let point = |t: f64| {
        let x = (t * steps as f64).clamp(0., steps as f64 - 1e-9);
        line[x as usize].lerp(line[x as usize + 1], x.fract())
    };
    let side = UP.cross(f.out);
    let thick = 0.02 * f.len;
    if k.level == 2 {
        // One broad leaf with a ridge, like a roof.
        let wide = f.leaf * 1.15;
        let line = [point(0.05), point(0.3), point(0.68), point(1.)];
        k.blade(green, &line, &[wide, wide * 0.85], UP, -0.3);
        return;
    }
    let stem = [point(0.), point(0.25), point(0.6), point(1.)];
    k.blade(rib, &stem, &[thick, thick * 0.6], UP, 0.7);
    let pairs = k.few(f.pairs);
    for i in 0..pairs {
        let t = 0.16 + 0.82 * (i as f64 + 0.4) / pairs as f64;
        let p = point(t);
        let ahead = unit(point(t + 0.03) - point(t - 0.03));
        let up = unit(side.cross(ahead) * -1.);
        let up = if up.z < 0. { -up } else { up };
        let len = f.leaf * (0.45 + 0.75 * libm::sin(PI * t.powf(0.8))) * k.r(0.85, 1.12);
        let wide = k.at([1., 2.4, 1.]) * 0.6 * f.len / f.pairs[0] as f64;
        let tips = [-1., 1.].map(|s| {
            let way = side * s * 0.9 + ahead * (0.5 + 0.7 * t) + up * 0.25 - UP * f.hang;
            p + unit(way) * len
        });
        k.pair(green, p + up * 0.02 * len, tips, ahead * wide);
    }
}

/// A line of points with a radius for a trunk.
pub(super) fn bole(from: Vec3, to: Vec3, sag: Vec3, r: [f64; 2], n: usize) -> Vec<(Vec3, f64)> {
    let at = |i: usize| {
        let t = i as f64 / n as f64;
        let p = from.lerp(to, t) + sag * libm::sin(t * PI);
        (p, r[0] + (r[1] - r[0]) * t.powf(0.7))
    };
    (0..=n).map(at).collect()
}

pub(super) fn palm(k: &mut Kit<'_>, h: f64) {
    let bark = k.paint(Skin::Bark, "8b7a63");
    let greens = k.greens(["3f6a2c", "5d8a38", "86a548"]);
    let rib = k.paint(Skin::Leaf, "a3a552");
    let old = k.paint(Skin::Leaf, "9a7a46");
    let nut = k.paint(Skin::Fruit, "6f7a34");
    k.stream(1);
    // The trunk leans away and turns back up.
    let lean = around(k.r(0., TAU));
    let far = h * k.r(0.08, 0.26);
    let top = lean * far + UP * h * 0.8;
    let rows = k.at([26, 8, 3]);
    let line = bole(
        -UP * 0.1,
        top,
        lean * -0.26 * far,
        [0.021 * h, 0.0135 * h],
        rows,
    );
    let ringed = k.level == 0;
    k.trunk(bark, &line, k.at([10, 7, 5]), |i, _| {
        let foot = 1. + 0.55 * (1. - i as f64 / rows as f64).powi(14);
        // The scars of old leaves are rings.
        foot * if ringed && i % 2 == 1 { 1.09 } else { 1. }
    });
    k.stream(2);
    let n = k.few([19, 16, 13]);
    let turn = k.r(0., TAU);
    for i in 0..n {
        let t = i as f64 / (n - 1) as f64;
        let f = Frond {
            out: around(turn + i as f64 * GOLDEN),
            rise: 1.32 - 1.45 * t + k.r(-0.1, 0.1),
            len: h * k.r(0.36, 0.44) * (0.82 + 0.25 * t),
            bend: k.r(1.05, 1.5) + 0.3 * t,
            pairs: [40, 17, 0],
            leaf: 0.092 * h,
            hang: 0.5 + 0.6 * t,
        };
        let tone = greens[if t < 0.3 {
            2
        } else {
            1 - usize::from(i % 3 == 0)
        }];
        frond(k, top + UP * 0.01 * h, &f, tone, rib);
    }
    // Dry leaves hang along the trunk.
    for i in 0..k.at([4, 3, 0]) {
        let f = Frond {
            out: around(turn + 1. + i as f64 * 1.7),
            rise: -0.75,
            len: h * k.r(0.26, 0.33),
            bend: 0.75,
            pairs: [24, 10, 0],
            leaf: 0.05 * h,
            hang: 0.9,
        };
        frond(k, top, &f, old, old);
    }
    k.stream(3);
    for i in 0..k.at([7, 5, 0]) {
        let out = around(turn + i as f64 * 0.95);
        let r = 0.0155 * h * k.r(0.85, 1.1);
        let p = top + out * 0.028 * h - UP * h * k.r(0.012, 0.04);
        k.ball(nut, p, v(r, r, 1.2 * r), k.at([8, 5, 4]), 0.03);
    }
    k.trunk = Some([0.024 * h, 0.6 * h]);
}

pub(super) fn date_palm(k: &mut Kit<'_>, h: f64) {
    let bark = k.paint(Skin::Bark, "7d6549");
    let greens = k.greens(["4b6a48", "66855a", "8a9f6c"]);
    let rib = k.paint(Skin::Leaf, "9a9a5c");
    let old = k.paint(Skin::Leaf, "94784c");
    let color = k.accent(&["c8782a", "a5521e"]);
    let date = k.paint(Skin::Fruit, &color);
    k.stream(1);
    let top = around(k.r(0., TAU)) * h * k.r(0., 0.05) + UP * h * 0.76;
    let r = 0.032 * h;
    let line = bole(-UP * 0.1, top, O, [r * 1.12, r], k.at([10, 5, 2]));
    k.tube(bark, &line, k.at([11, 8, 5]));
    // Stumps of cut leaves in spirals cover the trunk.
    let scales = k.few([170, 0, 0]);
    for i in 0..scales {
        let t = 0.03 + 0.97 * i as f64 / scales as f64;
        let x = t * (line.len() - 1) as f64;
        let j = (x as usize).min(line.len() - 2);
        let p = line[j].0.lerp(line[j + 1].0, x - j as f64);
        let out = around(i as f64 * GOLDEN);
        let s = r * k.r(0.8, 1.05);
        let from = p + out * r * 0.86 - UP * 0.6 * s;
        k.leaf(
            bark,
            from,
            from + out * 0.42 * s + UP * 1.15 * s,
            0.95 * s,
            out,
            0.22,
        );
    }
    k.stream(2);
    let n = k.few([34, 26, 18]);
    let turn = k.r(0., TAU);
    for i in 0..n {
        let t = i as f64 / (n - 1) as f64;
        let f = Frond {
            out: around(turn + i as f64 * GOLDEN),
            rise: 1.42 - 1.75 * t + k.r(-0.08, 0.08),
            len: h * k.r(0.3, 0.37),
            bend: k.r(0.65, 0.95),
            pairs: [34, 14, 0],
            leaf: 0.052 * h,
            hang: 0.05,
        };
        let tone = greens[if t < 0.35 {
            2
        } else {
            1 - usize::from(i % 3 == 0)
        }];
        frond(k, top + UP * 0.02 * h, &f, tone, rib);
    }
    for i in 0..k.at([7, 5, 0]) {
        let f = Frond {
            out: around(turn + 0.5 + i as f64 * 0.95),
            rise: -0.7,
            len: h * k.r(0.18, 0.25),
            bend: 0.8,
            pairs: [16, 7, 0],
            leaf: 0.036 * h,
            hang: 0.5,
        };
        frond(k, top, &f, old, old);
    }
    k.stream(3);
    for i in 0..k.at([6, 5, 3]) {
        let out = around(turn + 0.2 + i as f64 * TAU / 6.);
        let p = top + out * 0.075 * h - UP * 0.035 * h;
        let grains = k.few([16, 3, 1]);
        if k.level < 2 {
            k.leaf(rib, top, p + UP * 0.03 * h, 0.008 * h, out, 0.4);
        }
        for _ in 0..grains {
            let s = k.at([0.0062, 0.016, 0.026]) * h;
            let wide = if grains > 1 { 0.018 * h } else { 0. };
            let near = v(k.r(-1., 1.), k.r(-1., 1.), k.r(-2.2, 1.2)) * wide;
            k.bead(date, p + near, v(s, s, 1.7 * s));
        }
    }
    k.trunk = Some([1.05 * r, 0.7 * h]);
}

/// Leaves that hang around the end of a twig.
fn spray(k: &mut Kit<'_>, tones: [Paint; 3], at: Vec3, n: usize, wide: f64, len: f64, slim: f64) {
    for _ in 0..n {
        let off = v(k.r(-1., 1.), k.r(-1., 1.), k.r(-1.15, 0.8)) * wide;
        let way = v(k.r(-1., 1.), k.r(-1., 1.), k.r(-1.5, 0.15));
        let s = len * k.r(0.72, 1.2);
        let p = at + off;
        let tone = match k.r(0., 1.) {
            x if x < 0.24 => 0,
            x if x > 0.72 => 2,
            _ => 1,
        };
        let face = unit(off + UP * wide * 1.2 + v(0., 0., 0.001));
        k.leaf(tones[tone], p, p + unit(way) * s, slim * s, face, 0.18);
    }
}

pub(super) fn birch(k: &mut Kit<'_>, h: f64) {
    let white = k.paint(Skin::Flesh, "e4e0d6");
    let dark = k.paint(Skin::Bark, "2d2926");
    let twig = k.paint(Skin::Bark, "5b453b");
    let colors = k.season().pick(
        ["4a6b2c", "6f9440", "9ab857"],
        ["a8741e", "d9a22e", "efc64e"],
        ["4a6b2c", "6f9440", "9ab857"],
    );
    let tones = k.greens(colors);
    k.stream(1);
    let lean = around(k.r(0., TAU)) * h * k.r(0.01, 0.05);
    let bend = around(k.r(0., TAU)) * h * k.r(0.005, 0.022);
    let r = 0.0155 * h;
    let rows = k.at([12, 6, 3]);
    let mut line = bole(-UP * 0.08, lean + UP * h * 0.93, bend, [r, 0.16 * r], rows);
    line[0].1 = 1.5 * r;
    let sides = k.at([10, 7, 4]);
    k.tube(white, &line, sides);
    let at = |t: f64| {
        let x = (t * rows as f64).clamp(0., rows as f64 - 1e-9);
        let (a, b) = (line[x as usize], line[x as usize + 1]);
        (a.0.lerp(b.0, x.fract()), a.1 + (b.1 - a.1) * x.fract())
    };
    // Dark lines across the bark, wide and rough near the ground.
    k.stream(2);
    for i in 0..k.few([64, 0, 0]) {
        let t = (i as f64 / 64.).powf(1.35) * 0.72 + 0.006;
        let (p, r) = at(t);
        let a = i as f64 * GOLDEN + k.r(-0.3, 0.3);
        let half = k.r(0.3, 0.7) * if t < 0.1 { 1.5 } else { 1. };
        let on = |b: f64| p + around(b) * r * 1.005;
        let tall = r * k.r(0.14, 0.34) * if t < 0.1 { 2.4 } else { 1. };
        let line = [
            on(a - half),
            on(a - 0.4 * half),
            on(a + 0.4 * half),
            on(a + half),
        ];
        k.blade(dark, &line, &[tall, tall], around(a), -0.12);
    }
    k.stream(3);
    let n = k.few([24, 18, 12]);
    let mut ends: Vec<(Vec3, f64)> = vec![];
    for i in 0..n {
        let t = 0.27 + 0.7 * i as f64 / n as f64;
        let (p, r) = at(t);
        let out = around(i as f64 * GOLDEN + k.r(-0.3, 0.3));
        // Branches rise steeply, their ends hang.
        let len = h * (0.3 - 0.2 * t) * k.r(0.8, 1.2) * if t < 0.35 { 0.72 } else { 1. };
        let mid = p + (out * 0.5 + UP * 0.55) * len;
        let far = p + (out * 0.92 + UP * 0.72) * len;
        let end = p + (out * 1.16 + UP * 0.4) * len;
        let thick = (0.42 * r).max(0.0016 * h);
        let path = [
            (p, thick),
            (mid, thick * 0.66),
            (far, thick * 0.4),
            (end, 0.),
        ];
        if k.level < 2 {
            k.tube(
                if i % 3 == 0 { white } else { twig },
                &path,
                k.at([5, 3, 3]),
            );
        }
        ends.extend([(mid, len), (far, len), (end - UP * 0.12 * len, len)]);
        let side = UP.cross(out);
        for s in [-1., 1.] {
            let from = p.lerp(mid, 0.8);
            let to = from + (out * 0.35 + side * s * 0.5 + UP * 0.1) * len;
            if k.level == 0 {
                k.tube(twig, &[(from, thick * 0.45), (to, 0.)], 3);
            }
            ends.push((to, len));
        }
    }
    ends.push((lean + UP * h * 0.93, 0.13 * h));
    ends.push((lean + UP * h * 0.87, 0.16 * h));
    if k.season() == Season::Winter {
        if k.level < 2 {
            k.stream(4);
            for (p, len) in ends {
                for _ in 0..k.at([5, 2, 0]) {
                    let way = v(k.r(-0.5, 0.5), k.r(-0.5, 0.5), k.r(-0.9, 0.3));
                    k.tube(twig, &[(p, 0.0011 * h), (p + way * 0.5 * len, 0.)], 3);
                }
            }
        }
    } else {
        k.stream(4);
        let each = k.few([32, 9, 5]);
        let size = k.at([0.018, 0.035, 0.062]) * h;
        let skip = k.at([1, 1, 2]);
        for (p, len) in ends.into_iter().step_by(skip) {
            let wide = 0.17 * len + 0.016 * h;
            spray(k, tones, p - UP * 0.2 * wide, each, wide, size, 0.62);
        }
    }
    k.trunk = Some([1.25 * r, 0.6 * h]);
}

pub(super) fn willow(k: &mut Kit<'_>, h: f64) {
    let bark = k.paint(Skin::Bark, "5e4c3a");
    let twig = k.paint(Skin::Bark, "8a7d43");
    let colors = k.season().pick(
        ["47632f", "6d8a42", "9bb063"],
        ["8a7a2a", "b9a03a", "d6c05a"],
        ["47632f", "6d8a42", "9bb063"],
    );
    let tones = k.greens(colors);
    k.stream(1);
    let r = 0.045 * h;
    let lean = around(k.r(0., TAU)) * h * k.r(0.03, 0.08);
    let fork = lean + UP * h * 0.32;
    let mut line = bole(-UP * 0.1, fork, O, [r, 0.8 * r], k.at([5, 3, 1]));
    line[0].1 = 1.55 * r;
    let phase = k.r(0., TAU);
    let sides = k.at([14, 8, 5]);
    let fine = k.level == 0;
    k.trunk(bark, &line, sides, |i, a| {
        if fine {
            1. + 0.09 * (a * 4. + phase + 0.35 * i as f64).sin() + 0.05 * (a * 7.).sin()
        } else {
            1.
        }
    });
    // Limbs spread from the fork, each ends in a dome of hanging shoots.
    let n = 7;
    let mut heads = vec![];
    for i in 0..n {
        let out = around(phase + i as f64 * TAU / n as f64 + k.r(-0.25, 0.25));
        let far = if i == 0 { 0.03 } else { k.r(0.17, 0.27) } * h;
        let top = h * if i == 0 { 0.93 } else { k.r(0.7, 0.87) };
        let end = lean + out * far + UP * top;
        let mid = fork.lerp(end, 0.5) + out * 0.03 * h;
        let from = fork - UP * 0.03 * h;
        let path = [(from, 0.5 * r), (mid, 0.36 * r), (end, 0.14 * r)];
        k.tube(bark, &path, k.at([7, 5, 3]));
        heads.push((mid.lerp(end, 0.45), out, 0.7 * far));
        heads.push((end, out, far));
    }
    k.stream(2);
    let bare = k.season() == Season::Winter;
    let strands = k.few([230, 110, if bare { 40 } else { 64 }]);
    for i in 0..strands {
        let (head, out, far) = heads[i % heads.len()];
        let a = i as f64 * GOLDEN;
        let way = unit(around(a) + out * 0.55);
        let reach = h * k.r(0.05, 0.17) + 0.1 * far;
        let start = head + way * 0.2 * reach;
        let over = head + way * reach + UP * h * k.r(0.01, 0.05);
        let low = (h * k.r(0.07, 0.42)).min(over.z - 0.12 * h);
        let sway = around(k.r(0., TAU)) * h * 0.012;
        let hang = over + way * reach * 0.42 - UP * 0.35 * (over.z - low);
        let end = v(hang.x, hang.y, low) + way * 0.03 * h + sway;
        let path = [start, over, hang, end];
        let along = |t: f64| {
            let x = (t * 3.).clamp(0., 3. - 1e-9);
            path[x as usize].lerp(path[x as usize + 1], x.fract())
        };
        if k.level < 2 || bare {
            let w = 0.0022 * h * k.at([1., 1.4, 2.2]);
            k.blade(twig, &path, &[w, w], way, 0.8);
        }
        if bare {
            continue;
        }
        if k.level == 2 {
            // A shoot becomes one long leaf.
            let w = 0.055 * h;
            let tone = tones[i % 3];
            k.blade(tone, &path, &[w, w * 1.1], way, -0.3);
            continue;
        }
        let leaves = k.few([17, 8, 0]);
        let size = k.at([0.044, 0.074, 0.]) * h;
        for j in 0..leaves {
            let t = 0.12 + 0.87 * (j as f64 + k.r(0., 0.9)) / leaves as f64;
            let p = along(t);
            let x = around(j as f64 * GOLDEN + a);
            let to = p + unit(x * 0.55 + way * 0.2 - UP) * size * k.r(0.75, 1.2);
            let tone = tones[if t < 0.35 { 2 } else { (i + j) % 2 }];
            k.leaf(tone, p, to, k.at([0.2, 0.3, 0.]) * size, x + way, 0.2);
        }
    }
    k.trunk = Some([1.15 * r, 0.32 * h]);
}

/// Roots that leave the foot of a trunk and dive into the soil.
pub(super) fn feet(k: &mut Kit<'_>, mat: Paint, n: usize, r: f64, sides: usize) {
    let turn = k.r(0., TAU);
    for i in 0..n {
        let out = around(turn + i as f64 * TAU / n as f64 + k.r(-0.3, 0.3));
        let far = r * k.r(1.9, 3.);
        let side = UP.cross(out) * r * k.r(-0.7, 0.7);
        let line = [
            (out * 0.35 * r + UP * r * 1.35, 0.3 * r),
            (out * 1.05 * r + UP * r * 0.4, 0.36 * r),
            (out * 0.65 * far + side * 0.5 + UP * r * 0.06, 0.24 * r),
            (out * far + side - UP * r * 0.3, 0.07 * r),
        ];
        k.tube(mat, &line, sides);
    }
}

pub(super) fn dead(k: &mut Kit<'_>, h: f64) {
    let bark = k.paint(Skin::Bark, "7a6f63");
    let pale = k.paint(Skin::Bark, "9c9183");
    k.stream(1);
    let r = 0.034 * h;
    let phase = k.r(0., TAU);
    let fork = around(phase) * h * k.r(0.02, 0.07) + UP * h * 0.4;
    let sag = around(phase + 2.) * h * 0.02;
    let mut line = bole(-UP * 0.1, fork, sag, [r, 0.72 * r], k.at([6, 4, 2]));
    line[0].1 = 1.3 * r;
    let fine = k.level == 0;
    k.trunk(bark, &line, k.at([14, 8, 5]), |i, a| {
        // Ridges wind around the wood.
        let w = a + 0.3 * i as f64 + phase;
        if fine {
            1. + 0.1 * (w * 5.).sin() + 0.04 * (w * 9.).sin()
        } else {
            1.
        }
    });
    feet(k, bark, k.at([6, 5, 0]), 1.05 * r, k.at([6, 4, 3]));
    let mut ends = vec![];
    let n = 4;
    for i in 0..n {
        let main = i == 0;
        let out = around(phase + 1. + i as f64 * TAU / (n - 1) as f64);
        let from = if main {
            fork
        } else {
            fork.lerp(line[line.len() / 2].0, [0., 0.05, 0.4, 0.75][i])
        };
        let dir = if main {
            unit(out * 0.2 + UP)
        } else {
            unit(out + UP * k.r(0.35, 0.9))
        };
        let twig = Twig {
            len: h * if main { 0.27 } else { k.r(0.17, 0.25) },
            r: r * if main { 0.68 } else { 0.42 },
            depth: k.at([4, 3, 2]) - usize::from(!main),
            forks: if main { 3 } else { 2 + i % 2 },
            sides: k.at([8, 5, 4]),
            steps: k.at([4, 3, 2]),
            bend: 0.21,
            open: 0.8,
            lift: 0.05,
        };
        k.twigs(
            if i % 2 == 0 { bark } else { pale },
            from - dir * 0.6 * r,
            dir,
            twig,
            &mut ends,
        );
    }
    if fine {
        // Broken stubs and splinters.
        k.stream(2);
        for i in 0..7 {
            let t = 0.35 + 0.09 * i as f64;
            let x = t * (line.len() - 1) as f64;
            let p = line[x as usize]
                .0
                .lerp(line[(x as usize + 1).min(line.len() - 1)].0, x.fract());
            let out = around(i as f64 * GOLDEN);
            let end = p + (out + UP * k.r(0., 0.5)) * r * k.r(1.7, 2.6);
            let s = r * k.r(0.13, 0.22);
            k.tube(
                pale,
                &[(p, s), (end, 0.72 * s), (end + out * s * 1.8 + UP * s, 0.)],
                5,
            );
        }
    }
    k.trunk = Some([1.1 * r, 0.4 * h]);
}

pub(super) fn stump(k: &mut Kit<'_>, h: f64) {
    let bark = k.paint(Skin::Bark, "5f4c3b");
    let wood = k.paint(Skin::Flesh, "b8935f");
    let ring = k.paint(Skin::Flesh, "8e6a40");
    let moss = k.paint(Skin::Leaf, "5f7434");
    let cap = k.paint(Skin::Fruit, "a9743c");
    k.stream(1);
    let r = 0.62 * h * k.r(0.9, 1.1);
    let phase = k.r(0., TAU);
    let n = k.at([26, 14, 8]);
    let fine = k.level < 2;
    let form = move |a: f64| {
        if fine {
            1. + 0.055 * (a * 5. + phase).sin() + 0.035 * (a * 11. + 2. * phase).sin()
        } else {
            1.
        }
    };
    let slope = k.r(0.02, 0.06) * around(phase);
    let axis = unit(UP + slope);
    let profile = [
        [1.28 * r, -0.1 * h],
        [1.12 * r, 0.12 * h],
        [r, 0.42 * h],
        [0.97 * r, 0.93 * h],
        [0.93 * r, h],
    ];
    let whole = [[1.28 * r, -0.1 * h], [r, 0.42 * h], [0.95 * r, h]];
    let rows: &[[f64; 2]] = if k.level == 0 { &profile } else { &whole };
    k.turn(bark, O, axis, rows, n, form);
    feet(k, bark, k.at([7, 5, 4]), r, k.at([7, 5, 3]));
    // The cut lies a little inside of the bark, with rings of age.
    let top = axis * h;
    let disc = |k: &mut Kit<'_>, mat: Paint, f: f64, z: f64| {
        let p = [[f * r, -0.02 * h], [f * r, z * h], [0., z * h + 0.002]];
        k.turn(mat, top, axis, &p, n, form);
    };
    disc(k, wood, 0.86, 0.012);
    if k.level == 0 {
        for i in 0..4 {
            let f = 0.74 - 0.17 * i as f64;
            disc(k, ring, f, 0.016 + 0.008 * i as f64);
            disc(k, wood, f - 0.035, 0.020 + 0.008 * i as f64);
        }
        // Where the saw stopped, wood tore out.
        for i in 0..9 {
            let a = phase + 0.09 * (i as f64 - 4.);
            let p = top + around(a) * r * 0.86;
            let s = h * k.r(0.08, 0.24);
            let to = p + UP * s + around(a) * 0.05 * s;
            k.leaf(wood, p - UP * 0.03 * h, to, 0.085 * r, around(a), 0.3);
        }
        k.stream(2);
        for i in 0..26 {
            let a = phase + 2.4 + k.r(-0.8, 0.8);
            let z = h * if i < 12 { k.r(0., 0.45) } else { 0.99 };
            let far = r * if i < 12 {
                1.16 - 0.35 * z / h
            } else {
                k.r(0.72, 0.96)
            };
            let s = 0.09 * h * k.r(0.6, 1.4);
            k.ball(moss, around(a) * far + UP * z, v(s, s, 0.45 * s), 6, 0.2);
        }
        for i in 0..5 {
            // Bracket fungi in steps.
            let a = phase - 1.5 + 0.12 * (i % 2) as f64;
            let z = h * (0.24 + 0.13 * i as f64);
            let s = 0.2 * h * k.r(0.7, 1.);
            let p = around(a) * r * 1.02 + UP * z;
            let shelf = [
                [0.86 * s, -0.12 * s],
                [s, 0.],
                [0.6 * s, 0.17 * s],
                [0., 0.24 * s],
            ];
            k.turn(cap, p, UP + around(a) * 0.12, &shelf, 9, |_| 1.);
        }
    }
    k.trunk = Some([r, h]);
}
