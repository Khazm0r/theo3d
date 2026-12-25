//! What belongs on board of a station. Some things take another shape there
//! than anywhere else, such as a command chair for a throne. Others have
//! further forms that only a furnished room asks for, such as a console.
use super::*;

/// Numbers of the forms, above those of the usual copies.
pub(in super::super::super) const FORM: usize = 20;
pub(in super::super::super) const CONSOLE: usize = FORM;
pub(in super::super::super) const GALLEY: usize = FORM + 1;
pub(in super::super::super) const PLOT: usize = FORM;
pub(in super::super::super) const TERMINAL: usize = FORM;
pub(in super::super::super) const DATA: usize = FORM;
pub(in super::super::super) const DATA_TWO: usize = FORM + 1;
pub(in super::super::super) const CARGO: usize = FORM + 2;
pub(in super::super::super) const CARGO_TWO: usize = FORM + 3;
pub(in super::super::super) const GARDEN: usize = FORM + 4;
pub(in super::super::super) const CORE: usize = FORM + 5;
pub(in super::super::super) const CARGO_THREE: usize = FORM + 6;
pub(in super::super::super) const BUNK: usize = FORM;
pub(in super::super::super) const TOWER: usize = FORM;
pub(in super::super::super) const PRINTER: usize = FORM;
pub(in super::super::super) const FREIGHT: usize = FORM;
pub(in super::super::super) const FREIGHT_TWO: usize = FORM + 1;

/// The further forms: number and shape. The name is that of the usual thing.
pub(in super::super::super) const FORMS: [(usize, Thing); 16] = [
    form(CONSOLE, "counter", [1.6, 0.8, 1.08], 1, console),
    form(GALLEY, "counter", [1.6, 0.7, 1.05], 1, galley),
    form(PLOT, "table", [2.1, 2.1, 1.9], 1, plot),
    form(TERMINAL, "desk", [1.5, 0.75, 1.2], 2, terminal),
    form(DATA, "shelf", [1.2, 0.6, 2.05], 1, data),
    form(DATA_TWO, "shelf", [1.2, 0.6, 2.05], 1, data),
    form(CARGO, "shelf", [1.7, 0.62, 2.], 1, cargo),
    form(CARGO_TWO, "shelf", [1.7, 0.62, 2.], 1, cargo),
    form(CARGO_THREE, "shelf", [1.7, 0.62, 2.], 1, cargo),
    form(GARDEN, "shelf", [1.3, 0.5, 1.8], 1, garden),
    form(CORE, "shelf", [1.2, 0.6, 2.05], 1, core),
    form(BUNK, "bed", [1.1, 2.1, 2.05], 1, bunk),
    form(TOWER, "wardrobe", [1.3, 0.7, 2.05], 1, tower),
    form(PRINTER, "stove", [1.6, 0.9, 2.], 1, printer),
    form(FREIGHT, "crate", [1.2, 0.8, 0.76], 1, freight),
    form(FREIGHT_TWO, "crate", [1.2, 0.8, 0.76], 1, freight),
];
const fn form(
    number: usize,
    name: &'static str,
    size: [f64; 3],
    boxes: usize,
    make: fn(&mut Good),
) -> (usize, Thing) {
    let thing = Thing {
        name,
        size,
        boxes,
        make,
    };
    (number, thing)
}
/// How a station builds a thing that other styles build together.
pub(in super::super) fn instead(style: &str, name: &str) -> Option<fn(&mut Good)> {
    if style != "station" {
        return None;
    }
    Some(match name {
        "wardrobe" => lockers,
        "lectern" => pillar,
        "throne" => command,
        "rack" => suits,
        "workbench" => bench_top,
        "anvil" => arm,
        "hoard" => cradle,
        "campfire" => heater,
        _ => return None,
    })
}

/// Materials on board.
struct Kit {
    q: Quality,
    white: String,
    grey: String,
    dark: String,
    metal: String,
    glow: String,
    screen: String,
    line: String,
    amber: String,
    red: String,
}
impl Kit {
    fn new(g: &mut Good) -> Self {
        let [white, grey, dark, metal, glow] =
            roles(g, ["Wood", "Board", "Frame", "Metal", "Glow"]);
        Self {
            q: g.q,
            white,
            grey,
            dark,
            metal,
            glow,
            screen: g.own("ShelfScreen", "0b2a38 glow=.03,.16,.22 rough=.3"),
            line: g.own("DeckLine", "86e4ff glow=.35,1.45,1.8 rough=.4"),
            amber: g.own("DeckAmber", "ffb259 glow=1.7,.8,.18 rough=.4"),
            red: g.own(
                "ShelfAccent",
                "c4501c detail=plain edges=.3 dirt=.15 rough=.5 smooth=24",
            ),
        }
    }
    fn fine(&self) -> bool {
        self.q != Quality::Blockout
    }
    fn slab(&self, mat: &str, a: Point, b: Point, cut: f64) -> String {
        slab(self.q, mat, a, b, cut)
    }
    /// A white body on a dark plinth that stands back.
    fn body(&self, [x0, x1]: Flat, [y0, y1]: Flat, [lo, hi]: Flat) -> String {
        let e = 0.03;
        block(
            &self.dark,
            [x0 + e, y0 + e, lo],
            [x1 - e, y1 - e, lo + 0.081],
        ) + &self.slab(&self.white, [x0, y0, lo + 0.08], [x1, y1, hi], 0.012)
    }
}

/// A flat place in the room: its origin and the two ways along it. It looks
/// towards the reader.
#[derive(Clone, Copy)]
struct Face {
    o: Point,
    u: Point,
    v: Point,
}
type Mark = [Flat; 4];
impl Face {
    /// Upright and facing the front, at depth `y`.
    fn front(y: f64) -> Self {
        Self::lean([0., y, 0.], 90.)
    }
    /// The same leaning back until it lies flat at 0 degrees.
    fn lean(o: Point, rise: f64) -> Self {
        let (s, c) = libm::sincos(rise.to_radians());
        Self {
            o,
            u: [1., 0., 0.],
            v: [0., c, s],
        }
    }
    /// Turned about the upright line through its origin.
    fn turn(self, yaw: f64) -> Self {
        let (s, c) = libm::sincos(yaw.to_radians());
        let t = |[x, y, z]: Point| [x * c - y * s, x * s + y * c, z];
        Self {
            o: self.o,
            u: t(self.u),
            v: t(self.v),
        }
    }
    fn at(&self, [x, y]: Flat, out: f64) -> Point {
        go(
            go(go(self.o, x, self.u), y, self.v),
            out,
            cross(self.u, self.v),
        )
    }
    /// A board on it, from `z[0]` behind to `z[1]` before it.
    fn plate(&self, mat: &str, x: Flat, y: Flat, z: Flat) -> String {
        let ring = |out: f64| {
            let all = [[x[0], y[0]], [x[1], y[0]], [x[1], y[1]], [x[0], y[1]]];
            all.map(|p| self.at(p, out)).to_vec()
        };
        loft(mat, &[ring(z[0]), ring(z[1])])
    }
    /// The same with cut corners.
    fn tile(&self, mat: &str, x: Flat, y: Flat, z: Flat, cut: f64) -> String {
        let mid = [0.5 * (x[0] + x[1]), 0.5 * (y[0] + y[1])];
        let line = Cut::Soft(cut).ring(x[1] - x[0], y[1] - y[0]);
        let ring = |out: f64| {
            let all = line.iter().map(|p| [mid[0] + p[0], mid[1] + p[1]]);
            all.map(|p| self.at(p, out)).collect()
        };
        loft(mat, &[ring(z[0]), ring(z[1])])
    }
    /// Flat marks. Each is a pyramid whose tip lies below the surface.
    fn ink(&self, mat: &str, marks: &[Mark], out: f64) -> String {
        let one = |m: &Mark| {
            let mut points: Vec<_> = m.iter().map(|p| self.at(*p, out)).collect();
            let mid = |i: usize| 0.25 * m.iter().map(|p| p[i]).sum::<f64>();
            points.push(self.at([mid(0), mid(1)], out - 0.008));
            let faces = [
                [0, 1, 2],
                [0, 2, 3],
                [1, 0, 4],
                [2, 1, 4],
                [3, 2, 4],
                [0, 3, 4],
            ];
            mesh(mat, &points, &faces)
        };
        marks.iter().map(one).collect()
    }
}
fn oblong(x: Flat, y: Flat) -> Mark {
    [[x[0], y[0]], [x[1], y[0]], [x[1], y[1]], [x[0], y[1]]]
}
/// A stroke between two points.
fn stroke(a: Flat, b: Flat, w: f64) -> Mark {
    let [x, y] = [b[0] - a[0], b[1] - a[1]];
    let l = libm::hypot(x, y).max(1e-6);
    let [x, y] = [-y / l * 0.5 * w, x / l * 0.5 * w];
    [
        [a[0] - x, a[1] - y],
        [b[0] - x, b[1] - y],
        [b[0] + x, b[1] + y],
        [a[0] + x, a[1] + y],
    ]
}
/// A part of a ring, from and to in turns.
fn arc(at: Flat, r: Flat, [from, to]: Flat, n: usize) -> Vec<Mark> {
    let p = |r: f64, t: f64| {
        let (s, c) = libm::sincos(TAU * t);
        [at[0] + r * s, at[1] + r * c]
    };
    (0..n)
        .map(|i| {
            let [a, b] = [i, i + 1].map(|i| mix(from, to, i as f64 / n as f64));
            [p(r[0], a), p(r[0], b), p(r[1], b), p(r[1], a)]
        })
        .collect()
}

/// What a screen shows.
#[derive(Clone, Copy)]
enum Show {
    Curve,
    Bars,
    Dial,
    Rows,
    Plan,
}
/// A lit screen in a dark frame with a simple picture of its own.
fn display(g: &mut Good, k: &Kit, f: &Face, x: Flat, y: Flat, show: Show) -> String {
    let mut s = f.plate(&k.dark, x, y, [-0.012, 0.008]);
    let e = 0.014;
    let [x, y] = [[x[0] + e, x[1] - e], [y[0] + e, y[1] - e]];
    s += &f.ink(&k.screen, &[oblong(x, y)], 0.0105);
    if !k.fine() {
        return s;
    }
    let [w, h] = [x[1] - x[0], y[1] - y[0]];
    let p = |u: f64, v: f64| [x[0] + u * w, y[0] + v * h];
    let bar = |u: Flat, v: Flat| {
        oblong(
            [p(u[0], 0.)[0], p(u[1], 0.)[0]],
            [p(0., v[0])[1], p(0., v[1])[1]],
        )
    };
    let t = (0.022 * h).max(0.0035);
    let (mut line, mut warm) = (vec![], vec![]);
    // A heading and a rule below it.
    line.push(bar([0.05, 0.05 + g.rng.between(0.2, 0.34)], [0.88, 0.93]));
    warm.push(bar([0.86, 0.95], [0.88, 0.93]));
    match show {
        Show::Curve => {
            let n = 9;
            let mut last = p(0.06, g.rng.between(0.25, 0.5));
            for i in 1..n {
                let u = 0.06 + 0.88 * i as f64 / (n - 1) as f64;
                let next = p(u, g.rng.between(0.2, 0.78));
                let [p, q] = [last, next];
                line.push([p, q, [q[0], q[1] + 1.6 * t], [p[0], p[1] + 1.6 * t]]);
                last = next;
            }
            line.push(bar([0.06, 0.94], [0.1, 0.12]));
            warm.push(bar([0.62, 0.635], [0.12, 0.8]));
        }
        Show::Bars => {
            let n = 8;
            for i in 0..n {
                let u = 0.07 + 0.87 * i as f64 / n as f64;
                let b = bar([u, u + 0.065], [0.12, g.rng.between(0.25, 0.8)]);
                if i == 5 { warm.push(b) } else { line.push(b) }
            }
        }
        Show::Dial => {
            let r = (0.3 * h).min(0.22 * w);
            let at = p(0.3, 0.46);
            let k = g.rng.between(0.4, 0.8);
            line.extend(arc(at, [0.78 * r, r], [0., k], 9));
            warm.extend(arc(at, [0.78 * r, r], [k + 0.02, 0.98], 4));
            line.extend(arc(at, [0.3 * r, 0.42 * r], [0., 1.], 8));
            for i in 0..4 {
                let v = 0.18 + 0.15 * i as f64;
                line.push(bar([0.62, 0.62 + g.rng.between(0.1, 0.32)], [v, v + 0.06]));
            }
        }
        Show::Rows => {
            for i in 0..6 {
                let v = 0.1 + 0.12 * i as f64;
                line.push(bar([0.05, 0.14], [v, v + 0.05]));
                let b = bar([0.2, g.rng.between(0.4, 0.92)], [v, v + 0.05]);
                if i == 2 { warm.push(b) } else { line.push(b) }
            }
        }
        Show::Plan => {
            // Rooms along a way, one of them marked.
            line.push(bar([0.08, 0.92], [0.44, 0.47]));
            for i in 0..5 {
                let u = 0.09 + 0.17 * i as f64;
                for v in [[0.14, 0.38], [0.53, 0.77]] {
                    if g.rng.unit() < 0.2 {
                        continue;
                    }
                    let b = [u, u + 0.13];
                    if i == 3 && v[0] > 0.5 {
                        warm.push(bar(b, v));
                        continue;
                    }
                    let (a, c) = (0.012, 0.03);
                    line.push(bar(b, [v[0], v[0] + c]));
                    line.push(bar(b, [v[1] - c, v[1]]));
                    line.push(bar([b[0], b[0] + a], v));
                    line.push(bar([b[1] - a, b[1]], v));
                }
            }
        }
    }
    s + &f.ink(&k.line, &line, 0.013) + &f.ink(&k.amber, &warm, 0.013)
}
/// Rows of keys, some of them lit.
fn keys(g: &mut Good, k: &Kit, f: &Face, x: Flat, y: Flat, [nx, ny]: [usize; 2]) -> String {
    let mut s = f.plate(&k.dark, x, y, [-0.01, 0.009]);
    if !k.fine() {
        return s;
    }
    let [w, h] = [
        (x[1] - x[0] - 0.02) / nx as f64,
        (y[1] - y[0] - 0.02) / ny as f64,
    ];
    let mut all = [vec![], vec![], vec![]];
    for i in 0..nx {
        for j in 0..ny {
            let [a, b] = [x[0] + 0.01 + i as f64 * w, y[0] + 0.01 + j as f64 * h];
            let r = g.rng.unit();
            let m = if r < 0.62 {
                0
            } else {
                usize::from(r > 0.9) + 1
            };
            let m0 = oblong([a + 0.1 * w, a + 0.9 * w], [b + 0.14 * h, b + 0.86 * h]);
            all[m].push(m0);
        }
    }
    for (mat, marks) in [&k.grey, &k.line, &k.red].into_iter().zip(&all) {
        s += &f.ink(mat, marks, 0.0125);
    }
    s
}
/// Slots of a vent.
fn slots(k: &Kit, f: &Face, [x0, x1]: Flat, y: Flat, n: usize) -> String {
    let h = (y[1] - y[0]) / n as f64;
    let all: Vec<_> = (0..n)
        .map(|i| oblong([x0, x1], [y[0] + i as f64 * h, y[0] + (i as f64 + 0.5) * h]))
        .collect();
    f.ink(&k.dark, &all, 0.003)
}
/// Something to look at on both ends of a tall body: a panel, a vent and a
/// mark in colour.
fn ends(k: &Kit, a: f64, y: Flat, z: Flat) -> String {
    if !k.fine() {
        return String::new();
    }
    let mut s = String::new();
    for m in [-1., 1.] {
        let f = Face::front(0.).turn(90. * m);
        let f = Face {
            o: [m * a, 0., 0.],
            ..f
        };
        let [u, v] = if m > 0. { y } else { [-y[1], -y[0]] };
        s += &f.tile(&k.grey, [u, v], z, [-0.01, 0.008], 0.05);
        let on = Face {
            o: f.at([0., 0.], 0.008),
            ..f
        };
        let (u, v) = (u + 0.08, v - 0.08);
        s += &slots(k, &on, [u, v], [z[0] + 0.1, z[0] + 0.28], 3);
        let mark = oblong([u, u + 0.4 * (v - u)], [z[1] - 0.16, z[1] - 0.12]);
        s += &on.ink(&k.red, &[mark], 0.003);
    }
    s
}
/// The outline of a side, depth and height, drawn out along X. The first half
/// runs up the front, the second half down the back.
fn drawn(mat: &str, line: &[Flat], [x0, x1]: Flat) -> String {
    let ring = |x: f64| line.iter().map(|[y, z]| [x, *y, *z]).collect();
    capped(mat, &[ring(x0), ring(x1)], "strip")
}

/// A place to steer something: a slope of keys and three screens above it.
fn console(g: &mut Good) {
    let k = Kit::new(g);
    let [a, b] = [0.5 * g.size[0], 0.5 * g.size[1]];
    let h = g.size[2];
    let side = [
        [0.12, 0.],
        [0.04, 0.52],
        [-b, 0.66],
        [-b, 0.74],
        [0.03, 0.83],
        [0.17, h],
        [b, h],
        [b, 0.83],
        [b, 0.74],
        [b, 0.66],
        [b, 0.52],
        [b, 0.],
    ];
    let inner = [
        [0.16, 0.],
        [0.08, 0.5],
        [0.03 - b, 0.665],
        [0.03 - b, 0.715],
        [0.04, 0.81],
        [0.18, h - 0.02],
        [b - 0.02, h - 0.02],
        [b - 0.02, 0.81],
        [b - 0.02, 0.715],
        [b - 0.02, 0.665],
        [b - 0.02, 0.5],
        [b - 0.02, 0.],
    ];
    let mut s = drawn(&k.dark, &inner, [0.05 - a, a - 0.05]);
    for m in [[-a, 0.055 - a], [a - 0.055, a]] {
        s += &drawn(&k.white, &side, m);
    }
    // The slope and what leans back above it.
    let desk = Face::lean([0., 0.03 - b, 0.715], 14.4);
    let wall = Face::lean([0., 0.04, 0.81], 60.);
    let l = a - 0.06;
    s += &desk.plate(&k.white, [-l, l], [-0.02, 0.05], [-0.01, 0.012]);
    s += &desk.plate(&k.glow, [-l, l], [-0.034, -0.0205], [-0.02, -0.002]);
    s += &desk.plate(&k.grey, [-l, l], [0.055, 0.415], [-0.01, 0.004]);
    s += &keys(g, &k, &desk, [-0.68, -0.3], [0.09, 0.25], [7, 3]);
    s += &keys(g, &k, &desk, [0.3, 0.68], [0.09, 0.25], [6, 3]);
    let pad = [Show::Plan, Show::Rows][g.variant % 2];
    s += &display(g, &k, &desk, [-0.25, 0.25], [0.09, 0.37], pad);
    if k.fine() {
        let bits: Vec<_> = (0..6)
            .map(|i| {
                oblong(
                    [0.32 + 0.06 * i as f64, 0.35 + 0.06 * i as f64],
                    [0.3, 0.36],
                )
            })
            .collect();
        s += &desk.ink(&k.amber, &bits[..2], 0.006);
        s += &desk.ink(&k.line, &bits[2..], 0.006);
        let bits: Vec<_> = (0..3)
            .map(|i| {
                oblong(
                    [-0.66 + 0.12 * i as f64, -0.57 + 0.12 * i as f64],
                    [0.3, 0.36],
                )
            })
            .collect();
        s += &desk.ink(&k.red, &bits, 0.006);
    }
    for (x, show) in [
        ([-0.72, -0.26], Show::Curve),
        ([-0.24, 0.24], Show::Dial),
        ([0.26, 0.72], Show::Bars),
    ] {
        s += &display(g, &k, &wall, x, [0.02, 0.265], show);
    }
    // Seen from behind it is a cabinet with vents.
    let back = Face::front(b - 0.02).turn(180.);
    for x in [[-0.68, -0.04], [0.04, 0.68]] {
        s += &back.plate(&k.grey, x, [0.12, h - 0.12], [-0.01, 0.012]);
        s += &slots(
            &k,
            &Face {
                o: back.at([0., 0.], 0.012),
                ..back
            },
            [x[0] + 0.08, x[1] - 0.08],
            [0.2, 0.44],
            5,
        );
    }
    g.add(&s);
}

/// A desk for one person with a wide and a narrow screen.
fn terminal(g: &mut Good) {
    let k = Kit::new(g);
    let [a, b] = [0.5 * g.size[0], 0.5 * g.size[1]];
    let top = 0.76;
    let mut s = shell(
        &k.white,
        [0., 0.],
        [2. * a, 2. * b, 0.09],
        &[
            [0.01, top - 0.045],
            [0., top - 0.03],
            [0., top - 0.005],
            [0.005, top],
        ],
    );
    s += &rim(
        &k.glow,
        [a, b],
        0.09,
        &[
            [-0.03, top - 0.055],
            [-0.012, top - 0.055],
            [-0.012, top - 0.04],
            [-0.03, top - 0.04],
        ],
    );
    // A cabinet on one side, a panel on the other.
    s += &k.body([a - 0.5, a - 0.06], [0.08 - b, b - 0.04], [0., top - 0.04]);
    s += &k.slab(
        &k.white,
        [0.06 - a, 0.1 - b, 0.],
        [0.12 - a, b - 0.04, top - 0.04],
        0.01,
    );
    s += &k.slab(
        &k.grey,
        [0.115 - a, b - 0.1, 0.3],
        [a - 0.495, b - 0.06, top - 0.04],
        0.,
    );
    let front = Face::front(0.08 - b);
    if k.fine() {
        for z in [[0.1, 0.29], [0.305, 0.495], [0.51, 0.7]] {
            s += &front.plate(&k.grey, [a - 0.48, a - 0.08], z, [-0.002, 0.01]);
            s += &front.plate(
                &k.dark,
                [a - 0.34, a - 0.22],
                [z[1] - 0.05, z[1] - 0.03],
                [0., 0.018],
            );
        }
    }
    let deck = Face::lean([0., 0., top], 0.);
    s += &keys(g, &k, &deck, [-0.36, 0.1], [-0.27, -0.11], [10, 3]);
    s += &deck.plate(&k.dark, [0.18, 0.28], [-0.26, -0.12], [-0.002, 0.008]);
    for (x, w, turn, h, show) in [
        (-0.2, 0.33, 6., [0.11, 0.43], Show::Curve),
        (0.42, 0.2, -16., [0.11, 0.38], Show::Rows),
    ] {
        let f = Face::lean([x, 0.14, top], 84.).turn(turn);
        let foot = f.at([0., 0.], -0.05);
        s += &block(
            &k.dark,
            [foot[0] - 0.1, foot[1] - 0.06, top - 0.002],
            [foot[0] + 0.1, foot[1] + 0.08, top + 0.012],
        );
        s += &f.plate(&k.metal, [-0.02, 0.02], [0.005, 0.3], [-0.05, -0.03]);
        s += &f.plate(&k.white, [-w, w], h, [-0.034, -0.01]);
        s += &display(g, &k, &f, [-w, w], h, show);
    }
    g.add(&s);
}

/// An eight-sided table that shows a world and its orbits in the air.
fn plot(g: &mut Good) {
    let k = Kit::new(g);
    let w = g.size[0];
    let top = 0.94;
    let eight = |w: f64| [w, w, 0.293 * w];
    let mut s = shell(&k.dark, [0., 0.], eight(1.24), &[[0., 0.], [0., 0.09]]);
    s += &shell(
        &k.white,
        [0., 0.],
        eight(1.3),
        &[[0., 0.085], [0., 0.12], [0.16, 0.66], [0.02, 0.76]],
    );
    s += &shell(
        &k.dark,
        [0., 0.],
        eight(w - 0.1),
        &[[0.36, 0.7], [0., 0.8], [0.01, top - 0.1]],
    );
    // A white rim around a dark well.
    let c = 0.293 * w;
    let ring = [
        [0., 0.81],
        [0.002, 0.85],
        [-0.13, top],
        [-0.27, top],
        [-0.29, top - 0.08],
        [-0.06, 0.8],
    ];
    s += &rim(&k.white, [0.5 * w, 0.5 * w], c, &ring);
    let light = [
        [-0.291, top - 0.045],
        [-0.27, top - 0.045],
        [-0.27, top - 0.025],
        [-0.291, top - 0.025],
    ];
    s += &rim(&k.glow, [0.5 * w, 0.5 * w], c, &light);
    s += &shell(
        &k.screen,
        [0., 0.],
        eight(w - 0.56),
        &[[0., top - 0.09], [0., top - 0.055]],
    );
    // Screens on the slope of the rim, keys between them.
    let r = 0.5 * w;
    for i in 0..8 {
        let turn = 45. * i as f64;
        let (sin, cos) = libm::sincos(turn.to_radians());
        let y = 0.002 - r;
        let slope = libm::atan2(top - 0.85, 0.132).to_degrees();
        let f = Face::lean([-y * sin, y * cos, 0.85], slope).turn(turn);
        if i % 2 == 0 {
            let show = [Show::Curve, Show::Bars, Show::Rows, Show::Bars][i / 2];
            s += &display(g, &k, &f, [-0.33, 0.33], [0.012, 0.148], show);
        } else {
            s += &keys(g, &k, &f, [-0.27, 0.27], [0.03, 0.13], [9, 2]);
        }
        if k.fine() {
            let y = 0.65;
            let f = Face::front(0.).turn(turn);
            let f = Face {
                o: [y * sin, -y * cos, 0.],
                ..f
            };
            s += &f.plate(&k.glow, [-0.16, 0.16], [0.1, 0.112], [-0.02, 0.004]);
        }
    }
    // Lines of a map below the picture.
    let deck = Face::lean([0., 0., top - 0.055], 0.);
    let n = k.q.pick(8, 20, 32);
    let mut map = vec![];
    for r in [0.3, 0.46, 0.62] {
        let at = [0., 0., top - 0.055];
        s += &hoop(&k.line, at, r, [0., 0., 1.], 0.009, n);
    }
    for i in 0..4 {
        let (sin, cos) = libm::sincos(PI * i as f64 / 4.);
        map.push(stroke(
            [-0.64 * cos, -0.64 * sin],
            [0.64 * cos, 0.64 * sin],
            0.006,
        ));
    }
    s += &deck.ink(&k.line, &map, 0.004);
    s += &world(&k, 1.42, 0.27);
    g.add(&s);
}
/// A thin ring around a point.
fn hoop(mat: &str, at: Point, r: f64, axis: Point, thick: f64, n: usize) -> String {
    let axis = unit(axis);
    let side = if axis[1].abs() > 0.9 {
        [1., 0., 0.]
    } else {
        [0., 1., 0.]
    };
    let u = unit(cross(side, axis));
    let v = cross(axis, u);
    let rings: Vec<Vec<_>> = (0..n)
        .map(|i| {
            let (sin, cos) = libm::sincos(TAU * i as f64 / n as f64);
            let out = go(u.map(|x| x * cos), sin, v);
            [[0.5, 0.], [-0.4, 0.5], [-0.4, -0.5]]
                .map(|[a, b]| go(go(at, r + a * thick, out), b * thick, axis))
                .to_vec()
        })
        .collect();
    capped(mat, &rings, "closed")
}
/// A globe of lines with an orbit, on a thin ray that carries it.
fn world(k: &Kit, z: f64, r: f64) -> String {
    let n = k.q.pick(12, 24, 36);
    let ray = [[0., 0.05], [0.12, 0.012], [z - 0.88 + r, 0.006]];
    let mut s = turned_along(&k.line, [0., 0., 0.88], [0., 0., 1.], &ray, 5);
    let axis = unit([0.32, 0., 1.]);
    for lat in [-1., 0., 1.] {
        let (sin, cos) = libm::sincos(PI * lat / 6.);
        let at = go([0., 0., z], r * sin, axis);
        s += &hoop(&k.line, at, r * cos, axis, 0.011, n);
    }
    for i in 0..3 {
        let (sin, cos) = libm::sincos(PI * i as f64 / 3.);
        let axis = [cos, sin, -0.32 * cos];
        s += &hoop(&k.line, [0., 0., z], r, axis, 0.009, n);
    }
    let tilt = [0.3, 0.12, 1.];
    s += &hoop(&k.amber, [0., 0., z], 1.5 * r, tilt, 0.014, n);
    // A moon on the orbit.
    let o = unit(cross([0., 1., 0.], unit(tilt)));
    let moon = go([0., 0., z], 1.5 * r, o);
    let thin = [0.006, 0.006];
    s += &bar(&k.amber, [0., 0., z], moon, [0., 1., 0.], thin, Cut::Square);
    let at = show(moon);
    let sides = k.q.pick(6, 8, 12);
    s + &format!(
        "  orb {} {at} {} sides={sides}\n",
        k.white,
        show([0.035; 3])
    )
}

/// The frame of a cabinet with two bays, a line of light at its top and doors
/// at its back.
fn cabinet(k: &Kit, [a, b]: Flat, h: f64) -> String {
    let mut s = block(
        &k.dark,
        [0.02 - a, 0.05 - b, 0.],
        [a - 0.02, b - 0.05, h - 0.03],
    );
    for x in [[-a, 0.05 - a], [-0.025, 0.025], [a - 0.05, a]] {
        s += &k.slab(&k.white, [x[0], -b, 0.05], [x[1], b, h], 0.01);
    }
    s += &k.slab(
        &k.white,
        [0.045 - a, -b, h - 0.1],
        [a - 0.045, b, h - 0.004],
        0.01,
    );
    let f = Face::front(-b);
    s += &f.plate(
        &k.glow,
        [0.05 - a, a - 0.05],
        [h - 0.112, h - 0.1],
        [-0.05, -0.02],
    );
    if !k.fine() {
        return s;
    }
    s += &ends(k, a, [0.06 - b, b - 0.06], [0.16, h - 0.14]);
    let back = Face::front(b - 0.05).turn(180.);
    for m in [-1., 1.] {
        let x = [m * 0.29 - 0.23, m * 0.29 + 0.23];
        s += &back.plate(&k.grey, x, [0.12, h - 0.16], [-0.01, 0.014]);
        let f = Face {
            o: back.at([0., 0.], 0.014),
            ..back
        };
        s += &slots(k, &f, [x[0] + 0.05, x[1] - 0.05], [1.4, 1.75], 6);
        s += &slots(k, &f, [x[0] + 0.05, x[1] - 0.05], [0.25, 0.6], 6);
    }
    s
}
/// Two cabinets of computers with rows of small lights.
fn data(g: &mut Good) {
    let k = Kit::new(g);
    let [a, b] = [0.5 * g.size[0], 0.5 * g.size[1]];
    let h = g.size[2];
    let mut s = cabinet(&k, [a, b], h);
    if !k.fine() {
        g.add(&s);
        return;
    }
    let deep = Face::front(0.05 - b);
    let (mut line, mut warm, mut dark) = (vec![], vec![], vec![]);
    for m in [-1., 1.] {
        let mid = m * 0.5 * 0.96 * a;
        let [x0, x1] = [mid - 0.25, mid + 0.25];
        let mut z = 0.13;
        let mut n = 0;
        while z < h - 0.2 {
            let tall = [0.13_f64, 0.13, 0.22][(g.rng.unit() * 3.) as usize].min(h - 0.14 - z);
            let mat = if g.rng.unit() < 0.3 {
                &k.white
            } else {
                &k.grey
            };
            if n == 5 {
                // One of them has a screen to look after the others.
                let t = 0.24_f64.min(h - 0.14 - z);
                let show = if m < 0. { Show::Curve } else { Show::Rows };
                s += &display(g, &k, &deep, [x0, x1], [z, z + t - 0.012], show);
                z += t;
                n += 1;
                continue;
            }
            n += 1;
            s += &deep.plate(mat, [x0, x1], [z, z + tall - 0.014], [-0.01, 0.022]);
            let rows = if tall > 0.2 { 2 } else { 1 };
            for j in 0..rows {
                let v = z + 0.03 + 0.075 * j as f64;
                // Short and long lights by turns.
                let mut u = x0 + 0.03;
                for _ in 0..3 {
                    let l = [0.02, 0.05, 0.085][(g.rng.unit() * 3.) as usize];
                    let dot = oblong([u, u + l], [v, v + 0.014]);
                    if g.rng.unit() < 0.16 {
                        warm.push(dot);
                    } else {
                        line.push(dot);
                    }
                    u += l + 0.016;
                }
                dark.push(oblong([x0 + 0.03, x0 + 0.25], [v + 0.03, v + 0.042]));
            }
            for i in 0..3 {
                let u = x1 - 0.13 + 0.035 * i as f64;
                dark.push(oblong([u, u + 0.018], [z + 0.025, z + tall - 0.04]));
            }
            z += tall;
        }
    }
    s += &deep.ink(&k.line, &line, 0.025);
    s += &deep.ink(&k.amber, &warm, 0.025);
    s += &deep.ink(&k.dark, &dark, 0.025);
    g.add(&s);
}
/// The memory of a station: glowing rods behind ribs, and doors with a dial.
fn core(g: &mut Good) {
    let k = Kit::new(g);
    let [a, b] = [0.5 * g.size[0], 0.5 * g.size[1]];
    let h = g.size[2];
    let mut s = cabinet(&k, [a, b], h);
    let deep = Face::front(0.05 - b);
    let [x0, x1] = [0.06 - a, -0.035];
    let [lo, hi] = [0.2, h - 0.2];
    let n = k.q.pick(2, 3, 3);
    let step = (x1 - x0) / n as f64;
    for i in 0..n {
        let at = [x0 + (i as f64 + 0.5) * step, 0.045 - b, lo - 0.01];
        let mat = if i == 1 { &k.amber } else { &k.line };
        let tall = hi - lo + 0.02;
        s += &turned_along(mat, at, [0., 0., 1.], &[[0., 0.03], [tall, 0.03]], 6);
    }
    for z in [[0.1, lo], [hi, h - 0.112]] {
        s += &deep.plate(&k.white, [x0, x1], z, [-0.01, 0.04]);
    }
    for i in 1..4 {
        let z = lo + 0.25 * i as f64 * (hi - lo);
        s += &deep.plate(&k.metal, [x0, x1], [z - 0.018, z + 0.018], [-0.01, 0.045]);
    }
    let [x0, x1] = [0.035, a - 0.06];
    for z in [[0.1, 0.94], [1.36, h - 0.112]] {
        s += &deep.tile(&k.grey, [x0, x1], z, [-0.01, 0.03], 0.03);
    }
    s += &display(g, &k, &deep, [x0, x1], [0.97, 1.33], Show::Dial);
    if k.fine() {
        let f = Face {
            o: deep.at([0., 0.], 0.03),
            ..deep
        };
        s += &slots(&k, &f, [x0 + 0.08, x1 - 0.08], [0.2, 0.44], 5);
        s += &slots(&k, &f, [x0 + 0.08, x1 - 0.08], [1.46, 1.7], 5);
        let mark = oblong([x0 + 0.08, x0 + 0.2], [0.8, 0.83]);
        s += &f.ink(&k.red, &[mark], 0.003);
    }
    g.add(&s);
}

/// A box with a lid, handles and a label on its front.
fn bin(g: &mut Good, k: &Kit, [x0, x1]: Flat, [y0, y1]: Flat, [lo, hi]: Flat) -> String {
    let mat = match (g.rng.unit() * 6.) as usize {
        0 => &k.red,
        1 | 2 => &k.grey,
        _ => &k.white,
    };
    let lid = hi - 0.18 * (hi - lo).min(0.3);
    let mut s = k.slab(
        mat,
        [x0 + 0.006, y0 + 0.006, lo],
        [x1 - 0.006, y1 - 0.006, lid],
        0.,
    );
    s += &k.slab(&k.dark, [x0, y0, lid - 0.002], [x1, y1, hi], 0.012);
    if k.fine() {
        s += &label(
            g,
            k,
            &Face::front(y0 + 0.006),
            [x0 + 0.04, x1 - 0.04],
            [lo + 0.03, lid - 0.03],
        );
    }
    s
}
/// A pale plate with bars and a mark in colour.
fn label(g: &mut Good, k: &Kit, f: &Face, x: Flat, y: Flat) -> String {
    let [w, h] = [(x[1] - x[0]).min(0.22), (y[1] - y[0]).min(0.12)];
    let [x0, y0] = [x[0], y[0]];
    let mut s = f.ink(&k.dark, &[oblong([x0, x0 + w], [y0, y0 + h])], 0.003);
    let mut line = vec![];
    for i in 0..3 {
        let v = y0 + h * (0.16 + 0.26 * i as f64);
        let long = g.rng.between(0.3, 0.6);
        line.push(oblong(
            [x0 + 0.34 * w, x0 + (0.34 + long) * w],
            [v, v + 0.13 * h],
        ));
    }
    s += &f.ink(&k.white, &line, 0.0055);
    s += &f.ink(
        &k.amber,
        &[oblong(
            [x0 + 0.08 * w, x0 + 0.26 * w],
            [y0 + 0.16 * h, y0 + 0.81 * h],
        )],
        0.0055,
    );
    s
}
/// Bottles of gas side by side, with a coloured ring and a valve.
fn flasks(g: &mut Good, k: &Kit, [x0, x1]: Flat, z: f64, room: f64) -> String {
    let n = ((x1 - x0) / 0.15).floor().max(1.);
    let step = (x1 - x0) / n;
    let h = g.rng.between(0.7, 0.9) * room;
    let ring = if g.rng.unit() < 0.5 { &k.red } else { &k.amber };
    let sides = g.q.pick(6, 8, 14);
    let mut s = String::new();
    for i in 0..n as usize {
        let x = x0 + (i as f64 + 0.5) * step;
        let y = -0.14 + g.rng.between(-0.02, 0.02);
        let tube = |mat: &str, line: &[Flat]| {
            let line: Vec<_> = line
                .iter()
                .map(|[r, h]| format!("{},{},{},{}", neat(x), neat(y), neat(z + h), neat(*r)))
                .collect();
            format!("  tube {mat} {} steps=1 sides={sides}\n", line.join(" "))
        };
        s += &tube(
            if i % 2 == 0 { &k.white } else { &k.grey },
            &[[0.064, 0.], [0.066, h - 0.075], [0.03, h - 0.034]],
        );
        s += &tube(ring, &[[0.0675, 0.58 * h], [0.0675, 0.66 * h]]);
        s += &tube(&k.dark, &[[0.022, h - 0.036], [0.026, h]]);
    }
    s
}
/// A rack of steel with boxes and bottles on its boards.
fn cargo(g: &mut Good) {
    let k = Kit::new(g);
    let [a, b] = [0.5 * g.size[0], 0.5 * g.size[1]];
    let h = g.size[2];
    let mut s = String::new();
    for x in [-1., 1.] {
        for y in [-1., 1.] {
            let [u, v] = [x * (a - 0.03), y * (b - 0.03)];
            s += &block(&k.dark, [u - 0.03, v - 0.03, 0.], [u + 0.03, v + 0.03, h]);
        }
        let u = x * (a - 0.03);
        for z in [0.35, 1.05] {
            s += &bar(
                &k.metal,
                [u, 0.05 - b, z],
                [u, b - 0.05, z + 0.5],
                [1., 0., 0.],
                [0.02, 0.03],
                Cut::Square,
            );
        }
    }
    let levels = [0.12, 0.73, 1.29, h - 0.06];
    let front = Face::front(-b);
    for (i, z) in levels.into_iter().enumerate() {
        s += &k.slab(
            &k.grey,
            [0.05 - a, 0.02 - b, z],
            [a - 0.05, b - 0.02, z + 0.04],
            0.,
        );
        s += &front.plate(
            &k.white,
            [0.055 - a, a - 0.055],
            [z - 0.02, z + 0.045],
            [-0.025, 0.],
        );
        if k.fine() {
            let u = 0.1 - a + 0.3 * i as f64;
            s += &front.ink(
                &k.red,
                &[oblong([u, u + 0.16], [z - 0.005, z + 0.03])],
                0.0025,
            );
            s += &front.ink(
                &k.glow,
                &[oblong([a - 0.2, a - 0.1], [z + 0.006, z + 0.018])],
                0.0025,
            );
        }
    }
    // Each rack has another order of what its boards carry.
    let turn = g.variant % 3;
    for (i, z) in levels[..3].iter().enumerate() {
        let room = levels[i + 1] - z - 0.1;
        let lo = z + 0.0395;
        let mut x = 0.09 - a;
        let mut n = 3 * i + turn;
        while x < a - 0.3 {
            let w = g.rng.between(0.3, 0.62).min(a - 0.08 - x);
            let last = a - 0.08 - x - w < 0.3;
            n += 1;
            if last && g.rng.unit() < 0.4 {
                // A gap where something was taken.
                x += w;
                continue;
            }
            let y = [0.05 - b + g.rng.between(0., 0.05), b - 0.07];
            if n % 4 == turn && k.fine() {
                s += &flasks(g, &k, [x, x + w], lo, room);
            } else if n % 3 == 0 && room > 0.4 {
                // Flat boxes on each other, the upper ones a little askew.
                let h = g.rng.between(0.12, 0.15);
                let mut z = lo;
                for j in 0..if room > 0.44 { 3 } else { 2 } {
                    let e = 0.02 * j as f64;
                    let shy = g.rng.between(0., 0.03);
                    let x = [x + e, x + w - 0.5 * e - shy];
                    s += &bin(g, &k, x, [y[0] + e, y[1]], [z, z + h]);
                    z += h - 0.0005;
                }
            } else {
                let tall = room * g.rng.between(0.45, 0.94);
                s += &bin(g, &k, [x, x + w], y, [lo, lo + tall]);
            }
            x += w + 0.03;
        }
    }
    g.add(&s);
}

/// Plants in water under strips of light.
fn garden(g: &mut Good) {
    let k = Kit::new(g);
    let leaf = g.own("DeckLeaf", "4c8a3a detail=foliage rough=.62 bump=.1");
    let pale = g.own("DeckSprout", "8fb84a detail=foliage rough=.62 bump=.1");
    let [a, b] = [0.5 * g.size[0], 0.5 * g.size[1]];
    let h = g.size[2];
    let mut s = String::new();
    for x in [[-a, 0.05 - a], [a - 0.05, a]] {
        s += &k.slab(&k.white, [x[0], -b, 0.], [x[1], b, h], 0.012);
    }
    s += &ends(&k, a, [0.06 - b, b - 0.06], [0.14, h - 0.12]);
    let levels = [0.1, 0.66, 1.22];
    for z in levels {
        s += &k.slab(
            &k.white,
            [0.048 - a, 0.02 - b, z],
            [a - 0.048, b - 0.02, z + 0.13],
            0.012,
        );
        s += &block(
            &k.dark,
            [0.09 - a, 0.05 - b, z + 0.12],
            [a - 0.09, b - 0.05, z + 0.134],
        );
        let f = Face::front(0.02 - b);
        s += &f.plate(
            &k.line,
            [0.1 - a, a - 0.1],
            [z + 0.03, z + 0.04],
            [-0.01, 0.003],
        );
    }
    s += &k.slab(
        &k.white,
        [0.048 - a, 0.02 - b, h - 0.07],
        [a - 0.048, b - 0.02, h - 0.01],
        0.012,
    );
    for z in [levels[1], levels[2], h - 0.07] {
        s += &block(
            &k.glow,
            [0.1 - a, -0.04, z - 0.012],
            [a - 0.1, 0.04, z + 0.004],
        );
    }
    let n = k.q.pick(4, 5, 7);
    let step = (2. * a - 0.22) / n as f64;
    for (i, z) in levels.into_iter().enumerate() {
        for m in [-1., 1.] {
            let mats = [&leaf, &pale];
            let mat = mats[usize::from((i % 2 == 0) == (m > 0.))];
            let r = (0.5 * step + 0.012).min(0.136);
            for j in 0..n {
                let x = 0.11 - a + (j as f64 + 0.5) * step;
                let at = [x, m * 0.105, z + 0.13];
                let tall = [0.17, 0.3, 0.22][i] * g.rng.between(0.8, 1.05);
                s += &sprout(g, mat, at, [r, tall], k.q.pick(4, 6, 8));
            }
        }
    }
    g.add(&s);
}
/// A plant whose `n` leaves rise from its heart and bend outwards.
fn sprout(g: &mut Good, mat: &str, at: Point, [r, h]: Flat, n: usize) -> String {
    let turn = g.rng.unit();
    let mut points = vec![go(at, 0.3 * h, [0., 0., 1.]), go(at, -0.01, [0., 0., 1.])];
    let mut faces = vec![];
    for i in 0..2 * n {
        let (s, c) = libm::sincos(PI * (turn + i as f64) / n as f64);
        let [out, up] = if i % 2 == 0 {
            [g.rng.between(0.75, 1.05) * r, g.rng.between(0.6, 1.) * h]
        } else {
            [0.3 * r, 0.24 * h]
        };
        points.push([at[0] + out * c, at[1] + out * s, at[2] + up]);
        let [p, q] = [2 + i, 2 + (i + 1) % (2 * n)];
        faces.extend([[0, p, q], [1, q, p]]);
    }
    mesh(mat, &points, &faces)
}

/// Two beds above each other between white walls, with a ladder at the foot.
fn bunk(g: &mut Good) {
    let k = Kit::new(g);
    let [a, b] = [0.5 * g.size[0], 0.5 * g.size[1]];
    let h = g.size[2];
    let blue = cloth(g, "BedBlanket", "4d6170");
    let sheet = cloth(g, "BedSheet", "e9ebea");
    let mut s = String::new();
    // Head and foot. The head has a wing on both sides.
    let c = 0.12;
    let tall = [[a, 0.], [a, h - c], [a - c, h]];
    let place = |x: f64, z: f64, y: f64| [x, y, z];
    s += &panel(&k.white, &mirrored(&tall), [b, b - 0.07], 0.01, &place);
    s += &panel(&k.white, &mirrored(&tall), [-b, 0.05 - b], 0.01, &place);
    for z in [0.16, 1.12] {
        s += &k.slab(
            &k.dark,
            [0.05 - a, 0.04 - b, z - 0.05],
            [a - 0.05, b - 0.06, z + 0.02],
            0.,
        );
        s += &k.slab(
            &k.white,
            [0.01 - a, 0.04 - b, z],
            [a - 0.01, b - 0.06, z + 0.2],
            0.02,
        );
        s += &pad(
            k.q,
            &sheet,
            &couch(a - 0.06, [0.08 - b, b - 0.1]),
            z + 0.19,
            0.14,
        );
        s += &pad(
            k.q,
            &blue,
            &couch(a - 0.045, [0.07 - b, 0.42]),
            z + 0.21,
            0.145,
        );
        s += &pad(
            k.q,
            &sheet,
            &couch(0.33, [b - 0.46, b - 0.13]),
            z + 0.31,
            0.11,
        );
        let f = Face::front(b - 0.07);
        // A lamp to read by and a small screen.
        s += &f.plate(&k.glow, [-0.3, 0.3], [z + 0.72, z + 0.745], [-0.01, 0.012]);
        if k.fine() {
            s += &display(g, &k, &f, [-0.16, 0.16], [z + 0.48, z + 0.67], Show::Rows);
        }
        for m in [-1., 1.] {
            let e = Face::front(0.).turn(90. * m);
            let e = Face {
                o: [m * (a - 0.01), 0., 0.],
                ..e
            };
            s += &e.plate(
                &k.glow,
                [0.12 - b, b - 0.2],
                [z + 0.012, z + 0.024],
                [-0.01, 0.004],
            );
            if k.fine() {
                s += &e.plate(&k.grey, [-0.36, 0.36], [z + 0.06, z + 0.15], [-0.01, 0.006]);
                s += &e.ink(&k.red, &[oblong([0.4, 0.46], [z + 0.09, z + 0.12])], 0.003);
            }
        }
    }
    // Rails keep the upper sleeper in.
    for m in [-1., 1.] {
        let x = m * (a - 0.03);
        let line = [[x, 0.06, 1.31], [x, 0.06, 1.56], [x, b - 0.05, 1.56]];
        s += &tube(k.q, &k.metal, &bent(&line, 0.05, k.q.pick(1, 2, 4)), 0.014);
    }
    let y = -b;
    for m in [-1., 1.] {
        s += &block(
            &k.metal,
            [m * 0.2 - 0.014, y - 0.03, 0.25],
            [m * 0.2 + 0.014, y - 0.004, 1.75],
        );
        for z in [0.3, 1.7] {
            s += &block(
                &k.dark,
                [m * 0.2 - 0.02, y - 0.022, z - 0.02],
                [m * 0.2 + 0.02, y + 0.01, z + 0.02],
            );
        }
    }
    for i in 0..5 {
        let z = 0.36 + 0.29 * i as f64;
        s += &block(&k.metal, [-0.2, y - 0.028, z], [0.2, y - 0.006, z + 0.03]);
    }
    g.add(&s);
}
/// The outline of a mattress or a pillow.
fn couch(a: f64, [y0, y1]: Flat) -> Vec<Flat> {
    let c = 0.05;
    mirrored(&[[a - c, y0], [a, y0 + c], [a, y1 - c], [a - c, y1]])
}

/// Three narrow lockers side by side.
fn lockers(g: &mut Good) {
    let k = Kit::new(g);
    let [a, b] = [0.5 * g.size[0], 0.5 * g.size[1]];
    let h = g.size[2];
    let mut s = k.body([-a, a], [0.02 - b, b], [0., h - 0.05]);
    s += &k.slab(
        &k.dark,
        [0.03 - a, 0.05 - b, h - 0.055],
        [a - 0.03, b - 0.03, h],
        0.015,
    );
    s += &ends(&k, a, [0.08 - b, b - 0.06], [0.16, h - 0.14]);
    let f = Face::front(0.02 - b);
    s += &f.plate(
        &k.glow,
        [0.05 - a, a - 0.05],
        [h - 0.075, h - 0.063],
        [-0.01, 0.003],
    );
    let w = (2. * a - 0.08) / 3.;
    for i in 0..3 {
        let x = [0.045 - a + i as f64 * w, 0.035 - a + (i + 1) as f64 * w];
        let mat = if i == 1 { &k.grey } else { &k.white };
        s += &f.tile(
            &k.dark,
            [x[0] - 0.004, x[1] + 0.004],
            [0.106, h - 0.1],
            [-0.01, 0.004],
            0.03,
        );
        s += &f.tile(mat, x, [0.11, h - 0.104], [-0.01, 0.018], 0.03);
        if !k.fine() {
            continue;
        }
        let mid = 0.5 * (x[0] + x[1]);
        let on = Face {
            o: f.at([0., 0.], 0.018),
            ..f
        };
        s += &slots(&k, &on, [mid - 0.1, mid + 0.1], [h - 0.36, h - 0.2], 4);
        s += &slots(&k, &on, [mid - 0.1, mid + 0.1], [0.2, 0.32], 3);
        s += &on.plate(
            &k.dark,
            [x[1] - 0.08, x[1] - 0.04],
            [0.95, 1.17],
            [-0.004, 0.004],
        );
        s += &on.plate(
            &k.metal,
            [x[1] - 0.068, x[1] - 0.052],
            [0.98, 1.14],
            [0., 0.018],
        );
        let lamp = if i == 2 { &k.amber } else { &k.line };
        s += &on.ink(
            lamp,
            &[oblong([x[1] - 0.075, x[1] - 0.045], [1.19, 1.205])],
            0.003,
        );
        s += &on.ink(
            &k.red,
            &[oblong([mid - 0.1, mid - 0.02], [1.5, 1.56])],
            0.003,
        );
        s += &on.ink(
            &k.dark,
            &[
                oblong([mid, mid + 0.1], [1.5, 1.515]),
                oblong([mid, mid + 0.07], [1.53, 1.545]),
            ],
            0.003,
        );
    }
    g.add(&s);
}

/// A cold store, an oven and a machine for drinks in one wall.
fn tower(g: &mut Good) {
    let k = Kit::new(g);
    let [a, b] = [0.5 * g.size[0], 0.5 * g.size[1]];
    let h = g.size[2];
    let mut s = k.body([-a, a], [0.03 - b, b], [0., h]);
    s += &ends(&k, a, [0.1 - b, b - 0.08], [0.18, h - 0.12]);
    let f = Face::front(0.03 - b);
    s += &f.tile(
        &k.metal,
        [0.04 - a, -0.03],
        [0.1, 1.22],
        [-0.01, 0.025],
        0.03,
    );
    s += &f.tile(
        &k.metal,
        [0.04 - a, -0.03],
        [1.25, h - 0.06],
        [-0.01, 0.025],
        0.03,
    );
    s += &f.tile(&k.grey, [0.02, a - 0.04], [0.1, 0.74], [-0.01, 0.02], 0.03);
    // The oven glows a little.
    s += &f.tile(
        &k.dark,
        [0.02, a - 0.04],
        [0.77, 1.22],
        [-0.01, 0.022],
        0.03,
    );
    let on = Face {
        o: f.at([0., 0.], 0.024),
        ..f
    };
    s += &on.ink(&k.amber, &[oblong([0.09, a - 0.11], [0.86, 0.89])], 0.002);
    // A niche with two taps above a grid.
    s += &f.tile(
        &k.dark,
        [0.02, a - 0.04],
        [1.25, 1.66],
        [-0.01, 0.004],
        0.03,
    );
    s += &f.plate(&k.metal, [0.05, a - 0.07], [1.265, 1.285], [-0.01, 0.03]);
    s += &f.plate(&k.white, [0.02, a - 0.04], [1.6, 1.69], [-0.01, 0.03]);
    s += &display(
        g,
        &k,
        &Face {
            o: f.at([0., 0.], 0.004),
            ..f
        },
        [0.05, a - 0.07],
        [1.72, h - 0.07],
        Show::Bars,
    );
    if k.fine() {
        for z in [[1.05, 1.17], [1.3, 1.42]] {
            s += &on.plate(&k.dark, [-0.085, -0.06], z, [0., 0.03]);
        }
        s += &on.plate(&k.metal, [0.06, a - 0.08], [1.165, 1.185], [0., 0.035]);
        s += &on.plate(&k.dark, [0.2, 0.42], [0.66, 0.685], [-0.004, 0.02]);
        for x in [0.19, 0.42] {
            s += &turned_along(
                &k.metal,
                [x, 0.02 - b, 1.61],
                [0., 0., -1.],
                &[[0., 0.022], [0.05, 0.022], [0.08, 0.01]],
                6,
            );
            s += &stack(
                &k.white,
                [x, 0.022 - b],
                Cut::Round(7),
                &[[0.05, 0.03, 1.28], [0.07, 0.03, 1.37]],
            );
        }
        s += &on.ink(
            &k.line,
            &[oblong([-0.3, -0.12], [h - 0.2, h - 0.185])],
            0.003,
        );
        s += &on.ink(
            &k.red,
            &[oblong([0.08 - a, 0.2 - a], [h - 0.2, h - 0.17])],
            0.003,
        );
    }
    g.add(&s);
}
/// A counter with a basin, a tap and warm plates.
fn galley(g: &mut Good) {
    let k = Kit::new(g);
    let [a, b] = [0.5 * g.size[0], 0.5 * g.size[1]];
    let top = 0.93;
    let mut s = k.body([-a, a], [0.05 - b, b], [0., top - 0.16]);
    // The top lies around the basin.
    let [x0, x1, y0, y1] = [0.12, 0.64, 0.14 - b, b - 0.16];
    for (p, q) in [
        ([-a, -b], [x0, b]),
        ([x1, -b], [a, b]),
        ([x0 - 0.001, -b], [x1 + 0.001, y0]),
        ([x0 - 0.001, y1], [x1 + 0.001, b]),
    ] {
        s += &block(&k.metal, [p[0], p[1], top - 0.04], [q[0], q[1], top]);
    }
    s += &block(&k.white, [-a, 0.05 - b, top - 0.165], [x0, b, top - 0.035]);
    s += &block(&k.white, [x1, 0.05 - b, top - 0.165], [a, b, top - 0.035]);
    s += &block(
        &k.white,
        [x0 - 0.002, 0.05 - b, top - 0.165],
        [x1 + 0.002, y0, top - 0.035],
    );
    s += &block(
        &k.white,
        [x0 - 0.002, y1, top - 0.165],
        [x1 + 0.002, b, top - 0.035],
    );
    s += &block(
        &k.dark,
        [x0 - 0.01, y0 - 0.01, top - 0.165],
        [x1 + 0.01, y1 + 0.01, top - 0.14],
    );
    let r = [x0 + 0.26, b - 0.09, 0.];
    let line = [
        [r[0], r[1], top - 0.01],
        [r[0], r[1], top + 0.11],
        [r[0], r[1] - 0.18, top + 0.11],
        [r[0], r[1] - 0.18, top + 0.06],
    ];
    s += &tube(k.q, &k.metal, &bent(&line, 0.05, k.q.pick(1, 2, 4)), 0.014);
    let deck = Face::lean([0., 0., top], 0.);
    s += &deck.tile(&k.dark, [-0.72, -0.12], [-0.24, 0.24], [-0.01, 0.004], 0.04);
    let mut rings = arc([-0.57, 0.02], [0.075, 0.09], [0., 1.], k.q.pick(6, 12, 20));
    s += &deck.ink(&k.amber, &rings, 0.007);
    rings = arc([-0.27, 0.02], [0.095, 0.11], [0., 1.], k.q.pick(6, 12, 20));
    s += &deck.ink(&k.grey, &rings, 0.007);
    let f = Face::front(0.05 - b);
    s += &f.plate(
        &k.glow,
        [0.03 - a, a - 0.03],
        [top - 0.056, top - 0.045],
        [-0.01, 0.003],
    );
    for (i, x) in [[-0.77, -0.27], [-0.25, 0.25], [0.27, 0.77]]
        .into_iter()
        .enumerate()
    {
        s += &f.tile(&k.grey, x, [0.1, top - 0.19], [-0.01, 0.014], 0.025);
        s += &f.plate(
            &k.dark,
            [x[0] + 0.15, x[1] - 0.15],
            [top - 0.25, top - 0.225],
            [0., 0.026],
        );
        if k.fine() && i == 1 {
            let on = Face {
                o: f.at([0., 0.], 0.014),
                ..f
            };
            s += &on.ink(&k.red, &[oblong([0.12, 0.2], [0.16, 0.19])], 0.003);
        }
    }
    // Jars and a stack of trays keep to the wall.
    if k.fine() {
        for (x, r, t, mat) in [
            (-0.68, 0.05, 0.11, &k.white),
            (-0.56, 0.045, 0.09, &k.red),
            (-0.45, 0.04, 0.115, &k.grey),
        ] {
            let rows = [
                [2. * r, 2. * r, top - 0.002],
                [2. * r, 2. * r, top + 0.8 * t],
                [1.2 * r, 1.2 * r, top + t],
            ];
            s += &stack(mat, [x, b - 0.065], Cut::Round(8), &rows);
        }
    }
    g.add(&s);
}

/// A machine that prints parts behind a wide opening.
fn printer(g: &mut Good) {
    let k = Kit::new(g);
    let [a, b] = [0.5 * g.size[0], 0.5 * g.size[1]];
    let h = g.size[2];
    let (low, high) = (0.78, 1.62);
    let x1 = a - 0.4;
    let mut s = k.body([-a, a], [-b, b], [0., low]);
    s += &k.slab(&k.white, [-a, -b, high], [a, b, h - 0.1], 0.02);
    s += &k.slab(
        &k.dark,
        [0.1 - a, 0.1 - b, h - 0.105],
        [a - 0.5, b - 0.1, h],
        0.03,
    );
    s += &k.slab(&k.white, [x1, -b, low - 0.001], [a, b, high + 0.001], 0.);
    s += &k.slab(
        &k.white,
        [-a, -b, low - 0.001],
        [0.07 - a, b, high + 0.001],
        0.,
    );
    s += &block(
        &k.dark,
        [0.06 - a, b - 0.05, low - 0.001],
        [x1 + 0.01, b, high + 0.001],
    );
    // The chamber: bed, rails, head and a half finished wheel.
    s += &block(
        &k.dark,
        [0.069 - a, 0.05 - b, low - 0.001],
        [x1 + 0.001, b - 0.04, low + 0.02],
    );
    let mid = 0.5 * (x1 + 0.07 - a);
    s += &k.slab(
        &k.metal,
        [mid - 0.4, -0.3, low + 0.018],
        [mid + 0.4, 0.3, low + 0.07],
        0.008,
    );
    s += &block(
        &k.glow,
        [0.1 - a, 0.02 - b, high - 0.02],
        [x1 - 0.03, 0.06 - b, high + 0.004],
    );
    for y in [-0.05, 0.09] {
        s += &tube(
            k.q,
            &k.metal,
            &[[0.06 - a, y, 1.36], [x1 + 0.01, y, 1.36]],
            0.014,
        );
    }
    s += &k.slab(
        &k.red,
        [mid - 0.02, -0.1, 1.28],
        [mid + 0.18, 0.14, 1.46],
        0.012,
    );
    s += &turned_along(
        &k.metal,
        [mid + 0.08, 0.02, 1.285],
        [0., 0., -1.],
        &[[0., 0.04], [0.06, 0.035], [0.12, 0.01]],
        k.q.pick(5, 7, 12),
    );
    let n = k.q.pick(6, 12, 18);
    let wheel = |r: f64, z: Flat, mat: &str| {
        turned_along(
            mat,
            [mid + 0.02, 0.02, 0.],
            [0., 0., 1.],
            &[[z[0], r], [z[1], r]],
            n,
        )
    };
    s += &wheel(0.2, [low + 0.069, low + 0.17], &k.white);
    s += &wheel(0.09, [low + 0.169, low + 0.27], &k.white);
    s += &wheel(0.095, [low + 0.27, low + 0.284], &k.amber);
    if k.fine() {
        for i in 0..8 {
            let (sin, cos) = libm::sincos(TAU * i as f64 / 8.);
            let p = [mid + 0.02 + 0.205 * cos, 0.02 + 0.205 * sin];
            s += &block(
                &k.white,
                [p[0] - 0.03, p[1] - 0.03, low + 0.071],
                [p[0] + 0.03, p[1] + 0.03, low + 0.165],
            );
        }
    }
    s += &ends(&k, a, [0.1 - b, b - 0.1], [0.16, h - 0.24]);
    let f = Face::front(-b);
    s += &display(g, &k, &f, [x1 + 0.05, a - 0.05], [1.3, 1.56], Show::Dial);
    s += &keys(g, &k, &f, [x1 + 0.05, a - 0.05], [1.12, 1.26], [4, 2]);
    s += &f.plate(
        &k.glow,
        [0.03 - a, a - 0.03],
        [low - 0.05, low - 0.037],
        [-0.01, 0.003],
    );
    s += &f.ink(
        &k.red,
        &[oblong([0.08 - a, 0.5 - a], [high + 0.1, high + 0.13])],
        0.003,
    );
    for x in [[0.05 - a, -0.02], [0.02, a - 0.05]] {
        s += &f.tile(&k.grey, x, [0.12, low - 0.08], [-0.01, 0.014], 0.03);
        let on = Face {
            o: f.at([0., 0.], 0.014),
            ..f
        };
        s += &slots(&k, &on, [x[0] + 0.12, x[1] - 0.12], [0.24, 0.52], 5);
    }
    g.add(&s);
}

/// A box for freight with ribs, dark corners and labels. Others stand on it.
fn freight(g: &mut Good) {
    let k = Kit::new(g);
    let [a, b] = [0.5 * g.size[0], 0.5 * g.size[1]];
    let h = g.size[2];
    let second = g.variant != FREIGHT;
    let hull = if second { &k.red } else { &k.white };
    let mut s = k.slab(
        hull,
        [0.02 - a, 0.02 - b, 0.05],
        [a - 0.02, b - 0.02, h - 0.05],
        0.,
    );
    // Frames at both ends and a lid that lies lower than they do.
    for m in [-1., 1.] {
        let x = [m * a, m * (a - 0.09)];
        let x = [x[0].min(x[1]), x[0].max(x[1])];
        s += &k.slab(&k.dark, [x[0], -b, 0.], [x[1], b, h], 0.02);
    }
    s += &k.slab(
        &k.grey,
        [0.088 - a, 0.01 - b, h - 0.07],
        [a - 0.088, b - 0.01, h - 0.015],
        0.012,
    );
    s += &block(
        &k.dark,
        [0.088 - a, 0.03 - b, 0.02],
        [a - 0.088, b - 0.03, 0.06],
    );
    for turn in [90., 270.] {
        let f = Face::front(0.).turn(turn);
        let f = Face {
            o: f.at([0., 0.], a),
            ..f
        };
        s += &f.tile(
            hull,
            [0.07 - b, b - 0.07],
            [0.09, h - 0.09],
            [-0.01, 0.008],
            0.04,
        );
        s += &f.plate(&k.dark, [-0.12, 0.12], [0.46, 0.52], [0., 0.014]);
    }
    for turn in [0., 180.] {
        let f = Face::front(0.).turn(turn);
        let f = Face {
            o: f.at([0., 0.], b - 0.02),
            ..f
        };
        for x in [-0.27, 0.27] {
            s += &f.plate(
                hull,
                [x - 0.035, x + 0.035],
                [0.06, h - 0.075],
                [-0.005, 0.018],
            );
        }
        s += &f.plate(&k.dark, [-0.1, 0.1], [h - 0.17, h - 0.11], [-0.005, 0.012]);
        s += &f.plate(&k.metal, [-0.08, 0.08], [h - 0.15, h - 0.13], [0.01, 0.024]);
        if k.fine() {
            s += &label(g, &k, &f, [-0.2, 0.05], [0.24, 0.4]);
            let mark = if second { &k.white } else { &k.red };
            let bits: Vec<_> = (0..3)
                .map(|i| {
                    let x = 0.33 + 0.05 * i as f64;
                    [
                        [x, 0.14],
                        [x + 0.025, 0.14],
                        [x + 0.055, 0.24],
                        [x + 0.03, 0.24],
                    ]
                })
                .collect();
            s += &f.ink(mark, &bits, 0.003);
        }
    }
    g.add(&s);
}

/// A post with a screen for people who pass by.
fn pillar(g: &mut Good) {
    let k = Kit::new(g);
    let [w, d, h] = g.size;
    let a = 0.5 * w;
    let mut s = shell(
        &k.dark,
        [0., 0.],
        [0.86 * w, 0.9 * d, 0.1],
        &[[0., 0.], [0., 0.03], [0.02, 0.045]],
    );
    s += &rim(
        &k.glow,
        [0.43 * w - 0.02, 0.45 * d - 0.02],
        0.09,
        &[[-0.02, 0.044], [0., 0.044], [0., 0.052], [-0.02, 0.052]],
    );
    s += &stack(
        &k.white,
        [0., 0.06],
        Cut::Soft(0.03),
        &[[0.28, 0.2, 0.044], [0.2, 0.13, 0.5], [0.22, 0.14, h - 0.2]],
    );
    let f = Face::lean([0., -0.21, h - 0.26], 32.);
    s += &f.tile(&k.white, [-a, a], [-0.03, 0.44], [-0.055, 0.], 0.05);
    let show = [Show::Plan, Show::Rows][g.variant % 2];
    s += &display(g, &k, &f, [0.05 - a, a - 0.05], [0.1, 0.41], show);
    s += &keys(g, &k, &f, [0.08 - a, a - 0.08], [0.005, 0.075], [8, 1]);
    if k.fine() {
        let post = Face::front(-0.02);
        s += &post.plate(&k.line, [-0.008, 0.008], [0.3, 0.75], [-0.05, -0.003]);
    }
    g.add(&s);
}

/// The seat of whoever leads: high wings and a panel on each arm.
fn command(g: &mut Good) {
    let k = Kit::new(g);
    let [w, d, h] = g.size;
    let [a, b] = [0.5 * w, 0.5 * d];
    let blue = cloth(g, "ChairVelvet", "4d6170");
    let mut s = shell(
        &k.dark,
        [0., 0.],
        [w, d, 0.2],
        &[[0., 0.], [0., 0.05], [0.03, 0.08]],
    );
    s += &rim(
        &k.glow,
        [a - 0.028, b - 0.028],
        0.18,
        &[[-0.02, 0.078], [0., 0.078], [0., 0.088], [-0.02, 0.088]],
    );
    s += &stack(
        &k.white,
        [0., 0.03],
        Cut::Soft(0.08),
        &[
            [0.5, 0.5, 0.078],
            [0.3, 0.3, 0.2],
            [0.3, 0.3, 0.27],
            [0.56, 0.56, 0.36],
        ],
    );
    s += &k.slab(
        &k.white,
        [-0.33, 0.06 - b, 0.35],
        [0.33, b - 0.14, 0.42],
        0.03,
    );
    let seat = mirrored(&[
        [0.24, 0.08 - b],
        [0.28, 0.13 - b],
        [0.28, b - 0.26],
        [0.25, b - 0.2],
    ]);
    s += &pad(k.q, &blue, &seat, 0.415, 0.08);
    // The back leans and grows narrower towards the head.
    let f = Face::lean([0., b - 0.24, 0.42], 82.);
    let place = |u: f64, v: f64, o: f64| f.at([u, v], o);
    let tall = (h - 0.42) / 0.99;
    let outline = [
        [0.27, -0.06],
        [0.36, 0.3],
        [0.36, 0.85],
        [0.27, 1.05],
        [0.23, tall - 0.08],
        [0.15, tall],
    ];
    s += &panel(&k.white, &mirrored(&outline), [-0.07, 0.01], 0.015, &place);
    let light = [[0.375, 0.32], [0.375, 0.84]];
    s += &panel(&k.glow, &mirrored(&light), [-0.04, -0.028], 0., &place);
    for (x, y, out) in [
        (0.24, [0.05, 0.42], 0.07),
        (0.25, [0.45, 0.8], 0.06),
        (0.17, [0.98, 1.24], 0.08),
    ] {
        let line = mirrored(&[
            [x - 0.04, y[0]],
            [x, y[0] + 0.05],
            [x, y[1] - 0.05],
            [x - 0.04, y[1]],
        ]);
        s += &panel(&blue, &line, [0.005, out], 0.025, &place);
    }
    // Wings beside the shoulders.
    for m in [-1., 1.] {
        let line = [[-0.02, 0.32], [0.16, 0.4], [0.16, 0.74], [-0.02, 0.86]];
        let ring = |x: f64| {
            line.iter()
                .map(|[o, v]| f.at([m * x, *v], *o))
                .collect::<Vec<_>>()
        };
        s += &loft(&k.white, &[ring(0.31), ring(0.35)]);
        // An arm carries a small screen or keys.
        let x = m * (a - 0.1);
        s += &k.slab(
            &k.white,
            [x - 0.08, 0.1 - b, 0.6],
            [x + 0.08, b - 0.2, 0.68],
            0.02,
        );
        let u = [m * 0.29, m * (a - 0.03)];
        s += &k.slab(
            &k.dark,
            [u[0].min(u[1]), -0.1, 0.36],
            [u[0].max(u[1]), 0.12, 0.61],
            0.01,
        );
        let top = Face::lean([x, 0.1 - b, 0.68], 0.);
        if m < 0. {
            s += &display(g, &k, &top, [-0.065, 0.065], [0.02, 0.22], Show::Rows);
        } else {
            s += &keys(g, &k, &top, [-0.065, 0.065], [0.02, 0.22], [3, 5]);
        }
    }
    g.add(&s);
}

/// Two suits for outside, their helmets above them.
fn suits(g: &mut Good) {
    let k = Kit::new(g);
    let [w, d, h] = g.size;
    let [a, b] = [0.5 * w, 0.5 * d];
    let suit = cloth(g, "DeckSuit", "d3d6d3");
    let mut s = k.body([-a, a], [-b, b], [0., 0.16]);
    s += &block(
        &k.dark,
        [0.03 - a, b - 0.06, 0.15],
        [a - 0.03, b - 0.02, h - 0.04],
    );
    for x in [[-a, 0.06 - a], [-0.03, 0.03], [a - 0.06, a]] {
        s += &k.slab(&k.white, [x[0], 0.12 - b, 0.15], [x[1], b, h], 0.012);
    }
    s += &k.slab(
        &k.white,
        [0.05 - a, 0.12 - b, h - 0.07],
        [a - 0.05, b, h - 0.002],
        0.012,
    );
    s += &block(
        &k.glow,
        [0.08 - a, 0.15 - b, h - 0.078],
        [a - 0.08, 0.18 - b, h - 0.066],
    );
    let q = k.q;
    for m in [-1., 1.] {
        let x = m * 0.5 * a;
        let y = 0.03;
        // Boots, legs, trunk and arms, then the pack behind.
        for e in [-1., 1.] {
            let u = x + e * 0.085;
            s += &k.slab(
                &k.dark,
                [u - 0.055, y - 0.17, 0.158],
                [u + 0.055, y + 0.09, 0.27],
                0.02,
            );
            let rows = [
                [0.13, 0.14, 0.26],
                [0.12, 0.13, 0.5],
                [0.15, 0.16, 0.56],
                [0.155, 0.17, 0.86],
            ];
            s += &stack(&suit, [u, y], Cut::Soft(0.04), &rows);
            let p = x + e * 0.2;
            let arm = [
                [p - e * 0.03, y, 1.34],
                [p + e * 0.035, y - 0.01, 1.08],
                [p + e * 0.03, y - 0.05, 0.86],
            ];
            s += &sweep(&suit, &arm, [1., 0., 0.], Cut::Soft(0.035), |t| {
                [0.11 - 0.02 * t, 0.12 - 0.02 * t]
            });
            s += &k.slab(
                &k.dark,
                [p + e * 0.03 - 0.045, y - 0.1, 0.76],
                [p + e * 0.03 + 0.045, y - 0.005, 0.87],
                0.015,
            );
        }
        let rows = [
            [0.3, 0.2, 0.83],
            [0.32, 0.22, 0.92],
            [0.34, 0.24, 1.2],
            [0.36, 0.22, 1.33],
            [0.2, 0.18, 1.41],
        ];
        s += &stack(&suit, [x, y], Cut::Soft(0.06), &rows);
        s += &block(
            &k.dark,
            [x - 0.14, y + 0.08, 0.95],
            [x + 0.14, b - 0.05, 1.35],
        );
        let f = Face {
            o: [x, y - 0.12, 0.],
            ..Face::front(0.)
        };
        s += &f.tile(&k.grey, [-0.09, 0.09], [1.08, 1.25], [-0.03, 0.03], 0.02);
        s += &collar(q, &k.metal, [x, y, 1.4], 0.115, 0.03);
        s += &format!(
            "  orb {} {} {} sides={}\n",
            k.white,
            show([x, y, 1.555]),
            show([0.15, 0.15, 0.155]),
            q.pick(6, 10, 18)
        );
        // The visor is a second skin on the front of the helmet.
        s += &format!(
            "  orb {} {} {} sides={}\n",
            k.screen,
            show([x, y - 0.05, 1.56]),
            show([0.13, 0.12, 0.115]),
            q.pick(6, 10, 18)
        );
        if k.fine() {
            let on = Face {
                o: f.at([0., 0.], 0.03),
                ..f
            };
            let mark = if m < 0. { &k.red } else { &k.amber };
            s += &on.ink(mark, &[oblong([-0.07, 0.07], [1.1, 1.12])], 0.003);
            s += &on.ink(
                &k.line,
                &[
                    oblong([-0.07, -0.02], [1.18, 1.22]),
                    oblong([0.02, 0.07], [1.18, 1.22]),
                ],
                0.003,
            );
            s += &block(
                mark,
                [x - 0.165, y - 0.125, 0.95],
                [x + 0.165, y - 0.09, 0.98],
            );
        }
    }
    g.add(&s);
}

/// A place to examine and mend: screens on a wall, a lens on an arm.
fn bench_top(g: &mut Good) {
    let k = Kit::new(g);
    let [a, b] = [0.5 * g.size[0], 0.5 * g.size[1]];
    let h = g.size[2];
    let top = 0.9;
    let mut s = k.slab(&k.white, [-a, -b, top - 0.06], [a, b, top - 0.004], 0.012);
    s += &k.slab(
        &k.grey,
        [0.05 - a, 0.04 - b, top - 0.01],
        [a - 0.05, b - 0.06, top],
        0.,
    );
    let front = Face::front(-b);
    s += &front.plate(
        &k.glow,
        [0.03 - a, a - 0.03],
        [top - 0.074, top - 0.0605],
        [-0.03, -0.012],
    );
    // A cabinet with drawers on the left, a frame on the right.
    s += &k.body(
        [0.03 - a, 0.62 - a],
        [0.06 - b, b - 0.03],
        [0., top - 0.055],
    );
    s += &k.slab(
        &k.white,
        [a - 0.12, 0.08 - b, 0.],
        [a - 0.04, b - 0.03, top - 0.055],
        0.012,
    );
    s += &k.slab(
        &k.grey,
        [0.61 - a, b - 0.09, 0.3],
        [a - 0.11, b - 0.05, top - 0.055],
        0.,
    );
    if k.fine() {
        let f = Face::front(0.06 - b);
        for z in [[0.11, 0.35], [0.365, 0.605], [0.62, 0.81]] {
            s += &f.plate(&k.grey, [0.06 - a, 0.59 - a], z, [-0.01, 0.012]);
            s += &f.plate(
                &k.dark,
                [0.24 - a, 0.41 - a],
                [z[1] - 0.06, z[1] - 0.035],
                [0., 0.022],
            );
        }
        s += &f.ink(&k.red, &[oblong([0.1 - a, 0.18 - a], [0.15, 0.18])], 0.015);
    }
    // The wall of screens.
    s += &k.slab(
        &k.dark,
        [0.04 - a, b - 0.08, top - 0.01],
        [a - 0.04, b - 0.004, h - 0.02],
        0.,
    );
    s += &k.slab(&k.white, [-a, b - 0.16, h - 0.07], [a, b, h], 0.014);
    s += &block(
        &k.glow,
        [0.06 - a, b - 0.15, h - 0.078],
        [a - 0.06, b - 0.12, h - 0.066],
    );
    let wall = Face::front(b - 0.08);
    for (x, show) in [
        ([-0.82, -0.22], Show::Plan),
        ([-0.2, 0.3], Show::Dial),
        ([0.32, 0.82], Show::Curve),
    ] {
        s += &display(g, &k, &wall, x, [1.16, 1.58], show);
    }
    s += &keys(g, &k, &wall, [-0.82, 0.3], [1.02, 1.12], [16, 2]);
    // A lens above a tray, and a case with samples.
    let deck = Face::lean([0., 0., top], 0.);
    let line = [
        [0.72, b - 0.14, top - 0.01],
        [0.72, b - 0.14, top + 0.3],
        [0.55, -0.08, top + 0.34],
    ];
    s += &tube(k.q, &k.metal, &bent(&line, 0.06, k.q.pick(1, 2, 4)), 0.013);
    s += &turned_along(
        &k.white,
        [0.55, -0.08, top + 0.355],
        [0., 0., -1.],
        &[[0., 0.05], [0.04, 0.075], [0.055, 0.075]],
        k.q.pick(6, 9, 16),
    );
    s += &turned_along(
        &k.glow,
        [0.55, -0.08, top + 0.3015],
        [0., 0., -1.],
        &[[0., 0.06], [0.005, 0.06]],
        k.q.pick(6, 9, 16),
    );
    s += &deck.tile(&k.dark, [0.38, 0.72], [-0.26, 0.02], [-0.004, 0.012], 0.03);
    s += &keys(g, &k, &deck, [-0.62, -0.26], [-0.3, -0.16], [8, 3]);
    if k.fine() {
        s += &k.slab(
            &k.red,
            [0.47, -0.17, top + 0.01],
            [0.63, -0.05, top + 0.06],
            0.01,
        );
        s += &k.slab(
            &k.white,
            [-0.8, 0.02, top - 0.002],
            [-0.42, 0.24, top + 0.07],
            0.01,
        );
        for i in 0..4 {
            let x = -0.75 + 0.09 * i as f64;
            let mat = if i == 2 { &k.amber } else { &k.line };
            let rows = [[0.045, 0.045, top + 0.065], [0.045, 0.045, top + 0.15]];
            s += &stack(mat, [x, 0.13], Cut::Round(6), &rows);
            s += &stack(
                &k.dark,
                [x, 0.13],
                Cut::Round(6),
                &[[0.05, 0.05, top + 0.149], [0.05, 0.05, top + 0.17]],
            );
        }
    }
    g.add(&s);
}

/// A small robot that holds a part, on a round foot.
fn arm(g: &mut Good) {
    let k = Kit::new(g);
    let q = k.q;
    let n = q.pick(8, 12, 18);
    let foot = 0.31;
    let up = [0., 0., 1.];
    let mut s = turned_along(
        &k.dark,
        [0.; 3],
        up,
        &[[0., foot], [0.05, foot], [0.07, 0.25]],
        n,
    );
    s += &turned_along(&k.glow, [0.; 3], up, &[[0.069, 0.225], [0.08, 0.225]], n);
    s += &turned_along(
        &k.white,
        [0.; 3],
        up,
        &[[0.079, 0.21], [0.2, 0.19], [0.25, 0.14]],
        n,
    );
    // Two links between three round joints.
    let joint = [[-0.12, 0., 0.32], [0.02, 0., 0.7], [0.24, 0., 0.56]];
    let side = [0., 1., 0.];
    s += &k.slab(&k.white, [-0.19, -0.1, 0.2], [-0.05, 0.1, 0.36], 0.02);
    for (i, (r, w)) in [(0.075, 0.13), (0.065, 0.11), (0.05, 0.09)]
        .into_iter()
        .enumerate()
    {
        let p = joint[i];
        s += &turned_along(
            &k.dark,
            [p[0], -w, p[2]],
            side,
            &[
                [0., 0.8 * r],
                [0.02, r],
                [2. * w - 0.02, r],
                [2. * w, 0.8 * r],
            ],
            n,
        );
        if k.fine() {
            s += &turned_along(
                &k.red,
                [p[0], -w - 0.004, p[2]],
                side,
                &[[0., 0.4 * r], [0.01, 0.4 * r]],
                6,
            );
        }
    }
    s += &bar(
        &k.white,
        joint[0],
        joint[1],
        side,
        [0.13, 0.09],
        Cut::Soft(0.02),
    );
    s += &bar(
        &k.white,
        joint[1],
        joint[2],
        side,
        [0.1, 0.075],
        Cut::Soft(0.02),
    );
    s += &turned_along(
        &k.metal,
        joint[2],
        [0., 0., -1.],
        &[[0.03, 0.035], [0.13, 0.035], [0.14, 0.05], [0.16, 0.05]],
        q.pick(6, 8, 14),
    );
    for m in [-1., 1.] {
        let y = m * 0.045;
        s += &block(&k.dark, [0.215, y - 0.012, 0.3], [0.265, y + 0.012, 0.405]);
    }
    s += &k.slab(&k.amber, [0.2, -0.034, 0.27], [0.28, 0.034, 0.35], 0.);
    g.add(&s);
}

/// Crystals from outside in a tray that keeps them apart from the air.
fn cradle(g: &mut Good) {
    let k = Kit::new(g);
    let [w, d, h] = g.size;
    let gem = g.own("DeckCrystal", "3f9fb4 rough=.1 glow=.01,.07,.09 smooth=4");
    let deep = g.own("DeckViolet", "6d4aa8 rough=.1 glow=.03,.01,.07 smooth=4");
    let mut s = shell(
        &k.dark,
        [0., 0.],
        [w - 0.08, d - 0.08, 0.26],
        &[[0., 0.], [0., 0.05]],
    );
    let ring = [
        [0., 0.045],
        [0., 0.13],
        [-0.03, 0.17],
        [-0.11, 0.17],
        [-0.12, 0.08],
        [-0.03, 0.045],
    ];
    s += &rim(&k.white, [0.5 * w, 0.5 * d], 0.28, &ring);
    let light = [
        [-0.125, 0.12],
        [-0.112, 0.12],
        [-0.112, 0.135],
        [-0.125, 0.135],
    ];
    s += &rim(&k.glow, [0.5 * w, 0.5 * d], 0.28, &light);
    s += &shell(
        &k.grey,
        [0., 0.],
        [w - 0.2, d - 0.2, 0.24],
        &[[0., 0.045], [0., 0.095]],
    );
    let n = k.q.pick(6, 13, 18);
    for i in 0..n {
        let t = i as f64 / n as f64;
        // The tallest stand in the middle.
        let r = 0.42 * libm::sqrt(t);
        let (sin, cos) = libm::sincos(2.4 * i as f64 + 0.4);
        let at = [1.18 * r * cos, 0.84 * r * sin, 0.085];
        let tall = (h - 0.09) * (1. - 0.72 * t) * if i == 0 { 1. } else { g.rng.between(0.75, 1.) };
        let fat = 0.05 + 0.025 * (1. - t);
        let dir = [0.7 * r * cos, 0.7 * r * sin, 1.];
        let up = tall / libm::sqrt(1. + 0.49 * r * r);
        let rows = [[0., 0.8 * fat], [0.62 * up, fat], [up, 0.012]];
        s += &turned_along(if i % 4 == 1 { &deep } else { &gem }, at, dir, &rows, 5);
    }
    let f = Face::front(-0.5 * d);
    s += &label(g, &k, &f, [-0.24, 0.], [0.058, 0.125]);
    s += &f.ink(&k.line, &[oblong([0.06, 0.24], [0.085, 0.095])], 0.003);
    g.add(&s);
}

/// Warmth for a camp without a fire: glowing rods in a cage.
fn heater(g: &mut Good) {
    let k = Kit::new(g);
    let [w, _, h] = g.size;
    let q = k.q;
    let up = [0., 0., 1.];
    let hot = g.own("DeckHeat", "ff7a30 glow=5,1.5,.2 rough=.5");
    let n = q.pick(8, 12, 20);
    let r = 0.5 * w;
    let mut s = turned_along(
        &k.dark,
        [0.; 3],
        up,
        &[[0., r], [0.05, r], [0.08, r - 0.05]],
        n,
    );
    s += &turned_along(
        &k.white,
        [0.; 3],
        up,
        &[[0.079, r - 0.12], [0.16, r - 0.2], [0.2, r - 0.22]],
        n,
    );
    s += &turned_along(
        &hot,
        [0.; 3],
        up,
        &[[0.19, 0.2], [0.24, 0.17], [h - 0.14, 0.14], [h - 0.09, 0.1]],
        q.pick(6, 9, 14),
    );
    s += &turned_along(
        &k.white,
        [0.; 3],
        up,
        &[[h - 0.1, 0.3], [h - 0.05, 0.3], [h, 0.2]],
        n,
    );
    for i in 0..6 {
        let (sin, cos) = libm::sincos(TAU * i as f64 / 6.);
        s += &bar(
            &k.dark,
            [0.33 * cos, 0.33 * sin, 0.17],
            [0.27 * cos, 0.27 * sin, h - 0.09],
            [-sin, cos, 0.],
            [0.035, 0.03],
            Cut::Square,
        );
    }
    s += "  glow 0,0,.5 power=4 range=9 color=ff9a48 radius=.15\n";
    g.add(&s);
}
