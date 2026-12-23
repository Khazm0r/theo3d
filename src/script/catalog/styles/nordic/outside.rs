//! The outside of a longhouse: round staves on logs, posts that lean against
//! the walls, a steep roof whose ridge sweeps up at both ends below crossed
//! boards with beast heads, and turf on the smaller rooms.
use super::super::openings::{Drawn, Span};
use super::super::outdoors::{part as block, *};
use super::*;

/// Overhang of the roof at the gables and along the eaves.
const VERGE: f64 = 0.75;
const EAVE: f64 = 0.7;
/// The staves stand this far in front of the wall.
const FACE: f64 = 0.1;
/// Shingles with a blunt point.
const POINTED: &[[f64; 2]] = &[[0., 0.42], [0.5, 0.], [1., 0.42]];

impl Kit<'_> {
    /// The slope over a room of this width and height, with its ridge `lift`
    /// metres higher.
    fn nordic_slope(&self, [width, height]: [f64; 2], lift: f64) -> Slope {
        let thick = if width == self.size[0] {
            self.thick
        } else {
            let [share, lo, hi] = self.style.thick;
            (share * width).clamp(lo, hi)
        };
        let out = 0.5 * width + thick;
        let deep = (0.03 * width).clamp(0.14, 0.9).min(0.08 * height);
        let lid = match self.roof {
            "pitched" => deep + (0.012 * width).clamp(0.08, 0.36),
            "beams" => deep + (0.02 * width).clamp(0.2, 1.),
            "flat" => (0.02 * width).clamp(0.2, 1.),
            _ => 0.02,
        };
        let steep = (1.42 - 0.018 * width).clamp(1., 1.3);
        let kick = 0.62 * steep;
        let k = 0.26 * out;
        let z = height + lid + 0.08;
        let bend = [out - k, z + k * 0.86 * steep];
        let line = [
            [out + EAVE, z - EAVE * kick],
            [out, z],
            bend,
            [0., bend[1] + steep * 1.06 * bend[0]],
        ];
        let up = |x: f64| lift * (1. - x / out).max(0.);
        Slope::new(line.iter().map(|[x, z]| [*x, z + up(*x)]).collect(), 1)
    }
    /// How much higher the ridge lies `y` metres from the start of the room.
    fn nordic_lift(&self, y: f64) -> f64 {
        // Level in the middle, where all bays then share one model.
        let depth = self.size[1];
        let k = ((2. * y / depth - 1.).abs() - 0.3).max(0.) / 0.7;
        (0.055 * depth).min(1.2) * k * k
    }
    /// The same `out` metres in front of the first bay, whose slope goes on.
    fn nordic_verge(&self, out: f64) -> f64 {
        let [a, b] = [0., self.bay].map(|y| self.nordic_lift(y));
        a + (a - b) * out / self.bay
    }
    /// Turf suits the lower roofs, shingles the great ones.
    fn nordic_turf(&self) -> bool {
        self.size[0] < 7.5 || self.size[0] + self.size[2] < 12.2
    }
    /// Real height of a wall from outside.
    fn nordic_height(&self, s: &Span) -> f64 {
        if s.covered {
            s.height + if s.deck { 0.3 } else { 0. }
        } else {
            self.nordic_slope([self.size[0], self.size[2]], 0.)
                .at(0., 0.)[1]
        }
    }
    /// Width of a post and of a stave.
    fn nordic_wood(&self) -> [f64; 2] {
        let [_, _, height] = self.size;
        [
            (0.06 * self.bay).clamp(0.14, 0.2),
            (0.05 * height).clamp(0.2, 0.34),
        ]
    }

    /// Staves that face the open, up to any outline.
    fn nordic_front(
        &mut self,
        l: f64,
        z: &dyn Fn(f64) -> [f64; 2],
        hole: Option<(Hole, f64)>,
        stave: f64,
    ) -> String {
        let [wall, post] = ["Wall", "Post"].map(|r| self.mat(r));
        let mats = [&*wall, &*wall, &*wall, &*post];
        let hole = hole.map(|(o, off)| (beyond(o, l), off));
        let s = self.nordic_staves(&mats, [0., l], &|x| z(l - x), hole, stave, 0.05);
        turned(&s, l, FACE, 0.)
    }

    pub(super) fn nordic_facade(&mut self, s: &Span) -> Drawn {
        let [wall, post, carve, stone] = ["Wall", "Post", "Carve", "Stone"].map(|r| self.mat(r));
        let (l, high) = (s.length, self.nordic_height(s));
        let low = match (s.low > 0., s.raised) {
            (true, _) => s.low,
            (_, true) => -0.6,
            _ => -0.3,
        };
        if high - low < 0.02 || l < 0.02 {
            return Drawn::default();
        }
        let hole = s.hole.map(|o| lifted(o, -low));
        let mut trim = moved(
            &self.wall(&wall, l, high - low, [0., FACE - 0.05], hole, 0.),
            [0., 0., low],
        );
        if self.q == Quality::Blockout {
            return Drawn {
                solid: String::new(),
                trim,
            };
        }
        let [p, stave] = self.nordic_wood();
        let deck = if s.deck { 0.3 } else { 0. };
        let rim = s.hole.map_or(0., |o| (0.3 * o.half).clamp(0.1, 0.34));
        let cut = s.hole.map(|o| (o, 0.5 * rim));
        let free = s.low <= 0.;
        let foot = if free { 0.2 } else { low };
        trim += &self.nordic_front(l, &|_| [foot, high - 0.02], cut, stave);
        // Spans beside a doorway.
        let ways = match s.hole.filter(|_| s.door) {
            Some(o) => vec![[0., o.mid - o.half - rim], [o.mid + o.half + rim, l]],
            None => vec![[0., l]],
        };
        let lying = |x: [f64; 2], z: [f64; 2], out: f64| {
            if x[1] - x[0] < 0.02 {
                return String::new();
            }
            turned(&log(&post, x.map(|x| l - x), z, out - FACE), l, FACE, 0.)
        };
        for &x in &ways {
            if s.raised && free {
                // The upper floor rests on a carved beam.
                trim += &lying(x, [-0.08, 0.24], 0.23);
            } else if free {
                trim += &lying(x, [0.02, 0.36], 0.24);
                trim += &self.nordic_stones(&stone, x);
            }
        }
        if s.raised && free {
            trim += &turned(
                &self.nordic_plate([0., l], [-0.6, -0.08], 0.09),
                l,
                0.09,
                0.,
            );
        }
        let plate = (0.055 * self.size[2]).clamp(0.2, 0.42);
        // Below a roof it stays clear of the slope.
        let top = high - deck - if s.covered { 0. } else { 0.16 };
        // The beam below a gable takes its place there.
        let clear = (!s.end || s.covered || self.roof == "open")
            && s.hole.is_none_or(|o| o.top() + rim < top - plate);
        if top - low > 0.9 && clear {
            trim += &turned(
                &self.nordic_plate([0., l], [top - plate, top], 0.05),
                l,
                FACE,
                0.,
            );
        }
        if s.deck {
            trim += &self.nordic_rail(l, high);
        }
        // A post leans against the wall between two bays.
        let bare = free && !s.raised && !s.end && !s.door && s.from > 0.1;
        if bare && top > 2. && l > 1. {
            let line = [
                [0.95, -0.1, 0.5 * p, 0.55 * p],
                [0.12, top - plate, 0.5 * p, 0.55 * p],
            ];
            trim += &timber(&post, [0., 0., 0.], [0., 1.], &line, 0.6);
            trim += &loft(
                &stone,
                &[(-0.3, 0.26), (0.02, 0.24), (0.08, 0.17)].map(|(z, a)| {
                    let c = 0.4 * a;
                    [
                        [-a, c],
                        [-c, a],
                        [c, a],
                        [a, c],
                        [a, -c],
                        [c, -a],
                        [-c, -a],
                        [-a, -c],
                    ]
                    .map(|[x, y]| [x, 0.92 + y, z])
                    .to_vec()
                }),
            );
        }
        match s.hole {
            Some(o) if s.door => trim += &self.nordic_entrance(l, o, rim, top - plate),
            Some(o) => {
                let y = [0., FACE + 0.06];
                trim += &self.frame(&carve, o, -0.014, rim, y);
                trim += &self.frame(&post, o, rim - 0.03, 0.05, [0., FACE + 0.085]);
                trim += &block(
                    &carve,
                    [o.mid - o.half - 1.5 * rim, 0., o.sill - 0.09],
                    [o.mid + o.half + 1.5 * rim, FACE + 0.12, o.sill - 0.004],
                );
            }
            // Shields hang on a closed wall.
            None if free && l > 1.6 && top > 2.6 => {
                let n = if s.end { 1. } else { (l / 2.4).floor().max(1.) };
                let r = (0.13 * l / n).min(0.095 * top).clamp(0.24, 0.5);
                for i in 0..n as usize {
                    let x = l * (i as f64 + 0.5) / n;
                    let right = usize::from(s.from + x > 0.5 * s.whole);
                    let t = self.nordic_shield([l - x, -0.02, 0.56 * top], r, 2 * right + 1);
                    trim += &turned(&t, l, FACE - 0.01, 0.);
                }
            }
            None => {}
        }
        Drawn {
            solid: String::new(),
            trim,
        }
    }
    /// Rough stones below the lowest log.
    fn nordic_stones(&mut self, stone: &str, [a, b]: [f64; 2]) -> String {
        let l = b - a;
        if l < 0.125 {
            return String::new();
        }
        let n = (l / 0.55).round().max(1.);
        let mut s = String::new();
        for i in 0..n as usize {
            let [u, v] = [i, i + 1].map(|k| a + l * k as f64 / n);
            let (y, z) = (self.rng.between(0.24, 0.34), self.rng.between(0.05, 0.12));
            let ring = |x: f64, k: f64| {
                vec![
                    [x, 0., -0.3],
                    [x, y * k, -0.3],
                    [x, y * k, z - 0.08],
                    [x, y * k - 0.07, z],
                    [x, 0., z],
                ]
            };
            let round = 0.06_f64.min(0.35 * (v - u));
            s += &loft(
                stone,
                &[
                    ring(u + 0.006, 0.86),
                    ring(u + round, 1.),
                    ring(v - round, 1.),
                    ring(v - 0.006, 0.86),
                ],
            );
        }
        s
    }
    /// The carved portal with shields and torches beside it.
    fn nordic_entrance(&mut self, l: f64, o: Hole, rim: f64, free: f64) -> String {
        let [stone, post, iron, ember] = ["Stone", "Post", "Iron", "Ember"].map(|r| self.mat(r));
        let p = 0.16;
        // The inner half of its frame belongs to the room.
        let thick = std::mem::replace(&mut self.thick, 0.);
        let text = self.nordic_portal(beyond(o, l), 1.25 * rim, p, free);
        self.thick = thick;
        let mut s = turned(&text, l, FACE, 0.);
        let a = o.half + 1.3 * rim;
        s += &block(
            &stone,
            [o.mid - a - 0.3, 0., -0.3],
            [o.mid + a + 0.3, 1.1, -0.015],
        );
        let r = (0.17 * o.top()).min(0.5);
        let room = o.mid - a;
        if room > 2.3 * r {
            for d in [-1., 1.] {
                let x = l - (o.mid + d * (a + 0.12 + 1.1 * r));
                let kind = if d < 0. { 2 } else { 1 };
                let t = self.nordic_shield([x, -0.02, 0.62 * o.top()], r, kind);
                s += &turned(&t, l, FACE - 0.01, 0.);
            }
        }
        // A fire basket on a bracket.
        let far = a + 0.24 + 2.4 * r;
        if room > far + 0.2 {
            for d in [-1., 1.] {
                let (x, y, z) = (o.mid + d * far, FACE + 0.32, 0.72 * o.top());
                s += &block(
                    &post,
                    [x - 0.05, 0., z - 0.4],
                    [x + 0.05, FACE + 0.05, z + 0.25],
                );
                s += &beam(&iron, [x, FACE, z - 0.28], [x, y, z - 0.02], 0.03, 0.03);
                let ring = |r: f64, z: f64| {
                    [[-r, -r], [r, -r], [r, r], [-r, r]]
                        .map(|[u, v]| [x + u, y + v, z])
                        .to_vec()
                };
                s += &loft(&iron, &[ring(0.05, z - 0.04), ring(0.1, z + 0.02)]);
                s += &loft(
                    &ember,
                    &[
                        ring(0.08, z + 0.02),
                        ring(0.1, z + 0.1),
                        ring(0.03, z + 0.2),
                    ],
                );
                for [u, v] in [[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]] {
                    s += &beam(
                        &iron,
                        [x + 0.09 * u, y + 0.09 * v, z],
                        [x + 0.13 * u, y + 0.13 * v, z + 0.2],
                        0.022,
                        0.022,
                    );
                }
            }
        }
        s
    }
    /// A railing of round poles on the free edge of a ceiling.
    fn nordic_rail(&self, l: f64, z: f64) -> String {
        let [post, carve] = ["Post", "Carve"].map(|r| self.mat(r));
        let y = 0.03;
        let mut s = block(&post, [0., -0.05, z - 0.03], [l, FACE + 0.05, z + 0.05]);
        for (h, r) in [(0.3, 0.035), (0.62, 0.035), (1., 0.055)] {
            let line = [0., l].map(|x| [x, z + h, r, r]);
            let mat = if h == 1. { &carve } else { &post };
            s += &timber(mat, [0., y, 0.], [1., 0.], &line, 0.55);
        }
        let n = (l / 1.1).round().max(1.);
        for i in 0..=n as usize {
            let x = l * i as f64 / n;
            s += &lathe(
                &post,
                [x, y, z],
                &[
                    [0.004, 0.],
                    [0.06, 0.],
                    [0.055, 1.06],
                    [0.075, 1.1],
                    [0.004, 1.2],
                ],
                self.q.pick(6, 8, 12),
            );
        }
        s
    }

    pub(super) fn nordic_corner(&mut self, s: &Span) -> Drawn {
        let high = self.nordic_height(s) - if s.deck { 0.3 } else { 0. };
        let low = match (s.low > 0., s.raised) {
            (true, _) => s.low,
            (_, true) => -0.6,
            _ => -0.1,
        };
        if high - low < 0.3 {
            return Drawn::default();
        }
        let r = 0.2;
        let up = if s.covered { 0.4 } else { -0.03 };
        // It stands around the corner, with ribbons on the outer side.
        let trim = self.nordic_pole(
            [-0.02, -0.02, low],
            r,
            high - low + up,
            high - low - 0.8,
            [-0.62 * PI, 1.12 * PI],
        );
        let [core, stone] = ["Post", "Stone"].map(|r| self.mat(r));
        let a = self.thick.max(0.12);
        // Only the lowest post stands on a stone.
        let trim: String = trim
            .lines()
            .filter(|t| low > -0.2 && s.low <= 0. || !t.contains(&stone))
            .map(|t| format!("{t}\n"))
            .collect();
        let trim = trim + &block(&core, [-a, -a, low], [0.07, 0.07, high]);
        Drawn {
            solid: String::new(),
            trim,
        }
    }

    pub(super) fn nordic_eaves(&mut self, s: &Span) -> Drawn {
        if self.roof == "open" || s.length < 0.05 {
            return Drawn::default();
        }
        let [post, plank] = ["Post", "Roof"].map(|r| self.mat(r));
        let slope = self.nordic_slope([self.size[0], self.size[2]], 0.);
        let out = self.half[0] + self.thick;
        let place = |x: f64, w: f64, k: f64| {
            let [d, z] = slope.at(w, k);
            [x, d - out, z]
        };
        let edges = [None, None];
        let ends = ends(s, &slope, &edges, VERGE);
        let [w0, _] = slope.ends();
        let turf = self.nordic_turf();
        let mut trim = sheath(&plank, &[w0, 0.02], [-0.06, 0.], &place, &ends);
        if self.q != Quality::Blockout {
            trim += &self.nordic_skin(s.length, [w0 - 0.05, 0.], 1, &place, &ends);
            // Round rafters with their light ends in sight.
            let [a, b] = ends(0.);
            let n = ((b - a) / 0.9).round().max(1.);
            for i in 0..n as usize {
                let x = a + (b - a) * (i as f64 + 0.5) / n;
                let [p, q] = [w0 + 0.03, 0.1].map(|w| place(x, w, -0.13));
                let line = [p, q].map(|p| [p[1], p[2], 0.075, 0.07]);
                trim += &timber(&post, [x, 0., 0.], [0., 1.], &line, 0.6);
            }
            if turf {
                // A log holds the turf.
                let [_, y, z] = place(0., w0 + 0.05, 0.1);
                let line = [a - 0.12, b + 0.12].map(|x| [x, z, 0.1, 0.09]);
                trim += &timber(&post, [0., y, 0.], [1., 0.], &line, 0.6);
            }
        }
        Drawn {
            solid: String::new(),
            trim,
        }
    }
    /// Turf or shingles over the way `[from, to]`, in `n` steps along it.
    fn nordic_skin(
        &mut self,
        length: f64,
        [from, to]: [f64; 2],
        n: usize,
        place: Place<'_>,
        ends: Ends<'_>,
    ) -> String {
        if !self.nordic_turf() {
            let mats = ["Shingle", "Slate"].map(|r| self.mat(r));
            // Larger ones on the great roofs.
            let big =
                self.q.pick(1.6, 1.3, 1.25) * (self.size[0] / 9.).clamp(self.large.min(1.5), 1.5);
            let c = Shingles {
                mats: &[&mats[0], &mats[0], &mats[1]],
                tall: 0.3 * big,
                wide: 0.24 * big,
                thick: 0.04,
                loose: 0.12,
                edge: POINTED,
            };
            return self.shingles(&c, length, [from, to], place, ends);
        }
        let [turf, grass] = ["Turf", "Grass"].map(|r| self.mat(r));
        // Sods of uneven thickness, then single tufts.
        let deep = 0.13;
        let high = to + if n > 1 { 0. } else { 0.02 };
        let rows = ((high - from) / 0.55).round().max(1.) as usize;
        let cells = (length / 0.6).round().max(1.) as usize;
        let mut s = String::new();
        let hill = |u: f64, w: f64| {
            // Equal at both ends of a bay, so that the sods join.
            let a =
                libm::sin(TAU * u / length + 5. * w) + libm::sin(2. * TAU * u / length - 3. * w);
            deep + 0.018 * a
        };
        for i in 0..cells {
            let rings: Vec<_> = (0..=rows)
                .map(|k| {
                    let w = from + (high - from) * k as f64 / rows as f64;
                    let [a, b] = ends(w.min(to));
                    let [u, v] = [i, i + 1].map(|i| a + (b - a) * i as f64 / cells as f64);
                    vec![
                        place(u, w, -0.004),
                        place(v, w, -0.004),
                        place(v, w, hill(v, w)),
                        place(u, w, hill(u, w)),
                    ]
                })
                .collect();
            s += &loft(&turf, &rings);
        }
        let [a, b] = ends(from);
        let dense = self.q.pick(0., 0.8, 1.) / self.large.powi(3);
        let tufts = ((b - a) * (high - from) * dense) as usize;
        for _ in 0..tufts {
            let w = self.rng.between(from + 0.04, high - 0.04);
            let [a, b] = ends(w);
            // Each one comes back twice along the ridge.
            let step = (b - a) / 3.;
            let u = self.rng.between(a + 0.03, a + step - 0.03);
            let root = place(u, w, deep - 0.05);
            let next = place(u + step, w, deep - 0.05);
            let by: [f64; 3] = std::array::from_fn(|k| next[k] - root[k]);
            for _ in 0..3 {
                let tall = self.rng.between(0.12, 0.3);
                let lean = [self.rng.between(-0.12, 0.12), self.rng.between(-0.12, 0.12)];
                let tip = [root[0] + lean[0], root[1] + lean[1], root[2] + tall];
                let turn = self.rng.between(-1., 1.);
                s += &format!(
                    "  leaf {grass} {} {} {} normal={} repeat=3 by={}\n",
                    show(root),
                    show(tip),
                    neat(self.rng.between(0.025, 0.045)),
                    show([turn, 1. - turn.abs(), 0.3]),
                    show(by)
                );
            }
        }
        s
    }

    pub(super) fn nordic_gable(&mut self, s: &Span) -> Drawn {
        let base = self.nordic_height(s);
        if self.roof == "open" || s.low > base {
            return Drawn::default();
        }
        let [wall, post, carve] = ["Wall", "Post", "Carve"].map(|r| self.mat(r));
        let (l, t) = (s.length, self.thick);
        let mid = 0.5 * l;
        let slope = self.nordic_slope([self.size[0], self.size[2]], self.nordic_verge(t));
        let mut trim = below(&wall, &slope, mid, base - 0.05, [0., FACE - 0.05]);
        if self.q == Quality::Blockout {
            return Drawn {
                solid: String::new(),
                trim,
            };
        }
        let under = |x: f64| slope.height((x - mid).abs()) - 0.05;
        let [_, stave] = self.nordic_wood();
        let rise = slope.ridge() - base;
        // A round opening for the smoke, with a carved ring.
        let r = (0.045 * l).clamp(0.2, 0.42);
        let eye = [mid, base + 0.5 * rise];
        trim += &self.nordic_front(l, &|x| [base - 0.04, under(x).max(base)], None, stave);
        let ring = |mat: &str, k: [f64; 2], y: [f64; 2]| {
            let n = self.q.pick(8, 14, 28);
            let rings: Vec<_> = (0..n)
                .map(|i| {
                    let (sin, cos) = libm::sincos(TAU * i as f64 / n as f64);
                    [[k[0], y[0]], [k[1], y[0]], [k[1], y[1]], [k[0], y[1]]]
                        .map(|[k, y]| [eye[0] + r * k * cos, y, eye[1] + r * k * sin])
                        .to_vec()
                })
                .collect();
            loft(mat, &rings).replace('\n', " caps=closed\n")
        };
        trim += &ring(&post, [0.02, 1.02], [0.02, FACE + 0.02]);
        trim += &ring(&carve, [0.96, 1.42], [0.02, FACE + 0.07]);
        for k in [0., FRAC_PI_2] {
            let (sin, cos) = libm::sincos(k + 0.25 * PI);
            let y = FACE + 0.035;
            trim += &beam(
                &carve,
                [eye[0] - r * cos, y, eye[1] - r * sin],
                [eye[0] + r * cos, y, eye[1] + r * sin],
                0.05,
                0.05,
            );
        }
        // A beam below the gable carries shields.
        let belt = [base - 0.02, base + 0.3];
        trim += &turned(&self.nordic_plate([0., l], belt, 0.07), l, FACE, 0.);
        let size = (0.036 * l).clamp(0.2, 0.42);
        let n = ((0.62 * l) / (3.8 * size)).floor().max(1.) as i64;
        for i in 0..n {
            let x = mid + (i as f64 - 0.5 * (n - 1) as f64) * 3.8 * size;
            let z = belt[1] + 1.25 * size;
            if z + 1.2 * size < under(x) - 0.4 && z + 1.2 * size < eye[1] - 1.4 * r {
                let t = self.nordic_shield([l - x, -0.02, z], size, i as usize % 4);
                trim += &turned(&t, l, FACE - 0.01, 0.);
            }
        }
        // Purlins look out below the edge.
        for x in [0.5, 0.97] {
            for d in [-1., 1.] {
                let x = mid + d * x * mid;
                let z = under(x) - 0.12;
                let line = [[0., z, 0.09, 0.085], [VERGE - 0.1, z, 0.09, 0.085]];
                trim += &timber(&post, [x, 0., 0.], [0., 1.], &line, 0.6);
            }
        }
        // Boards follow the edge, cross at the ridge and end in beast heads.
        let slope = self.nordic_slope([self.size[0], self.size[2]], self.nordic_verge(t + VERGE));
        let [w0, w1] = slope.ends();
        let k = (0.014 * l).clamp(0.09, 0.2);
        for (d, near) in [-1., 1.].into_iter().zip(s.beside) {
            let w0 = if near > s.height - 0.6 { 0. } else { w0 - 0.1 };
            let mut line: Vec<_> = slope
                .steps([w0.max(slope.ends()[0]), w1])
                .iter()
                .map(|w| slope.at(*w, 0.02))
                .map(|[x, z]| [-x, z, 1.5 * k, 0.45 * k])
                .collect();
            let last = line[line.len() - 1];
            let before = line[line.len() - 2];
            let grade = (last[1] - before[1]) / (last[0] - before[0]);
            let far = 5. * k;
            line.push([far, last[1] + grade * far * 0.92, 1.5 * k, 0.45 * k]);
            let y = VERGE - 0.02 + d * 0.5 * k;
            trim += &timber(&carve, [mid, y, 0.], [-d, 0.], &line, 0.);
            let end = line[line.len() - 1];
            trim += &self.nordic_head([mid - d * end[0], y, end[1]], [-d, 0.], 5.2 * k);
            // Dark edge on the light board.
            let edge: Vec<_> = line
                .iter()
                .map(|p| [p[0], p[1], 0.35 * k, 0.6 * k])
                .collect();
            trim += &timber(&post, [mid, y, 0.], [-d, 0.], &edge[..edge.len() - 1], 0.);
        }
        Drawn {
            solid: String::new(),
            trim,
        }
    }

    pub(super) fn nordic_cover(&mut self, s: &Span) -> Drawn {
        if self.roof == "open" {
            return Drawn::default();
        }
        let [wall, post, plank] = ["Wall", "Post", "Roof"].map(|r| self.mat(r));
        let size = [self.size[0], self.size[2]];
        let slope = self.nordic_slope(size, 0.);
        let others = s.valley.map(|v| v.map(|v| self.nordic_slope(v, 0.)));
        // Beside another roof the raised ridge has to reach further.
        let tall = self.nordic_slope(size, self.nordic_lift(0.));
        let ends = ends(s, &tall, &others, VERGE);
        let [_, w1] = slope.ends();
        let out = slope.at(0., 0.)[0];
        let fine = self.q != Quality::Blockout;
        // Straight within each bay, so that the ridge bends between them.
        let [y0, y1] = [0., s.length].map(|y| self.nordic_lift(s.from + y));
        let up = move |y: f64| y0 + (y1 - y0) * y / s.length;
        let mut trim = String::new();
        for side in [-1., 1.] {
            let place = |y: f64, w: f64, k: f64| {
                let [x, z] = slope.at(w, k);
                [side * x, y, z + up(y) * (1. - slope.at(w, 0.)[0] / out)]
            };
            // Short steps, because the bays at the ends are twisted.
            let mut steps = vec![0.];
            for w in slope.steps([0., w1]).windows(2) {
                let n = ((w[1] - w[0]) / w1 * 9.).ceil();
                steps.extend((1..=n as usize).map(|i| w[0] + (w[1] - w[0]) * i as f64 / n));
            }
            trim += &sheath(&plank, &steps, [-0.09, -0.025], &place, &ends);
            if fine {
                trim += &self.nordic_skin(s.length, [0., w1], 4, &place, &ends);
            }
        }
        // A log lies on the ridge.
        let ridge = slope.ridge();
        let [a, b] = ends(w1);
        let r = if self.nordic_turf() { 0.12 } else { 0.1 };
        let line = [a, b].map(|y| [y, ridge + up(y) + 0.08, r, r]);
        trim += &timber(&post, [0.; 3], [0., 1.], &line, 0.6);
        for (k, y) in [(0, -s.thick), (1, s.length)] {
            if s.reach[k] == 0. || others[k].is_some() {
                continue;
            }
            let thin = s.thick.min(s.reach[k]);
            let y = if k == 0 { [-thin, 0.] } else { [y, y + thin] };
            let slope = self.nordic_slope(size, self.nordic_lift(0.));
            trim += &below(&wall, &slope, 0., s.height.min(self.size[2]), y);
        }
        Drawn {
            solid: String::new(),
            trim,
        }
    }

    /// Staves and the carved portal around a doorway between two rooms.
    pub(super) fn nordic_doorway(&mut self, s: &Span) -> Drawn {
        let [width, _, height] = self.size;
        let [wall, post, stone] = ["Wall", "Post", "Stone"].map(|r| self.mat(r));
        let (l, t) = (s.length, s.thick);
        let fine = self.q != Quality::Blockout;
        let h = s.height;
        let relief = if fine {
            (0.008 * height).clamp(0.03, 0.12)
        } else {
            0.
        };
        let mut solid = self.wall(&wall, l, h, [relief, t], s.hole, 0.);
        if let Some(o) = s.hole {
            solid += &block(
                &stone,
                [o.mid - o.half - 0.02, 0., -0.1],
                [o.mid + o.half + 0.02, t, 0.],
            );
        }
        if !fine {
            return Drawn {
                solid,
                trim: String::new(),
            };
        }
        // The measures of the walls beside it.
        let p = (0.085 * self.bay)
            .min(0.04 * width)
            .min(0.05 * height)
            .clamp(0.08, 0.6);
        let stave = (0.034 * height).clamp(0.2, 0.9);
        let foot = (0.035 * height).clamp(0.14, 0.4);
        let band = (0.05 * height).clamp(0.14, 0.9);
        let free = h.min(height);
        let steep = (self.ceiling - self.top) / (self.half[0] + t);
        let pitched = self.roof == "pitched" && s.end;
        let edge = |x: f64| {
            if pitched {
                h + steep * (0.5 * s.whole - (s.from + x - 0.5 * s.whole).abs())
            } else {
                h
            }
        };
        let rim = s.hole.map_or(0., |o| {
            (0.34 * o.half)
                .clamp(0.12, 0.5)
                .min(0.8 * (o.mid - o.half).min(l - o.mid - o.half))
        });
        let mats = [&*wall, &*wall, &*wall, &*post];
        let cut = s.hole.map(|o| (o, 0.5 * rim));
        let z = |x: f64| [0.5 * foot, edge(x) - 0.01];
        // At the corners the staves end in those of the side walls.
        let start = if s.end { (t - s.from).max(0.) } else { 0. };
        let end = if s.end {
            l.min(s.whole - t - s.from)
        } else {
            l
        };
        let mut trim = self.nordic_staves(&mats, [start, end], &z, cut, stave, relief);
        let spans = match s.hole {
            Some(o) => vec![
                [start, o.mid - o.half - 0.9 * rim],
                [o.mid + o.half + 0.9 * rim, end],
            ],
            None => vec![[start, end]],
        };
        for x in spans {
            if x[1] - x[0] > 0.02 {
                trim += &log(&post, x, [0., foot], 0.7 * p);
            }
        }
        if s.hole.is_none_or(|o| o.top() + 1.1 * rim < free - band) {
            trim += &self.nordic_plate([start, end], [free - band, free], 0.55 * p);
        }
        if s.end {
            let n = (width / (1.15 * self.bay)).round().clamp(2., 8.) as usize | 1;
            for i in 0..=n {
                let x = t + width * i as f64 / n as f64 - s.from;
                let away = s
                    .hole
                    .is_none_or(|o| (x - o.mid).abs() > o.half + rim + 1.1 * p);
                if away && x > start - 0.01 && x < end + 0.01 {
                    let r = 0.8 * p;
                    let line = [[0.02, 0.], [r, 0.], [0.94 * r, 1.], [0.02, 1.]]
                        .map(|[r, f]| [r, f * (edge(x) - 0.05)]);
                    trim += &lathe(&post, [x, 0., 0.], &line, self.q.pick(8, 14, 24));
                }
            }
        }
        let Some(o) = s.hole else {
            return Drawn { solid, trim };
        };
        // The many doorways in side walls do without ribbons and beast heads.
        let above = if s.end {
            edge(o.mid - o.half).min(free - band)
        } else {
            0.
        };
        trim += &self.nordic_portal(o, rim, p, above);
        // Shields beside the way.
        let r = (0.11 * free).min(0.42);
        let gap = o.mid - o.half - rim - 2. * p;
        if s.end && gap > 2.6 * r {
            for d in [-1., 1.] {
                let x = o.mid + d * (o.half + rim + 0.5 * gap);
                if x - r > start && x + r < end {
                    trim += &self.nordic_shields([x, 0.5 * free], r, 1, usize::from(d > 0.));
                }
            }
        }
        Drawn { solid, trim }
    }
}
