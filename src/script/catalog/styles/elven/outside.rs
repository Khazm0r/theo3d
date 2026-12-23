//! The outside of a grown house: pale walls between trunks with roots, whose
//! branches carry a swinging roof of leaf-shaped tiles, windows in braided
//! stems and leaves over the way in.
use super::super::openings::{Drawn, Span};
use super::super::outdoors::{part as block, *};
use super::*;

/// Overhang of the roof at the gables and along the eaves.
const VERGE: f64 = 0.7;
const EAVE: f64 = 0.85;
/// The pale wall in front of that of the room.
const FACE: f64 = 0.05;
/// Tiles like the tip of a leaf.
const LEAFY: &[[f64; 2]] = &[[0., 0.62], [0.5, 0.], [1., 0.62]];

impl Kit<'_> {
    /// The slope over a room of this width and height. It swings up from
    /// level eaves to a steep ridge.
    fn elven_slope(&self, [width, height]: [f64; 2]) -> Slope {
        let thick = if width == self.size[0] {
            self.thick
        } else {
            let [share, lo, hi] = self.style.thick;
            (share * width).clamp(lo, hi)
        };
        let out = 0.5 * width + thick;
        let depth = (0.025 * width).clamp(0.12, 0.7).min(0.08 * height);
        let lid = match self.roof {
            "pitched" => 0.5 * depth + (0.012 * out).clamp(0.08, 0.3),
            "beams" => depth + (0.02 * width).clamp(0.2, 1.),
            "flat" => (0.02 * width).clamp(0.2, 1.),
            // A vault stays below the edge of its end walls.
            _ => 0.1,
        };
        let z = height + lid + 0.08;
        let rise = (1.5 - 0.02 * width).clamp(1.1, 1.4) * out;
        let mut line = vec![[out + EAVE, z - 0.24 * EAVE], [out, z]];
        line.extend((1..=7).map(|i| {
            let s = i as f64 / 7.;
            [out * (1. - s), z + rise * s * (0.44 + 0.56 * s)]
        }));
        Slope::new(line, 1)
    }
    fn elven_height(&self, s: &Span) -> f64 {
        if s.covered {
            s.height.max(self.size[2]) + if s.deck { 0.3 } else { 0. }
        } else {
            self.elven_slope([self.size[0], self.size[2]]).at(0., 0.)[1]
        }
    }

    pub(super) fn elven_facade(&mut self, s: &Span) -> Drawn {
        let [wall, trim, column, leaf, gold] =
            ["Front", "Trim", "Column", "Leaf", "Gold"].map(|r| self.mat(r));
        let (l, high) = (s.length, self.elven_height(s));
        let low = match (s.low > 0., s.raised) {
            (true, _) => s.low,
            (_, true) => -0.6,
            _ => -0.3,
        };
        if high - low < 0.02 || l < 0.02 {
            return Drawn::default();
        }
        let hole = s.hole.map(|o| lifted(o, -low));
        let mut text = moved(
            &self.wall(&wall, l, high - low, [0., FACE], hole, 0.),
            [0., 0., low],
        );
        if self.q == Quality::Blockout {
            return Drawn {
                solid: String::new(),
                trim: text,
            };
        }
        let free = s.low <= 0.;
        let ground = free && !s.raised;
        let top = high - if s.deck { 0.3 } else { 0. };
        // From here on everything is drawn facing -Y and then turned.
        let hole = s.hole.map(|o| beyond(o, l));
        let door = hole.filter(|_| s.door);
        let foot = 0.42;
        let mut t = String::new();
        let ways = match door {
            Some(o) => vec![[0., o.mid - o.half], [o.mid + o.half, l]],
            None => vec![[0., l]],
        };
        if ground {
            for x in ways {
                if x[1] - x[0] > 0.02 {
                    t += &self.elven_foot(&trim, x, foot);
                }
            }
        } else if free {
            // Stems with leaves between them along the floor above.
            t += &moved(
                &self.elven_frieze([&trim, &leaf], l, 6.),
                [0., 0., -5.98 + 0.05],
            );
        }
        if top - low > 1.4 && door.is_none_or(|o| o.top() < top - 0.8) {
            let z = top - if s.covered { 0.32 } else { 0.1 };
            t += &moved(&self.elven_frieze([&trim, &leaf], l, 5.), [0., 0., z - 5.]);
        }
        if s.deck {
            t += &self.elven_rail(l, high);
        }
        let rim = (0.05 * hole.map_or(0., |o| o.half)).clamp(0.045, 0.1);
        match hole {
            Some(o) if s.door => {
                t += &self.frame(&trim, o, -0.01, 1.6 * rim, [-0.06, 0.03]);
                let at = [1.3 * rim, -0.05 - 0.3 * rim];
                t += &self.elven_braid([&trim, &gold], o, 2. * rim, foot, at);
                // Turned round, the wall starts at its other end.
                let start = s.from + l - s.whole;
                t += &self.elven_welcome(o, [start, s.from + l], top - 0.6);
                t += &block(
                    &trim,
                    [o.mid - o.half - 0.6, -1.25, -0.3],
                    [o.mid + o.half + 0.6, 0., -0.02],
                );
            }
            Some(o) => {
                // The frame grows out of the wall below the sill.
                let path = o.path(12, 1.1 * rim);
                t += &self.frame(&trim, o, -0.012, 1.4 * rim, [-0.05, 0.03]);
                let line: Vec<_> = path
                    .iter()
                    .map(|[x, z]| ([*x, -0.06, *z], 0.8 * rim))
                    .collect();
                let mut line = line;
                for i in [0, line.len() - 1] {
                    line[i].0[2] = (o.sill - 0.5).max(low + 0.1);
                    line[i].0[1] = 0.;
                    line[i].1 = 0.3 * rim;
                }
                t += &stem(&trim, &line, self.q.pick(5, 6, 8));
                let sill = |x: f64| {
                    let z = o.sill;
                    vec![
                        [x, 0., z - 0.12],
                        [x, -0.05, z - 0.11],
                        [x, -0.13, z - 0.03],
                        [x, -0.13, z],
                        [x, 0., z + 0.01],
                    ]
                };
                let a = o.half + 1.6 * rim;
                t += &loft(&trim, &[sill(o.mid - a), sill(o.mid + a)]);
                // A leaf stands on the tip of the arch.
                let z = o.top() + 1.8 * rim;
                if z + 0.6 < top - 0.4 {
                    let tall = (0.55 * o.half).clamp(0.25, 0.6);
                    let line: Vec<_> = (0..=5)
                        .map(|i| {
                            let v = i as f64 / 5.;
                            [o.mid, -0.06 - 0.12 * v * v, z - 0.05 + tall * v]
                        })
                        .collect();
                    t += &blade(&trim, &line, [1., 0., 0.], 0.42 * tall);
                }
            }
            // A blind window with a tree in relief where none is inside.
            None if free && l > 1.5 && top > 2.4 => {
                let shell = self.mat("Shell");
                let sill = if s.raised { 0.7 } else { 0.95 };
                let tall = (0.62 * (top - sill)).min(1.7 * l);
                let o = Hole::new(
                    self.arch,
                    0.5 * l,
                    (0.42 * l).min(0.55 * tall),
                    sill,
                    sill + tall,
                );
                t += &self.elven_panel([&shell, &trim, &leaf], o, 0.055);
            }
            None => {}
        }
        text += &turned(&t, l, FACE, 0.);
        // A trunk between two bays carries the eaves.
        if ground && !s.end && !s.door && s.from > 0.1 && l > 0.9 && top > 2. {
            text += &self.elven_buttress(&column, 0., top, s.covered);
        }
        Drawn {
            solid: String::new(),
            trim: text,
        }
    }
    /// A slender trunk with roots at `x`. Its branches bend out below the
    /// edge of the roof.
    fn elven_buttress(&self, mat: &str, x: f64, top: f64, covered: bool) -> String {
        let n = self.q.pick(5, 8, 11);
        let sides = self.q.pick(5, 8, 9);
        let r = 0.13;
        let fork = 0.66 * top;
        let trunk = sway(
            [x, 0.55, -0.12],
            [0., -0.5, 0.6 * fork],
            [x, 0.13, fork],
            [0., 0., 0.8 * fork],
            n,
        );
        let line: Vec<_> = trunk
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let v = i as f64 / n as f64;
                (*p, r * (1.15 - 0.4 * v + 0.9 * (1. - v).powi(6)))
            })
            .collect();
        let mut s = stem(mat, &line, sides);
        // Roots.
        for [u, v] in [[-0.42, 0.62], [0.4, 0.7], [0.06, 0.98]] {
            let way = sway(
                [x, 0.5, 0.42],
                [0.2 * u, 0.1, -0.5],
                [x + u, v, -0.08],
                [u, v - 0.5, -0.05],
                4,
            );
            let line: Vec<_> = way
                .iter()
                .enumerate()
                .map(|(i, p)| (*p, 0.085 * (1. - 0.16 * i as f64)))
                .collect();
            s += &stem(mat, &line, sides);
        }
        let deep = if covered { 0.1 } else { 0.62 };
        let end = top - if covered { 0.35 } else { 0.27 };
        let side = (0.8_f64 * deep).max(0.1);
        for (u, y) in [(-0.62, side), (0., deep), (0.62, side)] {
            let way = sway(
                [x, 0.13, fork - 0.15],
                [0.1 * u, 0., 0.9 * (end - fork)],
                [x + u, y, end],
                [1.2 * u, 1.4 * (y - 0.1), 0.4 * (end - fork)],
                n - 1,
            );
            let last = way.len() as f64 - 1.;
            let line: Vec<_> = way
                .iter()
                .enumerate()
                .map(|(i, p)| (*p, 0.085 * (1. - 0.55 * i as f64 / last)))
                .collect();
            s += &stem(mat, &line, sides);
        }
        s
    }
    /// Great leaves above the way in and lamps like buds beside it. `ends` are
    /// those of the whole wall, the piece with the door is often narrower.
    fn elven_welcome(&self, o: Hole, ends: [f64; 2], top: f64) -> String {
        let [trim, leaf, gold, light] = ["Trim", "Leaf", "Gold", "Light"].map(|r| self.mat(r));
        let n = self.q.pick(4, 8, 12);
        let z = o.top() + 0.22;
        let mut s = String::new();
        let wide = 1.1 * o.half;
        for (k, mat) in [
            (-1., &leaf),
            (-0.5, &trim),
            (0.5, &trim),
            (1., &leaf),
            (0., &leaf),
        ] {
            let k: f64 = k;
            let far = 1.15 - 0.3 * k.abs();
            let up = (0.42 - 0.2 * k.abs()).min((top - z).max(0.05));
            let line = sway(
                [o.mid + 0.12 * k, 0.03, z],
                [0.9 * k * wide, -0.5 * far, 1.5 * up],
                [o.mid + 1.25 * k * wide, -far, z - 0.12 - 0.3 * k.abs()],
                [0.5 * k * wide, -0.6 * far, -0.7],
                n,
            );
            // Across lies level, at a right angle to the way out.
            let d = [1.25 * k * wide - 0.12 * k, -far];
            let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
            let across = [-d[1] / len, d[0] / len, 0.];
            s += &blade(mat, &line, across, 0.85 * o.half);
        }
        for d in [-1., 1.] {
            let x = o.mid + d * (o.half + 0.45);
            if x < ends[0] + 0.25 || x > ends[1] - 0.25 {
                continue;
            }
            let z = (0.72 * o.top()).clamp(1.7, 2.6);
            let way = sway(
                [x, 0.02, z - 0.7],
                [0., -0.1, 0.9],
                [x, -0.34, z + 0.1],
                [0., -0.1, -0.5],
                n,
            );
            let line: Vec<_> = way
                .iter()
                .enumerate()
                .map(|(i, p)| (*p, 0.032 - 0.016 * i as f64 / n as f64))
                .collect();
            s += &stem(&gold, &line, self.q.pick(5, 6, 8));
            let bud = [
                [0.003, 0.],
                [0.05, 0.05],
                [0.085, 0.15],
                [0.075, 0.24],
                [0.03, 0.34],
                [0.003, 0.36],
            ];
            s += &lathe(&light, [x, -0.34, z - 0.26], &bud, self.q.pick(6, 8, 12));
            for i in 0..3 {
                let (b, a) = libm::sincos(std::f64::consts::TAU * (i as f64 + 0.25) / 3.);
                let line: Vec<_> = [(0.012, 0.1), (0.075, 0.02), (0.105, -0.12), (0.09, -0.25)]
                    .iter()
                    .map(|(r, h)| [x + r * a, -0.34 + r * b, z + h])
                    .collect();
                s += &blade(&leaf, &line, [-b, a, 0.], 0.1);
            }
        }
        s
    }
    /// Stems that swing between two rails on the free edge of a ceiling.
    fn elven_rail(&self, l: f64, z: f64) -> String {
        let [trim, leaf] = ["Trim", "Leaf"].map(|r| self.mat(r));
        let y = -0.02;
        let mut s = block(&trim, [0., -0.12, z - 0.05], [l, 0.05, z + 0.04]);
        for (h, r) in [(0.12, 0.022), (1.02, 0.04)] {
            s += &stem(&trim, &[([0., y, z + h], r), ([l, y, z + h], r)], 8);
        }
        let n = (l / 0.7).round().max(1.);
        let step = l / n;
        for d in [0., 1.] {
            let line: Vec<_> = (0..=8)
                .map(|i| {
                    let v = i as f64 / 8.;
                    let swing = libm::sin(std::f64::consts::PI * (v + d)) * 0.4 * step;
                    ([0.5 * step + swing, y, z + 0.1 + 0.92 * v], 0.018)
                })
                .collect();
            s += &stem(&trim, &line, 5)
                .replace('\n', &format!(" repeat={n} by={}\n", show([step, 0., 0.])));
        }
        s + &format!(
            "  leaf {leaf} {} {} {} normal=0,-1,0 repeat={n} by={}\n",
            show([0.5 * step, y, z + 0.34]),
            show([0.5 * step, y - 0.03, z + 0.8]),
            neat(0.3 * step),
            show([step, 0., 0.])
        )
    }

    pub(super) fn elven_corner(&mut self, s: &Span) -> Drawn {
        let [wall, column] = ["Front", "Column"].map(|r| self.mat(r));
        let high = self.elven_height(s) - if s.deck { 0.3 } else { 0. };
        let free = s.low <= 0.;
        let low = match (free, s.raised) {
            (false, _) => s.low,
            (_, true) => -0.6,
            _ => -0.15,
        };
        if high - low < 0.3 {
            return Drawn::default();
        }
        let end = high + if s.covered { 0.3 } else { -0.05 };
        let mut trim = block(&wall, [-0.3, -0.3, low], [FACE - 0.004, FACE - 0.004, high]);
        if self.q == Quality::Blockout {
            return Drawn {
                solid: String::new(),
                trim,
            };
        }
        // Three stems wind around the corner and spread below the roof.
        let n = self.q.pick(6, 12, 16);
        let sides = self.q.pick(5, 8, 9);
        let ground = free && !s.raised;
        for k in 0..3 {
            let line: Vec<_> = (0..=n)
                .map(|i| {
                    let v = i as f64 / n as f64;
                    let turn = std::f64::consts::TAU * (k as f64 / 3. + 0.16 * (end - low) * v);
                    let (b, a) = libm::sincos(turn);
                    let root = if ground { (1. - v).powi(7) } else { 0. };
                    let r = 0.1 + 0.2 * root;
                    let z = low + (end - low) * v;
                    let thick = 0.105 * (1. - 0.25 * v) + 0.06 * root;
                    ([0.02 + r * a, 0.02 + r * b, z], thick)
                })
                .collect();
            trim += &stem(&column, &line, sides);
        }
        if ground {
            for [u, v] in [[0.75, 0.1], [0.62, 0.62], [0.1, 0.75]] {
                let way = sway(
                    [0.1, 0.1, 0.5],
                    [0.2 * u, 0.2 * v, -0.6],
                    [u, v, -0.08],
                    [u, v, -0.05],
                    5,
                );
                let line: Vec<_> = way
                    .iter()
                    .enumerate()
                    .map(|(i, p)| (*p, 0.11 * (1. - 0.15 * i as f64)))
                    .collect();
                trim += &stem(&column, &line, sides);
            }
        }
        if !s.covered {
            let fork = high - 0.3 * (high - low).min(4.);
            for [u, v] in [[-0.7, 0.5], [0.5, 0.55], [0.5, -0.7]] {
                let end = [u, v, high - 0.24];
                let way = sway(
                    [0.05, 0.05, fork],
                    [0.1 * u, 0.1 * v, 0.9 * (high - fork)],
                    end,
                    [1.3 * u, 1.3 * v, 0.3 * (high - fork)],
                    n / 2,
                );
                let last = way.len() as f64 - 1.;
                let line: Vec<_> = way
                    .iter()
                    .enumerate()
                    .map(|(i, p)| (*p, 0.09 * (1. - 0.5 * i as f64 / last)))
                    .collect();
                trim += &stem(&column, &line, sides);
            }
        }
        Drawn {
            solid: String::new(),
            trim,
        }
    }

    pub(super) fn elven_eaves(&mut self, s: &Span) -> Drawn {
        if self.roof == "open" || s.length < 0.05 {
            return Drawn::default();
        }
        let [shell, trim, leaf] = ["Shell", "Trim", "Leaf"].map(|r| self.mat(r));
        let slope = self.elven_slope([self.size[0], self.size[2]]);
        let out = self.half[0] + self.thick;
        let place = |x: f64, w: f64, k: f64| {
            let [d, z] = slope.at(w, k);
            [x, d - out, z]
        };
        let edges = [None, None];
        let ends = ends(s, &slope, &edges, VERGE);
        let [w0, _] = slope.ends();
        let mut text = sheath(&shell, &[w0, 0.02], [-0.07, 0.], &place, &ends);
        if self.q != Quality::Blockout {
            text += &self.elven_tiles(s.length, [w0 - 0.04, 0.], &place, &ends);
            // A stem along the edge with leaves that hang from it.
            let [a, b] = ends(w0);
            let [_, y, z] = place(0., w0, -0.04);
            text += &stem(
                &trim,
                &[([a, y, z], 0.055), ([b, y, z], 0.055)],
                self.q.pick(5, 7, 10),
            );
            let n = ((b - a) / 0.34).round().max(1.);
            let step = (b - a) / n;
            text += &format!(
                "  leaf {leaf} {} {} {} normal=0,1,0 repeat={n} by={}\n",
                show([a + 0.5 * step, y + 0.01, z]),
                show([a + 0.5 * step, y + 0.05, z - 0.3]),
                neat(0.55 * step),
                show([step, 0., 0.])
            );
        }
        Drawn {
            solid: String::new(),
            trim: text,
        }
    }
    fn elven_tiles(
        &mut self,
        length: f64,
        way: [f64; 2],
        place: Place<'_>,
        ends: Ends<'_>,
    ) -> String {
        let mats = ["Tile", "Moss"].map(|r| self.mat(r));
        let fine = self.q.pick(1.6, 1.2, 1.05);
        // Long ones do not fit the hollow of a small roof.
        let big = (self.size[0] / 9.).clamp(1., 1.5);
        let wide = big.max(self.large);
        let c = Shingles {
            mats: &[&mats[0], &mats[0], &mats[1]],
            tall: 0.36 * fine * big,
            wide: 0.28 * fine * wide,
            thick: 0.035,
            loose: 0.03,
            edge: LEAFY,
        };
        self.shingles(&c, length, way, place, ends)
    }

    pub(super) fn elven_gable(&mut self, s: &Span) -> Drawn {
        let base = self.elven_height(s);
        if self.roof == "open" || s.low > base {
            return Drawn::default();
        }
        let [wall, trim, shell, leaf, gold, column] =
            ["Front", "Trim", "Shell", "Leaf", "Gold", "Column"].map(|r| self.mat(r));
        let l = s.length;
        let mid = 0.5 * l;
        let slope = self.elven_slope([self.size[0], self.size[2]]);
        let mut text = below(&wall, &slope, mid, base - 0.05, [0., FACE]);
        if self.q == Quality::Blockout {
            return Drawn {
                solid: String::new(),
                trim: text,
            };
        }
        let sides = self.q.pick(5, 7, 10);
        let ridge = slope.ridge();
        let rise = ridge - base;
        // A tall blind window with a tree, and stems that follow the edge.
        let tall = 0.5 * rise;
        let o = Hole::new(
            "pointed",
            mid,
            (0.2 * l).min(0.62 * tall),
            base + 0.32,
            base + 0.32 + tall,
        );
        let mut t = self.elven_panel([&shell, &trim, &leaf], o, 0.07);
        let up = o.top() + 0.2;
        let size = [0.13 * l, 0.2 * rise];
        t += &self.elven_spray([&gold, &leaf], [mid, up], size, 0.035);
        text += &turned(&t, l, FACE, 0.);
        for d in [-1., 1.] {
            let [_, w1] = slope.ends();
            for (deep, r) in [(0.34, 0.06), (0.62, 0.035)] {
                let line: Vec<_> = slope
                    .steps([0.3, w1 * 0.94])
                    .iter()
                    .map(|w| slope.at(*w, -deep))
                    .filter(|[x, z]| *x > 0.02 && *z > base)
                    .map(|[x, z]| ([mid + d * x, FACE + 0.02, z], r))
                    .collect();
                if line.len() > 1 {
                    text += &stem(&trim, &line, sides);
                }
            }
        }
        // The edge: a broad curved board, a stem on it and a curl at its foot.
        let y = VERGE - 0.06;
        let [w0, w1] = slope.ends();
        for (d, near) in [-1., 1.].into_iter().zip(s.beside) {
            let flush = near > s.height - 0.6;
            let w0 = if flush { 0. } else { w0 };
            let steps = slope.steps([w0, w1]);
            let rings: Vec<_> = steps
                .iter()
                .map(|&w| {
                    let at = |k: f64, y: f64| {
                        let [x, z] = slope.at(w, k);
                        [mid + d * if w == w1 { 0. } else { x }, y, z]
                    };
                    let k = if w == w1 { 1.7 } else { 1. };
                    vec![
                        at(0.03, y),
                        at(-0.26 * k, y),
                        at(-0.26 * k, y + 0.05),
                        at(0.03, y + 0.05),
                    ]
                })
                .collect();
            text += &loft(&trim, &rings);
            let mut line: Vec<_> = steps
                .iter()
                .map(|w| slope.at(*w, 0.05))
                .map(|[x, z]| ([mid + d * x.max(0.), y + 0.03, z], 0.06))
                .collect();
            if !flush {
                let ([x, y, z], _) = line[0];
                line.insert(0, ([x + d * 0.22, y, z + 0.02], 0.05));
                line.insert(0, ([x + d * 0.38, y, z + 0.14], 0.035));
                line.insert(0, ([x + d * 0.4, y, z + 0.28], 0.022));
                line.insert(0, ([x + d * 0.3, y, z + 0.33], 0.012));
            }
            text += &stem(&trim, &line, sides);
            // Leaves in pairs along the board.
            let n = (w1 / 0.62).floor() as usize;
            for i in 1..n {
                let w = w1 * i as f64 / n as f64;
                let ([x, z], [u, v]) = (slope.at(w, -0.12), slope.at(w + 0.36, -0.1));
                text += &format!(
                    "  leaf {leaf} {} {} .15 normal=0,1,0\n",
                    show([mid + d * x, y + 0.05, z]),
                    show([mid + d * u, y + 0.08, v])
                );
            }
        }
        // Purlins like branches below the edge.
        for w in [0.02, 0.4, 0.75] {
            for d in [-1., 1.] {
                let [x, z] = slope.at(w * w1, -0.14);
                let line = [
                    ([mid + d * x, 0., z - 0.3], 0.07),
                    ([mid + d * x, 0.35, z - 0.12], 0.06),
                    ([mid + d * x, y, z], 0.045),
                ];
                text += &stem(&column, &line, sides);
            }
        }
        // Three leaves and a bud rise from the ridge.
        let k = (0.05 * l).clamp(0.4, 0.9);
        let foot = [mid, y - 0.05, ridge - 0.1];
        for (u, tall, mat) in [(-0.42, 1.5, &leaf), (0.42, 1.5, &leaf), (0., 2.4, &trim)] {
            let u: f64 = u;
            let line: Vec<_> = (0..=7)
                .map(|i| {
                    let v = i as f64 / 7.;
                    [
                        foot[0] + k * u * 2. * v * v,
                        foot[1] + 0.3 * k * v * v,
                        foot[2] + k * tall * v * (1. - 0.18 * v),
                    ]
                })
                .collect();
            text += &blade(mat, &line, [1., 0., 0.], 0.34 * k * tall);
        }
        Drawn {
            solid: String::new(),
            trim: text,
        }
    }

    pub(super) fn elven_cover(&mut self, s: &Span) -> Drawn {
        if self.roof == "open" {
            return Drawn::default();
        }
        let [wall, shell, trim, leaf] = ["Wall", "Shell", "Trim", "Leaf"].map(|r| self.mat(r));
        let slope = self.elven_slope([self.size[0], self.size[2]]);
        let others = s.valley.map(|v| v.map(|v| self.elven_slope(v)));
        let ends = ends(s, &slope, &others, VERGE);
        let [_, w1] = slope.ends();
        let fine = self.q != Quality::Blockout;
        let mut text = String::new();
        for side in [-1., 1.] {
            let place = |y: f64, w: f64, k: f64| {
                let [x, z] = slope.at(w, k);
                [side * x, y, z]
            };
            text += &sheath(
                &shell,
                &slope.steps([0., w1]),
                [-0.07, -0.012],
                &place,
                &ends,
            );
            if fine {
                text += &self.elven_tiles(s.length, [0., w1], &place, &ends);
            }
        }
        // A stem on the ridge with a comb of leaves.
        let z = slope.ridge();
        let [a, b] = ends(w1);
        text += &stem(
            &trim,
            &[([0., a, z + 0.02], 0.1), ([0., b, z + 0.02], 0.1)],
            self.q.pick(5, 7, 10),
        );
        if fine {
            let n = ((b - a) / 0.5).round().max(1.);
            let step = (b - a) / n;
            text += &format!(
                "  leaf {leaf} {} {} {} normal=1,0,0 repeat={n} by={}\n",
                show([0., a + 0.3 * step, z + 0.05]),
                show([0.02, a + 0.75 * step, z + 0.48]),
                neat(0.42 * step),
                show([0., step, 0.])
            );
        }
        // The end walls reach higher than those at the sides.
        let low = self.ends_top();
        for (k, y) in [(0, -s.thick), (1, s.length)] {
            if s.reach[k] == 0. || others[k].is_some() {
                continue;
            }
            let thin = s.thick.min(s.reach[k]);
            let y = if k == 0 { [-thin, 0.] } else { [y, y + thin] };
            text += &below(&wall, &slope, 0., low, y);
        }
        Drawn {
            solid: String::new(),
            trim: text,
        }
    }

    /// A doorway between two rooms in braided stems, with vines beside it.
    pub(super) fn elven_doorway(&mut self, s: &Span) -> Drawn {
        let [wall, trim, column, leaf, gold] =
            ["Wall", "Trim", "Column", "Leaf", "Gold"].map(|r| self.mat(r));
        let (l, t, h) = (s.length, s.thick, s.height);
        let mut solid = self.wall(&wall, l, h, [0., t], s.hole, 0.);
        if let Some(o) = s.hole {
            solid += &block(
                &trim,
                [o.mid - o.half - 0.02, 0., -0.1],
                [o.mid + o.half + 0.02, t, 0.],
            );
        }
        let free = h.min(self.size[2]);
        let foot = (0.07 * self.top.min(self.size[2])).clamp(0.16, 0.9);
        let edges = if s.end {
            [
                (0.5 * t - s.from).max(0.),
                l.min(s.whole - 0.5 * t - s.from),
            ]
        } else {
            [0., l]
        };
        let mut text = String::new();
        let fine = self.q != Quality::Blockout;
        let spans = match s.hole {
            Some(o) => vec![[edges[0], o.mid - o.half], [o.mid + o.half, edges[1]]],
            None => vec![edges],
        };
        for x in &spans {
            if x[1] - x[0] > 0.02 {
                text += &self.elven_foot(&trim, *x, foot);
            }
        }
        if fine && !s.end {
            text += &self.elven_frieze([&trim, &leaf], l, free);
        }
        let Some(o) = s.hole else {
            return Drawn { solid, trim: text };
        };
        let rim = (0.06 * o.half).clamp(0.04, 0.12);
        text += &self.frame(&trim, o, -0.01, 1.3 * rim, [-0.05, t + 0.05]);
        if !fine {
            return Drawn { solid, trim: text };
        }
        let metal = if s.end { &gold } else { &trim };
        text += &self.elven_braid([&trim, metal], o, 1.6 * rim, foot, [rim, -0.05 - 0.3 * rim]);
        let up = o.top() + 2.4 * rim;
        // The vault leaves the end walls less room than their height.
        let sky = if s.end {
            self.elven_sky(0.)
        } else {
            0.94 * free
        };
        let room = 0.9 * sky.min(h) - up;
        if room > 0.1 * h {
            let wide = (2. * room).min(0.42 * l).min(0.55 * self.half[0]);
            text += &self.elven_spray([&gold, &leaf], [o.mid, up], [wide, room], 0.6 * rim);
        }
        // Blind windows on an end wall, vines where less room is left.
        for x in spans {
            let a = x[1] - x[0] - 5. * rim;
            let inner = if x[0] < o.mid {
                [x[0], x[1] - 5. * rim]
            } else {
                [x[0] + 5. * rim, x[1]]
            };
            if s.end && a > 1.1 {
                let tall = (0.62 * self.top).min(2.6 * o.half + 1.);
                let n = (a / (0.7 * tall)).floor().max(1.);
                let shell = self.mat("Shell");
                for i in 0..n as usize {
                    let mid = inner[0] + a * (i as f64 + 0.5) / n;
                    let wide = (0.55 * a / n).min(0.34 * tall);
                    let blind = Hole::new(self.arch, mid, wide, 0.95 * foot, tall);
                    text +=
                        &self.elven_panel([&shell, &trim, &leaf], blind, (0.02 * tall).min(0.1));
                }
            } else if a > 0.3 {
                let wide = (0.4 * a).min(0.3);
                let mid = 0.5 * (inner[0] + inner[1]);
                let z = [0.9 * foot, 0.8 * o.top()];
                text += &self.elven_vine([&column, &leaf], mid, wide, 1., z);
            }
        }
        Drawn { solid, trim: text }
    }
}
