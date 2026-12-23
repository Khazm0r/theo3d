//! A castle from outdoors: ashlar on a sloping foot, buttresses, lancets with
//! hoods, battlements on corbels, slate roofs behind the wall walk, turrets on
//! the corners of a tower and a gabled porch before the gate.
use super::super::masonry::{Roof, Sides, left, outwards, seen};
use super::super::openings::{Drawn, Span};
use super::*;

/// How far the faces of the outer stones stand before the wall.
const RELIEF: f64 = 0.07;
/// Rooms without a wall of this height to show stay plain.
const LEAST: f64 = 1.1;

impl Kit<'_> {
    /// Everything of the room lies in the ground.
    fn deep(&self) -> bool {
        self.place.z < -1. && self.place.z + self.size[2] < 0.7
    }
    fn on_ground(&self) -> bool {
        self.place.z.abs() < 0.3
    }
    /// A room that overlooks all others beside it gets turrets and a spire.
    fn lookout(&self) -> bool {
        let [w, d, h] = self.size;
        let p = &self.place;
        let [short, long] = [w.min(d), w.max(d)];
        let tops = p.near.iter().flatten().map(|n| n.1);
        let next = tops.fold(f64::MIN, f64::max);
        !p.covered
            && !p.passage
            && p.caps == [true; 2]
            && self.roof != "open"
            && self.roof != "pitched"
            && short <= 12.
            && long <= 1.5 * short
            && (next > f64::MIN || p.raised)
            && next < h - if p.raised { 0.3 } else { 1.5 }
    }
    /// Upper side of whatever lies on the walls.
    fn deck(&self) -> f64 {
        let h = self.size[2];
        if self.place.covered {
            return h + 0.3;
        }
        match self.roof {
            "beams" => self.top + 0.25,
            "vault" => h + self.thick.min(0.6),
            "flat" => h + (0.02 * self.size[0]).clamp(0.2, 1.),
            _ => self.top,
        }
    }

    /// A wall between two rooms like the bays beside it.
    pub(super) fn castle_doorway(&mut self, s: &Span) -> Drawn {
        let [wall, stone, trim] = ["Wall", "Stone", "Trim"].map(|r| self.mat(r));
        let (l, h, t, height) = (s.length, s.height, s.thick, self.size[2]);
        let fine = self.q != Quality::Blockout;
        let relief = if fine {
            (0.012 * height).clamp(0.03, 0.09)
        } else {
            0.
        };
        let mut solid = self.wall(&wall, l, h, [relief, t], s.hole, 0.);
        let rim = s.hole.map_or(0., |o| {
            let room = (o.mid - o.half).min(l - o.mid - o.half);
            (0.2 * o.half).clamp(0.14, 0.34).min(0.6 * room)
        });
        let mut trim_ = String::new();
        if fine {
            let tall = (0.05 * height).clamp(0.24, 0.9);
            let masonry = Courses {
                height: tall,
                length: 2.2 * tall,
                relief,
                bevel: 0.6 * relief,
                rough: 0.75,
            };
            let cut = s.hole.map(|o| (o, 0.7 * rim));
            // End walls have no plinth of heavier stones.
            let base = if s.end {
                0.
            } else {
                (2. * tall).min(0.3 * height)
            };
            if base > 0. {
                let foot = Courses {
                    height: base,
                    length: 1.4 * masonry.length,
                    ..masonry
                };
                trim_ += &self.courses(&[&stone], l, [0., base], cut, &foot);
            }
            trim_ += &self.courses(&[&wall, &wall, &wall, &stone], l, [base, h], cut, &masonry);
        }
        if let Some(o) = s.hole {
            let [a, b] = [o.mid - o.half - 0.02, o.mid + o.half + 0.02];
            solid += &block(&stone, [a, 0., -0.1], [b, t, 0.]);
            trim_ += &self.voussoirs(&trim, o, -0.01, rim, [-relief - 0.04, t]);
            if fine {
                trim_ += &self.frame(&trim, o, 1.02 * rim, 0.3 * rim, [-relief - 0.09, 0.05]);
            }
        }
        Drawn { solid, trim: trim_ }
    }

    pub(super) fn castle_facade(&mut self, s: &Span) -> Drawn {
        let (l, h) = (s.length, s.height);
        if self.deep() || h - s.low < LEAST || self.q == Quality::Blockout {
            return Drawn::default();
        }
        let [wall, stone, trim, iron] =
            ["Ashlar", "Rubble", "Dressed", "Iron"].map(|r| self.mat(r));
        let hole = seen(l, s.hole);
        let ground = self.on_ground() && s.low == 0.;
        let front = -RELIEF;
        let low = if ground { 0.9_f64.min(0.22 * h) } else { s.low };
        // A slit in a blind wall.
        let slit = (hole.is_none() && l > 1.5 && h - s.low > 2.8).then(|| {
            let z = s.low + (h - s.low) * if ground { 0.56 } else { 0.5 };
            let tall = (0.11 * h).clamp(0.45, 0.8);
            let mut o = Hole::new("flat", 0.5 * l, 0.44, z - tall, z + tall);
            o.half = 0.24;
            o
        });
        let rim = hole.map_or(0., |o| (0.24 * o.half).clamp(0.13, 0.36));
        let cut = hole.map(|o| (o, 0.7 * rim)).or(slit.map(|o| (o, 0.)));
        let row = (0.055 * h).clamp(0.34, 0.6);
        let ashlar = Courses {
            height: row,
            length: 2.1 * row,
            relief: RELIEF,
            bevel: 0.03,
            rough: 0.7,
        };
        let mut far = String::new();
        let body = self.courses(&[&wall, &wall, &stone, &wall], l, [low, h], cut, &ashlar);
        far += &outwards(&body, l, 0., RELIEF);
        if ground {
            // The foot stands before the wall below a sloping course.
            let foot = Courses {
                height: 0.5 * (low + 0.35),
                length: 1.5 * row * 2.1,
                bevel: 0.035,
                ..ashlar
            };
            let body = self.courses(&[&stone], l, [-0.35, low], cut, &foot);
            far += &outwards(&body, l, 0., RELIEF + 0.16);
            let gap = hole.filter(|_| s.door).map(|o| o.half + rim);
            for [a, b] in Self::halves(l, hole, gap) {
                let ring = |x: f64| {
                    vec![
                        [x, front - 0.19, low - 0.05],
                        [x, 0., low - 0.05],
                        [x, 0., low + 0.2],
                        [x, front, low + 0.17],
                        [x, front - 0.19, low + 0.05],
                    ]
                };
                far += &outwards(&loft(&trim, &[ring(a), ring(b)]), l, 0., 0.);
            }
        }
        let mut text = String::new();
        let mut solid = String::new();
        // One line of stone runs around the house below the windows.
        if let Some(sill) = self
            .light
            .map(|o| o.sill - 0.12)
            .filter(|z| *z > low + 0.6 && s.low < 0.1)
        {
            let gap = hole.filter(|_| s.door).map(|o| o.half + 1.3 * rim);
            for [a, b] in Self::halves(l, hole, gap) {
                text += &Self::ledge(&trim, [a, b], [front - 0.1, sill - 0.14, sill]);
            }
        }
        if let Some(o) = hole.filter(|_| !s.door) {
            text += &self.voussoirs(&trim, o, -0.01, rim, [front - 0.05, 0.04]);
            text += &Self::ledge(
                &trim,
                [o.mid - o.half - 1.5 * rim, o.mid + o.half + 1.5 * rim],
                [front - 0.15, o.sill - 0.15, o.sill + 0.015],
            );
            if o.rise > 0. {
                let hood = Hole {
                    sill: o.spring - 0.25 * o.rise,
                    ..o
                };
                text += &self.frame(&trim, hood, 1.12 * rim, 0.4 * rim, [front - 0.14, 0.02]);
            }
        }
        if let Some(o) = slit {
            let (z, tall) = (0.5 * (o.sill + o.top()), 0.5 * (o.top() - o.sill));
            text += &block(
                &iron,
                [o.mid - o.half, -0.012, o.sill],
                [o.mid + o.half, 0.02, o.top()],
            );
            for side in [-1., 1.] {
                for (a, b, x) in [
                    (o.sill, z - 0.05, 0.05),
                    (z - 0.05, z + 0.05, 0.16),
                    (z + 0.05, o.top(), 0.05),
                ] {
                    let [p, q] = [side * x, side * o.half].map(|v| o.mid + v);
                    text += &block(&trim, [p.min(q), front - 0.02, a], [p.max(q), 0., b]);
                }
            }
            for z in [z - tall - 0.13, z + tall] {
                let x = o.half + 0.1;
                text += &block(
                    &trim,
                    [o.mid - x, front - 0.04, z],
                    [o.mid + x, 0., z + 0.13],
                );
            }
        }
        if let Some(o) = hole.filter(|_| s.door) {
            let (a, b) = self.porch(o, rim, l, h);
            solid += &a;
            text += &b;
        }
        // Half a buttress at each end meets that of the next bay.
        let wide = (0.055 * h).clamp(0.2, 0.42).min(0.12 * l);
        let free = hole.map_or(0.5 * l, |o| o.mid.min(l - o.mid) - o.half - 1.5 * rim);
        if ground && h > 4.2 && l > 1.8 && free > wide + 0.05 {
            for left in [true, false] {
                text += &self.buttress(left, wide, l, h, row);
            }
        }
        Drawn {
            solid: outwards(&solid, l, 0., 0.),
            trim: far + &outwards(&text, l, 0., 0.),
        }
    }
    /// Both sides of a gap around an opening, or the whole length.
    fn halves(l: f64, hole: Option<Hole>, gap: Option<f64>) -> Vec<[f64; 2]> {
        match (hole, gap) {
            (Some(o), Some(g)) => vec![[0., o.mid - g], [o.mid + g, l]],
            _ => vec![[0., l]],
        }
        .into_iter()
        .filter(|[a, b]| b - a > 0.02)
        .collect()
    }
    /// A moulding with a sloping top: its front, then lower and upper edge.
    fn ledge(mat: &str, x: [f64; 2], [y, low, high]: [f64; 3]) -> String {
        let ring = |x: f64| {
            vec![
                [x, y + 0.05, low],
                [x, 0.02, low],
                [x, 0.02, high + 0.05],
                [x, y, high - 0.05],
                [x, y, low + 0.05],
            ]
        };
        loft(mat, &[ring(x[0]), ring(x[1])])
    }
    fn buttress(&mut self, left: bool, wide: f64, l: f64, h: f64, row: f64) -> String {
        let [stone, trim] = ["Rubble", "Dressed"].map(|r| self.mat(r));
        let deep = (0.1 * h).clamp(0.45, 1.05);
        let x = |a: f64, b: f64| if left { [a, b] } else { [l - b, l - a] };
        let mut s = String::new();
        // Two steps, the upper one ends below the battlements.
        let steps = [(-0.35, 0.44 * h, deep), (0.44 * h, 0.76 * h, 0.62 * deep)];
        for (i, (low, high, d)) in steps.into_iter().enumerate() {
            let next = if i == 0 { steps[1].2 } else { RELIEF - 0.02 };
            let n = ((high - low) / (1.15 * row)).round().max(1.) as usize;
            let tall = (high - low) / n as f64;
            for k in 0..n {
                let z = low + tall * k as f64;
                let out = d + 0.025 * libm::sin(5.1 * k as f64 + i as f64);
                let w = wide * if k % 2 == 0 { 1. } else { 0.93 };
                let [a, b] = x(0., w);
                let c = 0.025;
                let ring = |z: f64, e: f64| {
                    let [a, b] = if left { [a, b - e] } else { [a + e, b] };
                    vec![[a, -out + e, z], [b, -out + e, z], [b, 0., z], [a, 0., z]]
                };
                let mat = if i == 0 && k == 0 { &trim } else { &stone };
                s += &loft(
                    mat,
                    &[
                        ring(z, c),
                        ring(z + c, 0.),
                        ring(z + tall - c, 0.),
                        ring(z + tall, c),
                    ],
                );
            }
            // A sloping stone sheds the rain.
            let [a, b] = x(0., wide + 0.05);
            let rise = 1.25 * (d - next) + 0.1;
            let ring = |x: f64| {
                vec![
                    [x, -d - 0.07, high - 0.04],
                    [x, 0., high - 0.04],
                    [x, 0., high + rise],
                    [x, -next, high + rise],
                    [x, -d - 0.07, high + 0.06],
                ]
            };
            s += &loft(&trim, &[ring(a), ring(b)]);
        }
        s
    }
    /// A gabled front with a deep pointed arch, and a torch on either side.
    fn porch(&mut self, o: Hole, rim: f64, l: f64, h: f64) -> (String, String) {
        let [wall, stone, trim, iron, flame] =
            ["Ashlar", "Rubble", "Dressed", "Iron", "Flame"].map(|r| self.mat(r));
        let room = o.mid.min(l - o.mid);
        let side = (0.42 * o.half + 0.35).clamp(0.55, 1.3).min(room - o.half);
        let deep = (0.45 * o.half + 0.35).clamp(0.55, 1.2);
        let splay = (0.4 * side).min(0.4 * deep + 0.1);
        let half = o.half + side;
        let shoulder = (o.top() + splay + 0.35).min(h - 0.35).max(o.top() + 0.12);
        let splay = splay.min(shoulder - o.top() - 0.12).max(0.05);
        let peak = (shoulder + 1.05 * half).min(h - 0.2);
        let mid = half;
        let local = Hole { mid, ..o };
        // Walls of the porch, then its gable.
        let mut solid = self.wall(
            &wall,
            2. * half,
            shoulder,
            [-deep, -RELIEF + 0.01],
            Some(local),
            splay,
        );
        let x0 = o.mid - half;
        let slide = |text: &str| outwards(&outwards(text, 0., 0., 0.), 0., -x0, 0.);
        solid = slide(&solid);
        let mut s = String::new();
        let gable = peak - shoulder;
        if gable > 0.4 {
            let line = [[0., shoulder], [2. * half, shoulder], [half, peak]];
            s += &plate(&wall, &line, [-deep, 0.]);
            for k in [-1., 1.] {
                // A coping along both slopes.
                let ring = |x: f64, z: f64| {
                    vec![
                        [x, -deep - 0.1, z - 0.02],
                        [x, 0., z - 0.02],
                        [x, 0., z + 0.17],
                        [x, -deep - 0.1, z + 0.17],
                    ]
                };
                let foot = half + k * (half + 0.12);
                s += &loft(
                    &trim,
                    &[ring(foot, shoulder - 0.12 * gable / half), ring(half, peak)],
                );
            }
            let r = 0.12;
            let top = [half, -deep + 0.1, peak + 0.12];
            s += &lathe(
                &trim,
                top,
                &[
                    [0.02, 0.],
                    [r, 0.],
                    [0.5 * r, 0.12],
                    [1.2 * r, 0.26],
                    [0.4 * r, 0.42],
                    [0.02, 0.5],
                ],
                self.q.pick(6, 8, 12),
            );
            // A shield above the arch.
            let z = shoulder + 0.36 * gable;
            let w = (0.26 * gable).min(0.42);
            if w > 0.16 {
                let [cloth, gold] = ["Cloth", "Gold"].map(|r| self.mat(r));
                for (mat, k, y) in [(&gold, 1.2, 0.04), (&cloth, 1., 0.07)] {
                    let w = w * k;
                    let line = [
                        [half - 0.8 * w, z + 0.8 * w],
                        [half - 0.8 * w, z],
                        [half - 0.5 * w, z - 0.6 * w],
                        [half, z - w],
                        [half + 0.5 * w, z - 0.6 * w],
                        [half + 0.8 * w, z],
                        [half + 0.8 * w, z + 0.8 * w],
                    ];
                    s += &plate(mat, &line, [-deep - y, -deep + 0.02]);
                }
            }
        } else {
            s += &Self::ledge(
                &trim,
                [-0.1, 2. * half + 0.1],
                [-deep - 0.12, shoulder - 0.12, shoulder],
            );
        }
        // Three rings of stones step into the gate.
        let front = -deep;
        s += &self.voussoirs(
            &trim,
            local,
            splay - 0.02,
            0.9 * rim.max(0.2),
            [front - 0.07, front + 0.05],
        );
        s += &self.voussoirs(
            &stone,
            local,
            0.5 * splay - 0.02,
            0.5 * splay,
            [0.5 * front - 0.02, 0.5 * front + 0.1],
        );
        s += &self.voussoirs(&trim, local, -0.01, 0.8 * rim, [-RELIEF - 0.12, 0.04]);
        for k in [-1., 1.] {
            let x = half + k * (half - 0.45 * (side - splay));
            let z = 1.95_f64.min(shoulder - 0.6);
            let y = front - 0.2;
            s += &block(
                &iron,
                [x - 0.05, front - 0.02, z - 0.2],
                [x + 0.05, front + 0.02, z + 0.1],
            );
            s += &beam(&iron, [x, front, z - 0.12], [x, y, z], 0.035, 0.035);
            s += &lathe(
                &iron,
                [x, y, z - 0.12],
                &[
                    [0.015, 0.],
                    [0.035, 0.],
                    [0.085, 0.2],
                    [0.085, 0.24],
                    [0.015, 0.24],
                ],
                self.q.pick(6, 8, 12),
            );
            s += &lathe(
                &flame,
                [x, y, z + 0.1],
                &[[0.012, 0.], [0.06, 0.05], [0.055, 0.12], [0.012, 0.3]],
                self.q.pick(6, 8, 12),
            );
        }
        // Two broad steps lead up from the ground.
        for (z, more) in [(-0.02, 0.25), (-0.17, 0.6)] {
            let x = half - 0.1;
            let step = block(
                &stone,
                [half - x - 0.3 * more, front - more, z - 0.2],
                [half + x + 0.3 * more, 0., z],
            );
            solid += &slide(&step);
        }
        (solid, slide(&s))
    }

    /// Long and short stones clasp the corners.
    pub(super) fn castle_corner(&mut self, s: &Span) -> Drawn {
        if self.deep() || s.height - s.low < LEAST || self.q == Quality::Blockout {
            return Drawn::default();
        }
        let [stone, trim] = ["Rubble", "Dressed"].map(|r| self.mat(r));
        let ground = self.on_ground() && s.low == 0.;
        let foot = if ground {
            0.9_f64.min(0.22 * s.height)
        } else {
            s.low
        };
        let tall = (0.055 * s.height).clamp(0.34, 0.6);
        let mut d = self.quoins(
            &trim,
            [foot, s.height + 0.02],
            tall,
            1.9 * tall,
            RELIEF + 0.06,
        );
        if ground {
            let more = self.quoins(
                &stone,
                [-0.35, foot + 0.06],
                0.5 * foot,
                2.3 * tall,
                RELIEF + 0.26,
            );
            d.trim += &more.trim;
        }
        d
    }

    /// Battlements, the roof behind them, chimneys and turrets.
    pub(super) fn castle_whole(&mut self, _: &Span) -> Drawn {
        let mut d = Drawn::default();
        if self.deep() {
            return d;
        }
        let place = self.place.clone();
        let fine = self.q != Quality::Blockout;
        let [w, _, h] = self.size;
        let t = self.thick;
        let sides = Sides {
            half: self.half[1],
            out: self.half[0] + t,
            caps: place.caps.map(|c| if c { t } else { 0. }),
        };
        let [wall, stone, trim] = ["Ashlar", "Rubble", "Dressed"].map(|r| self.mat(r));
        let base = self.deck();
        let rect = sides.rect();
        // Parts of each wall beside which nothing as high stands.
        let open: Vec<Vec<[f64; 2]>> = (0..4)
            .map(|k| {
                if k % 2 == 0 && !place.caps[k / 2] {
                    return vec![];
                }
                let near = place.near[k].iter().filter(|n| n.1 > h - 0.4).map(|n| n.0);
                let above = place.above.iter().filter_map(|r| sides.touch(k, *r));
                left(sides.range(k), near.chain(above))
            })
            .collect();
        // A line of stone hides the floor between two storeys.
        if place.z > 1. && place.raised && fine {
            for k in 0..4 {
                if k % 2 == 0 && !place.caps[k / 2] {
                    continue;
                }
                let near = place.near[k].iter().filter(|n| n.1 > 1.).map(|n| n.0);
                for [a, b] in left(sides.range(k), near) {
                    let e = if k % 2 == 0 { 0.15 } else { -0.01 };
                    let y = RELIEF + 0.08;
                    let line = [
                        [-0.02, -0.1],
                        [y - 0.06, -0.1],
                        [y, -0.03],
                        [y, 0.05],
                        [0.01, 0.14],
                        [-0.02, 0.14],
                    ];
                    d.trim += &sides.bar(&trim, k, [a - e, b + e], &line);
                    let row = Courses {
                        height: 0.32,
                        length: 0.95,
                        relief: RELIEF,
                        bevel: 0.03,
                        rough: 0.7,
                    };
                    let body = self.courses(&[&wall, &stone], b - a, [-0.66, -0.06], None, &row);
                    d.trim += &sides.lay(&body, k, [a, b], RELIEF);
                }
            }
        }
        if self.roof == "open" && !place.covered {
            return d;
        }
        if self.roof == "pitched" && !place.covered {
            self.slates(&sides, &open, &mut d);
            return d;
        }
        let terrace = place.covered;
        if terrace && open.iter().all(|o| o.is_empty()) {
            return d;
        }
        // The walk is paved with stone.
        let floor = if terrace {
            super::super::house::around_all(rect, &place.above)
        } else {
            vec![rect]
        };
        for [a, b, c, e] in &floor {
            if b - a > 0.1 && e - c > 0.1 {
                d.solid += &block(&stone, [*a, *c, base - 0.02], [*b, *e, base + 0.06]);
            }
        }
        let size = (0.1 * w).clamp(0.55, 1.); // of the battlements
        let lookout = self.lookout();
        let outer = 0.3;
        let foot = self.top.max(h) - 0.02;
        for (k, open) in open.iter().enumerate() {
            let whole = sides.range(k);
            // Below the crown even a hidden wall must close.
            // The side walls below a vault are low.
            let low = if k % 2 == 1 { self.top.min(foot) } else { foot };
            let deep = (0.3 * t).max(0.1);
            d.trim += &sides.block(&wall, k, whole, [-deep, 0.012], [low - 0.1, base + 0.01]);
            if fine && foot - low > 0.3 {
                let row = (0.055 * low).clamp(0.34, 0.6);
                let ashlar = Courses {
                    height: row,
                    length: 2.1 * row,
                    relief: RELIEF,
                    bevel: 0.03,
                    rough: 0.7,
                };
                for [a, b] in open {
                    let z = [low, base - 0.3];
                    let body =
                        self.courses(&[&wall, &wall, &stone, &wall], b - a, z, None, &ashlar);
                    d.trim += &sides.lay(&body, k, [*a, *b], RELIEF);
                }
            }
            for [a, b] in open {
                let ends = [(a - whole[0]).abs() < 0.01, (b - whole[1]).abs() < 0.01];
                self.battlements_out(
                    &sides,
                    k,
                    [*a, *b],
                    ends,
                    (base, foot, size, lookout),
                    &mut d,
                );
            }
        }
        // Corners where two open walls meet.
        for (k, n) in [(0, 1), (1, 2), (2, 3), (3, 0)] {
            // Seen from above the walls run 0 right to left, 1 back to front.
            let at_end = |k: usize, end: bool| {
                let r = sides.range(k);
                open[k].iter().any(|o| {
                    if end {
                        (o[1] - r[1]).abs() < 0.01
                    } else {
                        (o[0] - r[0]).abs() < 0.01
                    }
                })
            };
            let [x, y] = match k {
                0 => [rect[1], rect[2]],
                1 => [rect[1], rect[3]],
                2 => [rect[0], rect[3]],
                _ => [rect[0], rect[2]],
            };
            let (first, second) = match k {
                0 => (at_end(0, false), at_end(1, true)),
                1 => (at_end(1, false), at_end(2, true)),
                2 => (at_end(2, false), at_end(3, true)),
                _ => (at_end(3, false), at_end(0, true)),
            };
            debug_assert_eq!(n, (k + 1) % 4);
            if !(first && second) {
                continue;
            }
            let (sx, sy) = (x.signum(), if y > 0. { 1. } else { -1. });
            if lookout {
                self.turret([x, y], [sx, sy], base, size, &mut d);
            } else {
                let [p, q] = [outer + 0.03, -0.62 * size - 0.2];
                let xs = [x + sx * p, x + sx * q];
                let ys = [y + sy * p, y + sy * q];
                let (a, b) = (xs[0].min(xs[1]), xs[0].max(xs[1]));
                let (c, e) = (ys[0].min(ys[1]), ys[0].max(ys[1]));
                let top = base + 2.1 * size;
                d.solid += &block(&wall, [a, c, base - 0.4], [b, e, top]);
                d.trim += &block(
                    &trim,
                    [a - 0.05, c - 0.05, base - 0.02],
                    [b + 0.05, e + 0.05, base + 0.12],
                );
                let ring = |g: f64, z: f64| {
                    vec![
                        [a - g, c - g, z],
                        [b + g, c - g, z],
                        [b + g, e + g, z],
                        [a - g, e + g, z],
                    ]
                };
                let shrink = -0.42 * (b - a);
                d.trim += &loft(
                    &trim,
                    &[
                        ring(0.06, top),
                        ring(0.06, top + 0.1),
                        ring(shrink, top + 0.38 * size),
                    ],
                );
            }
        }
        if !terrace && self.roof != "flat" {
            self.castle_roof(&sides, &open, (base, size, lookout), &mut d);
        }
        d
    }

    fn battlements_out(
        &mut self,
        sides: &Sides,
        k: usize,
        [a, b]: [f64; 2],
        ends: [bool; 2],
        (base, foot, size, lookout): (f64, f64, f64, bool),
        d: &mut Drawn,
    ) {
        let [wall, stone, trim] = ["Ashlar", "Rubble", "Dressed"].map(|r| self.mat(r));
        let (outer, inner) = (0.3, -0.14);
        let fine = self.q != Quality::Blockout;
        // Only one of two walls fills the corner.
        let e = |end: bool, by: f64| if end && k % 2 == 0 { by } else { 0. };
        let run = |by: f64| [a - e(ends[0], by), b + e(ends[1], by)];
        d.trim += &sides.block(&stone, k, run(RELIEF), [-0.02, RELIEF], [foot - 0.35, base]);
        let l = b - a;
        if fine {
            // Corbels carry the parapet over the face of the wall.
            let n = (l / (0.72 * size + 0.12)).round().max(1.) as usize;
            let c = 0.13 * size + 0.03;
            for i in 0..n {
                let s = a + l * (i as f64 + 0.5) / n as f64;
                let line = [
                    [0.02, base - 0.7],
                    [RELIEF + 0.04, base - 0.7],
                    [outer - 0.06, base - 0.36],
                    [outer, base - 0.2],
                    [outer, base - 0.03],
                    [0.02, base - 0.03],
                ];
                d.trim += &sides.bar(&trim, k, [s - c, s + c], &line);
            }
        }
        let line = [
            [inner, base - 0.05],
            [outer + 0.03, base - 0.05],
            [outer + 0.06, base],
            [outer + 0.06, base + 0.09],
            [outer, base + 0.14],
            [inner, base + 0.14],
        ];
        d.trim += &sides.bar(&trim, k, run(outer), &line);
        let skin = 0.035;
        let front = if fine { outer - skin } else { outer };
        d.solid += &sides.block(
            &wall,
            k,
            [a, b],
            [inner, front],
            [base + 0.1, base + 0.95 * size],
        );
        if fine {
            let small = Courses {
                height: 0.42 * size,
                length: 0.95 * size,
                relief: skin,
                bevel: 0.02,
                rough: 0.6,
            };
            let z = [base + 0.13, base + 0.95 * size - 0.01];
            let body = self.courses(&[&wall, &stone, &wall], l, z, None, &small);
            d.trim += &sides.lay(&body, k, [a, b], outer);
        }
        // Merlons keep clear of what stands on the corners.
        let corner = if lookout {
            0.95 * size
        } else {
            0.62 * size + 0.2
        };
        let [p, q] = [
            a + if ends[0] { corner } else { 0. },
            b - if ends[1] { corner } else { 0. },
        ];
        let gap = 0.62 * size;
        let n = ((q - p - gap) / (1.55 * size)).round().max(0.) as usize;
        if n == 0 {
            return;
        }
        let step = (q - p - gap) / n as f64;
        for i in 0..n {
            let s = p + gap + step * i as f64;
            let r = [s, s + step - gap];
            let top = base + 1.75 * size;
            d.trim += &sides.block(
                &wall,
                k,
                r,
                [inner, outer],
                [base + 0.95 * size - 0.02, top],
            );
            let c = [r[0] - 0.04, r[1] + 0.04];
            let line = [
                [inner - 0.05, top],
                [outer + 0.05, top],
                [outer + 0.05, top + 0.06],
                [0.5 * (inner + outer), top + 0.24 * size],
                [inner - 0.05, top + 0.06],
            ];
            d.trim += &sides.bar(&trim, k, c, &line);
        }
    }

    /// A round turret on corbels at a corner, with a pointed roof.
    fn turret(
        &mut self,
        [x, y]: [f64; 2],
        [sx, sy]: [f64; 2],
        base: f64,
        size: f64,
        d: &mut Drawn,
    ) {
        let [wall, trim, slate, iron, gold] =
            ["Ashlar", "Dressed", "Slate", "Iron", "Gold"].map(|r| self.mat(r));
        let sides = self.q.pick(8, 16, 28);
        let r = 0.95 * size;
        let at = [x + 0.12 * sx * size, y + 0.12 * sy * size, base];
        let high = 2.7 * size;
        d.solid += &lathe(
            &wall,
            at,
            &[
                [0.05, -1.5 * size],
                [0.94 * r, -size],
                [0.94 * r, high],
                [0.05, high],
            ],
            sides,
        );
        // Rings that grow out of the corner.
        let mut line = vec![[0.05, -2.6 * size], [0.12 * r, -2.6 * size]];
        for i in 0..5 {
            let k = (i + 1) as f64 / 5.;
            let q = r * libm::sin(k * 1.45);
            let z = size * (-2.5 + 0.34 * i as f64);
            line.extend([[q, z + 0.1 * size], [q, z + 0.28 * size]]);
        }
        line.push([0.05, -0.9 * size]);
        d.trim += &lathe(&trim, at, &line, sides);
        for z in [0.05, 2.5] {
            let z = z * size;
            d.trim += &lathe(
                &trim,
                at,
                &[
                    [0.9 * r, z],
                    [1.05 * r, z],
                    [1.09 * r, z + 0.05],
                    [1.09 * r, z + 0.12],
                    [0.9 * r, z + 0.16],
                ],
                sides,
            );
        }
        for a in [0., 0.25 * std::f64::consts::PI, 0.5 * std::f64::consts::PI] {
            let (s, c) = libm::sincos(a);
            let [u, v] = [c * sx, s * sy];
            let p = |k: f64, z: f64| [at[0] + k * r * u, at[1] + k * r * v, base + z * size];
            d.trim += &beam(&iron, p(0.915, 0.9), p(0.915, 1.9), 0.13, 0.13);
        }
        // Rows of slates on a cone that flares at its foot.
        let tall = 3.3 * size;
        let n = self.q.pick(4, 8, 14);
        let mut line = vec![[0.05, high]];
        for i in 0..n {
            let k = |i: usize| {
                let t = i as f64 / n as f64;
                (
                    1.24 * r * (1. - t) * (1. - 0.32 * t) + 0.03,
                    high + tall * t,
                )
            };
            let ((p, z), (q, u)) = (k(i), k(i + 1));
            line.extend([[p + 0.025, z], [q, u]]);
        }
        line.push([0.02, high + tall]);
        d.trim += &lathe(&slate, at, &line, sides);
        d.trim += &lathe(
            &gold,
            [at[0], at[1], base + high + tall - 0.05],
            &[
                [0.01, 0.],
                [0.05, 0.02],
                [0.03, 0.12],
                [0.1, 0.24],
                [0.03, 0.36],
                [0.02, 0.8],
                [0.005, 0.85],
            ],
            self.q.pick(6, 8, 12),
        );
    }

    /// A steep hipped roof inside the battlements.
    fn castle_roof(
        &mut self,
        sides: &Sides,
        open: &[Vec<[f64; 2]>],
        (base, size, lookout): (f64, f64, bool),
        d: &mut Drawn,
    ) {
        let [wall, stone, trim, slate, plank, iron] =
            ["Ashlar", "Rubble", "Dressed", "Slate", "Plank", "Iron"].map(|r| self.mat(r));
        let [a, b, c, e] = sides.rect();
        let short = (b - a).min(e - c);
        let walk = |k: usize| {
            let free: f64 = open[k].iter().map(|o| o[1] - o[0]).sum();
            if free > 0.5 {
                0.14 + (0.07 * short).clamp(0.2, 0.8)
            } else {
                0.15
            }
        };
        let rect = [a + walk(3), b - walk(1), c + walk(0), e - walk(2)];
        let [w, l] = [rect[1] - rect[0], rect[3] - rect[2]];
        if w.min(l) < 0.8 {
            return;
        }
        let knee = 0.4 * size;
        d.solid += &block(
            &stone,
            [rect[0], rect[2], base],
            [rect[1], rect[3], base + knee],
        );
        let pitch = if lookout {
            1.9
        } else {
            1.15 - 0.012 * (short - 8.).clamp(0., 25.)
        };
        let roof = Roof {
            rect,
            base: base + knee,
            pitch,
            slopes: [true; 4],
            over: [0.16; 4],
        };
        d.trim += &roof.tiles(&slate, &plank, 0.42, 0.035);
        d.trim += &roof.caps(&iron, 0.075);
        let n = self.q.pick(6, 8, 14);
        let ends = roof.ridge();
        for p in &ends {
            let at = [p[0], p[1], p[2] + 0.05];
            let k = if lookout { 1.7 } else { 1. };
            d.trim += &lathe(
                &iron,
                at,
                &[
                    [0.02, 0.],
                    [0.12, 0.],
                    [0.05, 0.12],
                    [0.1, 0.24],
                    [0.03, 0.38],
                    [0.02, 0.9],
                    [0.004, 1.],
                ]
                .map(|[r, z]| [k * r, k * z]),
                n,
            );
        }
        if self.q == Quality::Blockout {
            return;
        }
        if lookout {
            // A pennant for the highest spot.
            let [cloth, gold] = ["Cloth", "Gold"].map(|r| self.mat(r));
            let [x, y, z] = ends[0];
            let top = z + 1.7;
            d.trim += &format!(
                "  tube {iron} {},.03 {},.02 steps=1 sides=6\n",
                show([x, y, z]),
                show([x, y, top + 1.5])
            );
            let n = 8;
            let rings: Vec<_> = (0..=n)
                .map(|i| {
                    let t = i as f64 / n as f64;
                    let (h, sway) = (0.42 * (1. - t) + 0.012, 0.16 * t * libm::sin(6. * t));
                    let (px, py, z) = (x + 0.03 + 1.6 * t, y + sway, top + 1.02 - 0.12 * t);
                    [[-0.01, -h], [0.01, -h], [0.01, h], [-0.01, h]]
                        .map(|[u, v]| [px, py + u, z + v])
                        .to_vec()
                })
                .collect();
            d.trim += &loft(&cloth, &rings);
            d.trim += &format!(
                "  orb {gold} {} .07,.07,.07 sides=8\n",
                show([x, y, top + 1.53])
            );
            return;
        }
        // Dormers look out over the battlements on both long sides.
        let along = w > l;
        let long = w.max(l);
        let ridge = roof.top();
        let rise = ridge - roof.base;
        let run = long - w.min(l);
        if rise > 2.6 && run > 2.4 {
            let n = (run / 5.5).round().clamp(1., 8.) as usize;
            let mid = [0.5 * (rect[0] + rect[1]), 0.5 * (rect[2] + rect[3])];
            for i in 0..n {
                let v = run * ((i as f64 + 0.5) / n as f64 - 0.5);
                for side in [-1., 1.] {
                    // From the eaves inwards along the depth of the dormer.
                    let half = 0.5 * w.min(l);
                    let to = |u: f64, s: f64, z: f64| -> [f64; 3] {
                        let q = side * (half - u);
                        if along {
                            [mid[0] + v + s, mid[1] + q, z]
                        } else {
                            [mid[0] + q, mid[1] + v + s, z]
                        }
                    };
                    let (hw, u0) = (0.55, 0.45);
                    let z0 = roof.base + pitch * u0 - 0.1;
                    let eave = z0 + 1.15;
                    let tip = eave + 1.2 * hw;
                    let far = ((tip - roof.base) / pitch + 0.1).min(half);
                    let ring = |u: f64| {
                        [[-hw, z0], [hw, z0], [hw, eave], [0., tip], [-hw, eave]]
                            .map(|[s, z]| to(u, s, z))
                            .to_vec()
                    };
                    d.trim += &loft(&wall, &[ring(u0), ring(far)]);
                    for k in [-1., 1.] {
                        let (o, g) = (hw + 0.14, 0.14 * 1.2);
                        let ring = |u: f64| {
                            [
                                [0., tip + 0.02],
                                [k * o, eave - g + 0.02],
                                [k * o, eave - g + 0.1],
                                [0., tip + 0.12],
                            ]
                            .map(|[s, z]| to(u, s, z))
                            .to_vec()
                        };
                        d.trim += &loft(&slate, &[ring(u0 - 0.16), ring(far)]);
                    }
                    let hole = |g: f64| {
                        [
                            [-0.2 - g, z0 + 0.35 - g],
                            [0.2 + g, z0 + 0.35 - g],
                            [0.2 + g, eave - 0.1],
                            [0., eave + 0.25 + g],
                            [-0.2 - g, eave - 0.1],
                        ]
                    };
                    for (mat, g, y) in [(&trim, 0.1, 0.03), (&iron, 0., 0.045)] {
                        let ring = |u: f64| hole(g).map(|[s, z]| to(u, s, z)).to_vec();
                        d.trim += &loft(mat, &[ring(u0 - y), ring(u0 + 0.05)]);
                    }
                }
            }
        }
        // A chimney for rooms with a hearth.
        if w * l > 26. && !self.place.passage {
            let at = if along {
                [rect[0] + 0.2 * w, rect[2] + 0.36 * l]
            } else {
                [rect[0] + 0.36 * w, rect[3] - 0.2 * l]
            };
            let s = if w * l > 90. {
                [1.3, 0.8]
            } else {
                [0.95, 0.65]
            };
            let s = if along { s } else { [s[1], s[0]] };
            let low = roof.at(at) - 0.6 * pitch - 0.2;
            d.trim += &self.chimney([&stone, &trim, &iron], at, [low.max(base), ridge + 0.75], s);
        }
    }

    /// Slates over the open truss, with stone copings on the gables.
    fn slates(&mut self, sides: &Sides, open: &[Vec<[f64; 2]>], d: &mut Drawn) {
        let [w, _, h] = self.size;
        let [trim, slate, plank, iron, wall] =
            ["Dressed", "Slate", "Plank", "Iron", "Ashlar"].map(|r| self.mat(r));
        let rise = (0.3 * w).min(0.26 * h).max(0.3);
        let cover = (0.01 * w).clamp(0.08, 0.3);
        let eave = (0.03 * w + 0.15).min(self.overhang);
        let ends = [0, 2].map(|k: usize| if open[k].is_empty() { 0. } else { 0.02 });
        let roof = Roof {
            rect: sides.rect(),
            base: self.top + cover + 0.005,
            pitch: rise / sides.out,
            slopes: [false, true, false, true],
            over: [ends[0], eave + 0.05, ends[1], eave + 0.05],
        };
        d.trim += &roof.tiles(&slate, &plank, 0.42, 0.035);
        d.trim += &roof.caps(&iron, 0.09);
        let t = self.thick;
        for k in [0, 2] {
            if !self.place.caps[k / 2] {
                continue;
            }
            // Between the gable and the boards, then the coping above.
            let line = roof.upright(k, self.top - 0.05);
            let y = sides.at(k, 0., 0., 0.)[1];
            let inner = if k == 0 { t } else { -t };
            d.trim += &plate(&wall, &line, [y.min(y + inner), y.max(y + inner)]);
            if open[k].is_empty() {
                continue;
            }
            let (a, b) = (y - inner.signum() * 0.16, y + 0.6 * inner);
            for s in [-1., 1.] {
                let foot = sides.out + 0.18;
                let ring = |x: f64| {
                    let z = roof.at([s * x, y]);
                    vec![
                        [s * x, a, z - 0.2],
                        [s * x, b, z - 0.2],
                        [s * x, b, z + 0.26],
                        [s * x, a, z + 0.26],
                    ]
                };
                d.trim += &loft(&trim, &[ring(foot), ring(0.)]);
            }
        }
    }
}
