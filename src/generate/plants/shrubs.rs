//! Bushes, dry shrubs and cacti.
use super::Season;
use super::kit::*;
use theo_geom::Vec3;

/// Lobes of a crown. Twigs grow out of them, their dark inside keeps the light
/// out.
pub(super) struct Lobes(pub Vec<(Vec3, Vec3)>);
impl Lobes {
    /// Place `n` on the hull with the direction outwards, not inside of
    /// another lobe.
    pub fn hull(&self, k: &mut Kit<'_>, i: usize, n: usize) -> (Vec3, Vec3) {
        let mut best = (O, UP);
        for t in 0..6 {
            let (c, r) = self.0[(i + t) % self.0.len()];
            let z = 1. - (2. * i as f64 + 1.) / n as f64 * 0.9 + k.r(-0.12, 0.12);
            let z = z.clamp(-0.75, 1.);
            let a = i as f64 * GOLDEN + k.r(-0.4, 0.4) + t as f64;
            let d = around(a) * (1. - z * z).sqrt() + UP * z;
            let p = c + r * d;
            best = (p, unit(d / r));
            let deep = |&(o, q): &(Vec3, Vec3)| ((p - o) / q).length() < 0.86;
            if p.z > 0.05 * c.z && !self.0.iter().any(deep) {
                break;
            }
        }
        best
    }
}

struct Shrub {
    wide: f64,
    /// Leafy twigs on the hull.
    twigs: [usize; 3],
    /// Length of a leaf and its width as a share of that.
    leaf: [f64; 2],
}

/// A crown of leafy twigs. Gives the ends of the twigs with their directions.
fn shrub(k: &mut Kit<'_>, h: f64, s: &Shrub, tones: [Paint; 3], stem: Paint) -> Vec<[Vec3; 2]> {
    k.stream(1);
    let w = h * s.wide;
    let n = 6;
    let turn = k.r(0., TAU2);
    let mut lobes = vec![(v(0., 0., 0.56 * h), v(0.56 * w, 0.56 * w, 0.34 * h))];
    for i in 0..n {
        let a = turn + i as f64 * TAU2 / n as f64 + k.r(-0.3, 0.3);
        let r = v(1., 1., 0.) * w * k.r(0.34, 0.54) + UP * h * k.r(0.2, 0.33);
        let far = w * k.r(0.36, 0.58);
        lobes.push((around(a) * far + UP * h * k.r(0.32, 0.62), r));
    }
    let lobes = Lobes(lobes);
    // Stems from one root, seen below the leaves and through gaps.
    k.stream(2);
    for i in 0..k.few([7, 3, 0]) {
        let to = lobes.0[1 + i % n].0;
        let foot = around(turn + i as f64 * GOLDEN) * w * k.r(0.04, 0.12) - UP * 0.04 * h;
        let mid = foot.lerp(to, 0.5) - UP * h * k.r(0., 0.06);
        let r = h * k.r(0.012, 0.02);
        k.tube(stem, &[(foot, r), (mid, r * 0.8), (to, r * 0.5)], 4);
    }
    k.stream(3);
    // Only a shade behind the leaves, never a surface of its own.
    let dark = k.season().pick("1f3016", "3a2411", "1f3016");
    let dark = k.paint(Skin::Leaf, dark);
    if k.level == 0 {
        let r = v(0.36 * w, 0.36 * w, 0.17 * h);
        k.ball(dark, UP * 0.5 * h, r, 7, 0.3);
        // Large leaves deep in the shade close the gaps between the twigs.
        let n = k.few([100, 0, 0]);
        for i in 0..n {
            let (p, out) = lobes.hull(k, i, n);
            let side = unit(out.cross(v(k.r(-1., 1.), k.r(-1., 1.), k.r(-0.4, 1.))));
            let len = 0.17 * h.sqrt() * k.r(0.8, 1.2);
            let from = p - out * h * k.r(0.12, 0.22) - side * len * 0.45;
            k.leaf(dark, from, from + side * len, 0.62 * len, out, -0.12);
        }
    } else {
        let core = k.at([0.7, 0.6, 0.74]);
        for &(c, r) in &lobes.0 {
            k.ball(tones[0], c, r * core, k.at([7, 6, 5]), 0.25);
        }
    }
    k.stream(4);
    let n = k.few(s.twigs);
    let each = k.at([8, 3, 1]);
    let size = s.leaf[0] * k.at([1., 2., 4.]);
    let mut ends = vec![];
    for i in 0..n {
        let (p, out) = lobes.hull(k, i, n);
        let stray = v(k.r(-1., 1.), k.r(-1., 1.), k.r(-0.5, 0.9));
        let way = unit(out + stray * 0.45 + UP * 0.25);
        // Some twigs stand out, others leave a gap.
        let len = h.sqrt() * k.r(0.2, 0.32);
        let tip = p + way * h * k.r(-0.07, 0.085);
        let foot = tip - way * len;
        if k.level == 0 {
            k.tube(stem, &[(foot, 0.0045 * h), (tip, 0.)], 3);
        }
        let x = unit(way.cross(out + stray));
        let y = way.cross(x);
        let turn = k.r(0., TAU2);
        for j in 0..each {
            // From the shaded foot to the young leaves at the tip.
            let t = (j as f64 + 1.) / each as f64;
            let (sin, cos) = libm::sincos(turn + j as f64 * GOLDEN);
            let open = x * cos + y * sin;
            let last = j + 1 == each;
            let to = way * if last { 1. } else { 0.55 } + open * if last { 0.35 } else { 1. };
            let to = unit(to - UP * 0.12);
            let len = size * (1.15 - 0.4 * t) * k.r(0.8, 1.2);
            let back = if k.level == 2 { 0.5 } else { 0. };
            let from = foot.lerp(tip, 0.3 + 0.7 * t) - to * len * back;
            let light = t + 0.7 * (p.z / h - 0.6) + k.r(-0.2, 0.2);
            let tone = usize::from(light > 0.42) + usize::from(light > 0.9);
            let face = unit(out * 0.6 + UP * 0.7 + stray * 0.2);
            k.leaf(
                tones[tone],
                from,
                from + to * len,
                len * s.leaf[1],
                face,
                0.2,
            );
        }
        ends.push([tip, way]);
    }
    ends
}
const TAU2: f64 = std::f64::consts::TAU;

/// The bare branches of a bush in winter.
fn bare(k: &mut Kit<'_>, h: f64, wide: f64, stem: Paint) -> Vec<[Vec3; 2]> {
    k.stream(5);
    let mut ends = vec![];
    let turn = k.r(0., TAU2);
    for i in 0..k.few([9, 8, 6]) {
        let a = turn + i as f64 * GOLDEN;
        let dir = unit(around(a) * k.r(0.25, 0.75) * wide * 1.7 + UP);
        let twig = Twig {
            len: h * k.r(0.32, 0.44),
            r: h * k.at([0.012, 0.014, 0.02]),
            depth: k.at([3, 2, 1]),
            forks: 2,
            sides: k.at([4, 3, 3]),
            steps: k.at([3, 2, 1]),
            bend: 0.13,
            open: 0.75,
            lift: 0.06,
        };
        let foot = around(a) * 0.05 * h - UP * 0.04 * h;
        k.twigs(stem, foot, dir, twig, &mut ends);
    }
    ends
}

/// `n` of these, evenly taken from all.
fn spread(ends: &[[Vec3; 2]], n: usize) -> Vec<[Vec3; 2]> {
    let n = n.min(ends.len());
    (0..n).map(|i| ends[i * ends.len() / n]).collect()
}

fn tones(k: &mut Kit<'_>, summer: [&str; 3], autumn: [&str; 3]) -> [Paint; 3] {
    let all = k.season().pick(summer, autumn, summer);
    k.greens(all)
}

pub(super) fn bush(k: &mut Kit<'_>, h: f64) {
    let stem = k.paint(Skin::Bark, "5d4a38");
    if k.season() == Season::Winter {
        bare(k, h, 0.62, stem);
        return;
    }
    let tones = tones(
        k,
        ["2f4a22", "4f7430", "7d9c44"],
        ["6b3a1c", "b0602a", "d6993a"],
    );
    let s = Shrub {
        wide: 0.54,
        twigs: [94, 90, 66],
        leaf: [0.102 * h.sqrt(), 0.54],
    };
    shrub(k, h, &s, tones, stem);
}

pub(super) fn berries(k: &mut Kit<'_>, h: f64) {
    let stem = k.paint(Skin::Bark, "57402f");
    let color = k.accent(&["b3202a", "b3202a", "3b3f7a", "d0641e"]);
    let fruit = k.paint(Skin::Fruit, &color);
    let s = Shrub {
        wide: 0.56,
        twigs: [78, 78, 58],
        leaf: [0.106 * h.sqrt(), 0.52],
    };
    let r = 0.0135 * h.sqrt();
    let winter = k.season() == Season::Winter;
    let places: Vec<_> = if winter {
        bare(k, h, 0.62, stem)
    } else {
        let tones = tones(
            k,
            ["27432a", "3f6a35", "6a8f45"],
            ["5a2f1e", "9a4a28", "c08436"],
        );
        let ends = shrub(k, h, &s, tones, stem);
        spread(&ends, k.few([18, 18, 12]))
    };
    k.stream(7);
    let each = if winter { 1 } else { k.at([4, 1, 1]) };
    let size = k.at([1., 2.1, 3.1]);
    for [p, out] in places.into_iter().take(if winter { 64 } else { 30 }) {
        for _ in 0..each {
            let near = v(k.r(-1., 1.), k.r(-1., 1.), k.r(-1.4, 0.6)) * r * 1.7;
            let at = p + out * r * 0.9 * size + if each > 1 { near } else { O };
            let r = r * size * k.r(0.85, 1.15);
            k.bead(fruit, at, Vec3::splat(r));
        }
    }
}

pub(super) fn flowers(k: &mut Kit<'_>, h: f64) {
    let stem = k.paint(Skin::Bark, "57483a");
    if k.season() == Season::Winter {
        bare(k, h, 0.6, stem);
        return;
    }
    let color = k.accent(&["d85c86", "f1e4ea", "b04a9a", "e8c23c", "c8323f"]);
    let petal = k.paint(Skin::Petal, &color);
    let heart = k.paint(Skin::Petal, "f0c64a");
    let tones = tones(
        k,
        ["28452a", "43693a", "6f9150"],
        ["4f4422", "7f6a30", "a98a40"],
    );
    let s = Shrub {
        wide: 0.54,
        twigs: [68, 68, 54],
        leaf: [0.11 * h.sqrt(), 0.54],
    };
    let ends = shrub(k, h, &s, tones, stem);
    k.stream(6);
    let n = k.few([30, 30, 18]);
    let r = k.at([1., 1.15, 1.9]) * 0.052 * h.sqrt();
    // Blossoms of autumn are few.
    let n = k.season().pick(n, n / 3, 0);
    for [p, out] in spread(&ends, n) {
        let axis = unit(out + UP * 0.35 + v(k.r(-0.3, 0.3), k.r(-0.3, 0.3), 0.));
        let at = p + out * r * 0.25;
        let r = r * k.r(0.78, 1.2);
        if k.level < 2 {
            let petals = k.at([6, 4, 3]);
            k.blossom(petal, at, axis, r, petals, 0.35);
        } else {
            k.bead(petal, at, v(1., 1., 0.6) * r);
        }
        if k.level == 0 {
            k.bead(heart, at + axis * r * 0.12, Vec3::splat(r * 0.17));
        }
    }
}

pub(super) fn dry(k: &mut Kit<'_>, h: f64) {
    let stem = k.paint(Skin::Bark, "8a7355");
    let tip = k.paint(Skin::Bark, "a8926c");
    let leaf = k.paint(Skin::Leaf, "a08d58");
    k.stream(1);
    let mut ends = vec![];
    let turn = k.r(0., TAU2);
    for i in 0..k.few([9, 8, 6]) {
        let a = turn + i as f64 * GOLDEN;
        let dir = unit(around(a) * k.r(0.35, 1.5) + UP);
        let twig = Twig {
            len: h * k.r(0.32, 0.46),
            r: h * k.at([0.013, 0.015, 0.024]),
            depth: k.at([3, 2, 1]),
            forks: 2,
            sides: k.at([4, 3, 3]),
            steps: k.at([3, 2, 1]),
            bend: 0.24,
            open: 0.85,
            lift: 0.05,
        };
        let mat = if i % 3 == 0 { tip } else { stem };
        k.twigs(
            mat,
            around(a) * 0.04 * h - UP * 0.03 * h,
            dir,
            twig,
            &mut ends,
        );
    }
    k.stream(2);
    let n = k.few([110, 40, 14]);
    let len = 0.05 * h.sqrt() * k.at([1., 1.7, 3.2]);
    for i in 0..n {
        let [p, d] = ends[(i * 7) % ends.len()];
        let way = unit(d + v(k.r(-1., 1.), k.r(-1., 1.), k.r(-0.8, 0.8)));
        let from = p - d * len * k.r(0., 1.6);
        k.leaf(leaf, from, from + way * len, len * 0.34, UP, 0.25);
    }
}

/// A ribbed column with a round top.
fn column(k: &mut Kit<'_>, mat: Paint, line: &[(Vec3, f64)], ribs: usize) {
    let sides = if k.level == 0 { ribs * 2 } else { ribs };
    let depth = if k.level == 0 { 0.17 } else { 0. };
    let mut all = line.to_vec();
    let (end, r) = all[all.len() - 1];
    let axis = unit(end - all[all.len() - 2].0);
    all.push((end + axis * r * 0.55, r * 0.82));
    all.push((end + axis * r * 0.88, r * 0.42));
    all.push((end + axis * r, 0.));
    k.trunk(mat, &all, sides, |_, a| {
        1. - depth * (0.5 - 0.5 * (a * ribs as f64).cos())
    });
}
fn spines(k: &mut Kit<'_>, mat: Paint, at: Vec3, out: Vec3, len: f64) {
    let side = unit(out.cross(UP));
    for s in [-0.8, 0.8] {
        let way = unit(out + side * s * 0.8 + UP * k.r(-0.5, 0.6));
        k.leaf(
            mat,
            at - out * len * 0.1,
            at + way * len,
            len * 0.13,
            UP,
            0.6,
        );
    }
}

pub(super) fn cactus(k: &mut Kit<'_>, h: f64) {
    let form = k.form(&["column", "column", "barrel", "paddles"]);
    let skin = k.paint(Skin::Fruit, "4d7048");
    let thorn = k.paint(Skin::Petal, "d9cfa8");
    let color = k.accent(&["d84a78", "e8a13a", "e9dcc0"]);
    let petal = k.paint(Skin::Petal, &color);
    k.stream(1);
    match form {
        "barrel" => {
            // Grows wide, not tall.
            let h = 0.32 * h;
            let ribs = 16;
            for i in 0..3 {
                let s = [1., 0.62, 0.44][i];
                let at = around(2.1 * i as f64 + k.r(0., 1.)) * h * [0., 0.86, 0.8][i];
                let r = 0.46 * h * s;
                let rows = [0.62, 0.92, 1., 0.96, 0.8, 0.46];
                let mut p: Vec<_> = (rows.iter().enumerate())
                    .map(|(j, f)| [r * f, h * s * (0.19 * j as f64 - 0.03)])
                    .collect();
                p.push([0., h * s * 0.98]);
                let fine = k.level == 0;
                let sides = if fine { 2 * ribs } else { k.at([0, 12, 7]) };
                k.turn(skin, at, UP, &p, sides, |a| {
                    let dip = 0.5 - 0.5 * (a * ribs as f64).cos();
                    if fine { 1. - 0.2 * dip } else { 0.92 }
                });
                if fine {
                    for n in 0..ribs * 3 {
                        let a = n as f64 * TAU2 / ribs as f64;
                        let j = 1 + n / ribs;
                        let [far, z] = p[j];
                        let out = unit(around(a) + UP * [0., 0.1, 0.3, 0.6][j]);
                        spines(k, thorn, at + around(a) * far + UP * z, out, 0.09 * h * s);
                    }
                }
                for n in 0..k.at([5, 3, 0]) {
                    let a = n as f64 * 1.26;
                    let top = at + around(a) * r * 0.3 + UP * h * s * 0.92;
                    let axis = unit(around(a) * 0.4 + UP);
                    k.blossom(petal, top, axis, 0.1 * h * s, 7, 0.55);
                }
            }
            k.trunk = Some([0.4 * h, h]);
        }
        "paddles" => {
            let h = 0.55 * h;
            let mut open = vec![(O - UP * 0.04 * h, UP, 0.36 * h, k.r(0., TAU2))];
            let mut made = 0;
            let most = k.few([17, 13, 9]);
            while made < most && made < open.len() {
                let (from, up, len, face) = open[made];
                made += 1;
                let normal = around(face);
                let side = unit(up.cross(normal));
                let mid = from + up * len * 0.52;
                // A flat oval, thicker at its foot.
                let ring = k.at([12, 8, 6]);
                let mut rows = vec![];
                for (t, f) in [(-0.5, 0.5), (0., 1.), (0.5, 0.5)] {
                    rows.extend((0..ring).map(|i| {
                        let (s, c) = libm::sincos(i as f64 * TAU2 / ring as f64);
                        let wide = 0.34 * (1. + 0.16 * c);
                        let edge = 0.62 + 0.38 * f;
                        mid + (up * c * 0.52 + side * s * wide) * len * edge
                            + normal * t * len * 0.13
                    }));
                }
                let n = ring;
                let mut t = vec![];
                for row in 0..2 {
                    for i in 0..n {
                        let j = (i + 1) % n;
                        let q = [
                            row * n + i,
                            row * n + j,
                            (row + 1) * n + j,
                            (row + 1) * n + i,
                        ];
                        let q = q.map(|x| x as u32);
                        t.extend([[q[0], q[1], q[2]], [q[0], q[2], q[3]]]);
                    }
                }
                for i in 1..n as u32 - 1 {
                    let top = 2 * n as u32;
                    t.extend([[0, i + 1, i], [top, top + i, top + i + 1]]);
                }
                k.shell(skin, &rows, &t);
                if k.level == 0 {
                    for i in 0..7 {
                        let (s, c) = libm::sincos(i as f64 * 2.4);
                        let far = 0.13 + 0.03 * i as f64;
                        let on = mid + (up * c * 0.9 + side * s * 0.62) * len * far;
                        let sign = if i % 2 == 0 { 1. } else { -1. };
                        spines(
                            k,
                            thorn,
                            on + normal * sign * len * 0.06,
                            normal * sign,
                            0.1 * len,
                        );
                    }
                }
                let ends = if made < 4 { 3 } else { 2 };
                for i in 0..ends {
                    let a = (i as f64 - 0.5 * (ends - 1) as f64) * k.r(0.7, 1.0) + k.r(-0.15, 0.15);
                    let (s, c) = libm::sincos(a);
                    let way = unit(up * c + side * s + UP * 0.12 + normal * k.r(-0.35, 0.35));
                    let from = mid + (up * c * 0.5 + side * s * 0.33) * len;
                    open.push((from, way, len * k.r(0.72, 0.92), face + k.r(-0.7, 0.7)));
                    if made > 6 && k.level < 2 {
                        let n = petal;
                        k.blossom(n, from + way * 0.05 * len, way, 0.13 * len, 5, 0.9);
                    }
                }
                if made > 6 {
                    // The outer ones carry blossoms instead of more paddles.
                    open.truncate(most.min(open.len()));
                }
            }
            k.trunk = Some([0.16 * h, 0.6 * h]);
        }
        _ => {
            let r = 0.075 * h;
            let ribs = 11;
            let lean = around(k.r(0., TAU2)) * 0.02 * h;
            let mut line = vec![(-UP * 0.05 * h, r * 0.86)];
            for i in 1..=6 {
                let t = i as f64 / 6.;
                let far = [0.95, 1.05, 1.08, 1.04, 0.98, 0.9][i - 1];
                line.push((lean * t * t + UP * (h - r) * t, r * far * k.r(0.97, 1.03)));
            }
            column(k, skin, &line, ribs);
            let arms = 2 + (k.r(0., 2.99) as usize);
            let turn = k.r(0., TAU2);
            let mut stems = vec![(line.clone(), r)];
            for i in 0..arms {
                let a = turn + i as f64 * 2.3;
                let z = h * k.r(0.3, 0.52);
                let out = around(a);
                let far = h * k.r(0.13, 0.19);
                let up = h * k.r(0.2, 0.36);
                let s = r * k.r(0.56, 0.7);
                let arm = vec![
                    (out * r * 0.5 + UP * z, s * 0.8),
                    (out * (r + 0.42 * far) + UP * (z + 0.01 * h), s * 0.95),
                    (out * (r + 0.85 * far) + UP * (z + 0.05 * h), s),
                    (out * (r + far) + UP * (z + 0.13 * h), s),
                    (out * (r + far) + UP * (z + 0.13 * h + 0.5 * up), s),
                    (out * (r + 0.97 * far) + UP * (z + 0.13 * h + up), s * 0.9),
                ];
                column(k, skin, &arm, 8);
                stems.push((arm, s));
            }
            if k.level == 0 {
                for (i, (line, r)) in stems.iter().enumerate() {
                    let ribs = if i == 0 { ribs } else { 8 };
                    let rows = if i == 0 { 5 } else { 2 };
                    for n in 0..ribs * rows / 2 {
                        let t = (n as f64 + 0.5) / (ribs * rows / 2) as f64;
                        let at = 1.2 + t * (line.len() as f64 - 2.3);
                        let j = at as usize;
                        let p = line[j].0.lerp(line[j + 1].0, at.fract());
                        let axis = unit(line[j + 1].0 - line[j].0);
                        let a = (n * 5 % ribs) as f64 * TAU2 / ribs as f64;
                        let x = around(a);
                        let out = unit(x - axis * axis.dot(x));
                        spines(k, thorn, p + out * *r * 0.98, out, 0.3 * r);
                    }
                }
            }
            for (line, r) in &stems {
                let (top, _) = line[line.len() - 1];
                for n in 0..k.at([4, 3, 0]) {
                    let a = n as f64 * 1.6 + 0.4;
                    let at = top + around(a) * *r * 0.62 + UP * r * 0.62;
                    k.blossom(petal, at, unit(around(a) * 0.9 + UP), 0.36 * r, 7, 0.55);
                }
            }
            k.trunk = Some([1.1 * r, h]);
        }
    }
}
