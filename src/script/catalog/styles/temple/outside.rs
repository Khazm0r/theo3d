//! The temple from outside: a podium, columns that stand half in the wall, an
//! entablature all around, a low roof of tiles and a portico before the door.
use super::super::covers::{Slope, slide};
use super::super::openings::{Drawn, Edge, Span, outwards};
use super::*;

pub(super) const MATERIALS: &str = "mat ThTempleRoof a85a3c detail=plaster age=.4 smooth=30";

/// One step of an entablature or podium: lower and upper edge, projection.
type Layer = [f64; 3];
/// The measures that all sides of one storey share.
struct Order {
    /// Upper edge of the cornice and underside of the entablature.
    top: f64,
    base: f64,
    /// Radius of the columns. Their axis lies in the face of the wall.
    r: f64,
    /// Height of the roof in the middle, its fall per metre and its overhang.
    ridge: f64,
    slope: f64,
    eave: f64,
    foot: f64,
}
/// Columns below a roof of their own, before a wall.
struct Porch {
    mid: f64,
    half: f64,
    deep: f64,
    columns: usize,
    /// Least distance of the two in the middle.
    way: f64,
    /// The entablature of the building goes on around it.
    whole: bool,
    /// How far the roof reaches beyond its start and end.
    ends: [bool; 2],
}

impl Order {
    fn e(&self) -> f64 {
        self.top - self.base
    }
    /// Entablature from below: three bands, frieze, cornice.
    fn layers(&self) -> [Layer; 8] {
        let (e, a) = (self.e(), 0.95 * self.r);
        [
            [0., 0.15, 0.],
            [0.148, 0.31, 0.025],
            [0.308, 0.36, 0.075],
            [0.358, 0.6, 0.],
            [0.598, 0.65, 0.06],
            [0.648, 0.77, 0.075],
            [0.768, 0.88, 0.32],
            [0.878, 1., 0.38],
        ]
        .map(|[lo, hi, p]| [self.base + lo * e, self.base + hi * e, a + p * e])
    }
    fn out(&self) -> f64 {
        0.95 * self.r + 0.38 * self.e()
    }
    fn plinth(&self) -> f64 {
        1.5 * self.r + 0.1
    }
    /// Steps of the podium. It hides in level ground if the house is not raised.
    fn podium(&self, lift: f64) -> Vec<Layer> {
        let q = self.plinth();
        if lift < 0.15 {
            return vec![[-0.35, 0.02, q]];
        }
        let k = (0.16 * lift).clamp(0.05, 0.3);
        vec![
            [-lift - 0.4, k - lift, q + 0.12],
            [k - lift - 0.002, 1.4 * k - lift, q + 0.06],
            [1.4 * k - lift - 0.002, -0.9 * k, q],
            [-0.9 * k - 0.002, 0.02, q + 0.09],
        ]
    }
}
/// Whether a room beside an edge hides everything there.
fn hidden(top: f64, height: f64) -> bool {
    top > height - 0.3
}
/// A ring of boxes: `x` along the wall, layers outwards from it.
fn bands(mat: &str, x: [f64; 2], layers: &[Layer], low: f64) -> String {
    layers
        .iter()
        .filter(|l| l[1] > low + 0.05)
        .map(|[lo, hi, p]| block(mat, [x[0], -0.05, lo.max(low)], [x[1], *p, *hi]))
        .collect()
}

impl Kit<'_> {
    fn temple_order(&self) -> Order {
        let [width, _, height] = self.size;
        let out = self.half[0] + self.thick;
        let mut slope = 0.27;
        let mut top = match self.roof {
            // The storey above starts here.
            _ if self.place.covered => height + 0.6,
            "open" => height,
            "pitched" => self.top,
            "flat" => height + (0.02 * width).clamp(0.2, 1.),
            "vault" => self.ends_top(),
            _ => self.top + 0.25,
        };
        if self.roof == "pitched" {
            slope = (self.ceiling - self.top) / out;
        } else if self.roof == "vault" {
            // The slopes clear the shell of the vault.
            let t = self.thick.min(0.6);
            let (a, b) = (self.half[0] + t, self.rise + t);
            let ridge = self.top + (b * b + (slope * a).powi(2)).sqrt();
            top = top.max(ridge - slope * out);
        }
        let e = (0.17 * top).clamp(0.4, 2.6);
        let r = ((top - e) / 19.).clamp(0.11, 0.65).min(0.11 * self.bay);
        let mut o = Order {
            top,
            base: top - e,
            r,
            ridge: 0.,
            slope,
            eave: 0.,
            foot: (0.1 * top).clamp(0.3, 1.2),
        };
        o.eave = o.out() + 0.1;
        o.ridge = top + slope * (out + o.eave) + 0.05;
        o
    }

    /// The gutter with a small leaf before every raised tile.
    fn temple_gutter(&self, at: Slope, u: [f64; 2], d: f64, out: f64) -> String {
        let trim = self.mat("Trim");
        let [a, b] = [-0.09, 0.1];
        let ring = |u: f64| {
            [(d - 0.05, a), (d + 0.03, a), (d + 0.08, b), (d - 0.02, b)]
                .map(|(d, h)| at(u, d, h))
                .to_vec()
        };
        let mut s = loft(&trim, &[ring(u[0]), ring(u[1])]);
        if self.q == Quality::Blockout {
            return s;
        }
        let step = (0.07 * out).clamp(0.4, 1.);
        let l = u[1] - u[0];
        let n = (l / step).round().max(1.);
        let k = 0.3 * step;
        for i in 0..n as usize {
            let x = u[0] + (i as f64 + 0.5) * l / n;
            let ring = |d: f64| {
                [
                    (-0.6, 0.),
                    (-0.75, 0.7),
                    (-0.35, 1.25),
                    (0., 1.5),
                    (0.35, 1.25),
                    (0.75, 0.7),
                    (0.6, 0.),
                ]
                .map(|(a, h)| at(x + a * k, d, b - 0.02 + h * k))
                .to_vec()
            };
            s += &loft(&trim, &[ring(d), ring(d + 0.06)]);
        }
        s
    }

    /// A shaft with base and scrolls between two heights, whole or the quarter
    /// towards `side` that a piece of wall carries. The shaft is one part.
    fn temple_column(&self, [x, y]: [f64; 2], side: f64, r: f64, z: [f64; 2]) -> [String; 2] {
        let [trim, shaft] = ["Trim", "Column"].map(|m| self.mat(m));
        let whole = side == 0.;
        let turn = |n: usize, cut: f64, rows: &[[f64; 2]], mat: &str| {
            // Points per flute, flutes per quarter.
            let k = if cut > 0. { self.q.pick(1, 3, 4) } else { 1 };
            let count = n * k;
            let rings: Vec<_> = rows
                .iter()
                .enumerate()
                .map(|(j, [a, z])| {
                    // The ends are smooth, a fan of triangles closes them.
                    let cut = if j == 0 || j + 1 == rows.len() {
                        0.
                    } else {
                        cut
                    };
                    let at = |i: usize| {
                        let deep = (std::f64::consts::PI * (i % k) as f64 / k as f64).sin();
                        let q = a * r * (1. - cut * deep.sqrt());
                        let turn = 0.5 * std::f64::consts::PI * i as f64 / count as f64;
                        let (s, c) = libm::sincos(turn);
                        [x + if whole { c } else { side * c } * q, y + s * q, *z]
                    };
                    if whole {
                        return (0..4 * count).map(at).collect();
                    }
                    let mut ring = vec![[x, y - 0.04, *z], [x + side * a * r, y - 0.04, *z]];
                    ring.extend((0..=count).map(at));
                    ring
                })
                .collect();
            loft(mat, &rings)
        };
        let [low, up] = z;
        let n = self.q.pick(3, 5, 6);
        let high = up - 0.9 * r;
        let tall = high - low;
        let rows = [
            [1., low],
            [0.99, low + 0.06 * tall],
            [0.96, low + 0.35 * tall],
            [0.85, high - 0.04 * tall],
            [0.84, high],
        ];
        let body = turn(
            n,
            if self.q == Quality::Blockout { 0. } else { 0.1 },
            &rows,
            &shaft,
        );
        let tile = |w: f64, a: f64, b: f64| {
            let x = if whole {
                [x - w * r, x + w * r]
            } else {
                [x.min(x + side * w * r), x.max(x + side * w * r)]
            };
            let from = if whole { y - w * r } else { y - 0.04 };
            block(&trim, [x[0], from, a], [x[1], y + w * r, b])
        };
        let mut s = tile(1.45, low - 0.01, low + 0.3 * r);
        let rows = [
            [1.38, 0.29],
            [1.42, 0.45],
            [1.36, 0.58],
            [1.12, 0.66],
            [1.12, 0.78],
            [1.22, 0.84],
            [1.2, 0.98],
            [1., 1.04],
        ];
        s += &turn(n, 0., &rows.map(|[a, z]| [a, low + z * r]), &trim);
        let rows = [
            [0.92, 0.],
            [0.92, 0.06],
            [0.84, 0.1],
            [0.86, 0.22],
            [1.14, 0.5],
            [1.1, 0.62],
        ];
        s += &turn(
            n,
            0.,
            &rows.map(|[a, z]| [a, high - 0.02 * r + z * r]),
            &trim,
        );
        s += &tile(1.22, up - 0.25 * r, up + 0.01);
        if self.q != Quality::Blockout {
            let sides = self.q.pick(8, 12, 20);
            for k in [-1., 1.] {
                if !whole && k != side {
                    continue;
                }
                let long = if whole { 2.2 } else { 1.12 };
                let at = [
                    x + 1.02 * k * r,
                    if whole { y } else { y + 0.55 * r },
                    high + 0.38 * r,
                ];
                s += &cylinder(&trim, at, 0.36 * r, long * r, sides, " angle=90,0,0");
                let ring = long + 0.1;
                s += &cylinder(&trim, at, 0.22 * r, ring * r, sides, " angle=90,0,0");
            }
        }
        [body, s]
    }

    pub(super) fn temple_facade(&mut self, s: &Span) -> Drawn {
        let p = s.around;
        if self.place.z < -0.1 {
            return Drawn::default();
        }
        let o = self.temple_order();
        if hidden(s.low, self.size[2]) {
            return Drawn::default();
        }
        let [wall, trim] = ["Wall", "Trim"].map(|m| self.mat(m));
        let (l, t) = (s.length, s.thick);
        let fine = self.q != Quality::Blockout;
        // The corner covers the end of the side walls, on the end walls it
        // takes their first metre.
        let shift = |e: Edge| match (e, s.end) {
            (Edge::Corner, true) => -t,
            (Edge::Corner | Edge::Blunt, false) => t,
            _ => 0.,
        };
        let x = [-shift(p.ends[0]), l + shift(p.ends[1])];
        let x = if s.end {
            x
        } else {
            [
                if p.ends[0] == Edge::Blunt { -t } else { 0. },
                if p.ends[1] == Edge::Blunt { l + t } else { l },
            ]
        };
        // The corner alone covers a short piece.
        if x[1] - x[0] < 0.02 {
            return Drawn::default();
        }
        let mut solid = String::new();
        let mut body = String::new();
        // The wall behind a high cornice.
        if o.top > s.height + 0.02 {
            let a = if s.end {
                [0., l]
            } else {
                [-shift(p.ends[0]), l + shift(p.ends[1])]
            };
            body += &block(
                &wall,
                [a[0], -t, s.height - 0.02],
                [a[1], -0.01, o.top - 0.01],
            );
        }
        let opening = s.hole.filter(|_| s.low == 0.);
        let door = opening.filter(|_| s.door);
        if s.low == 0. {
            if self.place.z < 0.1 {
                for [lo, hi, q] in o.podium(p.lift) {
                    solid += &block(&trim, [x[0], -0.05, lo], [x[1], q, hi]);
                }
            }
            let f = o.foot;
            let feet = door.map_or(vec![x], |h| {
                let a = h.half + 0.1;
                vec![[x[0], h.mid - a], [h.mid + a, x[1]]]
            });
            for x in feet {
                body += &bands(
                    &trim,
                    x,
                    &[
                        [0., 0.34 * f, 0.11],
                        [0.338 * f, f, 0.05],
                        [0.96 * f, 1.06 * f, 0.085],
                    ],
                    0.,
                );
            }
        }
        let low = if s.low > 0. { s.low } else { o.foot };
        let rim = opening.map_or(0., |h| (0.17 * h.half).clamp(0.07, 0.4));
        if fine && o.base - low > 0.5 {
            let c = Courses {
                height: (0.065 * o.top).clamp(0.34, 0.8),
                length: 2.4 * (0.065 * o.top).clamp(0.34, 0.8),
                relief: 0.025,
                bevel: 0.018,
                rough: 0.,
            };
            let cut = opening.map(|h| (h, 0.6 * rim));
            // Only the ends that a corner leaves free.
            let long = x[1] - x[0];
            let cut = cut.map(|(h, off)| {
                (
                    Hole {
                        mid: h.mid - x[0],
                        ..h
                    },
                    off,
                )
            });
            let text = self.courses(&[&wall], long, [low, o.base], cut, &c);
            body += &slide(&outwards(&text, c.relief), x[0]);
        }
        if let Some(h) = opening {
            let y = |out: f64| [-out, 0.03];
            body += &outwards(&self.frame(&trim, h, -0.005, rim, y(0.07)), 0.);
            body += &outwards(&self.frame(&trim, h, rim - 0.006, 0.4 * rim, y(0.11)), 0.);
            let a = h.half + 1.9 * rim;
            let z = h.top() + 1.5 * rim;
            if h.sill > 0. {
                body += &block(
                    &trim,
                    [h.mid - a, -0.02, h.sill - 0.12],
                    [h.mid + a, 0.15, h.sill + 0.005],
                );
            }
            // A small gable above the opening.
            let up = 0.34 * a;
            if z + up + 0.3 * rim < o.base && (door.is_none() || p.porch < 2.4) {
                body += &block(&trim, [h.mid - a, -0.02, z], [h.mid + a, 0.16, z + 0.09]);
                let line = [
                    [h.mid - a - 0.05, z + 0.085],
                    [h.mid + a + 0.05, z + 0.085],
                    [h.mid, z + 0.085 + up],
                ];
                body += &plate(&trim, &line, [-0.02, 0.2]);
            }
        }
        // Half columns between the bays. A corner has a pillar of its own.
        for (i, side) in [(0, 1.), (1, -1.)] {
            if p.ends[i] == Edge::Inside {
                let at = [i as f64 * l, 0.];
                let z = [s.low.max(0.) + if s.low > 0. { 0.02 } else { 0. }, o.base];
                let room = opening.is_none_or(|h| (at[0] - h.mid).abs() - h.half > 1.5 * o.r);
                if z[1] - z[0] > 6. * o.r && room {
                    let [shaft, rest] = self.temple_column(at, side, o.r, z);
                    solid += &shaft;
                    body += &rest;
                }
            }
        }
        body += &self.temple_entablature(&o, x, s.low);
        if self.place.covered && !p.over {
            body += &self.temple_balusters(x, [-0.1, 0.1].map(|v| 0.3 * o.out() + v), o.top);
        }
        if let Some(h) = door {
            body += &self.temple_way_in(s, &o, h, &mut solid);
        }
        Drawn { solid, trim: body }
    }
    /// All bands with the small blocks below the cornice.
    fn temple_entablature(&self, o: &Order, x: [f64; 2], low: f64) -> String {
        let trim = self.mat("Trim");
        let layers = o.layers();
        let mut s = bands(&trim, x, &layers, low);
        if self.q != Quality::Blockout && low < o.base {
            let (e, l) = (o.e(), x[1] - x[0]);
            let k = 0.11 * e;
            let n = (l / (1.7 * k)).round().clamp(1., 60.);
            let step = l / n;
            let [lo, hi, p] = layers[5];
            s += &format!(
                "  box {trim} {} {} repeat={n} by={}\n",
                show([x[0] + 0.5 * step, p + 0.045 * e, lo + 0.5 * (hi - lo)]),
                show([0.58 * step, 0.1 * e, 0.8 * (hi - lo)]),
                show([step, 0., 0.])
            );
            // Round shields on the frieze.
            let [lo, hi, p] = layers[3];
            let r = 0.36 * (hi - lo);
            let n = (l / (6. * r)).round().clamp(1., 24.);
            for i in 0..n as usize {
                let at = [x[0] + (i as f64 + 0.5) * l / n, p, 0.5 * (lo + hi)];
                s += &cylinder(
                    &self.mat("Gold"),
                    at,
                    r,
                    0.05 * e,
                    self.q.pick(6, 10, 16),
                    " angle=90,0,0",
                );
            }
        }
        s
    }
    fn temple_balusters(&self, x: [f64; 2], y: [f64; 2], z: f64) -> String {
        let trim = self.mat("Trim");
        let mut s = block(&trim, [x[0], y[0], z - 0.01], [x[1], y[1], z + 0.1]);
        s += &block(
            &trim,
            [x[0], y[0] - 0.02, z + 0.66],
            [x[1], y[1] + 0.02, z + 0.78],
        );
        let n = ((x[1] - x[0]) / 0.3).round().max(1.);
        let step = (x[1] - x[0]) / n;
        if self.q == Quality::Blockout {
            return s + &block(&trim, [x[0], y[0] + 0.05, z], [x[1], y[1] - 0.05, z + 0.7]);
        }
        let rows = [
            [0.01, 0.09],
            [0.05, 0.09],
            [0.075, 0.12],
            [0.045, 0.18],
            [0.075, 0.32],
            [0.04, 0.52],
            [0.06, 0.62],
            [0.06, 0.67],
            [0.01, 0.67],
        ];
        for i in 0..n as usize {
            let at = [x[0] + (i as f64 + 0.5) * step, 0.5 * (y[0] + y[1]), z];
            s += &lathe(&trim, at, &rows, self.q.pick(4, 6, 10));
        }
        s
    }
    /// Around the stairs, `long` metres.
    pub(super) fn temple_rail(&self, long: f64) -> String {
        let trim = self.mat("Trim");
        let mut s = self.temple_balusters([-0.1, long + 0.1], [-0.1, 0.1], 0.04);
        for x in [0., long] {
            s += &block(&trim, [x - 0.12, -0.12, -0.015], [x + 0.12, 0.12, 0.9]);
            s += &block(&trim, [x - 0.15, -0.15, 0.89], [x + 0.15, 0.15, 0.97]);
        }
        s
    }
    /// The door without a portico over the whole front: two columns below a
    /// roof of their own, and steps.
    fn temple_way_in(&mut self, s: &Span, o: &Order, h: Hole, solid: &mut String) -> String {
        let p = s.around;
        if self.place.z > 0.1 || self.temple_portico(s, o).is_some() {
            return String::new();
        }
        let base = h.top() + 0.35;
        let e = (0.16 * base).max(0.36);
        let mut small = Order {
            top: base + e,
            base,
            r: (base / 19.).max(0.12),
            ridge: 0.,
            slope: 0.3,
            eave: 0.,
            foot: 0.,
        };
        small.eave = small.out() + 0.06;
        let half = (h.half + 0.25 + 1.6 * small.r).min(0.5 * s.length + 0.4);
        small.ridge = small.top + small.slope * (half + small.eave) + 0.05;
        let deep = (1.2 * half).clamp(1.3, 2.6).min(p.porch - 1.2);
        if deep < 1. || small.top + 0.1 > o.base {
            self.flight(
                s,
                [h.mid, h.half + 0.4, o.plinth() + 0.09],
                [&self.mat("Floor"), &self.mat("Trim")],
                solid,
            );
            return String::new();
        }
        let porch = Porch {
            mid: h.mid,
            half,
            deep,
            columns: 2,
            way: 0.,
            whole: false,
            ends: [true; 2],
        };
        self.temple_porch(s, &small, &porch, solid)
    }
    /// The portico before a whole end wall, if there is room for one.
    fn temple_portico(&self, s: &Span, o: &Order) -> Option<Porch> {
        let p = s.around;
        let half = self.half[0] + self.thick;
        let deep = (0.7 * half).clamp(2., 6.).min(p.porch - 1.4);
        if !s.end
            || self.place.covered
            || self.roof == "open"
            || self.place.z.abs() > 0.1
            || deep < 1.6
        {
            return None;
        }
        let gaps = (2. * half / (6.6 * o.r)).round().clamp(1., 7.) as usize;
        let columns = (gaps + 1).next_multiple_of(2);
        // The gap before the gate is wider, the others need room to walk.
        let way = self.gate.get().map_or(1.4, |g| 2. * g.half) + 3. * o.r + 0.2;
        let fits = |n: usize| {
            n <= 2 || 2. * half - way.max(2. * half / (n - 1) as f64) >= 4.6 * o.r * (n - 2) as f64
        };
        let columns = if fits(columns) { columns } else { columns - 2 };
        Some(Porch {
            mid: half,
            half,
            deep,
            columns,
            way,
            whole: true,
            ends: p.beside.map(|v| !hidden(v, self.size[2])),
        })
    }

    /// Columns, entablature, roof, gable and steps of a porch.
    fn temple_porch(&mut self, s: &Span, o: &Order, p: &Porch, solid: &mut String) -> String {
        let [wall, trim, floor] = ["Wall", "Trim", "Floor"].map(|m| self.mat(m));
        let (a, b) = (p.mid - p.half, p.mid + p.half);
        let axis = 0.95 * o.r;
        let q = o.plinth() + 0.09;
        let mut body = String::new();
        // The podium goes on below the columns.
        for [lo, hi, k] in o.podium(s.around.lift) {
            *solid += &block(
                &trim,
                [a - k, if p.whole { k } else { 0. }, lo],
                [b + k, p.deep + k, hi],
            );
        }
        if p.whole {
            // Between the parts of the podium at the wall.
            *solid += &block(&trim, [a - 0.02, 0., -0.3], [b + 0.02, q, 0.02]);
        }
        body += &block(&floor, [a - 0.2, 0.05, 0.], [b + 0.2, p.deep + 0.2, 0.026]);
        let n = p.columns - 1;
        let even = 2. * p.half / n as f64;
        let place = |i: usize| {
            if n < 3 || even >= p.way {
                return a + even * i as f64;
            }
            let side = (p.half - 0.5 * p.way) / (n / 2) as f64;
            let k = i as f64 * side;
            if i <= n / 2 {
                a + k
            } else {
                b - (n - i) as f64 * side
            }
        };
        let mut spots: Vec<_> = (0..=n).map(|i| [place(i), p.deep]).collect();
        if p.deep > 9. * o.r + 1.4 {
            spots.extend([a, b].map(|x| [x, 0.5 * p.deep]));
        }
        for at in spots {
            let [shaft, rest] = self.temple_column(at, 0., o.r, [0.02, o.base]);
            *solid += &shaft;
            body += &rest;
        }
        for [lo, hi, k] in o.layers() {
            body += &block(&trim, [a - k, p.deep - axis, lo], [b + k, p.deep + k, hi]);
            let from = if p.whole { k } else { 0. };
            for x in [[a - k, a + axis], [b - axis, b + k]] {
                body += &block(&trim, [x[0], from, lo], [x[1], p.deep - axis, hi]);
            }
        }
        let e = o.e();
        body += &block(
            &trim,
            [a + axis - 0.01, 0., o.base + 0.55 * e],
            [b - axis + 0.01, p.deep - axis + 0.01, o.top - 0.01],
        );
        if self.q != Quality::Blockout {
            // Beams below the ceiling, blocks below the cornice.
            for i in 1..n {
                let x = place(i);
                body += &block(
                    &trim,
                    [x - 0.6 * o.r, 0., o.base + 0.2 * e],
                    [x + 0.6 * o.r, p.deep - axis, o.base + 0.56 * e],
                );
            }
            let [lo, hi, k] = o.layers()[5];
            let m = ((b - a + 2. * k) / (0.187 * e)).round().clamp(2., 200.);
            let step = (b - a + 2. * k) / m;
            body += &format!(
                "  box {trim} {} {} repeat={m} by={}\n",
                show([a - k + 0.5 * step, p.deep + k + 0.045 * e, 0.5 * (lo + hi)]),
                show([0.58 * step, 0.1 * e, 0.8 * (hi - lo)]),
                show([step, 0., 0.])
            );
        }
        body += &self.temple_pediment(o, p, &wall);
        self.flight(
            s,
            [p.mid, p.half - 0.35, p.deep + q],
            [&self.mat("Floor"), &self.mat("Trim")],
            solid,
        );
        body
    }
    /// The gable with its slanting cornices, and the roof between it and the wall.
    fn temple_pediment(&self, o: &Order, p: &Porch, wall: &str) -> String {
        let [trim, ground, gold] = ["Trim", "Coffer", "Gold"].map(|m| self.mat(m));
        let (e, k) = (o.e(), o.out());
        let y = p.deep;
        let z = |d: f64| o.ridge - o.slope * d;
        let mut s = String::new();
        let line = [
            [p.mid - p.half, o.top - 0.02],
            [p.mid + p.half, o.top - 0.02],
            [p.mid + p.half, z(p.half) - 0.04],
            [p.mid, z(0.) - 0.04],
            [p.mid - p.half, z(p.half) - 0.04],
        ];
        // The start of the roof closes the space above the wall.
        s += &plate(wall, &line, [-0.02, y + 0.3 * k]);
        let deep = y + 0.34 * k;
        let inner = [
            [p.mid - p.half, o.top],
            [p.mid + p.half, o.top],
            [p.mid, z(0.) - 0.3 * e],
        ];
        s += &plate(&ground, &inner, [y, deep]);
        for (i, side) in [-1., 1.].into_iter().enumerate() {
            let far = p.half + if p.ends[i] { o.eave } else { 0. };
            let at = |u: f64, d: f64, h: f64| [p.mid + side * d, u, z(d) + h];
            let mut rake = |h: [f64; 2], u: [f64; 2], d: f64| {
                let ring = |d: f64| {
                    vec![
                        at(u[0], d, h[0]),
                        at(u[1], d, h[0]),
                        at(u[1], d, h[1]),
                        at(u[0], d, h[1]),
                    ]
                };
                s += &loft(&trim, &[ring(0.), ring(d)]);
            };
            rake([-0.05 - 0.15 * e, -0.05], [y, y + k], far);
            rake(
                [-0.05 - 0.27 * e, -0.045 - 0.15 * e],
                [y, y + 0.62 * k],
                far - 0.1 * k,
            );
            rake([-0.08, 0.1], [y + k - 0.02, y + k + 0.09], far + 0.05);
            s += &self.tiles(
                &self.mat("Roof"),
                &at,
                [0., y + k],
                [0., far],
                self.half[0] + self.thick,
            );
            if p.ends[i] {
                s += &self.temple_gutter(&at, [0., y + k], far, self.half[0] + self.thick);
            }
        }
        s += &self.ridge(&self.mat("Roof"), [p.mid, o.ridge], [0., y + k + 0.09]);
        if self.q == Quality::Blockout {
            return s;
        }
        // A wreath in the gable, leaves on its three corners.
        let up = z(0.) - 0.3 * e - o.top;
        let r = 0.27 * up;
        let c = [p.mid, deep, o.top + 0.4 * up];
        s += &cylinder(
            &gold,
            c,
            r,
            0.08 * up,
            self.q.pick(8, 20, 32),
            " angle=90,0,0",
        );
        s += &cylinder(
            &ground,
            c,
            0.74 * r,
            0.1 * up,
            self.q.pick(8, 20, 32),
            " angle=90,0,0",
        );
        s += &cylinder(
            &gold,
            c,
            0.36 * r,
            0.14 * up,
            self.q.pick(6, 12, 20),
            " angle=90,0,0",
        );
        for side in [-1., 1.] {
            // Shields that shrink towards the corners.
            let mut d = 1.55 * r;
            for _ in 0..5 {
                let room = z(d) - 0.3 * e - o.top;
                let k = (0.36 * room).min(0.62 * r);
                d += k;
                if k < 0.05 || d + k > p.half - 0.2 {
                    break;
                }
                let at = [p.mid + side * d, deep, o.top + 1.12 * k];
                let n = self.q.pick(8, 14, 24);
                s += &cylinder(&trim, at, k, 0.09 * up, n, " angle=90,0,0");
                s += &cylinder(&gold, at, 0.42 * k, 0.15 * up, n, " angle=90,0,0");
                d += 1.35 * k;
            }
        }
        let size = (0.3 * e).clamp(0.16, 0.6);
        let mut spots = vec![[p.mid, o.ridge + 0.1]];
        for (i, side) in [-1., 1.].into_iter().enumerate() {
            if p.ends[i] {
                let d = p.half + o.eave - 0.8 * size;
                spots.push([p.mid + side * d, z(d) + 0.08]);
            }
        }
        for (i, [x, z]) in spots.into_iter().enumerate() {
            let k = if i == 0 { 1.5 * size } else { size };
            s += &self.temple_leaf([x, y + 0.9 * o.out(), z], k);
        }
        s
    }
    /// A fan of seven leaves on a small block.
    fn temple_leaf(&self, [x, y, z]: [f64; 3], k: f64) -> String {
        let [trim, gold] = ["Trim", "Gold"].map(|m| self.mat(m));
        let mut s = block(
            &trim,
            [x - 0.5 * k, y - 0.25 * k, z - 0.2 * k],
            [x + 0.5 * k, y + 0.25 * k, z + 0.22 * k],
        );
        for i in -3..=3 {
            let (b, a) = libm::sincos(0.42 * i as f64);
            let long = k * (1.45 - 0.13 * (i * i) as f64 / 2.);
            let at = |u: f64, v: f64| [x + b * u + a * v, z + 0.15 * k + a * u - b * v];
            let w = 0.12 * k;
            let line = [
                at(0., -0.3 * w),
                at(0.6 * long, -w),
                at(long, 0.),
                at(0.6 * long, w),
                at(0., 0.3 * w),
            ];
            s += &plate(&gold, &line, [y - 0.07 * k, y + 0.07 * k]);
        }
        s
    }

    /// The square between two walls: podium, pillar and all bands around it.
    pub(super) fn temple_corner(&mut self, s: &Span) -> Drawn {
        let p = s.around;
        let h = self.size[2];
        if self.place.z < -0.1 || p.beside.iter().all(|v| hidden(*v, h)) {
            return Drawn::default();
        }
        let o = self.temple_order();
        let [wall, trim] = ["Wall", "Trim"].map(|m| self.mat(m));
        let t = s.thick;
        // Nothing stands out into a room beside the corner.
        let square = |mat: &str, back: f64, [lo, hi, q]: Layer| {
            let [x, y] = p.beside.map(|v| {
                if hidden(v, h) || v > lo.max(0.) + 0.05 {
                    -0.01
                } else {
                    q
                }
            });
            block(mat, [-back, -back, lo], [x, y, hi])
        };
        let mut solid = String::new();
        let mut body = String::new();
        if self.place.z < 0.1 {
            for l in o.podium(p.lift) {
                solid += &square(&trim, t, l);
            }
        }
        if o.top > s.height + 0.02 {
            body += &block(
                &wall,
                [-t, -t, s.height - 0.02],
                [-0.01, -0.01, o.top - 0.012],
            );
        }
        let f = o.foot;
        for l in [
            [0., 0.34 * f, 0.16],
            [0.338 * f, f, 0.1],
            [0.96 * f, 1.06 * f, 0.13],
        ] {
            body += &square(&trim, t, l);
        }
        // Above a lower room the pillar gets its full width back.
        let mut marks = vec![f];
        marks.extend(p.beside.into_iter().filter(|v| *v > f && *v < o.base - 0.2));
        marks.push(o.base);
        marks.sort_by(f64::total_cmp);
        let (k, w) = (0.4 * o.r, t.max(1.9 * o.r));
        for m in marks.windows(2) {
            solid += &square(&trim, w, [m[0], m[1] + 0.01, k]);
        }
        for (lo, hi, q) in [(0.9, 0.72, 0.07), (0.5, 0.3, 0.05), (0.32, 0., 0.12)] {
            body += &square(
                &trim,
                w + 0.05,
                [o.base - lo * o.r, o.base - hi * o.r, k + q * o.r * 4.],
            );
        }
        for l in o.layers() {
            body += &square(&trim, t, l);
        }
        if self.place.covered && !p.over {
            let q = 0.3 * o.out() + 0.16;
            body += &square(&trim, -q + 0.4, [o.top - 0.01, o.top + 0.86, q]);
            body += &square(&trim, -q + 0.44, [o.top + 0.86, o.top + 0.94, q + 0.04]);
        }
        Drawn { solid, trim: body }
    }
    /// The roof beyond the side walls.
    pub(super) fn temple_eaves(&mut self, s: &Span) -> Drawn {
        let p = s.around;
        if self.roof == "open" || self.place.z < -0.1 || hidden(s.low, self.size[2]) {
            return Drawn::default();
        }
        let o = self.temple_order();
        let out = self.half[0] + s.thick;
        let at = |u: f64, d: f64, h: f64| [u, d - out, o.ridge - o.slope * d + h];
        let ext = p.ends.map(|e| if e == Edge::Inside { 0. } else { s.thick });
        let u = [-ext[0], s.length + ext[1]];
        let trim = self.tiles(&self.mat("Roof"), &at, u, [out - 0.02, out + o.eave], out)
            + &self.temple_gutter(&at, u, out + o.eave, out);
        Drawn {
            solid: String::new(),
            trim,
        }
    }
    pub(super) fn temple_gable(&mut self, s: &Span) -> Drawn {
        let p = s.around;
        if self.roof == "open" || self.place.z < -0.1 || hidden(s.low, self.size[2]) {
            return Drawn::default();
        }
        let o = self.temple_order();
        if let Some(porch) = self.temple_portico(s, &o) {
            let mut solid = String::new();
            let trim = self.temple_porch(s, &o, &porch, &mut solid);
            return Drawn { solid, trim };
        }
        let half = 0.5 * s.length;
        let flat = Porch {
            mid: half,
            half,
            deep: 0.,
            columns: 0,
            way: 0.,
            whole: true,
            ends: p.beside.map(|v| !hidden(v, self.size[2])),
        };
        let wall = self.mat("Wall");
        Drawn {
            solid: String::new(),
            trim: self.temple_pediment(&o, &flat, &wall),
        }
    }
    pub(super) fn temple_roof(&mut self, s: &Span) -> Drawn {
        let p = s.around;
        if self.roof == "open" || self.place.z < -0.1 {
            return Drawn::default();
        }
        let o = self.temple_order();
        let out = self.half[0] + s.thick;
        let ext = p.ends.map(|e| if e == Edge::Inside { 0. } else { s.thick });
        let y = [-ext[0], s.length + ext[1]];
        let z = |d: f64| o.ridge - o.slope * d;
        let edge = out - 0.01;
        let mut body = String::new();
        let wall = self.mat("Wall");
        if self.roof == "vault" || self.roof == "pitched" {
            // Only a shell, the room rises into the roof.
            for side in [-1., 1.] {
                let ring = |y: f64| {
                    vec![
                        [0., y, z(0.) - 0.1],
                        [side * edge, y, z(edge) - 0.1],
                        [side * edge, y, z(edge) - 0.03],
                        [0., y, z(0.) - 0.03],
                    ]
                };
                body += &loft(&wall, &[ring(y[0]), ring(y[1])]);
            }
        } else {
            let line = [
                [-edge, o.top - 0.02],
                [edge, o.top - 0.02],
                [edge, z(edge) - 0.03],
                [0., z(0.) - 0.03],
                [-edge, z(edge) - 0.03],
            ];
            body += &plate(&wall, &line, y);
        }
        for side in [-1., 1.] {
            let at = |u: f64, d: f64, h: f64| [side * d, u, z(d) + h];
            body += &self.tiles(&self.mat("Roof"), &at, y, [0., out - 0.02], out);
        }
        body += &self.ridge(&self.mat("Roof"), [0., o.ridge], y);
        Drawn {
            solid: String::new(),
            trim: body,
        }
    }

    /// A doorway of the gate's design between two rooms, or the plain wall.
    pub(super) fn temple_doorway(&mut self, s: &Span) -> Drawn {
        let [wall, trim] = ["Wall", "Trim"].map(|m| self.mat(m));
        let (l, h, t) = (s.length, s.height, s.thick);
        let fine = self.q != Quality::Blockout;
        let relief = if fine { 0.012 } else { 0. };
        let free = self.top.min(self.size[2]);
        let foot = (0.12 * free).clamp(0.4, 1.8);
        let tall = (0.055 * self.size[2]).clamp(0.28, 1.1);
        let mut solid = self.wall(&wall, l, h, [relief, t], s.hole, 0.);
        let rim = s.hole.map_or(0., |o| {
            let room = (o.mid - o.half).min(l - o.mid - o.half);
            (0.17 * o.half).clamp(0.1, 0.4).min(0.55 * room)
        });
        let mut body = String::new();
        if fine {
            let c = Courses {
                height: tall,
                length: 2.6 * tall,
                relief,
                bevel: 0.012,
                rough: 0.,
            };
            let from = if s.end { 0. } else { foot };
            body += &self.courses(&[&wall], l, [from, h], s.hole.map(|o| (o, 0.6 * rim)), &c);
        }
        let back = relief + 0.02;
        let beside = |a: f64| {
            s.hole
                .map_or(vec![[0., l]], |o| vec![[0., o.mid - a], [o.mid + a, l]])
        };
        if !s.end {
            // Tall slabs at the foot, as in the other bays.
            for [a, b] in beside(s.hole.map_or(0., |o| o.half + 0.5 * rim)) {
                if b - a > 0.01 {
                    body += &block(&trim, [a, -0.02, 0.], [b, back, foot - 0.08]);
                    body += &block(&trim, [a, -0.055, foot - 0.09], [b, back, foot]);
                    body += &block(&trim, [a, -0.06, 0.], [b, 0., 0.22 * foot]);
                }
            }
        }
        // The cornice of the room, unless the doorway reaches into it.
        let step = 0.022 * free;
        let lower = free - 6.4 * step;
        let cut = s.hole.filter(|o| o.top() + 1.3 * rim > lower);
        for [a, b] in cut.map_or(vec![[0., l]], |o| beside(o.half + 0.5 * rim)) {
            for (i, out) in [0.035, 0.08, 0.13].into_iter().enumerate() {
                let lo = free - (3 - i) as f64 * step;
                body += &block(&trim, [a, -out * t.max(0.8), lo], [b, back, lo + step]);
            }
            body += &block(&trim, [a, -0.03, lower], [b, back, lower + 0.4 * step]);
        }
        if let Some(o) = s.hole {
            let [a, b] = [o.mid - o.half - 0.02, o.mid + o.half + 0.02];
            solid += &block(&trim, [a, 0., -0.1], [b, t, 0.]);
            let end = if s.outside { t + 0.06 } else { t };
            body += &self.frame(&trim, o, -0.01, rim, [-0.05, end]);
            if fine {
                body += &self.frame(&trim, o, 0.8 * rim, 0.45 * rim, [-0.1, back]);
            }
            let z = o.top() + 1.5 * rim;
            let a = (o.half + 1.9 * rim).min(o.mid - 0.03).min(l - o.mid - 0.03);
            if z + 0.8 * rim < lower {
                body += &block(
                    &trim,
                    [o.mid - a, -0.13, z],
                    [o.mid + a, back, z + 0.35 * rim],
                );
                let a = a + 0.02;
                body += &block(
                    &trim,
                    [o.mid - a, -0.2, z + 0.34 * rim],
                    [o.mid + a, back, z + 0.7 * rim],
                );
            }
        }
        Drawn { solid, trim: body }
    }
}
