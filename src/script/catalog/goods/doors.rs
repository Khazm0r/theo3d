//! Doors and gates: a casing in the opening and one or two leaves that turn
//! or slide. A leaf is drawn from its hinge along X, closed, with its front
//! at Y 0. It opens towards -Y, so nothing behind its front is ever in its way.
use super::stores::{
    FRONT, bar, braid, hewn, lozenge, mats, panel, ribbon, smooth, stud, tile, tone, tube, wreath,
};
use super::*;

type Point = [f64; 3];
type Flat = [f64; 2];

/// How far the casing stands into the opening.
pub(in super::super) const LINING: f64 = 0.035;
/// Between a leaf and what is around it.
const GAP: f64 = 0.005;
/// The casing reaches so far into the wall.
pub(in super::super) const SUNK: f64 = 0.03;
/// Free passages from here on get two leaves.
const TWO: f64 = 1.45;

/// The outline of an opening: half its width, then the height at which the
/// arch starts and how far it rises. It is centred at X 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in super::super) struct Arch {
    pub half: f64,
    pub spring: f64,
    pub rise: f64,
    pub point: f64,
}
impl Arch {
    /// Height of the opening at `x` when its outline moves inwards by `off`.
    pub fn top(&self, x: f64, off: f64) -> f64 {
        if self.rise <= 0. {
            return self.spring - off;
        }
        let p = self.point;
        let c = ((x.abs() / (self.half - off) + p) / (1. + p)).min(1.);
        let end = (1. - (p / (1. + p)).powi(2)).sqrt();
        self.spring + (1. - c * c).max(0.).sqrt() / end * (self.rise - off)
    }
    /// Whether a point lies in the opening, moved inwards by `off`.
    pub fn holds(&self, [x, z]: Flat, off: f64) -> bool {
        x.abs() < self.half - off && z < self.top(x, off)
    }
    /// From the floor over the arch and down again, `off` further inside.
    fn path(&self, off: f64, low: f64, n: usize) -> Vec<Flat> {
        let a = self.half - off;
        let mut list = vec![[-a, low]];
        if self.rise <= 0. {
            list.extend([[-a, self.spring - off], [a, self.spring - off]]);
        } else {
            let p = self.point;
            let end = libm::acos(p / (1. + p));
            list.extend((0..=2 * n).map(|i| {
                let t = i as f64 / n as f64 - 1.;
                let angle = (1. - t.abs()) * end;
                let x = (1. + p) * libm::cos(angle) - p;
                let z = libm::sin(angle) / libm::sin(end) * (self.rise - off);
                [if t < 0. { -x } else { x } * a, self.spring + z]
            }));
        }
        list.push([a, low]);
        list
    }
}

/// What a door has to fit into.
#[derive(Clone, Copy, Debug)]
pub(in super::super) struct Make {
    pub arch: Arch,
    /// Lower edge above the floor.
    pub low: f64,
    /// Above this height the arch is filled and stands still.
    pub cut: Option<f64>,
    /// A single leaf hangs at -X.
    pub left: bool,
    pub angle: f64,
    /// The leaves disappear in the wall.
    pub slide: bool,
    /// How far the casing reaches into the wall.
    pub sunk: f64,
    /// Back of the casing. Its front is that of the leaves.
    pub deep: f64,
}
impl Make {
    pub fn double(&self) -> bool {
        self.slide || 2. * (self.arch.half - LINING) >= TWO
    }
    /// Length of one leaf.
    pub fn leaf(&self) -> f64 {
        let all = 2. * (self.arch.half - LINING);
        if self.double() {
            0.5 * all - 1.5 * GAP
        } else {
            all - 2. * GAP
        }
    }
}
/// How thick the leaves of a style are.
pub(in super::super) fn thick(style: &str, leaf: f64) -> f64 {
    let base = match style {
        "castle" | "dwarven" | "underworld" => 0.07,
        "temple" | "nordic" | "desert" => 0.06,
        "station" => 0.08,
        _ => 0.05,
    };
    // A great gate needs more than a cottage door.
    base * (0.75 + 0.25 * leaf).clamp(1., 1.8)
}

/// One leaf, from its hinge at U 0 to its free edge.
struct Leaf<'a> {
    w: f64,
    t: f64,
    low: f64,
    /// Upper edge, which may follow an arch.
    top: &'a dyn Fn(f64) -> f64,
    /// Where that edge is lowest.
    h: f64,
    flat: bool,
    step: f64,
}
impl Leaf<'_> {
    /// The part between two uprights and two heights, below the arch by `d`.
    fn part(&self, [a, b]: Flat, [z0, z1]: Flat, d: f64) -> Vec<Flat> {
        let n = if self.flat {
            1
        } else {
            ((b - a) / self.step).ceil().max(1.) as usize
        };
        let mut line = vec![[a, z0], [b, z0]];
        line.extend((0..=n).rev().filter_map(|i| {
            let u = a + (b - a) * i as f64 / n as f64;
            let z = ((self.top)(u) - d).min(z1);
            (z > z0 + 1e-3).then_some([u, z])
        }));
        line.dedup_by(|p, q| (p[0] - q[0]).hypot(p[1] - q[1]) < 1e-6);
        // Points on a straight line only cost triangles.
        let flat = |p: Flat, q: Flat, r: Flat| {
            ((q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])).abs() < 1e-7
        };
        let mut i = 1;
        while i + 1 < line.len() {
            if flat(line[i - 1], line[i], line[i + 1]) {
                line.remove(i);
            } else {
                i += 1;
            }
        }
        line
    }
    /// The whole leaf, smaller by `d` on every side.
    fn whole(&self, d: f64) -> Vec<Flat> {
        self.part([d, self.w - d], [self.low + d, f64::MAX], d)
    }
    /// From `into` below a face to `out` before it. The front is side 0.
    fn face(&self, side: usize, into: f64, out: f64) -> Flat {
        if side == 0 {
            [-out, into]
        } else {
            [self.t - into, self.t + out]
        }
    }
    /// A way to lay ribbons on a face.
    fn on(&self, side: usize) -> impl Fn(f64, f64, f64) -> Point {
        let t = self.t;
        move |u, z, out| [u, if side == 0 { -out } else { t + out }, z]
    }
    /// Heights of things that repeat, as shares of the straight part.
    fn at(&self, share: f64) -> f64 {
        self.low + share * (self.h - self.low)
    }
    /// The hand of a person, or the middle of a low gate.
    fn hand(&self) -> f64 {
        (self.low + 1.04).min(self.at(0.55))
    }
}
/// A convex plate in X and Z with cut edges on both sides.
fn slab(q: Quality, mat: &str, line: &[Flat], [a, b]: Flat, cut: f64) -> String {
    let c = cut.min(0.3 * (b - a));
    if line.len() < 3 {
        return String::new();
    }
    if q == Quality::Blockout || c < 0.0012 {
        return plate(mat, line, [a, b]);
    }
    let inner = super::stores::inset(line, c);
    let ring = |line: &[Flat], y: f64| line.iter().map(|[x, z]| [*x, y, *z]).collect();
    let rings = [
        ring(&inner, a),
        ring(line, a + c),
        ring(line, b - c),
        ring(&inner, b),
    ];
    super::stores::loft(mat, &rings)
}
/// A band on a face around a convex outline.
fn border(mat: &str, l: &Leaf<'_>, side: usize, d: f64, width: f64, out: f64) -> String {
    let line = l.whole(d + 0.5 * width);
    ribbon(mat, &line, width, [-0.004, out], true, &l.on(side))
}
/// A round nail on a face.
fn nail(mat: &str, l: &Leaf<'_>, side: usize, [u, z]: Flat, on: f64, r: f64, n: usize) -> String {
    let (y, way) = if side == 0 {
        (-on, FRONT)
    } else {
        (l.t + on, "-90,0,0")
    };
    let mut s = stud(mat, [u, y, z], way, r, 0.75 * r, n);
    if side == 1 {
        // `stud` only knows the front.
        s = stud(mat, [u, y + 0.125 * r, z], "", r, 0.75 * r, n)
            .replace(" angle=\n", &format!(" angle={way}\n"));
    }
    s
}

/// Upright boards that follow the arch.
fn planks(g: &mut Good, l: &Leaf<'_>, mats: &[&str], width: f64, y: Flat, d: f64) -> String {
    let all = l.w - 2. * d;
    let n = (all / width).round().max(2.) as usize;
    // Boards of a saw differ a little.
    let mut ends = vec![d];
    for i in 1..n {
        let off = g.rng.between(-0.12, 0.12) * all / n as f64;
        ends.push(d + all * i as f64 / n as f64 + off);
    }
    ends.push(l.w - d);
    let cut = g.q.pick(0., 0.004, 0.005);
    let list = ends.windows(2).enumerate();
    list.map(|(i, e)| {
        let gap = |edge: bool| if edge { 0. } else { 0.0012 };
        let u = [e[0] + gap(i == 0), e[1] - gap(i + 1 == n)];
        let foot = l.low
            + d
            + if g.q == Quality::Hero {
                g.rng.between(0., 0.004)
            } else {
                0.
            };
        let mat = mats[(i * 5 + g.variant) % mats.len()];
        slab(g.q, mat, &l.part(u, [foot, f64::MAX], d), y, cut)
    })
    .collect()
}
/// A long hinge across a leaf that ends in a spear, with nails.
fn hinge(g: &Good, mat: &str, l: &Leaf<'_>, side: usize, z: f64, long: f64, h: f64) -> String {
    let (u, y) = (long * l.w, l.face(side, 0.004, 0.007));
    let n = g.q.pick(3, 5, 8);
    let shaft = [
        [0.004, z - 0.5 * h],
        [u - 1.6 * h, z - 0.32 * h],
        [u - 1.6 * h, z + 0.32 * h],
        [0.004, z + 0.5 * h],
    ];
    let head = [
        [u - 1.62 * h, z - 0.3 * h],
        [u - 1.1 * h, z - 0.72 * h],
        [u, z],
        [u - 1.1 * h, z + 0.72 * h],
        [u - 1.62 * h, z + 0.3 * h],
    ];
    let mut s = slab(g.q, mat, &shaft, y, 0.002) + &slab(g.q, mat, &head, y, 0.002);
    let nails = g.q.pick(0, 3, ((u / 0.13) as usize).clamp(3, 8));
    for i in 0..nails {
        let at = 0.05 + (u - 1.1 * h - 0.05) * i as f64 / (nails - 1).max(1) as f64;
        s += &nail(mat, l, side, [at, z], 0.0065, (0.16 * h).max(0.008), n);
    }
    s
}
/// The eyes in which the leaf turns.
fn knuckles(g: &Good, mat: &str, heights: &[f64], h: f64) -> String {
    let r = (0.2 * h).clamp(0.008, 0.022);
    heights
        .iter()
        .map(|z| {
            cylinder(
                mat,
                [0.002, -0.4 * r, *z],
                r,
                1.5 * h,
                g.q.pick(5, 8, 12),
                "",
            )
        })
        .collect()
}
/// A ring on a round plate, on both faces.
fn rings(g: &Good, mat: &str, l: &Leaf<'_>, r: f64) -> String {
    let (u, z) = (l.w - (1.5 * r).max(0.09), l.hand());
    let n = g.q.pick(6, 10, 16);
    let mut s = String::new();
    for side in 0..2 {
        let on = l.on(side);
        let round = |r: f64, out: f64| -> Vec<Point> {
            (0..n)
                .map(|i| {
                    let (s, c) = libm::sincos(std::f64::consts::TAU * i as f64 / n as f64);
                    on(u + r * c, z + r * s, out)
                })
                .collect()
        };
        s += &super::stores::loft(
            mat,
            &[
                round(0.78 * r, -0.003),
                round(0.78 * r, 0.004),
                round(0.6 * r, 0.009),
                round(0.24 * r, 0.011),
                round(0.2 * r, 0.03),
                round(0.1 * r, 0.034),
            ],
        );
        let k = g.q.pick(4, 5, 8);
        let ring: Vec<Vec<Point>> = (0..n)
            .map(|i| {
                let (s, c) = libm::sincos(std::f64::consts::TAU * i as f64 / n as f64);
                (0..k)
                    .map(|j| {
                        let (v, w) = libm::sincos(std::f64::consts::TAU * j as f64 / k as f64);
                        let a = r * (1. + 0.11 * w);
                        let hang = 0.024 - 0.006 * (1. - c) + 0.11 * r * v;
                        on(u + a * s, z - 0.92 * r + a * c, hang)
                    })
                    .collect()
            })
            .collect();
        s += &wreath(mat, &ring);
    }
    s
}
/// A lever with its plate, on both faces.
fn lever(g: &Good, mat: &str, l: &Leaf<'_>) -> String {
    let (u, z) = (l.w - 0.07, l.hand());
    let mut s = String::new();
    for side in 0..2 {
        let y = l.face(side, 0.003, 0.007);
        s += &slab(
            g.q,
            mat,
            &tile([u - 0.024, u + 0.024], [z - 0.13, z + 0.07], 0.01),
            y,
            0.002,
        );
        let on = l.on(side);
        let at = |u: f64, z: f64, out: f64, r: f64| {
            let [a, b, c] = on(u, z, out);
            [a, b, c, r]
        };
        let line = [
            at(u, z, 0., 0.01),
            at(u, z, 0.04, 0.01),
            at(u - 0.03, z, 0.052, 0.01),
            at(u - 0.12, z - 0.004, 0.052, 0.008),
        ];
        s += &tube(mat, &smooth(&line, g.q.pick(1, 1, 3)), g.q.pick(4, 6, 10));
    }
    s
}
/// Boards across the back, with a brace that carries the free edge.
fn ledges(g: &mut Good, mat: &str, l: &Leaf<'_>, at: &[f64], h: f64, brace: bool) -> String {
    let y = l.face(1, 0.002, 0.026);
    let (a, b) = (0.035, l.w - 0.035);
    let cut = g.q.pick(0., 0.005, 0.007);
    let mut s: String = at
        .iter()
        .map(|z| {
            slab(
                g.q,
                mat,
                &tile([a, b], [z - 0.5 * h, z + 0.5 * h], 0.),
                y,
                cut,
            )
        })
        .collect();
    if brace {
        for z in at.windows(2) {
            let [lo, hi] = [z[0] + 0.5 * h + 0.002, z[1] - 0.5 * h - 0.002];
            let line = [
                [a + 0.03, lo],
                [a + 0.03 + 1.1 * h, lo],
                [b - 0.03, hi],
                [b - 0.03 - 1.1 * h, hi],
            ];
            s += &slab(g.q, mat, &line, [y[0], y[1] - 0.003], cut);
        }
    }
    if g.q == Quality::Hero {
        let iron = g.mat("Metal");
        for z in at {
            let n = (l.w / 0.17).round().max(2.) as usize;
            for i in 0..n {
                let u = a + (b - a) * (i as f64 + 0.5) / n as f64;
                let up = if i % 2 == 0 { 0.2 } else { -0.2 };
                s += &nail(&iron, l, 1, [u, z + up * h], 0.0255, 0.007, 5);
            }
        }
    }
    s
}
/// Upright and level frames of wood with thinner panels between them. The
/// last number of `rows` is the share of the height above the last rail.
fn panelled(
    g: &mut Good,
    l: &Leaf<'_>,
    [wood, across, inner]: [&str; 3],
    [cols, rows]: [usize; 2],
    [stile, rail]: Flat,
) -> (String, Vec<[Flat; 2]>) {
    let q = g.q;
    let y = [0., l.t];
    let thin = [0.22 * l.t, 0.78 * l.t];
    let cut = q.pick(0., 0.004, 0.006);
    let field = (l.w - stile) / cols as f64;
    let mut s = String::new();
    for i in 0..=cols {
        let u = i as f64 * field;
        s += &slab(
            q,
            wood,
            &l.part([u, u + stile], [l.low, f64::MAX], 0.),
            y,
            cut,
        );
    }
    let foot = 1.5 * rail;
    let room = l.h - l.low - foot - rail;
    let step = room / rows as f64;
    let mut fields = vec![];
    for c in 0..cols {
        let u = [c as f64 * field + stile, (c + 1) as f64 * field];
        // The rails end between the uprights.
        s += &slab(q, across, &l.part(u, [l.low, l.low + foot], 0.), y, cut);
        for r in 0..rows {
            let z = l.low + foot + r as f64 * step;
            let end = if r + 1 == rows { l.h } else { z + step };
            let top = end - rail;
            let last = r + 1 == rows;
            s += &slab(
                q,
                across,
                &l.part(u, [top, if last { f64::MAX } else { end }], 0.),
                y,
                cut,
            );
            let [a, b, c, d] = [u[0] - 0.008, u[1] + 0.008, z - 0.008, top + 0.008];
            s += &plate(inner, &tile([a, b], [c, d], 0.), thin);
            fields.push([u, [z, top]]);
        }
    }
    (s, fields)
}

/// The leaf of each style.
fn draw(g: &mut Good, l: &Leaf<'_>) -> String {
    let [wood, board, frame, metal] = mats(g, ["Wood", "Board", "Frame", "Metal"]);
    let q = g.q;
    if q == Quality::Blockout {
        let mat = if g.style == "industrial" {
            &frame
        } else {
            &wood
        };
        let hand = l.hand();
        let y = [-0.03, l.t + 0.03];
        return plate(mat, &l.whole(0.), [0., l.t])
            + &block(
                &metal,
                [l.w - 0.12, y[0], hand - 0.06],
                [l.w - 0.06, y[1], hand + 0.06],
            );
    }
    let big = (0.6 + 0.4 * l.w).clamp(0.9, 1.9);
    let sides = q.pick(4, 5, 8);
    let mut s = String::new();
    match g.style {
        "castle" => {
            let aged = tone(g, "DoorAged", "Wood", 0.82, 2);
            s += &planks(g, l, &[&wood, &aged], 0.2, [0., l.t], 0.);
            let h = 0.075 * big;
            let bands = if l.h > 2.9 {
                vec![l.at(0.1), l.at(0.37), l.at(0.64), l.at(0.91)]
            } else {
                vec![l.at(0.14), l.at(0.5), l.at(0.86)]
            };
            for z in &bands {
                for side in 0..2 {
                    s += &hinge(g, &metal, l, side, *z, 0.93, h);
                }
            }
            s += &knuckles(g, &metal, &bands, h);
            // Rows of nails between the bands.
            let step = q.pick(1., 0.24, 0.17) * big;
            for z in bands.windows(2) {
                let n = ((z[1] - z[0] - h) / step).floor().max(1.) as usize;
                let m = ((l.w - 0.12) / step).round().max(2.) as usize;
                for i in 0..n {
                    for k in 0..=m {
                        let u = 0.06 + (l.w - 0.12) * (k as f64 + 0.5 * (i % 2) as f64) / m as f64;
                        let at = [u, z[0] + (z[1] - z[0]) * (i + 1) as f64 / (n + 1) as f64];
                        if u < l.w - 0.03
                            && (at[1] - l.hand()).abs().max((u - l.w + 0.1).abs()) > 0.15
                        {
                            s += &nail(&metal, l, 0, at, 0., 0.013 * big, q.pick(3, 4, 6));
                        }
                    }
                }
            }
            s += &rings(g, &metal, l, 0.075 * big);
        }
        "temple" => {
            let rows = ((l.h - l.low) / 0.75).round().clamp(2., 5.) as usize;
            let dark = tone(g, "DoorField", "Wood", 0.8, 2);
            let cols = if l.w > 1.5 { 2 } else { 1 };
            let (body, fields) = panelled(
                g,
                l,
                [&wood, &board, &dark],
                [cols, rows],
                [0.11 * big, 0.12 * big],
            );
            s += &body;
            let k = 0.02 * big;
            for [u, z] in fields {
                let line = tile(
                    [u[0] + 0.5 * k, u[1] - 0.5 * k],
                    [z[0] + 0.5 * k, z[1] - 0.5 * k],
                    0.,
                );
                let mid = [0.5 * (u[0] + u[1]), 0.5 * (z[0] + z[1])];
                for side in 0..2 {
                    let place = l.on(side);
                    let deep = -0.22 * l.t;
                    s += &ribbon(&metal, &line, k, [deep - 0.004, deep + 0.012], true, &place);
                    // A rosette in the middle of each field.
                    let r = 0.24 * (u[1] - u[0]).min(z[1] - z[0]);
                    let n = q.pick(8, 16, 32);
                    let ring = |r: f64, out: f64, wave: f64| -> Vec<Point> {
                        (0..n)
                            .map(|i| {
                                let a = std::f64::consts::TAU * i as f64 / n as f64;
                                let r = r * (1. - wave * libm::sin(4. * a).abs());
                                let (s, c) = libm::sincos(a);
                                place(mid[0] + r * c, mid[1] + r * s, deep + out)
                            })
                            .collect()
                    };
                    s += &super::stores::loft(
                        &metal,
                        &[
                            ring(0.3 * r, -0.003, 0.),
                            ring(r, -0.003, 0.22),
                            ring(0.94 * r, 0.008, 0.22),
                            ring(0.5 * r, 0.004, 0.1),
                            ring(0.34 * r, 0.013, 0.),
                            ring(0.12 * r, 0.018, 0.),
                        ],
                    );
                }
            }
            for i in 0..rows {
                let z = l.low + (l.h - l.low) * (i as f64 + 0.02) / rows as f64 + 0.06;
                for side in 0..2 {
                    s += &nail(
                        &metal,
                        l,
                        side,
                        [0.055 * big, z],
                        0.,
                        0.018 * big,
                        sides + 2,
                    );
                    s += &nail(
                        &metal,
                        l,
                        side,
                        [l.w - 0.055 * big, z],
                        0.,
                        0.018 * big,
                        sides + 2,
                    );
                }
            }
            s += &rings(g, &metal, l, 0.065 * big);
            s += &knuckles(g, &metal, &[l.at(0.1), l.at(0.9)], 0.08);
        }
        "timber" => {
            let aged = tone(g, "DoorAged", "Wood", 0.86, 2);
            let y = [0.25 * l.t, 0.75 * l.t];
            s += &planks(g, l, &[&wood, &aged], 0.13, y, 0.02);
            let (stile, cut) = (0.11 * big, 0.006);
            let full = [0., l.t];
            for u in [[0., stile], [l.w - stile, l.w]] {
                s += &slab(q, &frame, &l.part(u, [l.low, f64::MAX], 0.), full, cut);
            }
            let u = [stile - 0.001, l.w - stile + 0.001];
            let mid = l.at(0.47);
            let level = [
                [l.low, l.low + 1.6 * stile],
                [mid - 0.5 * stile, mid + 0.5 * stile],
                [l.h - stile, f64::MAX],
            ];
            let rail = tone(g, "DoorRail", "Frame", 1., 0);
            for z in level {
                s += &slab(q, &rail, &l.part(u, z, 0.), [0.002, l.t - 0.002], cut);
            }
            // The braces rise from the hinge side, where the weight hangs.
            for z in [[level[0][1], level[1][0]], [level[1][1], level[2][0]]] {
                let k = 1.15 * stile;
                let line = [
                    [u[0], z[0]],
                    [u[0] + k, z[0]],
                    [u[1], z[1]],
                    [u[1] - k, z[1]],
                ];
                s += &slab(q, &frame, &line, [0.004, l.t - 0.004], cut);
            }
            let z = [l.at(0.09), l.at(0.93)];
            for z in z {
                s += &hinge(g, &metal, l, 0, z, 0.62, 0.055 * big);
            }
            s += &knuckles(g, &metal, &z, 0.055 * big);
            s += &lever(g, &metal, l);
        }
        "nordic" => {
            let aged = tone(g, "DoorAged", "Wood", 0.84, 2);
            let carve = g.own("DoorCarve", "b28a58 detail=wood age=.2 smooth=44");
            s += &planks(g, l, &[&wood, &aged], 0.24, [0., l.t], 0.);
            // A carved field of bands between two staves.
            let half = 0.15 * l.w;
            let mid = 0.5 * l.w;
            let z = [l.at(0.2), l.at(0.8)];
            for side in 0..2 {
                let on = l.on(side);
                for m in [-1., 1.] {
                    let u = mid + m * (half + 0.035);
                    let y = l.face(side, 0.004, 0.012);
                    s += &bar(
                        &carve,
                        [u - 0.014, y[0], z[0] - 0.03],
                        [u + 0.014, y[1], z[1] + 0.03],
                        0.004,
                    );
                }
                let place = |a: f64, h: f64, out: f64| on(mid + h, z[0] + a, out);
                let waves = ((z[1] - z[0]) / (3.2 * half)).round().max(1.);
                s += &braid(
                    &carve,
                    [z[1] - z[0], 0., half],
                    waves,
                    q.pick(6, 8, 16),
                    [0.36 * half, 0.009],
                    false,
                    &place,
                );
            }
            // Hinges that end in two curls.
            let bands = [l.at(0.1), l.at(0.9)];
            for (i, z) in bands.into_iter().enumerate() {
                let up = if i == 0 { -1. } else { 1. };
                for side in 0..2 {
                    s += &hinge(g, &metal, l, side, z, 0.86, 0.06 * big);
                    if q == Quality::Hero {
                        for m in [1., -1.] {
                            let on = l.on(side);
                            let r = 0.055 * big;
                            let line: Vec<_> = (0..=10)
                                .map(|k| {
                                    let t = f64::from(k) / 10.;
                                    let (s, c) = libm::sincos(4.4 * t);
                                    let a = r * (1. - 0.62 * t);
                                    let p = on(0.3 * l.w + 1.4 * a * s, z + m * (r - a * c), 0.004);
                                    [p[0], p[1], p[2], 0.0085 * big * (1. - 0.4 * t)]
                                })
                                .collect();
                            // Not over the edge of the leaf.
                            if m != up || (0.1 * l.h) > 2.2 * r {
                                s += &tube(&metal, &line, 6);
                            }
                        }
                    }
                }
            }
            s += &knuckles(g, &metal, &bands, 0.06 * big);
            s += &rings(g, &metal, l, 0.065 * big);
        }
        "desert" => {
            let rows = ((l.h - l.low) / 0.62).round().clamp(3., 6.) as usize;
            let dark = tone(g, "DoorField", "Wood", 0.72, 2);
            let (body, fields) = panelled(
                g,
                l,
                [&wood, &board, &dark],
                [1, rows],
                [0.1 * big, 0.075 * big],
            );
            s += &body;
            for [u, z] in fields {
                let mid = [0.5 * (u[0] + u[1]), 0.5 * (z[0] + z[1])];
                let (a, h) = (0.5 * (u[1] - u[0]), 0.5 * (z[1] - z[0]));
                for side in 0..2 {
                    let on = l.on(side);
                    let deep = -0.22 * l.t;
                    // Two squares make a star of eight points.
                    let r = 0.86 * a.min(h);
                    let k = r / 2_f64.sqrt();
                    let square = [[-k, -k], [k, -k], [k, k], [-k, k]]
                        .map(|p| [mid[0] + p[0], mid[1] + p[1]]);
                    let turned = lozenge(mid, [r, r]);
                    for (line, out) in [(&square[..], 0.009), (&turned[..], 0.0105)] {
                        s += &ribbon(
                            &wood,
                            line,
                            0.018 * big,
                            [deep - 0.004, deep + out],
                            true,
                            &on,
                        );
                    }
                    if a > 1.6 * r {
                        for m in [-1., 1.] {
                            let line = lozenge(
                                [mid[0] + m * 0.5 * (a + r), mid[1]],
                                [0.42 * (a - r), 0.8 * h],
                            );
                            s += &ribbon(
                                &wood,
                                &line,
                                0.014 * big,
                                [deep - 0.004, deep + 0.009],
                                true,
                                &on,
                            );
                        }
                    }
                    s += &nail(&metal, l, side, mid, deep, 0.02 * big, sides + 2);
                }
            }
            // Brass nails along the edge.
            let n = ((l.h - l.low) / (q.pick(1., 0.3, 0.16) * big)) as usize;
            for i in 0..n {
                let z = l.low + (l.h - l.low) * (i as f64 + 0.5) / n as f64;
                for u in [0.05 * big, l.w - 0.05 * big] {
                    s += &nail(&metal, l, 0, [u, z], 0., 0.011 * big, sides);
                }
            }
            s += &rings(g, &metal, l, 0.06 * big);
            s += &knuckles(g, &metal, &[l.at(0.1), l.at(0.9)], 0.07);
        }
        "elven" => {
            // Two long boards below a stem that climbs to the free edge.
            let pale = tone(g, "DoorPale", "Wood", 1.1, 2);
            let k = 0.44 * l.w;
            let cut = 0.006;
            for (u, mat) in [([0., k - 0.0015], &wood), ([k + 0.0015, l.w], &pale)] {
                s += &slab(q, mat, &l.part(u, [l.low, f64::MAX], 0.), [0., l.t], cut);
            }
            let n = q.pick(6, 12, 24);
            let tall = l.h - l.low;
            for side in 0..2 {
                let on = l.on(side);
                s += &border(&metal, l, side, 0.035, 0.012, 0.005);
                let stem = |t: f64| {
                    let z = l.at(0.05 + 0.86 * t);
                    [l.w * (0.24 + 0.5 * t * t + 0.1 * libm::sin(5.2 * t)), z]
                };
                let line: Vec<_> = (0..=n).map(|i| stem(i as f64 / n as f64)).collect();
                s += &ribbon(&metal, &line, 0.016, [-0.004, 0.007], false, &on);
                for i in 0..q.pick(0, 5, 9) {
                    let t = 0.1 + 0.095 * f64::from(i) * if q == Quality::Hero { 1. } else { 1.8 };
                    let [a, b] = [stem(t), stem(t + 0.02)];
                    let way = (b[1] - a[1]).atan2(b[0] - a[0]);
                    let m = if i % 2 == 0 { 1. } else { -1. };
                    let turn = way + m * 0.85;
                    let long = 0.085 * tall.min(2.6) * (1. - 0.35 * t);
                    let (sn, cs) = libm::sincos(turn);
                    let at = |f: f64, w: f64| {
                        [
                            a[0] + long * (f * cs - w * sn),
                            a[1] + long * (f * sn + w * cs),
                        ]
                    };
                    let leaf = [
                        at(0., 0.),
                        at(0.3, -0.2),
                        at(0.62, -0.15),
                        at(1., 0.),
                        at(0.62, 0.15),
                        at(0.3, 0.2),
                    ];
                    let inside = leaf.iter().all(|p| p[0] > 0.05 && p[0] < l.w - 0.05);
                    if inside && (a[1] - l.hand()).abs() > 0.12 {
                        s += &slab(q, &metal, &leaf, l.face(side, 0.003, 0.006), 0.003);
                    }
                }
                // A handle like a bud.
                let (u, z) = (l.w - 0.08, l.hand());
                let at = |u: f64, z: f64, out: f64, r: f64| {
                    let p = on(u, z, out);
                    [p[0], p[1], p[2], r]
                };
                let line = [
                    at(u, z + 0.15, 0., 0.006),
                    at(u - 0.006, z + 0.1, 0.03, 0.009),
                    at(u - 0.012, z, 0.045, 0.012),
                    at(u - 0.006, z - 0.1, 0.03, 0.009),
                    at(u, z - 0.15, 0., 0.006),
                ];
                s += &tube(&metal, &smooth(&line, q.pick(1, 2, 4)), sides + 2);
            }
            s += &knuckles(g, &metal, &[l.at(0.1), l.at(0.9)], 0.07);
        }
        "dwarven" => {
            let iron = g.own(
                "DoorIron",
                "474c51 detail=metal metal=.55 rough=.5 rust=.25 edges=.4 smooth=24",
            );
            s += &slab(q, &iron, &l.whole(0.), [0., l.t], 0.01);
            let band = 0.085 * big;
            for side in 0..2 {
                let on = l.on(side);
                s += &border(&metal, l, side, 0.012, band, 0.014);
                // Angles that point upwards, one inside the other.
                let (a, b) = (band + 0.05, l.w - band - 0.05);
                let mid = 0.5 * (a + b);
                let rows = ((l.h - l.low) / (0.62 * big)).round().clamp(3., 7.) as usize;
                for i in 0..rows {
                    let z = l.at(0.12 + 0.68 * i as f64 / rows as f64);
                    let up = 0.36 * (b - a);
                    let line = [[a, z], [mid, z + up], [b, z]];
                    if z + up + band > l.h - band {
                        continue;
                    }
                    let mat = if i % 2 == 0 { &metal } else { &frame };
                    s += &ribbon(mat, &line, 0.05 * big, [-0.004, 0.012], false, &on);
                    if q == Quality::Hero {
                        for p in line {
                            s += &nail(&iron, l, side, p, 0.011, 0.012 * big, 6);
                        }
                    }
                }
                let n = q.pick(0, 6, 12);
                for i in 0..n {
                    let z = l.at(0.03 + 0.94 * i as f64 / (n - 1) as f64);
                    for u in [0.012 + 0.5 * band, l.w - 0.012 - 0.5 * band] {
                        s += &nail(&metal, l, side, [u, z], 0.013, 0.016 * big, sides);
                    }
                }
            }
            s += &rings(g, &metal, l, 0.08 * big);
            s += &knuckles(g, &iron, &[l.at(0.1), l.at(0.5), l.at(0.9)], 0.11 * big);
        }
        "industrial" => {
            let glass = g.own("DoorGlass", "28363a rough=.08 metal=.2");
            let dark = g.own("DoorRubber", "17191a detail=plain rough=.8");
            let warn = g.own("DoorPaint", "d6a21f detail=plain edges=.7 rust=.3 rough=.6");
            // Steel around a window at the height of the eyes.
            let u = [0.5 * l.w - 0.13 * big, 0.5 * l.w + 0.13 * big];
            let eye = l.hand() + 0.22;
            let z = [eye, (eye + 0.62).min(l.h - 0.16)];
            let y = [0., l.t];
            for (u, z) in [
                ([0., u[0]], [l.low, f64::MAX]),
                ([u[1], l.w], [l.low, f64::MAX]),
                (u, [l.low, z[0]]),
                (u, [z[1], f64::MAX]),
            ] {
                s += &plate(&frame, &l.part(u, z, 0.), y);
            }
            s += &plate(
                &glass,
                &tile([u[0] - 0.01, u[1] + 0.01], [z[0] - 0.01, z[1] + 0.01], 0.),
                [0.4 * l.t, 0.6 * l.t],
            );
            for side in 0..2 {
                let on = l.on(side);
                s += &ribbon(&dark, &tile(u, z, 0.015), 0.026, [-0.012, 0.006], true, &on);
                s += &border(&frame, l, side, 0.02, 0.03, 0.006);
                // A stiff field below, a plate against boots and a stripe.
                let low = [l.low + 0.05, l.low + 0.27];
                s += &slab(
                    q,
                    &metal,
                    &tile([0.07, l.w - 0.07], low, 0.01),
                    l.face(side, 0.003, 0.004),
                    0.002,
                );
                let field = [low[1] + 0.07, l.hand() - 0.2];
                if field[1] > field[0] + 0.1 {
                    s += &slab(
                        q,
                        &frame,
                        &tile([0.1, l.w - 0.1], field, 0.03),
                        l.face(side, 0.003, 0.009),
                        0.007,
                    );
                }
                let line = [l.hand() + 0.13, l.hand() + 0.16];
                s += &slab(
                    q,
                    &warn,
                    &tile([0.07, l.w - 0.07], line, 0.),
                    l.face(side, 0.002, 0.0025),
                    0.,
                );
                if q == Quality::Hero {
                    for u in [0.1, l.w - 0.1] {
                        for z in low.map(|z| z + if z == low[0] { 0.03 } else { -0.03 }) {
                            s += &nail(&frame, l, side, [u, z], 0.0035, 0.009, 6);
                        }
                    }
                }
            }
            // The bar inside, a lever and three hinges.
            let bar_z = l.hand() - 0.05;
            let y = l.t + 0.06;
            s += &tube(
                &metal,
                &[[0.1, y, bar_z, 0.016], [l.w - 0.16, y, bar_z, 0.016]],
                sides + 2,
            );
            for u in [0.12, l.w - 0.18] {
                s += &hewn(
                    &dark,
                    [u - 0.03, l.t - 0.002, bar_z - 0.03],
                    [u + 0.03, y + 0.004, bar_z + 0.03],
                    0.006,
                );
            }
            let closer = l.h - 0.11;
            s += &hewn(
                &metal,
                [0.08, l.t - 0.002, closer],
                [0.32, l.t + 0.05, closer + 0.055],
                0.006,
            );
            s += &lever(g, &metal, l);
            s += &knuckles(g, &metal, &[l.at(0.1), l.at(0.5), l.at(0.92)], 0.09);
        }
        "station" => {
            let glow = g.mat("Glow");
            let mark = g.own("DoorMark", "c4501c detail=plain rough=.5 smooth=24");
            let y = [0.18 * l.t, 0.82 * l.t];
            s += &slab(q, &frame, &l.whole(0.), y, 0.);
            // Shells on both sides leave a dark joint around each field.
            let mid = l.at(0.44);
            let k = 0.34 * l.w;
            let edge = l.w - 0.012;
            for side in 0..2 {
                let deep = 0.18 * l.t;
                let y = l.face(side, deep + 0.004, 0.);
                let low = [
                    [0.012, l.low + 0.012],
                    [edge, l.low + 0.012],
                    [edge, mid - 0.006],
                    [k, mid - 0.006],
                    [0.012, mid + 0.6 * k - 0.006],
                ];
                s += &slab(q, &wood, &low, y, 0.007);
                let mut high = l.part([0.012, edge], [mid + 0.006, f64::MAX], 0.012);
                high[0][1] += 0.6 * k;
                high.insert(1, [k + 0.004, mid + 0.006]);
                s += &slab(q, &board, &high, y, 0.007);
                let out = l.face(side, 0.004, 0.0035);
                let z = [l.hand() + 0.36, (l.hand() + 0.4).min(l.h - 0.2)];
                s += &slab(
                    q,
                    &glow,
                    &tile([0.45 * l.w, edge - 0.03], z, 0.006),
                    out,
                    0.,
                );
                s += &slab(
                    q,
                    &mark,
                    &tile([0.06, edge - 0.03], [l.low + 0.1, l.low + 0.135], 0.),
                    out,
                    0.,
                );
                s += &slab(
                    q,
                    &frame,
                    &tile(
                        [l.w - 0.085, l.w - 0.035],
                        [l.hand() - 0.14, l.hand() + 0.14],
                        0.012,
                    ),
                    out,
                    0.002,
                );
            }
        }
        "underworld" => {
            let glow = g.mat("Glow");
            s += &planks(g, l, &[&board, &wood], 0.3, [0., l.t], 0.);
            let ribs = ((l.h - l.low) / 0.42).round().clamp(3., 8.) as usize;
            for side in 0..2 {
                let on = l.on(side);
                let at = |u: f64, z: f64, out: f64, r: f64| {
                    let p = on(u, z, out);
                    [p[0], p[1], p[2], r]
                };
                // A spine near the free edge and ribs that lead to the hinge.
                let spine = l.w - 0.2;
                let line: Vec<_> = (0..=8)
                    .map(|i| {
                        let t = f64::from(i) / 8.;
                        at(
                            spine + 0.02 * libm::sin(6. * t),
                            l.at(0.05 + 0.9 * t),
                            0.008,
                            0.022 * big * (1. - 0.2 * t),
                        )
                    })
                    .collect();
                s += &tube(&frame, &line, sides);
                for i in 0..ribs {
                    let z = l.at(0.1 + 0.74 * (i as f64 + 0.3) / ribs as f64);
                    let reach = spine - 0.05;
                    // On a narrow leaf they bend less and get thinner.
                    let k = (reach / 0.45).min(1.);
                    let big = big * k;
                    let line = [
                        at(spine, z + 0.12 * k, 0.006, 0.017 * big),
                        at(spine - 0.4 * reach, z + 0.1 * k, 0.022, 0.015 * big),
                        at(spine - 0.8 * reach, z, 0.018, 0.012 * big),
                        at(spine - reach, z - 0.1 * k, -0.002, 0.005 * big),
                    ];
                    s += &tube(&frame, &smooth(&line, q.pick(1, 2, 4)), sides);
                }
                // Light seeps out along the joint.
                let z = [l.hand() + 0.15, l.at(0.9)];
                if z[1] > z[0] + 0.1 {
                    s += &slab(
                        q,
                        &glow,
                        &tile([l.w - 0.075, l.w - 0.055], z, 0.008),
                        l.face(side, 0.002, 0.003),
                        0.,
                    );
                }
            }
            let bands = [l.at(0.07), l.at(0.93)];
            for z in bands {
                s += &hinge(g, &metal, l, 0, z, 0.9, 0.07 * big);
                for i in 0..q.pick(0, 3, 5) {
                    let u = l.w * (0.12 + 0.16 * f64::from(i));
                    s += &format!(
                        "  cone {metal} {} {} .05 sides={sides} angle=90,0,0\n",
                        show([u, -0.028, z]),
                        neat(0.016 * big)
                    );
                }
            }
            s += &knuckles(g, &metal, &bands, 0.09);
            s += &rings(g, &metal, l, 0.07 * big);
        }
        _ => {
            // Country doors are often painted, each house in its own colour.
            let paint = match g.variant % 4 {
                1 => Some((
                    "DoorGreen",
                    "56725f detail=wood contrast=.3 edges=.4 dirt=.2",
                )),
                2 => Some((
                    "DoorBlue",
                    "4d6878 detail=wood contrast=.3 edges=.4 dirt=.2",
                )),
                3 => Some(("DoorRed", "7a4034 detail=wood contrast=.3 edges=.4 dirt=.2")),
                _ => None,
            };
            let pair = match paint {
                Some((role, s)) => [g.own(role, s), g.own(role, s)],
                None => [wood.clone(), tone(g, "DoorAged", "Wood", 0.84, 2)],
            };
            s += &planks(g, l, &[&pair[0], &pair[1]], 0.16, [0., l.t], 0.);
            let at = if l.h > 3. {
                vec![l.at(0.12), l.at(0.5), l.at(0.88)]
            } else {
                vec![l.at(0.15), l.at(0.85)]
            };
            let back = if paint.is_some() {
                pair[0].clone()
            } else {
                board.clone()
            };
            s += &ledges(g, &back, l, &at, 0.13 * big, true);
            let h = 0.05 * big;
            for z in &at {
                s += &hinge(g, &metal, l, 0, *z, 0.8, h);
            }
            s += &knuckles(g, &metal, &at, h);
            s += &rings(g, &metal, l, 0.05 * big);
            let (u, z) = (l.w - 0.075, l.hand() - 0.17);
            s += &panel(
                &metal,
                &tile([u - 0.03, u + 0.03], [z - 0.05, z + 0.05], 0.01),
                [-0.005, 0.004],
                0.002,
            );
        }
    }
    s
}

/// The same lines at another place along X, or mirrored there.
fn placed(text: &str, pin: f64, flip: bool) -> String {
    let fine = |x: f64| ((x * 1e5).round() / 1e5 + 0.).to_string();
    let map = |p: &str| {
        let (x, rest) = p.split_once(',').unwrap_or((p, ""));
        let x: f64 = x.parse().unwrap_or(0.);
        format!("{},{rest}", fine(pin + if flip { -x } else { x }))
    };
    let mut out = String::new();
    for line in text.lines() {
        let mut words = line.split_ascii_whitespace();
        let kind = words.next().unwrap_or("");
        out += "  ";
        out += kind;
        for (i, word) in words.enumerate() {
            out.push(' ');
            // A material, an option, a number or the size of a box.
            if word.contains('=') || !word.contains(',') || kind == "box" && i > 1 {
                out += word;
            } else {
                let all: Vec<_> = word.split('|').map(map).collect();
                out += &all.join("|");
            }
        }
        out.push('\n');
    }
    out
}

/// The frame around the leaves, with a stop behind them.
fn casing(g: &mut Good, m: &Make, t: f64) -> String {
    let mat = match g.style {
        "industrial" | "station" => g.mat("Frame"),
        "dwarven" => g.mat("Metal"),
        _ => g.mat("Frame"),
    };
    let n = g.q.pick(3, 6, 10);
    let ring = |inner: f64, outer: f64, y: Flat, cut: f64| -> String {
        let [a, b, c] = [outer, inner, inner - cut].map(|d| {
            let path = m.arch.path(d, 0., n);
            // The portals of a station have cut corners.
            if g.style != "station" || m.sunk < 0.06 || path.len() != 4 {
                return path;
            }
            let c = if d < 0. { 1.1 * m.sunk } else { 0.006 };
            let [p, q] = [path[1], path[2]];
            let mut list = vec![path[0], [p[0], p[1] - c], [p[0] + c, p[1]]];
            list.extend([[q[0] - c, q[1]], [q[0], q[1] - c], path[3]]);
            list
        });
        let rings: Vec<Vec<Point>> = (0..a.len())
            .map(|i| {
                let at = |p: Flat, y: f64| [p[0], y, p[1]];
                if cut > 0. {
                    vec![
                        at(a[i], y[0]),
                        at(c[i], y[0]),
                        at(b[i], y[0] + cut),
                        at(b[i], y[1]),
                        at(a[i], y[1]),
                    ]
                } else {
                    vec![
                        at(a[i], y[0]),
                        at(b[i], y[0]),
                        at(b[i], y[1]),
                        at(a[i], y[1]),
                    ]
                }
            })
            .collect();
        super::stores::loft(&mat, &rings)
    };
    let cut = g.q.pick(0., 0.004, 0.006);
    let y = [if m.slide { -0.02 } else { 0.001 }, m.deep];
    let mut s = ring(LINING, -m.sunk, y, cut);
    if !m.slide && m.deep > t + 0.02 {
        s += &ring(
            LINING + 0.016,
            LINING - 0.003,
            [t + 0.006, m.deep - 0.004],
            0.,
        );
    }
    if let Some(cut) = m.cut {
        // A beam above the leaves, and boards between it and the arch.
        let a = m.arch.half - LINING + 0.004;
        let beam = 0.09;
        let top = |x: f64| m.arch.top(x, LINING - 0.004);
        s += &hewn(
            &mat,
            [-a, 0.003, cut],
            [a, m.deep - 0.003, cut + beam],
            0.008,
        );
        let l = Leaf {
            w: 2. * a,
            t,
            low: cut + beam - 0.004,
            top: &|u| top(u - a),
            h: cut,
            flat: m.arch.rise <= 0.,
            step: g.q.pick(0.3, 0.12, 0.06),
        };
        let fill = if g.style == "industrial" {
            g.mat("Frame")
        } else {
            g.mat("Wood")
        };
        // The boards end where the arch comes down to the beam.
        let mut ends = [0., a];
        for _ in 0..20 {
            let mid = 0.5 * (ends[0] + ends[1]);
            ends[usize::from(top(mid) < l.low + 0.01)] = mid;
        }
        let all = 2. * ends[0];
        let count = (all / 0.2).round().max(2.) as usize;
        for i in 0..count {
            let u = [i, i + 1].map(|k| a - ends[0] + all * k as f64 / count as f64);
            let line = l.part([u[0] + 0.001, u[1] - 0.001], [l.low, f64::MAX], 0.);
            if line.len() > 3 {
                let body = plate(&fill, &line, [0.2 * t, 0.9 * t]);
                s += &placed(&body, -a, false);
            }
        }
    }
    s
}

/// Casing and leaves, the part that stands still first.
pub(in super::super) fn build(g: &mut Good, m: &Make) {
    let t = thick(g.style, m.leaf());
    let s = casing(g, m, t);
    g.add(&s);
    let (w, half) = (m.leaf(), m.arch.half - LINING - GAP);
    let slim = m.arch.rise <= 0.;
    let hinges: &[bool] = if m.double() {
        &[true, false]
    } else if m.left {
        &[true]
    } else {
        &[false]
    };
    for &left in hinges {
        let top = |u: f64| {
            let free = m.arch.top(-half + u, LINING) - GAP;
            m.cut.map_or(free, |c| free.min(c - GAP))
        };
        // An arch is the same on both sides, so one drawing does for both.
        let h = top(0.).min(top(w)).max(m.low + 0.6);
        let l = Leaf {
            w,
            t,
            low: m.low,
            top: &top,
            h,
            flat: slim || (0..=8).all(|i| (top(w * f64::from(i) / 8.) - top(0.)).abs() < 1e-9),
            step: g.q.pick(0.3, 0.12, 0.06),
        };
        let kind = if w > 1.3 { "gate" } else { "door" };
        let pin = if left { -half } else { half };
        let turn = if left { -m.angle } else { m.angle };
        if m.slide {
            let by = if left { -(w - 0.03) } else { w - 0.03 };
            g.add(&format!(
                "  usable slide by={},0,0 time=.6 colliders=1 as={kind}",
                neat(by)
            ));
        } else {
            let time = neat(0.5 + 0.35 * w);
            g.add(&format!(
                "  usable turn at={},0,0 angle={} time={time} colliders=1 as={kind}",
                neat(pin),
                neat(turn)
            ));
        }
        let mut s = draw(g, &l);
        if left && m.double() && !m.slide && g.q != Quality::Blockout {
            // A strip covers the joint between the leaves.
            let mat = g.mat(
                if matches!(g.style, "industrial" | "dwarven" | "underworld") {
                    "Metal"
                } else {
                    "Wood"
                },
            );
            s += &bar(
                &mat,
                [w - 0.02, -0.014, m.low + 0.02],
                [w + 0.022, 0.002, top(w) - 0.02],
                0.004,
            );
        }
        g.add(&placed(&s, pin, !left));
    }
}

/// `put door`: an opening of the usual size.
pub(super) fn door(g: &mut Good) {
    let [w, _, h] = g.size;
    let m = Make {
        arch: Arch {
            half: 0.5 * w,
            spring: h,
            rise: 0.,
            point: 0.,
        },
        low: 0.012,
        cut: None,
        left: true,
        angle: 90.,
        slide: false,
        sunk: 0.,
        deep: 0.12,
    };
    build(g, &m);
}
