//! The free sides of stairs in the lower room. Each style builds them like its
//! walls: a string below the steps, posts, and panels, arches or courses
//! between them. A side is drawn as seen from outside, X to the right, Y from
//! the outer face of the steps (0) inwards to `DEEP`, Z up. The boxes for
//! collisions belong to the steps, so nothing here has one.
use super::dwarven::{facet, hewn, lozenge};
use super::rails::tube;
use super::*;

/// How far the core below the steps stands back behind its sides.
pub(super) const DEEP: f64 = 0.1;
/// The furthest part. The opening in the floor above is hardly wider.
const OUT: f64 = -0.034;
/// Plates cover the edge of the steps.
const FACE: f64 = -0.008;
/// The string reaches from the steps down to here.
const STRING: f64 = 0.2;
/// Plates end behind the string.
const BEHIND: f64 = STRING - 0.03;
/// Lower sides have no room for an opening.
const LOW: f64 = 0.8;

/// One side: the lower edge of the steps from left to right.
pub(super) struct Side(pub Vec<[f64; 2]>);
/// What stands between two posts, or runs out where the steps begin.
struct Field {
    x: [f64; 2],
    toe: bool,
}
impl Side {
    fn ends(&self) -> [f64; 2] {
        [self.0[0][0], self.0[self.0.len() - 1][0]]
    }
    /// The line that holds the point `u`.
    fn part(&self, u: f64) -> [[f64; 2]; 2] {
        let mut all = self.0.windows(2).map(|p| [p[0], p[1]]);
        all.find(|p| u <= p[1][0])
            .unwrap_or([self.0[self.0.len() - 2], self.0[self.0.len() - 1]])
    }
    /// Height of the lower edge of the steps.
    fn at(&self, u: f64) -> f64 {
        let [a, b] = self.part(u);
        a[1] + (b[1] - a[1]) * (u - a[0]) / (b[0] - a[0])
    }
    /// The part of a convex outline that lies `drop` below the steps.
    fn below(&self, p: &[[f64; 2]], drop: f64) -> Vec<[f64; 2]> {
        let mid = p.iter().map(|p| p[0]).sum::<f64>() / p.len() as f64;
        let [a, b] = self.part(mid);
        let slope = (b[1] - a[1]) / (b[0] - a[0]);
        let over = |p: [f64; 2]| p[1] - (a[1] + slope * (p[0] - a[0]) - drop);
        let mut out: Vec<[f64; 2]> = vec![];
        for i in 0..p.len() {
            let (p, q) = (p[i], p[(i + 1) % p.len()]);
            let (f, g) = (over(p), over(q));
            if f <= 0. {
                out.push(p);
            }
            if f * g < 0. {
                let t = f / (f - g);
                out.push([0, 1].map(|k| p[k] + t * (q[k] - p[k])));
            }
        }
        // Corners that almost meet leave no room for a bevel.
        let far = |a: &[f64; 2], b: &[f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]) > 0.012;
        let mut line: Vec<[f64; 2]> = vec![];
        for p in out {
            if line.last().is_none_or(|q| far(q, &p)) {
                line.push(p);
            }
        }
        if line.len() > 1 && !far(&line[0], &line[line.len() - 1]) {
            line.pop();
        }
        line
    }
    /// The same of a rectangle.
    fn cell(&self, [a, b]: [f64; 2], [low, high]: [f64; 2], drop: f64) -> Vec<[f64; 2]> {
        self.below(&[[a, low], [b, low], [b, high], [a, high]], drop)
    }
    /// Fields of about this length. None goes around a corner of the line.
    fn fields(&self, about: f64) -> Vec<Field> {
        let mut out = vec![];
        for p in self.0.windows(2) {
            let ([a, za], [b, zb]) = (p[0], p[1]);
            let cut = |z: f64| a + (b - a) * (z - za) / (zb - za);
            let mut x = [a, b];
            if za < LOW && zb > LOW {
                x[0] = cut(LOW);
                out.push(Field {
                    x: [a, x[0]],
                    toe: true,
                });
            } else if zb < LOW && za > LOW {
                x[1] = cut(LOW);
            }
            let n = ((x[1] - x[0]) / about).round().max(1.);
            let step = (x[1] - x[0]) / n;
            out.extend((0..n as usize).map(|i| Field {
                x: [i, i + 1].map(|i| x[0] + i as f64 * step),
                toe: false,
            }));
            if x[1] < b {
                out.push(Field {
                    x: [x[1], b],
                    toe: true,
                });
            }
        }
        out
    }
    /// Posts at both ends and between the fields, inside of the ends.
    fn posts(&self, fields: &[Field], half: f64) -> Vec<[f64; 2]> {
        let [a, b] = self.ends();
        let mut list = vec![];
        let toe = [
            fields.first().is_some_and(|f| f.toe),
            fields.last().is_some_and(|f| f.toe),
        ];
        if !toe[0] {
            list.push([a, a + 2. * half]);
        }
        list.extend(fields[1..].iter().map(|f| [f.x[0] - half, f.x[0] + half]));
        if !toe[1] {
            list.push([b - 2. * half, b]);
        }
        list
    }
    /// The free width between the posts of a field.
    fn clear(&self, f: &Field, half: f64) -> [f64; 2] {
        let [a, b] = self.ends();
        let far = |x: f64, end: f64| if (x - end).abs() < 1e-9 { 2. } else { 1. };
        [
            f.x[0] + far(f.x[0], a) * half,
            f.x[1] - far(f.x[1], b) * half,
        ]
    }

    /// Bars along the whole line, from `above` to `under` its height.
    fn band(&self, mat: &str, [above, under]: [f64; 2], y: [f64; 2], cut: f64) -> String {
        let [mut a, mut b] = self.ends();
        // Where the steps begin it would end in a point.
        let thin = (0.03 - above).max(0.);
        let foot = |z: f64| {
            let hits = |p: &[[f64; 2]]| (p[0][1] - z) * (p[1][1] - z) < 0.;
            self.0
                .windows(2)
                .find(|p| hits(p))
                .map(|p| p[0][0] + (p[1][0] - p[0][0]) * (z - p[0][1]) / (p[1][1] - p[0][1]))
        };
        if self.at(a) < thin {
            a = foot(thin).unwrap_or(a);
        }
        if self.at(b) < thin {
            b = foot(thin).unwrap_or(b);
        }
        let mut us: Vec<f64> = vec![a, b];
        us.extend(foot(under));
        us.extend(self.0.iter().map(|p| p[0]));
        us.retain(|u| *u >= a && *u <= b);
        us.sort_by(f64::total_cmp);
        us.dedup_by(|p, q| (*p - *q).abs() < 0.004);
        let ring = |y: f64, cut: f64| -> Vec<[f64; 3]> {
            let edges = us.iter().map(|&u| {
                let [low, high] = [(self.at(u) - under).max(0.), self.at(u) + above];
                let cut = cut.min(0.25 * (high - low));
                (u, low + cut, high - cut)
            });
            let low = edges.clone().map(|(u, low, _)| [u, y, low]);
            let high = edges.rev().map(|(u, _, high)| [u, y, high]);
            low.chain(high).collect()
        };
        let mut rings = vec![ring(y[0], cut)];
        if cut > 0. {
            rings.push(ring(y[0] + cut, 0.));
        }
        rings.push(ring(y[1], 0.));
        strip(mat, &rings)
    }
    /// A course along the floor.
    fn plinth(&self, mat: &str, h: f64, y: [f64; 2], cut: f64) -> String {
        let one = |p: &[[f64; 2]]| {
            let cell = self.cell([p[0][0], p[1][0]], [0., h], 0.03);
            stone(mat, &cell, y, cut)
        };
        self.0.windows(2).map(one).collect()
    }
    /// A plate with an opening that reaches down to the floor.
    fn arch(&self, mat: &str, [a, b]: [f64; 2], o: Hole, n: usize, y: [f64; 2]) -> String {
        let high = |u: f64| self.at(u) - BEHIND;
        let mut s = String::new();
        for [p, q] in [[a, o.mid - o.half], [o.mid + o.half, b]] {
            if q - p > 0.005 {
                s += &plate(mat, &[[p, 0.], [q, 0.], [q, high(q)], [p, high(p)]], y);
            }
        }
        let low = o.curve(n, 0.);
        let ring = |y: f64| {
            let top = low.iter().rev().map(|p| [p[0], y, high(p[0])]);
            let low = low.iter().map(|p| [p[0], y, p[1]]);
            low.chain(top).collect()
        };
        s + &strip(mat, &[ring(y[0]), ring(y[1])])
    }
    /// Stones in courses. Every one ends below the steps.
    fn stones(
        &self,
        mats: &[&str],
        x: [f64; 2],
        low: f64,
        [l, h]: [f64; 2],
        y: [f64; 2],
    ) -> String {
        let top = (self.at(x[0]).max(self.at(x[1])) - BEHIND).max(low + 0.05);
        // The same courses on every part of a side.
        let rows = ((top - low) / h).ceil() as usize;
        let n = ((x[1] - x[0]) / l).round().max(1.);
        let l = (x[1] - x[0]) / n;
        let mut s = String::new();
        for k in 0..rows {
            let z = [k, k + 1].map(|k| low + k as f64 * h);
            let shift = 0.5 * (k % 2) as f64;
            for i in 0..=n as usize {
                // Joints are not all above each other.
                let loose = |i: usize| 0.16 * (((7 * i + 3 * k) % 5) as f64 / 2. - 1.);
                let at = |i: usize| x[0] + (i as f64 - shift + loose(i)) * l;
                let a = if i == 0 { x[0] } else { at(i) };
                let b = if i as f64 + 1. - shift >= n {
                    x[1]
                } else {
                    at(i + 1)
                };
                let [a, b] = [a.max(x[0]) + 0.004, b.min(x[1]) - 0.004];
                if b - a < 0.05 {
                    continue;
                }
                let cell = self.cell([a, b], [z[0] + 0.004, z[1] - 0.004], BEHIND);
                let back = 0.006 * ((5 * i + 2 * k) % 3) as f64;
                let mat = mats[(3 * i + 2 * k + i * k) % mats.len()];
                s += &stone(mat, &cell, [y[0] + back, y[1]], 0.012);
            }
        }
        s
    }
    /// An opening for an arch below the string.
    fn hole(&self, arch: &str, [a, b]: [f64; 2], rim: f64) -> Hole {
        let top = self.at(a).min(self.at(b)) - STRING - 0.04 - rim;
        Hole::new(arch, 0.5 * (a + b), b - a - 2. * rim, 0., top)
    }
}

/// A band whose caps join its lower edge with the upper one.
fn strip(mat: &str, rings: &[Vec<[f64; 3]>]) -> String {
    loft(mat, rings).replace('\n', " caps=strip\n")
}
fn area(p: &[[f64; 2]]) -> f64 {
    let next = |i: usize| p[(i + 1) % p.len()];
    let sum = (0..p.len()).map(|i| p[i][0] * next(i)[1] - next(i)[0] * p[i][1]);
    0.5 * sum.sum::<f64>()
}
/// A convex plate with a chamfer, unless next to nothing is left of it.
fn stone(mat: &str, p: &[[f64; 2]], y: [f64; 2], cut: f64) -> String {
    if p.len() < 3 || area(p) < 0.0015 {
        String::new()
    } else if cut > 0. {
        facet(mat, p, y, cut)
    } else {
        plate(mat, p, y)
    }
}
/// The outline moved inwards by `d`, if something is left.
fn smaller(p: &[[f64; 2]], d: f64) -> Option<Vec<[f64; 2]>> {
    if p.len() < 3 {
        return None;
    }
    let q = super::underworld::inset(p, &vec![d; p.len()]);
    // Each edge keeps its direction as long as there is room.
    let n = p.len();
    let fits = (0..n).all(|i| {
        let j = (i + 1) % n;
        let [a, b] = [&*p, &q].map(|p| [p[j][0] - p[i][0], p[j][1] - p[i][1]]);
        a[0] * b[0] + a[1] * b[1] > 0.
    });
    (fits && area(&q) > 0.004).then_some(q)
}
/// Bars along the edges of an outline.
fn rim(mat: &str, p: &[[f64; 2]], w: f64, y: [f64; 2], cut: f64) -> String {
    let Some(q) = smaller(p, w) else {
        return String::new();
    };
    let one = |i: usize| {
        let j = (i + 1) % p.len();
        stone(mat, &[p[i], p[j], q[j], q[i]], y, cut)
    };
    (0..p.len()).map(one).collect()
}
fn middle(p: &[[f64; 2]]) -> [f64; 2] {
    [0, 1].map(|k| p.iter().map(|p| p[k]).sum::<f64>() / p.len() as f64)
}

impl Kit<'_> {
    /// Courses of three tones between pale corner stones.
    pub(super) fn stone_side(&self, d: &Side) -> String {
        let [trim, a, b, c] = ["Trim", "HouseStone", "HousePale", "HouseDark"].map(|r| self.mat(r));
        let fields = d.fields(9.);
        let mut s = d.band(&trim, [0., STRING], [OUT, DEEP], 0.012);
        s += &d.plinth(&c, 0.2, [-0.024, DEEP], 0.014);
        for f in &fields {
            let x = d.clear(f, 0.);
            s += &d.stones(&[&a, &b, &a, &c], x, 0.2, [0.52, 0.26], [FACE, DEEP]);
        }
        s
    }

    /// Pointed blind arches between flat buttresses.
    pub(super) fn castle_side(&self, d: &Side) -> String {
        let [wall, stone, trim] = ["Wall", "Stone", "Trim"].map(|r| self.mat(r));
        let half = 0.07;
        let fields = d.fields(0.85);
        let mut s = d.band(&trim, [0., STRING], [OUT, DEEP], 0.016);
        for f in &fields {
            if f.toe {
                let mats = [&*wall, &wall, &stone];
                s += &d.stones(&mats, f.x, 0., [0.46, 0.24], [FACE, DEEP]);
                continue;
            }
            let x = d.clear(f, half);
            let o = d.hole("pointed", x, 0.05);
            let n = self.q.pick(4, 6, 8);
            s += &d.arch(&wall, x, o, n, [FACE, DEEP]);
            s += &d.stones(
                &[&wall, &stone, &wall],
                x,
                0.,
                [0.42, 0.24],
                [0.06, DEEP + 0.01],
            );
            let ring: Vec<_> = o
                .path(n, -0.004)
                .into_iter()
                .zip(o.path(n, 0.045))
                .collect();
            let rings: Vec<_> = ring
                .iter()
                .map(|([x, z], [u, w])| {
                    vec![
                        [*x, 0.012, *z],
                        [*u, -0.022, *w],
                        [*u, 0.02, *w],
                        [*x, 0.05, *z],
                    ]
                })
                .collect();
            s += &loft(&trim, &rings);
        }
        for [a, b] in d.posts(&fields, half) {
            let top = d.at(a).min(d.at(b)) - BEHIND;
            s += &hewn(&trim, [a, -0.03, 0.], [b, DEEP, 0.18], 0.014);
            s += &hewn(
                &stone,
                [a + 0.008, -0.018, 0.17],
                [b - 0.008, DEEP, top],
                0.012,
            );
        }
        s
    }

    /// Framed panels with gilded bosses between pilasters.
    pub(super) fn temple_side(&self, d: &Side) -> String {
        let [wall, trim, blue, gold] = ["Wall", "Trim", "Coffer", "Gold"].map(|r| self.mat(r));
        let (half, foot) = (0.075, 0.18);
        let fields = d.fields(1.);
        let mut s = d.band(&trim, [0., 0.13], [OUT, DEEP], 0.012);
        s += &d.band(&trim, [-0.12, STRING], [-0.018, DEEP], 0.);
        s += &d.plinth(&trim, foot, [-0.03, DEEP], 0.014);
        for f in &fields {
            let x = d.clear(f, if f.toe { 0. } else { half });
            s += &stone(&wall, &d.cell(x, [0., 9.], BEHIND), [0.03, DEEP], 0.);
            let Some(p) = smaller(&d.cell(x, [foot, 9.], STRING), 0.06) else {
                continue;
            };
            s += &rim(&trim, &p, 0.04, [-0.006, 0.05], 0.012);
            let Some(q) = smaller(&p, 0.05) else {
                continue;
            };
            s += &stone(&blue, &q, [0.018, 0.05], 0.);
            let [x, z] = middle(&q);
            let r = if f.toe { 0.045 } else { 0.075 };
            for (mat, k, y) in [(&trim, 1.45, 0.012), (&gold, 1., -0.004)] {
                let line = [
                    [0.004, 0.],
                    [k * r, 0.],
                    [0.8 * k * r, 0.02],
                    [0.004, 0.026],
                ];
                let dish = lathe(mat, [0.; 3], &line, self.q.pick(8, 12, 16));
                let at = show([x, y + 0.02, z]);
                s += &dish.replace('\n', &format!(" rot=90,0,0 at={at}\n"));
            }
        }
        for [a, b] in d.posts(&fields, half) {
            let top = d.at(a).min(d.at(b)) - STRING;
            s += &block(
                &trim,
                [a + 0.012, -0.02, foot - 0.02],
                [b - 0.012, DEEP, top + 0.02],
            );
            for (z, h, k) in [
                (foot, 0.05, 0.),
                (top - 0.09, 0.035, 0.006),
                (top - 0.055, 0.055, 0.),
            ] {
                s += &block(&trim, [a + k, OUT + 0.004 + k, z], [b - k, DEEP, z + h]);
            }
            let top = d.at(a).max(d.at(b)) - BEHIND;
            let cap = d.cell([a + 0.02, b - 0.02], [foot, top], BEHIND);
            s += &stone(&trim, &cap, [-0.012, DEEP], 0.);
        }
        s
    }

    /// A steel channel on posts, with folded sheet metal behind braces.
    pub(super) fn industrial_side(&self, d: &Side) -> String {
        let [steel, frame, deck, paint] = ["Steel", "Frame", "Deck", "Paint"].map(|r| self.mat(r));
        let half = 0.045;
        let fields = d.fields(1.1);
        let mut s = d.band(&steel, [-0.03, STRING - 0.03], [-0.014, DEEP], 0.);
        s += &d.band(&paint, [0., 0.035], [OUT, DEEP], 0.);
        s += &d.band(&steel, [0.035 - STRING, STRING], [OUT, DEEP], 0.);
        s += &d.plinth(&frame, 0.12, [-0.02, DEEP], 0.);
        for f in &fields {
            let x = d.clear(f, if f.toe { 0. } else { half });
            s += &stone(&frame, &d.cell(x, [0.1, 9.], BEHIND), [0.06, DEEP], 0.);
            // One fold after the other, each with slanted flanks.
            let n = ((x[1] - x[0]) / 0.15).round().max(1.);
            let w = (x[1] - x[0]) / n;
            for i in 0..n as usize {
                let a = x[0] + (i as f64 + 0.12) * w;
                s += &stone(
                    &deck,
                    &d.cell([a, a + 0.76 * w], [0.1, 9.], BEHIND),
                    [0.026, 0.07],
                    0.022,
                );
            }
            if f.toe {
                continue;
            }
            let z = [0.16, d.at(x[0]).min(d.at(x[1])) - STRING - 0.04];
            for (a, b, y) in [(x[0], x[1], 0.004), (x[1], x[0], 0.016)] {
                s += &beam(&steel, [a, y, z[0]], [b, y, z[1]], 0.045, 0.014);
            }
            let mid = [0.5 * (x[0] + x[1]), 0.5 * (z[0] + z[1])];
            s += &plate(&steel, &lozenge(mid, [0.09, 0.09]), [-0.008, 0.024]);
        }
        for [a, b] in d.posts(&fields, half) {
            s += &stone(&steel, &d.cell([a, b], [0., 9.], BEHIND), [-0.02, DEEP], 0.);
            s += &block(&frame, [a - 0.02, -0.026, 0.], [b + 0.02, DEEP, 0.03]);
        }
        s
    }

    /// Upright boards between posts, with a rail across the high fields.
    pub(super) fn timber_side(&self, d: &Side) -> String {
        let [oak, plank, board] = ["Post", "Plank", "Board"].map(|r| self.mat(r));
        let half = 0.05;
        let fields = d.fields(1.);
        let mut s = d.band(&oak, [0.04, STRING], [OUT, DEEP], 0.01);
        s += &d.plinth(&oak, 0.13, [-0.026, DEEP], 0.01);
        for f in &fields {
            let x = d.clear(f, if f.toe { 0. } else { half });
            let n = ((x[1] - x[0]) / 0.17).round().max(1.);
            let w = (x[1] - x[0]) / n;
            for i in 0..n as usize {
                let a = x[0] + i as f64 * w;
                let cell = d.cell([a + 0.003, a + w - 0.003], [0.1, 9.], BEHIND);
                let mat = if i % 3 == 1 { &board } else { &plank };
                let y = 0.03 + 0.004 * (i * 2 % 3) as f64;
                s += &stone(mat, &cell, [y, DEEP], 0.01);
            }
            let top = d.at(x[0]).min(d.at(x[1])) - STRING;
            if top > 1.4 && !f.toe {
                s += &block(&oak, [x[0], -0.008, 1.05], [x[1], 0.06, 1.15]);
            }
        }
        for [a, b] in d.posts(&fields, half) {
            let cell = d.cell([a, b], [0.1, 9.], BEHIND);
            s += &stone(&oak, &cell, [-0.02, DEEP], 0.01);
        }
        s
    }

    /// Slender pointed arches on stems, a leaf in each.
    pub(super) fn elven_side(&self, d: &Side) -> String {
        let [wall, trim, shell, leaf, gold] =
            ["Wall", "Trim", "Shell", "Leaf", "Gold"].map(|r| self.mat(r));
        let fields = d.fields(0.62);
        let n = self.q.pick(4, 6, 8);
        let mut s = d.band(&trim, [0., 0.15], [OUT, DEEP], 0.02);
        s += &d.plinth(&trim, 0.12, [-0.028, DEEP], 0.02);
        for f in &fields {
            if f.toe {
                s += &stone(&wall, &d.cell(f.x, [0., 9.], 0.12), [FACE, DEEP], 0.);
                if let Some(p) = smaller(&d.cell(f.x, [0.12, 9.], 0.15), 0.05) {
                    s += &rim(&trim, &p, 0.022, [-0.022, 0.02], 0.008);
                    // A leaf that lies along the slope.
                    let [x, z] = middle(&p);
                    let up = if d.at(f.x[0]) < d.at(f.x[1]) { 1. } else { -1. };
                    let [a, b] = [-0.13, 0.17].map(|t| [x + up * t, -0.014, z + 0.55 * t]);
                    s += &foliage(&leaf, a, b, 0.09);
                }
                continue;
            }
            let x = d.clear(f, 0.);
            let o = d.hole("pointed", x, 0.055);
            s += &d.arch(&wall, x, o, n, [FACE, DEEP]);
            s += &stone(
                &shell,
                &d.cell(x, [0., 9.], BEHIND),
                [0.075, DEEP + 0.01],
                0.,
            );
            let line: Vec<_> = o
                .path(n, 0.012)
                .into_iter()
                .map(|[x, z]| ([x, -0.006, z], 0.02))
                .collect();
            s += &tube(&trim, &line, 6);
            let (x, top) = (o.mid, o.top());
            let bud = format!(
                "  orb {gold} {} 0.018,0.014,0.034 sides=8\n",
                show([x, -0.016, top + 0.03])
            );
            s += &bud;
            // A stem with a leaf at its end and one on either side.
            let z = [0.12, 0.62 * top];
            s += &tube(
                &trim,
                &[([x, 0.06, z[0]], 0.012), ([x, 0.06, z[1]], 0.007)],
                5,
            );
            s += &foliage(
                &leaf,
                [x, 0.058, z[1] - 0.02],
                [x, 0.058, z[1] + 0.2 * top],
                0.5 * o.half,
            );
            for side in [-1., 1.] {
                let from = [x, 0.058, 0.6 * z[1]];
                let to = [x + side * 0.62 * o.half, 0.058, 0.6 * z[1] + 0.8 * o.half];
                s += &foliage(&leaf, from, to, 0.34 * o.half);
            }
        }
        s
    }

    /// Hewn piers, openings with stepped heads and a ribbon of bronze.
    pub(super) fn dwarven_side(&self, d: &Side) -> String {
        let [wall, dark, trim, bronze, ember] =
            ["Wall", "Stone", "Trim", "Bronze", "Ember"].map(|r| self.mat(r));
        let half = 0.09;
        let fields = d.fields(1.05);
        let mut s = d.band(&trim, [0., STRING], [-0.026, DEEP], 0.016);
        s += &d.band(&bronze, [-0.07, 0.12], [OUT, 0.], 0.);
        s += &d.plinth(&trim, 0.2, [-0.026, DEEP], 0.02);
        for f in &fields {
            if f.toe {
                s += &d.stones(&[&wall, &wall, &dark], f.x, 0.2, [0.5, 0.26], [FACE, DEEP]);
                continue;
            }
            let x = d.clear(f, half);
            let top = d.at(x[0]).min(d.at(x[1])) - STRING - 0.05;
            let rise = (0.14 * top).min(0.16);
            // Three stones on each side carry the head.
            let head = d.cell(x, [top - 0.01, 9.], BEHIND);
            s += &stone(&trim, &head, [FACE, DEEP], 0.012);
            let w = x[1] - x[0];
            for (k, share) in [(1., 0.26), (2., 0.13)] {
                let z = [top - k * rise + 0.004, top - (k - 1.) * rise];
                for [a, b] in [[x[0], x[0] + share * w], [x[1] - share * w, x[1]]] {
                    s += &hewn(&trim, [a, FACE + 0.006 * k, z[0]], [b, DEEP, z[1]], 0.012);
                }
            }
            let mid = 0.5 * (x[0] + x[1]);
            let free = [0.2, top - 2. * rise];
            let n = ((free[1] - free[0]) / 0.42).round().max(1.);
            let h = (free[1] - free[0]) / n;
            for i in 0..n as usize {
                let at = [mid, free[0] + (i as f64 + 0.5) * h];
                let a = [0.26 * w, 0.42 * h];
                s += &rim(&bronze, &lozenge(at, a), 0.028, [0.055, DEEP + 0.01], 0.008);
                s += &facet(
                    &ember,
                    &lozenge(at, a.map(|v| 0.45 * v)),
                    [0.06, DEEP + 0.01],
                    0.012,
                );
            }
        }
        for [a, b] in d.posts(&fields, half) {
            let top = d.at(a).min(d.at(b)) - BEHIND;
            let n = ((top - 0.2) / 0.42).round().max(1.);
            let h = (top - 0.2) / n;
            for i in 0..n as usize {
                let z = [i, i + 1].map(|i| 0.2 + i as f64 * h);
                let k = 0.008 * (i % 2) as f64;
                s += &hewn(&dark, [a + k, k - 0.022, z[0]], [b - k, DEEP, z[1]], 0.018);
            }
            // The corner left below a rising string.
            s += &stone(
                &dark,
                &d.cell([a, b], [top - 0.05, 9.], BEHIND),
                [0., DEEP],
                0.,
            );
        }
        s
    }

    /// Niches with tiles below a frieze of small lozenges.
    pub(super) fn desert_side(&self, d: &Side) -> String {
        let [wall, trim, clay, tile, blue] =
            ["Wall", "Trim", "Clay", "Tile", "Blue"].map(|r| self.mat(r));
        let fields = d.fields(0.9);
        let n = self.q.pick(4, 7, 10);
        let mut s = d.band(&blue, [0., STRING], [-0.018, DEEP], 0.);
        for z in [[0., 0.035], [0.035 - STRING, STRING]] {
            s += &d.band(&trim, z, [OUT, DEEP], 0.008);
        }
        for p in d.0.windows(2) {
            let ([a, za], [b, zb]) = (p[0], p[1]);
            let long = (b - a).hypot(zb - za);
            let m = (long / 0.17).round().max(1.);
            for i in 0..m as usize {
                let t = (i as f64 + 0.5) / m;
                let at = [a + t * (b - a), za + t * (zb - za) - 0.5 * STRING];
                if at[1] < 0.07 {
                    continue;
                }
                // The lozenge lies along the line.
                let [u, v] = [(b - a) / long, (zb - za) / long];
                let line = [[-0.07, 0.], [0., -0.05], [0.07, 0.], [0., 0.05]]
                    .map(|[x, z]| [at[0] + x * u - z * v, at[1] + x * v + z * u]);
                let mat = if i % 2 == 0 { &tile } else { &trim };
                s += &facet(mat, &line, [-0.028, 0.], 0.006);
            }
        }
        s += &d.plinth(&clay, 0.14, [-0.026, DEEP], 0.012);
        for f in &fields {
            if f.toe {
                s += &stone(&wall, &d.cell(f.x, [0., 9.], BEHIND), [FACE, DEEP], 0.);
                if let Some(p) = smaller(&d.cell(f.x, [0.14, 9.], STRING), 0.05) {
                    s += &rim(&trim, &p, 0.03, [-0.02, 0.02], 0.008);
                    if let Some(q) = smaller(&p, 0.028) {
                        s += &stone(&tile, &q, [-0.012, 0.02], 0.);
                    }
                }
                continue;
            }
            let x = d.clear(f, 0.);
            let mut o = d.hole("pointed", x, 0.12);
            o.point = 0.45;
            s += &d.arch(&wall, x, o, n, [FACE, DEEP]);
            s += &self.frame(&trim, o, -0.006, 0.05, [-0.024, 0.03]);
            let y = [0.08, DEEP + 0.01];
            s += &plate(&blue, &o.path(n, 0.004), y);
            // Lozenges in rows, the outer ones cut by the frame.
            let r = o.half / 2.;
            let rows = ((o.spring - 0.14) / (2. * r)).round().max(1.);
            let h = (o.spring - 0.14) / rows / 2.;
            for k in 0..rows as usize {
                let z = 0.14 + (2 * k + 1) as f64 * h;
                for i in [-1., 1.] {
                    let at = [o.mid + i * r, z];
                    s += &facet(
                        &tile,
                        &lozenge(at, [0.86 * r, 0.86 * h]),
                        [0.066, 0.09],
                        0.01,
                    );
                    s += &facet(
                        &trim,
                        &lozenge(at, [0.34 * r, 0.34 * h]),
                        [0.058, 0.09],
                        0.008,
                    );
                }
            }
            let at = [o.mid, o.spring + 0.36 * o.rise];
            s += &facet(
                &tile,
                &lozenge(at, [0.5 * o.half, 0.4 * o.rise]),
                [0.066, 0.09],
                0.01,
            );
            s += &facet(
                &trim,
                &lozenge(at, [0.2 * o.half, 0.16 * o.rise]),
                [0.058, 0.09],
                0.008,
            );
        }
        s
    }

    /// Plates with open joints, and a line of light below the steps.
    pub(super) fn station_side(&self, d: &Side) -> String {
        let [panel, shade, frame, accent, light] =
            ["Panel", "Shade", "Frame", "Accent", "Light"].map(|r| self.mat(r));
        let fields = d.fields(1.);
        // The cheeks beside the steps are broad.
        let drop = STRING + 0.1;
        let mut s = d.band(&panel, [0., 0.24], [OUT, DEEP], 0.012);
        s += &d.band(&frame, [-0.22, drop], [0.03, DEEP], 0.);
        s += &d.band(&light, [-0.25, 0.275], [0.01, 0.04], 0.);
        s += &d.plinth(&frame, 0.12, [0.01, DEEP], 0.);
        for (i, f) in fields.iter().enumerate() {
            let x = d.clear(f, 0.);
            s += &stone(&frame, &d.cell(x, [0.1, 9.], BEHIND), [0.05, DEEP], 0.);
            let x = [x[0] + 0.012, x[1] - 0.012];
            let top = d.at(x[0]).max(d.at(x[1])) - drop;
            let low = d.at(x[0]).min(d.at(x[1])) - drop;
            // Tall fields have a narrow plate above the floor.
            let cut = if low > 0.9 { 0.56 } else { 0.13 };
            if low > 0.9 {
                let mat = if i % 3 == 0 { &accent } else { &shade };
                s += &stone(
                    mat,
                    &d.cell(x, [0.13, cut - 0.02], drop),
                    [0.004, 0.06],
                    0.018,
                );
                // Slots for the air.
                let mid = 0.5 * (x[0] + x[1]);
                for k in 0..3 {
                    let z = 0.25 + 0.07 * k as f64;
                    let w = 0.3 * (x[1] - x[0]);
                    s += &block(&frame, [mid - w, -0.002, z], [mid + w, 0.02, z + 0.025]);
                }
            }
            let p = d.cell(x, [cut, top.max(cut)], drop);
            s += &stone(&panel, &p, [-0.012, 0.06], 0.024);
            if let Some(q) = smaller(&p, 0.09).filter(|_| !f.toe) {
                s += &rim(&shade, &q, 0.018, [-0.018, 0.], 0.);
            }
        }
        s
    }

    /// Level boards between round poles below a carved string.
    pub(super) fn nordic_side(&self, d: &Side) -> String {
        let [wall, wood, carve, red, blue] =
            ["Wall", "Post", "Carve", "Red", "Blue"].map(|r| self.mat(r));
        let half = 0.065;
        let fields = d.fields(1.1);
        let mut s = d.band(&carve, [0.03, STRING], [-0.02, DEEP], 0.012);
        s += &d.plinth(&wood, 0.14, [-0.026, DEEP], 0.014);
        // Two ribbons that weave along the string.
        let [a, b] = d.ends();
        let n = ((b - a) / 0.34).round().max(2.) as usize;
        let k = self.q.pick(4, 6, 8);
        for side in [-1., 1.] {
            let rings: Vec<Vec<_>> = (0..=n * k)
                .map(|i| {
                    let u = a + (b - a) * i as f64 / (n * k) as f64;
                    let (p, q) = libm::sincos(std::f64::consts::PI * i as f64 / k as f64);
                    let z = d.at(u) - 0.085 + side * 0.05 * p;
                    let y = -0.022 + side * 0.004 * q;
                    [[y, -0.015], [y, 0.015], [0., 0.015], [0., -0.015]]
                        .map(|[y, w]| [u, y, z + w])
                        .to_vec()
                })
                .filter(|r: &Vec<[f64; 3]>| r[0][2] > 0.02)
                .collect();
            if rings.len() > 1 {
                s += &loft(&wood, &rings);
            }
        }
        for f in &fields {
            let x = d.clear(f, if f.toe { 0. } else { half });
            let top = d.at(x[0]).max(d.at(x[1])) - BEHIND;
            let rows = ((top - 0.12) / 0.2).round().max(1.);
            let h = (top - 0.12) / rows;
            for k in 0..rows as usize {
                let z = [k, k + 1].map(|k| 0.12 + k as f64 * h);
                let cell = d.cell(x, [z[0] + 0.003, z[1] - 0.003], BEHIND);
                s += &stone(&wall, &cell, [0.024, DEEP], 0.016);
            }
        }
        for (i, [a, b]) in d.posts(&fields, half).into_iter().enumerate() {
            let x = 0.5 * (a + b);
            let top = d.at(a).max(d.at(b)) - 0.1;
            s += &cylinder(&wood, [x, 0.036, 0.5 * top], half, top, 10, "");
            for z in [0.2, 0.3] {
                let ring = [[0.05, 0.], [0.07, 0.012], [0.07, 0.038], [0.05, 0.05]];
                s += &lathe(&carve, [x, 0.036, z], &ring, 10);
            }
            let boss = [x, -0.014, d.at(x) - 0.085];
            let mat = if i % 2 == 0 { &red } else { &blue };
            s += &cylinder(mat, boss, 0.06, 0.036, 10, " angle=90,0,0");
        }
        s
    }

    /// Ribs of bone that grow out of the floor, with embers behind them.
    pub(super) fn underworld_side(&self, d: &Side) -> String {
        let [wall, dark, bone, thorn, core] =
            ["Wall", "Stone", "Bone", "Thorn", "Core"].map(|r| self.mat(r));
        let fields = d.fields(1.05);
        let k = self.q.pick(4, 6, 9);
        let mut s = d.band(&bone, [0., 0.075], [OUT, DEEP], 0.02);
        s += &d.band(&dark, [-0.07, STRING], [-0.01, DEEP], 0.02);
        for f in &fields {
            if f.toe {
                s += &d.stones(&[&wall, &dark], f.x, 0., [0.44, 0.27], [FACE, DEEP]);
                continue;
            }
            let x = f.x;
            let low = d.at(x[0]).min(d.at(x[1])) - STRING;
            // Broken slabs behind the ribs leave a crack between them.
            let mid = 0.5 * (x[0] + x[1]);
            for (a, b, i) in [(x[0], mid, 0), (mid, x[1], 1)] {
                let high = d.at(a).max(d.at(b)) - BEHIND;
                let n = (high / 0.6).round().max(2.) as usize;
                for j in 0..n {
                    let z = [j, j + 1].map(|j| high * j as f64 / n as f64);
                    let lean = |j: usize| 0.035 * ((2 * j % 3) as f64 - 1.);
                    let edge = |x: f64, j: usize| if x == mid { x + lean(j) } else { x };
                    let p = [
                        [edge(a, j) + 0.008, z[0] + 0.006],
                        [edge(b, j) - 0.008, z[0] + 0.006],
                        [edge(b, j + 1) - 0.008, z[1] - 0.006],
                        [edge(a, j + 1) + 0.008, z[1] - 0.006],
                    ];
                    let mat = if (i + j) % 3 == 0 { &dark } else { &wall };
                    let y = 0.05 + 0.01 * ((i + 2 * j) % 3) as f64;
                    s += &stone(mat, &d.below(&p, BEHIND), [y, DEEP], 0.016);
                }
            }
            s += &block(
                &core,
                [mid - 0.06, 0.088, 0.03],
                [mid + 0.06, DEEP + 0.004, low],
            );
            // Two ribs bend towards each other and carry the string.
            for side in [-1., 1.] {
                for (from, to, r) in [(0.92, 0.5, 0.034), (0.5, 0.12, 0.024)] {
                    let half = 0.5 * (x[1] - x[0]);
                    let top = mid + side * to * half;
                    let line: Vec<_> = (0..=k)
                        .map(|i| {
                            let v = i as f64 / k as f64;
                            let bow = libm::sin(0.5 * std::f64::consts::PI * v);
                            let u = mid
                                + side
                                    * half
                                    * (from + (to - from) * (1. - (1. - bow * bow).sqrt()));
                            let z = (d.at(top) - 0.16) * bow;
                            ([u, 0.012, z], r * (1.15 - 0.45 * v))
                        })
                        .collect();
                    s += &tube(&bone, &line, 6);
                }
            }
        }
        for [a, b] in d.posts(&fields, 0.05) {
            let x = 0.5 * (a + b);
            let top = d.at(a).min(d.at(b)) - BEHIND;
            // A shard with its point on the string.
            let ring = |w: f64, y: f64, z: f64| {
                [
                    [-w, DEEP],
                    [-0.6 * w, y + 0.03],
                    [0.2 * w, y],
                    [w, y + 0.04],
                    [w, DEEP],
                ]
                .map(|[u, y]| [x + u, y, z])
                .to_vec()
            };
            s += &loft(
                &thorn,
                &[
                    ring(0.05, -0.03, 0.),
                    ring(0.042, -0.024, 0.6 * top),
                    ring(0.03, -0.012, top),
                ],
            );
        }
        s
    }
}
/// A leaf that lies flat on its ground.
fn foliage(mat: &str, a: [f64; 3], b: [f64; 3], w: f64) -> String {
    format!(
        "  leaf {mat} {} {} {} normal=0,-1,0\n",
        show(a),
        show(b),
        neat(w)
    )
}
