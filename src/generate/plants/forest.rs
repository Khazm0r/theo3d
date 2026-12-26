//! Trees of a forest: spruce, pine, oak, beech and linden. Thousands of them
//! stand in one picture, so each has four forms.
use super::Season;
use super::kit::*;
use super::shrubs::Lobes;
use super::trees::{bole, feet};
use std::f64::consts::{PI, TAU};
use theo_geom::Vec3;

const SNOW: &str = "e6ebee";

/// Place and radius on a line at `t` from 0 to 1.
fn on(line: &[(Vec3, f64)], t: f64) -> (Vec3, f64) {
    let last = (line.len() - 1) as f64;
    let x = (t * last).clamp(0., last - 1e-9);
    let (a, b) = (line[x as usize], line[x as usize + 1]);
    (a.0.lerp(b.0, x.fract()), a.1 + (b.1 - a.1) * x.fract())
}

/// Dead stubs where lower branches broke off.
fn stubs(k: &mut Kit<'_>, mat: Paint, line: &[(Vec3, f64)], [low, high]: [f64; 2], n: usize) {
    for i in 0..n {
        let (p, r) = on(
            line,
            low + (high - low) * (i as f64 + k.r(0., 0.9)) / n as f64,
        );
        let out = around(i as f64 * GOLDEN + k.r(-0.5, 0.5));
        let far = r * k.r(2.5, 9.);
        let end = p + out * far - UP * far * k.r(0., 0.35);
        k.tube(mat, &[(p, 0.2 * r), (end, 0.)], 3);
    }
}

/// A branch of a conifer: twigs of needles to both sides of a bent line, like
/// a roof. Its tip rises again.
struct Bough {
    from: Vec3,
    out: Vec3,
    len: f64,
    rise: f64,
    sag: f64,
}
impl Bough {
    fn at(&self, t: f64) -> Vec3 {
        let z = self.rise * t - self.sag * t.powf(1.4) + 0.42 * self.sag * t.powi(4);
        self.from + (self.out * t * (1. - 0.12 * self.rise.abs()) + UP * z) * self.len
    }
}

pub(super) fn spruce(k: &mut Kit<'_>, h: f64) {
    let bark = k.paint(Skin::Bark, "5c4838");
    let needles = ["223b26", "365736", "547640"];
    let tones = needles.map(|c| k.paint(Skin::Needle, c));
    let winter = k.season() == Season::Winter;
    let snow = k.paint(Skin::Needle, SNOW);
    k.stream(1);
    let lean = around(k.r(0., TAU)) * h * k.r(0., 0.018);
    let r = 0.0145 * h;
    let mut line = bole(
        -UP * 0.1,
        lean + UP * h * 0.975,
        O,
        [r, 0.07 * r],
        k.by([8, 4, 1, 1]),
    );
    line[0].1 = 1.45 * r;
    k.tube(bark, &line, k.by([9, 5, 3, 3]));
    // Slim or broad, with green down to the grass or a bare foot.
    let wide = k.r(0.19, 0.27) * h;
    let bare = k.r(0.05, 0.17);
    let full = k.r(0.62, 0.9);
    if k.level == 0 {
        k.stream(2);
        feet(k, bark, 5, 1.05 * r, 4);
        stubs(k, bark, &line, [0.03, bare + 0.08], 9);
    }
    k.stream(3);
    let arms = 6;
    let n = k.few4([168, 106, 100, 34]);
    let turn = k.r(0., TAU);
    // One side has less light.
    let shade = around(k.r(0., TAU)) * k.r(0.04, 0.16);
    for i in 0..n {
        let whorl = i / arms;
        let u = (i as f64 + 0.5) / n as f64;
        let t = bare + (0.965 - bare) * (u.powf(0.93) + k.r(-0.4, 0.4) / n as f64 * arms as f64);
        let t = t.clamp(bare, 0.97);
        let (from, thick) = on(&line, t);
        let a = turn + whorl as f64 * GOLDEN + (i % arms) as f64 * TAU / arms as f64;
        let out = around(a + k.r(-0.32, 0.32));
        let s = 1. - (t - bare) / (1. - bare);
        let low = (0.72 + 2.2 * (1. - s)).min(1.);
        let gap = if k.r(0., 1.) < 0.07 { 0.6 } else { 1. };
        let len = wide * s.powf(full) * low * gap * k.r(0.8, 1.16) * (1. - out.dot(shade));
        let len = len.max(0.022 * h);
        let bough = Bough {
            from,
            out,
            len,
            rise: 0.95 - 1.15 * s + k.r(-0.09, 0.09),
            sag: 0.12 + 0.32 * s,
        };
        let light = (1. - s) * 0.5 + k.r(-0.3, 0.3);
        let tone = |x: f64| tones[usize::from(x > 0.12) + usize::from(x > 0.68)];
        let side = UP.cross(out);
        if k.level >= 2 {
            let w = len * k.by([0., 0., 0.75, 1.5]);
            let bend = -0.24;
            let (a, b) = (bough.at(0.02), bough.at(1.02));
            let face = unit((b - a).cross(side) * -1.);
            let mat = if winter && i % 5 < 2 {
                snow
            } else {
                tone(light + k.by([0., 0., 0.5, 0.6]))
            };
            k.leaf(mat, a, b, w, face, bend);
            continue;
        }
        if k.level == 0 {
            let w = (0.5 * thick).min(0.02 * len + 0.004 * h);
            let spine = [0., 0.35, 0.7, 0.98].map(|t| bough.at(t));
            k.blade(bark, &spine, &[w, 0.6 * w], UP, 0.9);
        }
        let pairs = if k.level == 0 {
            let most = 4. + 9. * (len / wide).min(1.);
            ((most * (0.4 + 0.6 * k.plant.detail)).round() as usize).max(3)
        } else if len > 0.4 * wide {
            4
        } else {
            3
        };
        let gap = 0.88 / pairs as f64;
        for j in 0..pairs {
            let t = 0.12 + gap * (j as f64 + 0.35);
            let p = bough.at(t);
            let ahead = unit(bough.at(t + 0.05) - bough.at(t - 0.05));
            // Longest at a third, a short brush at the end.
            let reach = len * (0.17 + 0.36 * libm::sin(PI * (t + 0.18).min(1.).powf(0.8)));
            let tips = [-1., 1.].map(|s| {
                let hang = k.r(0.18, 0.5);
                let way = unit(side * s + ahead * k.r(0.55, 0.85) - UP * hang);
                p + way * reach * k.r(0.8, 1.2)
            });
            let foot = ahead * gap * len * k.by([0.95, 1.1, 1., 1.]);
            let mat = if winter && (i + j) % 5 < 2 {
                snow
            } else {
                tone(light + t - 0.2)
            };
            k.pair(mat, p, tips, foot);
        }
        let brush = if winter && i % 2 == 0 {
            snow
        } else {
            tone(light + 0.75)
        };
        k.leaf(brush, bough.at(0.8), bough.at(1.09), 0.13 * len, UP, -0.2);
        if k.level == 0 {
            // Fine twigs hang from the older branches.
            for j in 0..if s > 0.25 && !winter { 3 } else { 0 } {
                let p = bough.at(0.25 + 0.2 * j as f64 + k.r(-0.08, 0.08));
                let way = side * k.r(-0.4, 0.4) + out * k.r(0., 0.4) - UP;
                let to = p + way * len * k.r(0.1, 0.2);
                k.leaf(tones[0], p, to, 0.06 * len, out, 0.1);
            }
            if winter {
                let on = [0.1, 0.4, 0.75, 1.].map(|t| bough.at(t) + UP * 0.012 * len);
                k.blade(snow, &on, &[0.16 * len, 0.13 * len], UP, 0.15);
            }
        }
    }
    // The leading shoot.
    let top = line[line.len() - 1].0;
    if k.level < 2 {
        for i in 0..4 {
            let way = around(turn + i as f64 * PI / 2.) * 0.5 + UP;
            let from = top - UP * 0.03 * h;
            k.leaf(tones[2], from, from + way * 0.028 * h, 0.006 * h, UP, 0.1);
        }
    }
    k.leaf(
        tones[1],
        top - UP * 0.04 * h,
        lean + UP * h,
        0.012 * h,
        Vec3::X,
        0.2,
    );
    k.trunk = Some([1.2 * r, 0.6 * h]);
}

pub(super) fn pine(k: &mut Kit<'_>, h: f64) {
    let bark = k.paint(Skin::Bark, "66503f");
    let red = k.paint(Skin::Bark, "ab6d45");
    let needles = ["2c4630", "48693d", "6c8a4b"];
    let tones = needles.map(|c| k.paint(Skin::Needle, c));
    let winter = k.season() == Season::Winter;
    let snow = k.paint(Skin::Needle, SNOW);
    k.stream(1);
    let lean = around(k.r(0., TAU)) * h * k.r(0.02, 0.07);
    let bend = around(k.r(0., TAU)) * h * k.r(0.01, 0.035);
    let r = 0.0185 * h;
    let mut line = bole(
        -UP * 0.1,
        lean + UP * h * 0.93,
        bend,
        [r, 0.24 * r],
        k.by([12, 6, 3, 2]),
    );
    line[0].1 = 1.4 * r;
    // The bark of the upper trunk is red.
    let half = k.by([6, 3, 2, 1]);
    let sides = k.by([11, 6, 4, 3]);
    let mut low = line[..=half].to_vec();
    low[half].1 *= 1.02;
    k.tube(bark, &low, sides);
    k.tube(red, &line[half..], sides);
    let bare = k.r(0.44, 0.62);
    let wide = k.r(0.2, 0.27) * h;
    if k.level == 0 {
        k.stream(2);
        feet(k, bark, 5, 1.05 * r, 5);
        stubs(k, red, &line, [0.3, bare], 7);
    }
    k.stream(3);
    // Cushions of needles at the ends of crooked limbs.
    let n = 15;
    let turn = k.r(0., TAU);
    let mut pads: Vec<(Vec3, Vec3, f64)> = vec![];
    for i in 0..n {
        let u = (i as f64 + 0.5) / n as f64;
        let t = bare + (0.98 - bare) * u;
        let (from, thick) = on(&line, t);
        let out = around(turn + i as f64 * GOLDEN + k.r(-0.4, 0.4));
        let len = wide * libm::sin(PI * (0.22 + 0.68 * u)).powf(0.7) * k.r(0.65, 1.2);
        let rise = k.r(0.05, 0.4) + 0.7 * u * u;
        let mid = from + (out * 0.55 + UP * (0.55 * rise - k.r(0., 0.14))) * len;
        let end = from + (out + UP * rise) * len;
        if k.level < 2 {
            let w = 0.5 * thick;
            k.tube(
                red,
                &[(from, w), (mid, 0.65 * w), (end, 0.2 * w)],
                k.by([5, 3, 3, 3]),
            );
        }
        let side = UP.cross(out);
        for (f, s) in [
            (1.02, 0.),
            (0.88, 1.),
            (0.82, -1.),
            (0.58, 0.9),
            (0.52, -0.9),
        ] {
            let base = if f > 0.55 {
                mid.lerp(end, (f - 0.55) / 0.45)
            } else {
                from.lerp(mid, f / 0.55)
            };
            let p = base + (side * s * k.r(0.2, 0.34) + UP * k.r(0.03, 0.12)) * len;
            if k.level == 0 && s != 0. {
                k.tube(red, &[(base, 0.2 * thick), (p, 0.)], 3);
            }
            pads.push((p, out, k.r(0.043, 0.062) * h));
        }
    }
    let top = line[line.len() - 1].0;
    for i in 0..4 {
        let out = around(turn + i as f64 * PI / 2.);
        pads.push((top + out * 0.03 * h + UP * h * k.r(0., 0.05), out, 0.05 * h));
    }
    k.stream(4);
    let all = pads.len();
    let step = k.by([1, 1, 1, 3]);
    let grow = k.by([1., 1., 1.25, 2.15]);
    for (i, &(p, out, size)) in pads.iter().enumerate().step_by(step) {
        let light = 0.6 * (p.z / h - 0.7) / 0.3;
        let tone = |x: f64| tones[usize::from(x > 0.2) + usize::from(x > 0.72)];
        if k.level >= 2 {
            // A cushion is one or two broad leaves.
            for b in 0..if k.level == 2 { 1 + i % 2 } else { 1 } {
                let mat = if winter && (i + b) % 5 < 2 {
                    snow
                } else {
                    tone(light + k.r(-0.1, 0.55))
                };
                let a = k.r(0., TAU);
                let way = unit(around(a) + out * 0.4 + UP * k.r(-0.05, 0.55)) * size * grow;
                let from = p - way * 0.9 + UP * k.r(0., 0.4) * size;
                k.leaf(mat, from, from + way * 2.1, 1.5 * size * grow, UP, -0.16);
            }
            continue;
        }
        // Brushes that point up and outwards from the middle of a cushion.
        let brushes = k.by([7, 2, 1, 1]);
        let each = k.few4([6, 4, 1, 1]);
        let long = size * k.by([0.9, 1.25, 1., 1.]);
        for b in 0..brushes {
            let a = b as f64 * GOLDEN + i as f64;
            let far = if b == 0 { 0.1 } else { k.r(0.45, 0.95) } * size;
            let foot = p + around(a) * far + UP * size * k.r(-0.12, 0.3);
            let axis = unit(around(a) * far / size + UP * 0.75);
            let x = axis.any_orthonormal_vector();
            let y = axis.cross(x);
            let shift = k.r(0., TAU);
            for j in 0..each {
                let (s, c) = libm::sincos(shift + j as f64 * TAU / each as f64);
                let open = k.r(0.75, 1.3);
                let way = unit(axis + (x * c + y * s) * open);
                let up = way.z * 0.5 + k.r(-0.25, 0.25) + light;
                let mat = if winter && (j + b) % 5 < 2 && way.z > 0. {
                    snow
                } else {
                    tone(up)
                };
                let w = long * k.by([0.2, 0.46, 1., 1.]);
                k.leaf(mat, foot - way * 0.1 * long, foot + way * long, w, UP, 0.15);
            }
        }
    }
    debug_assert!(all > 60);
    k.trunk = Some([1.2 * r, bare * h]);
}

struct Broad {
    bark: (Skin, &'static str),
    summer: [&'static str; 3],
    autumn: [&'static str; 3],
    /// Dark inside of the crown in summer and autumn.
    shade: [&'static str; 2],
    /// Radius of the trunk, where the limbs begin and radius of the crown.
    r: f64,
    fork: [f64; 2],
    wide: [f64; 2],
    /// How far up the trunk goes on and how crooked the limbs are.
    through: f64,
    crook: f64,
    /// Ridges of the bark.
    rough: f64,
    /// Widest part of the crown, 0 at its foot.
    belly: f64,
    /// Length of a leaf and its width.
    leaf: [f64; 2],
}

fn broad(k: &mut Kit<'_>, h: f64, s: &Broad) {
    let bark = k.paint(s.bark.0, s.bark.1);
    let season = k.season();
    let tones = season
        .pick(s.summer, s.autumn, s.summer)
        .map(|c| k.paint(Skin::Leaf, c));
    let dark = k.paint(Skin::Leaf, season.pick(s.shade[0], s.shade[1], s.shade[0]));
    k.stream(1);
    let r = s.r * h;
    let lean = around(k.r(0., TAU)) * h * k.r(0.01, 0.04);
    let bend = around(k.r(0., TAU)) * h * k.r(0.004, 0.02);
    let fork = k.r(s.fork[0], s.fork[1]);
    let wide = k.r(s.wide[0], s.wide[1]) * h;
    let end = s.through * r;
    let rows = k.by([9, 5, 2, 1]);
    let mut line = bole(-UP * 0.1, lean + UP * h * 0.8, bend, [r, end], rows);
    line[0].1 = 1.45 * r;
    line[rows].1 = 0.;
    let phase = k.r(0., TAU);
    let rough = if k.level == 0 { s.rough } else { 0. };
    k.trunk(bark, &line, k.by([15, 7, 4, 3]), |i, a| {
        let w = a + 0.12 * i as f64 + phase;
        1. + rough * ((w * 5.).sin() + 0.5 * (w * 3. + 1.).sin())
    });
    if k.level == 0 {
        feet(k, bark, 6, 1.08 * r, 6);
    }
    // Clouds of leaves on the hull of the crown.
    k.stream(2);
    let bottom = fork + 0.02;
    let tall = 0.5 * (0.97 - bottom) * h;
    let mid = lean + UP * (bottom * h + tall);
    let n = 26;
    let mut lobes = vec![];
    for i in 0..n {
        let z = 0.97 - 1.72 * (i as f64 + 0.5) / n as f64;
        let ring = (1. - z * z).max(0.).sqrt();
        // Broad below the middle or above it.
        let ring = ring * (1. - (z - s.belly) * 0.28 * z.signum()).clamp(0.6, 1.1);
        let out = around(phase + i as f64 * GOLDEN + k.r(-0.25, 0.25));
        let far = k.r(0.6, 0.8);
        let size = k.r(0.27, 0.41) * wide;
        let at = mid + out * wide * ring * far + UP * tall * z * 0.78;
        lobes.push((at, v(1., 1., 0.72) * size));
    }
    // A limb leads to each of them.
    k.stream(3);
    let bare = season == Season::Winter;
    let every = k.by([1, 2, 4, 26]);
    for (i, &(to, size)) in lobes.iter().enumerate() {
        let flat = (to - mid).with_z(0.).length();
        let t = (to.z / h - k.r(0.55, 0.9) * flat / h).clamp(fork, 0.76) / 0.8;
        let (from, thick) = on(&line, t);
        let crook = v(k.r(-1., 1.), k.r(-1., 1.), k.r(-0.7, 0.3)) * s.crook * flat.max(0.1 * h);
        let knee = from.lerp(to, 0.45) + crook + UP * 0.05 * flat;
        let w = (0.62 * thick).min(0.016 * h) * k.r(0.7, 1.1);
        if i % every == 0 || bare {
            let path = [(from, w), (knee, 0.62 * w), (to, 0.26 * w)];
            if k.level < 2 {
                k.tube(bark, &path, k.by([6, 3, 3, 3]));
            } else if bare && (k.level == 2 || i % 2 == 0) {
                k.tube(bark, &[(from, 1.3 * w), (to + (to - knee) * 0.6, 0.)], 3);
            }
        }
        if bare && k.level < 3 {
            let mut ends = vec![];
            let dir = unit(to - knee + UP * 0.2 * size.x);
            let twig = Twig {
                len: size.x * k.r(0.75, 1.),
                r: 0.3 * w,
                depth: k.by([3, 2, 1, 0]),
                forks: k.by([3, 3, 2, 1]),
                sides: 3,
                steps: k.by([2, 1, 1, 1]),
                bend: 0.16 + s.crook,
                open: 0.95,
                lift: 0.08,
            };
            k.twigs(bark, to, dir, twig, &mut ends);
        }
    }
    k.trunk = Some([1.2 * r, fork * h]);
    if bare {
        return;
    }
    k.stream(4);
    let lobes = Lobes(lobes);
    if k.level < 2 {
        // Large leaves in the shade close the crown behind the outer ones.
        let n = k.few([520, 130, 0]);
        for i in 0..n {
            let (p, out) = lobes.hull(k, i, n);
            let side = unit(out.cross(v(k.r(-1., 1.), k.r(-1., 1.), k.r(-0.4, 1.))));
            let len = k.by([0.135, 0.26, 0., 0.]) * wide * k.r(0.75, 1.2);
            let from = p - out * wide * k.r(0.05, 0.15) - side * len * 0.45;
            let mat = if i % 3 == 0 { dark } else { tones[0] };
            k.leaf(mat, from, from + side * len, 0.62 * len, out, -0.12);
        }
    }
    k.stream(5);
    let n = k.few4([560, 290, 130, 26]);
    let each = k.by([4, 1, 0, 0]);
    let leaf = s.leaf[0] * h * k.by([1., 1.95, 4.7, 11.]);
    for i in 0..n {
        let (p, out) = lobes.hull(k, i, n);
        let stray = v(k.r(-1., 1.), k.r(-1., 1.), k.r(-0.6, 0.6));
        let way = unit(out + stray * 0.55 + UP * 0.12);
        let tip = p + way * wide * k.r(-0.03, 0.07);
        // Few leaves have to fill the crown from afar, some lie inside.
        let tip = if k.level >= 2 && i % 2 == 1 {
            tip - out * wide * 0.27
        } else {
            tip
        };
        let foot = tip - way * leaf * 3.;
        if k.level == 0 && i % 5 == 0 {
            k.tube(bark, &[(foot - way * leaf, 0.0011 * h), (tip, 0.)], 3);
        }
        let x = unit(way.cross(out + stray));
        let y = way.cross(x);
        let turn = k.r(0., TAU);
        let light = 0.3 + 0.45 * out.z + 0.35 * (p.z - mid.z) / tall + k.r(-0.3, 0.3);
        let tone = |x: f64| tones[usize::from(x > 0.15) + usize::from(x > 0.72)];
        for j in 0..each {
            // Leaves stand in opposite pairs, each pair across the last one.
            let t = (j as f64 + 0.6) / (each as f64 + 0.6);
            let (sin, cos) = libm::sincos(turn + j as f64 * PI * 0.5);
            let open = x * cos + y * sin;
            let at = foot.lerp(tip, t);
            let broad = way * leaf * s.leaf[1];
            let tips = [-1., 1.].map(|s| {
                let len = leaf * k.r(0.85, 1.2);
                at + unit(open * s - UP * k.r(0., 0.35)) * len + broad * 0.4
            });
            k.wings(tone(light + 0.4 * (t - 0.5)), at, tips, broad);
        }
        let to =
            unit(way * k.by([1., 1., 0.45, 0.3]) - UP * 0.25 + stray * k.by([0.2, 0.2, 0.8, 0.9]));
        let from = tip - to * leaf * k.by([0., 0.2, 0.5, 0.5]);
        let face = unit(out * k.by([0.6, 0.6, 1., 1.]) + UP * k.by([0.7, 0.7, 0.45, 0.45]));
        k.leaf(
            tone(light + k.by([0.25, 0.3, 0.12, 0.2])),
            from,
            from + to * leaf * 1.15,
            leaf * s.leaf[1] * 1.2,
            face,
            0.2,
        );
    }
}

pub(super) fn oak(k: &mut Kit<'_>, h: f64) {
    let s = Broad {
        bark: (Skin::Bark, "5b4c3e"),
        summer: ["34502a", "557336", "7f9a4b"],
        autumn: ["7a4a22", "a86c2c", "c9943f"],
        shade: ["2a4020", "4a3018"],
        r: 0.036,
        fork: [0.2, 0.29],
        wide: [0.42, 0.52],
        through: 0.2,
        crook: 0.13,
        rough: 0.05,
        belly: 0.1,
        leaf: [0.025, 0.52],
    };
    broad(k, h, &s);
}
pub(super) fn beech(k: &mut Kit<'_>, h: f64) {
    let s = Broad {
        bark: (Skin::Flesh, "8d8a80"),
        summer: ["2f5528", "4f7c35", "7fa24c"],
        autumn: ["8a4a1e", "c0752a", "dda345"],
        shade: ["264020", "523012"],
        r: 0.023,
        fork: [0.24, 0.34],
        wide: [0.29, 0.36],
        through: 0.3,
        crook: 0.05,
        rough: 0.012,
        belly: 0.,
        leaf: [0.0185, 0.58],
    };
    broad(k, h, &s);
}
pub(super) fn linden(k: &mut Kit<'_>, h: f64) {
    let s = Broad {
        bark: (Skin::Bark, "655a4c"),
        summer: ["3c5e2a", "638a3a", "93b157"],
        autumn: ["9a7a1e", "cfa42e", "e8c955"],
        shade: ["2e4521", "5a4616"],
        r: 0.026,
        fork: [0.17, 0.25],
        wide: [0.31, 0.38],
        through: 0.26,
        crook: 0.07,
        rough: 0.035,
        belly: -0.45,
        leaf: [0.021, 0.64],
    };
    broad(k, h, &s);
}
