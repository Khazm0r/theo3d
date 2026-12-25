//! The outside of a dwarven building and its doorways: heavy courses between
//! stepped piers, portals with runes, roofs of stone slabs and forge chimneys.
use super::super::openings::{Drawn, Hooks, Span};
use super::*;

pub(super) const HOOKS: Hooks = Hooks {
    doorway: Some(|k, s| k.dwarven_doorway(s)),
    facade: Some(|k, s| k.dwarven_facade(s)),
    corner: Some(|k, s| k.dwarven_edge(s)),
    eaves: Some(|k, s| k.dwarven_eaves(s)),
    gable: Some(|k, s| k.dwarven_gable(s)),
    roof: Some(|k, s| k.dwarven_slabs(s)),
    whole: None,
    rail: Some(|k, long| k.dwarven_rail(long)),
    side: Some(|k, d| k.dwarven_side(d)),
    ..Hooks::NONE
};

/// Signs of straight strokes on a grid of 2 by 4.
const RUNES: [&[[f64; 4]]; 8] = [
    &[[0., 0., 0., 4.], [0., 4., 2., 3.], [0., 2.6, 2., 1.6]],
    &[[1., 0., 1., 4.], [1., 4., 0., 2.8], [1., 4., 2., 2.8]],
    &[[0., 0., 0., 4.], [2., 0., 2., 4.], [0., 2.7, 2., 1.3]],
    &[[0., 0., 1., 2.], [1., 2., 0., 4.], [2., 0., 2., 4.]],
    &[
        [1., 0., 2., 2.],
        [2., 2., 1., 4.],
        [1., 4., 0., 2.],
        [0., 2., 1., 0.],
    ],
    &[[0., 0., 0., 4.], [0., 4., 2., 2.6], [2., 2.6, 0., 1.3]],
    &[[0., 0., 2., 4.], [0., 4., 2., 0.], [0., 0., 0., 4.]],
    &[[1., 0., 1., 4.], [0., 1.2, 2., 2.4], [0., 2.4, 2., 3.6]],
];

/// Where the outside of a hall changes: the edge of the roof on the side
/// walls and on the end walls, the height of the cornice, how far it stands
/// out, and the upper side of the ceiling from the wall to the middle.
struct Rise {
    side: f64,
    end: f64,
    band: f64,
    out: f64,
    cover: Vec<[f64; 2]>,
}

/// Lines turned around Z and then moved, also those that have a turn and a
/// place already.
pub(in super::super) fn placed(s: &str, yaw: f64, at: [f64; 3]) -> String {
    let read = |w: &str| -> Vec<f64> { w.split(',').filter_map(|v| v.parse().ok()).collect() };
    let (b, a) = libm::sincos(yaw.to_radians());
    let mut out = String::new();
    for line in s.lines() {
        let (mut turn, mut p) = (yaw, vec![0.; 3]);
        let mut rest = String::from(" ");
        for w in line.split_ascii_whitespace() {
            if let Some(v) = w.strip_prefix("rot=") {
                turn += read(v)[2];
            } else if let Some(v) = w.strip_prefix("at=") {
                p = read(v);
            } else {
                rest += " ";
                rest += w;
            }
        }
        let p = [
            at[0] + a * p[0] - b * p[1],
            at[1] + b * p[0] + a * p[1],
            at[2] + p[2],
        ];
        if turn != 0. {
            rest += &format!(" rot=0,0,{}", neat(turn));
        }
        if p != [0.; 3] {
            rest += &format!(" at={}", show(p));
        }
        out += &rest;
        out += "\n";
    }
    out
}
/// From the frame of a hook to the one of these drawings: they look at a wall
/// from the front, which is -Y, and start at its left end.
pub(in super::super) fn faced(s: &str, l: f64) -> String {
    placed(s, 180., [l, 0., 0.])
}
/// Half a pier at `x`, `w` wide towards the side of its sign.
fn half_pier(mat: &str, x: f64, w: f64, d: f64, z: [f64; 2], cut: f64) -> String {
    let c = cut.min(0.4 * w.abs()).min(0.4 * d).min(0.3 * (z[1] - z[0]));
    let ring = |k: f64, z: f64| {
        let [u, d] = [w - k * w.signum(), d - k];
        let e = c * w.signum();
        vec![
            [x, 0.05, z],
            [x, -d, z],
            [x + u - e, -d, z],
            [x + u, c - d, z],
            [x + u, 0.05, z],
        ]
    };
    loft(mat, &[ring(0., z[0]), ring(0., z[1] - c), ring(c, z[1])])
}

impl Kit<'_> {
    /// The upper side of the ceiling from the wall to the middle, `beams` is
    /// its height with that roof. A vault may swell between its ribs.
    pub(in super::super) fn cover_line(&self, beams: f64, swell: f64) -> Vec<[f64; 2]> {
        let [w, _, h] = self.size;
        let out = self.half[0] + self.thick;
        match self.roof {
            "beams" => vec![[out, beams], [0., beams]],
            "flat" => {
                let z = h + (0.02 * w).clamp(0.2, 1.);
                vec![[out, z], [0., z]]
            }
            "pitched" => {
                let c = (0.01 * w).clamp(0.08, 0.3);
                vec![[out, self.top + c], [0., self.ceiling + c]]
            }
            "vault" => {
                let n = self.q.pick(8, 14, 20) / 2;
                let t = self.thick.min(0.6);
                let line = (0..=n).map(|i| {
                    let (s, c) = libm::sincos(std::f64::consts::FRAC_PI_2 * i as f64 / n as f64);
                    [
                        (self.half[0] + t) * c,
                        self.top + (self.rise + swell + t) * s,
                    ]
                });
                line.collect()
            }
            _ => vec![],
        }
    }
    fn dwarven_rise(&self) -> Rise {
        let [w, _, h] = self.size;
        let cover = self.cover_line(self.ceiling + (0.02 * w).clamp(0.2, 1.), 0.);
        let side = match self.roof {
            "vault" => self.top + 0.3,
            _ => cover.first().map_or(h + 0.3, |p| p[1]),
        };
        let end = match self.roof {
            "vault" => self.size[2] + 0.15,
            _ => side,
        };
        let band = (0.17 * h).clamp(0.45, 1.8).max(side - self.top + 0.15);
        let eave = if self.roof == "pitched" {
            (0.03 * w + 0.2).min(self.overhang)
        } else {
            0.
        };
        Rise {
            side,
            end,
            band,
            out: (0.034 * w).clamp(0.2, 0.8).max(eave),
            cover,
        }
    }
    /// One sign in the middle of `at`, `h` high.
    fn dwarven_rune(
        &self,
        mat: &str,
        [x, z]: [f64; 2],
        h: f64,
        kind: usize,
        y: [f64; 2],
    ) -> String {
        let (k, w) = (0.25 * h, 0.1 * h);
        RUNES[kind % RUNES.len()]
            .iter()
            .map(|[a, b, c, d]| {
                let p = |u: f64, v: f64| {
                    [
                        x + 0.8 * k * (u - 1.),
                        0.5 * (y[0] + y[1]),
                        z + k * (v - 2.),
                    ]
                };
                beam(mat, p(*a, *b), p(*c, *d), w, y[1] - y[0])
            })
            .collect()
    }
    /// A slab with cut corners, a bronze edge and signs above each other.
    fn dwarven_tablet(&self, x: f64, a: f64, z: [f64; 2], y: f64, first: usize) -> String {
        let [stone, bronze, flame] = ["Stone", "Bronze", "Flame"].map(|r| self.mat(r));
        let line = |d: f64| {
            let (a, c) = (a - d, 0.45 * a);
            let [p, q] = [z[0] + d, z[1] - d];
            [
                [x + c - a, p],
                [x + a - c, p],
                [x + a, p + c],
                [x + a, q - c],
                [x + a - c, q],
                [x + c - a, q],
                [x - a, q - c],
                [x - a, p + c],
            ]
        };
        let deep = 0.2 * a;
        let mut s = facet(&bronze, &line(0.), [y - 0.6 * deep, y + 0.05], 0.1 * deep);
        s += &facet(&stone, &line(0.13 * a), [y - deep, y], 0.25 * deep);
        let high = z[1] - z[0] - 1.1 * a;
        let n = (high / (1.9 * a)).floor().clamp(1., 6.);
        let step = high / n;
        for i in 0..n as usize {
            let at = [x, z[0] + 0.55 * a + step * (i as f64 + 0.5)];
            let y = [y - deep - 0.035 * a, y - deep + 0.03];
            s += &self.dwarven_rune(&flame, at, (1.25 * a).min(0.8 * step), first + i, y);
        }
        s
    }
    fn dwarven_stones(&self, relief: f64) -> Courses {
        let unit = (0.11 * self.size[2]).clamp(0.38, 1.4);
        Courses {
            height: unit,
            length: 1.9 * unit,
            relief,
            bevel: 0.7 * relief,
            rough: 0.6,
        }
    }

    /// One bay from outside.
    fn dwarven_facade(&mut self, s: &Span) -> Drawn {
        let [wall, stone, trim, bronze] = ["Wall", "Stone", "Trim", "Bronze"].map(|r| self.mat(r));
        let fine = self.q != Quality::Blockout;
        let rise = self.dwarven_rise();
        let covered = self.roof == "open";
        let edge = if s.end { rise.end } else { rise.side };
        let (l, low) = (s.length, s.low);
        // Down to the floor between two storeys, up to the cornice.
        let from = if low > 0. { low } else { -0.3 };
        let to = if covered {
            edge
        } else {
            edge - rise.band + 0.03
        };
        if to - from < 0.1 {
            return Drawn::default();
        }
        let tall = to - from;
        let hole = s.hole.map(|o| Hole {
            mid: l - o.mid,
            ..o
        });
        let mut solid = String::new();
        let mut trims = String::new();
        let foot = (0.1 * self.size[2]).clamp(0.3, 1.2);
        let deep = 0.75 * rise.out;
        let base = if low > 0. { from } else { foot };
        let rim = hole.map_or(0., |o| (0.24 * o.half).clamp(0.09, 0.4));
        let relief = (0.014 * self.size[2]).clamp(0.05, 0.13);
        if fine {
            let c = self.dwarven_stones(relief);
            let cut = hole.map(|o| (o, 0.6 * rim));
            let body = self.courses(&[&wall, &wall, &stone], l, [base - 0.02, to], cut, &c);
            // The front of the courses comes to lie before the wall.
            trims += &placed(&body, 0., [0., -relief, 0.]);
        }
        // A foot in two steps.
        if low == 0. {
            let gaps = hole.filter(|_| s.door).map_or(vec![[0., l]], |o| {
                vec![[0., o.mid - o.half - rim], [o.mid + o.half + rim, l]]
            });
            for [a, b] in gaps {
                if b - a < 0.02 {
                    continue;
                }
                for (mat, d, z) in [
                    (&stone, deep, [from, 0.5 * foot]),
                    (&trim, 0.62 * deep, [0.5 * foot - 0.02, foot]),
                ] {
                    solid += &hewn(mat, [a, -d, z[0]], [b, 0.05, z[1]], 0.15 * foot);
                }
            }
        }
        if covered {
            // The ledge of a storey.
            let z = [to - 0.24, to + 0.04];
            trims += &hewn(&trim, [0., -0.5 * deep - 0.05, z[0]], [l, 0.05, z[1]], 0.05);
        }
        let post = (0.09 * self.bay).min(0.055 * self.size[0]).clamp(0.14, 0.9);
        let piers = l > 5. * post && l > 1.6 && !s.door && tall > 1.4;
        if piers {
            let marks = [0., 0.42, 0.8, 1.].map(|f| base + f * (to - base));
            for (x, side) in [(0., 1.), (l, -1.)] {
                for (k, (mat, w, d)) in
                    [(&stone, 1.25, 1.), (&wall, 1.05, 0.72), (&trim, 1.25, 0.95)]
                        .into_iter()
                        .enumerate()
                {
                    let z = [marks[k] - 0.02, marks[k + 1]];
                    let part = half_pier(mat, x, side * w * post, d * deep, z, 0.3 * post);
                    if k == 0 && low == 0. {
                        solid += &part;
                    } else {
                        trims += &part;
                    }
                }
                if fine {
                    let z = marks[2] - 0.35 * post;
                    let band = [z - 0.22 * post, z];
                    trims +=
                        &half_pier(&bronze, x, side * 1.1 * post, 0.77 * deep, band, 0.3 * post);
                }
            }
        }
        match hole {
            Some(o) if s.door => {
                let [a, b] = self.dwarven_entrance(o, [l, to], relief);
                solid += &a;
                trims += &b;
            }
            Some(o) if fine => {
                let y = [-relief - 0.4 * rim - 0.03, 0.03];
                trims += &self.dwarven_mouth(o, rim, y, 0.4 * self.thick);
            }
            None if fine && piers && to - base > 1.6 => {
                let room = 0.5 * l - 1.5 * post;
                let z = [0.12, 0.88].map(|f| base + f * (to - base));
                let a = (0.24 * room).min(0.12 * (z[1] - z[0])).min(0.8);
                let y = -relief - 0.01;
                if a > 0.12 {
                    if s.end {
                        let [frame, body] =
                            self.dwarven_panel([0.5 * l, y], 1.15 * a, z, 0.2 * a, false);
                        trims += &(frame + &body);
                    } else {
                        trims += &self.dwarven_blind([0.5 * l, y], room, [base, to]);
                    }
                }
            }
            _ => {}
        }
        Drawn {
            solid: faced(&solid, l),
            trim: faced(&trims, l),
        }
    }

    /// A barred slit with the light of a fire behind it.
    fn dwarven_blind(&self, [x, y]: [f64; 2], room: f64, [low, high]: [f64; 2]) -> String {
        let tall = high - low;
        let o = Hole::new(
            self.arch,
            x,
            (0.46 * room).min(0.24 * tall),
            low + 0.34 * tall,
            low + 0.82 * tall,
        );
        let rim = (0.42 * o.half).clamp(0.07, 0.4);
        let mut s = self.dwarven_mouth(o, rim, [y - 0.7 * rim, y + 0.02], y + 0.05);
        let back = o.path(self.q.pick(6, 10, 16), 0.01);
        s += &plate(&self.mat("Flame"), &back, [y - 0.02, y + 0.03]);
        let rows = (0.62 * (o.top() - o.sill) / o.half).round().clamp(2., 8.);
        let bar = 0.13 * o.half + 0.01;
        let y = [y - 0.03 - bar, y - 0.03];
        s + &self.bars(&self.mat("Iron"), o, [3, rows as usize], bar, y)
    }

    /// Rings around the door, a pylon with signs on each side and a stepped
    /// head with an ember. Solid parts, then the rest.
    fn dwarven_entrance(&mut self, o: Hole, [l, top]: [f64; 2], relief: f64) -> [String; 2] {
        let [wall, stone, trim, bronze, iron, ember, flame] =
            ["Wall", "Stone", "Trim", "Bronze", "Iron", "Ember", "Flame"].map(|r| self.mat(r));
        let mid = o.mid;
        // The door of the style stands alone in its wall and takes more of it.
        let more = if (mid - 0.5 * l).abs() < 1e-6 && l < 1.2 * self.half[0] {
            0.3 * (self.half[0] + self.thick - 0.5 * l)
        } else {
            0.
        };
        let side = mid.min(l - mid) - o.half + more;
        let rim = (0.22 * o.half)
            .clamp(0.1, 0.5)
            .min(0.3 * side)
            .min(0.2 * (top - o.top()));
        if rim < 0.05 {
            return Default::default();
        }
        let step = 0.55 * rim + 0.05;
        let mut solid = String::new();
        let mut s = String::new();
        let mut high = 0.;
        for (k, mat) in [&trim, &stone].into_iter().enumerate() {
            let off = (rim - 0.01) * k as f64;
            let y = -relief - step * (k + 1) as f64;
            let ring = Hole {
                spring: o.spring + 0.004 * k as f64,
                ..o
            };
            solid += &self.dwarven_ring(mat, ring, off, rim, [y, 0.05]);
            high = o.top() + off + rim;
        }
        let front = -relief - 2. * step;
        // Pylons.
        let x = o.half + 2. * rim - 0.03;
        let w = (side - 2. * rim).min(0.8 * o.half).max(0.);
        let tower = (high + 1.2 * rim).min(top - 0.1);
        let sill = 0.5 * w.max(rim);
        if w > 0.2 {
            for k in [-1., 1.] {
                let span = |a: f64, b: f64| {
                    let [a, b] = [mid + k * a, mid + k * b];
                    [a.min(b), a.max(b)]
                };
                let deep = front - 0.9 * w;
                let cut = 0.12 * w;
                for (mat, e, d, z) in [
                    (&stone, 0., 0., [-0.3, sill]),
                    (&wall, 0.09, 0.12, [sill - 0.02, 0.8 * tower]),
                    (&trim, 0., 0.02, [0.8 * tower - 0.02, 0.9 * tower]),
                    (&stone, 0.12, 0.16, [0.9 * tower - 0.02, tower]),
                ] {
                    let [a, b] = span(x + e * w * 0.5, x + w * (1. - e));
                    solid += &hewn(mat, [a, deep + d * w, z[0]], [b, 0.05, z[1]], cut);
                }
                if self.q == Quality::Blockout {
                    continue;
                }
                let at = mid + k * (x + 0.49 * w);
                let z = [sill + 0.18 * w, 0.8 * tower - 0.2 * w];
                let first = if k < 0. { 0 } else { 4 };
                s += &self.dwarven_tablet(at, 0.32 * w, z, deep + 0.13 * w, first);
                // A bowl of fire stands on top.
                let y = 0.5 * (deep + front);
                let r = 0.4 * w;
                let bowl = |mat: &str, line: &[[f64; 2]]| {
                    let rings: Vec<_> = line
                        .iter()
                        .map(|[q, z]| {
                            octagon(q * r, 0.3 * q * r, tower + z * r)
                                .into_iter()
                                .map(|[u, v, z]| [at + u, y + v, z])
                                .collect()
                        })
                        .collect();
                    loft(mat, &rings)
                };
                s += &bowl(
                    &iron,
                    &[[0.5, -0.05], [0.42, 0.25], [0.95, 0.7], [1., 0.85]],
                );
                s += &bowl(&bronze, &[[1.04, 0.7], [1.04, 0.84]]);
                s += &bowl(&ember, &[[0.85, 0.8], [0.7, 0.98]]);
                s += &bowl(
                    &flame,
                    &[[0.45, 0.9], [0.55, 1.2], [0.28, 1.75], [0.04, 2.3]],
                );
            }
        }
        // The head: three blocks, wide ones below, then a peak.
        let room = top - high;
        let h = (0.28 * room).min(0.9 * rim);
        let reach = x + 0.35 * w;
        let wide = [1., 0.8, 0.58].map(|k| k * reach);
        let y = [front - 0.35 * rim, 0.05];
        s += &self.dwarven_stack(mid, wide, [high - 0.02, h], y, 0.18 * rim);
        let z = high + 3. * h - 0.02;
        let peak = (top - z + 0.1).min(0.8 * reach);
        if peak > 0.25 {
            let a = 0.6 * reach;
            let line = [
                [mid - a, z - 0.02],
                [mid + a, z - 0.02],
                [mid + a, z + 0.22 * peak],
                [mid, z + peak],
                [mid - a, z + 0.22 * peak],
            ];
            s += &facet(&stone, &line, [front + 0.1 * rim, 0.05], 0.12 * rim);
            let slope = -0.78 * peak / a;
            let bar = [slope, 0.13 * peak];
            let y = [front - 0.2 * rim, 0.];
            s += &chevron(&trim, [mid, z + 0.96 * peak], 1.06 * a, bar, y);
            if self.q != Quality::Blockout {
                let y = [front - 0.05 * rim, 0.];
                s += &chevron(
                    &bronze,
                    [mid, z + 0.84 * peak],
                    0.9 * a,
                    [slope, 0.06 * peak],
                    y,
                );
                let (at, b) = ([mid, z + 0.4 * peak], 0.25 * peak);
                s += &diamond(&bronze, at, [b, b], 0.3, y);
                s += &facet(&ember, &lozenge(at, [0.62 * b, 0.62 * b]), y, 0.2 * b);
            }
        }
        // A broad threshold.
        let b = x + w + 0.1;
        let deep = front - 0.9 * w - 0.5;
        solid += &block(&stone, [mid - b, deep, -0.3], [mid + b, 0., 0.025]);
        [solid, s]
    }

    /// The cornice with a parapet of sloping blocks. It serves side walls and,
    /// as part of the gable, end walls.
    fn dwarven_cornice(&self, l: f64, edge: f64, low: f64, teeth: bool) -> String {
        let [stone, trim] = ["Stone", "Trim"].map(|r| self.mat(r));
        let rise = self.dwarven_rise();
        let z = edge - rise.band;
        if low > edge - 0.35 * rise.band {
            // Level stones where the roof of a neighbour begins.
            let from = low.min(edge - 0.1);
            return block(&trim, [0., -0.04, from], [l, 0.3, edge + 0.06]);
        }
        let mut s = String::new();
        if self.q == Quality::Blockout {
            s += &block(&trim, [0., -rise.out, z.max(low)], [l, 0.1, edge]);
        } else {
            let high = edge + 0.004;
            let body = self.dwarven_frieze([0., l], z.max(low), high);
            s += &body;
            // Closes the joint between the wall and the ceiling.
            s += &block(
                &stone,
                [0., -0.03, z.max(low) + 0.05],
                [l, 0.3, edge - 0.02],
            );
        }
        let k = (0.4 * rise.band).clamp(0.2, 0.7);
        let back = 0.5 * self.thick;
        s += &hewn(
            &trim,
            [0., -1.02 * rise.out, edge - 0.02],
            [l, back, edge + 0.4 * k],
            0.1 * k,
        );
        if !teeth {
            return s;
        }
        let n = (l / (2.7 * k)).round().clamp(1., 40.);
        let step = l / n;
        for i in 0..n as usize {
            let x = (i as f64 + 0.5) * step;
            for (w, z, y) in [(0.36, [0.36, 0.95], 0.), (0.22, [0.92, 1.3], 0.12)] {
                let [a, b] = z.map(|z| edge + z * k);
                let w = w * step;
                let slant = (0.12 * k).min(0.3 * w);
                let line = [
                    [x - w, a],
                    [x + w, a],
                    [x + w - slant, b],
                    [x + slant - w, b],
                ];
                let y = [y * k - 0.85 * rise.out, 0.7 * back - y * k];
                s += &facet(&stone, &line, y, 0.12 * k);
            }
        }
        s
    }
    fn dwarven_eaves(&mut self, s: &Span) -> Drawn {
        let edge = self.dwarven_rise().side;
        let body = if self.roof == "open" || s.low >= edge {
            String::new()
        } else {
            self.dwarven_cornice(s.length, edge, s.low, true)
        };
        Drawn {
            solid: String::new(),
            trim: faced(&body, s.length),
        }
    }

    /// Steps of the roof from the wall to the middle: where each one starts
    /// and ends, the ceiling below both edges and its upper side.
    fn dwarven_steps(&self) -> Vec<[f64; 5]> {
        let rise = self.dwarven_rise();
        let out = self.half[0] + self.thick;
        let cover = rise.cover;
        let Some(&[_, first]) = cover.first() else {
            return vec![];
        };
        if self.roof == "vault" {
            return cover
                .windows(2)
                .enumerate()
                .map(|(i, p)| {
                    let [[a, low], [b, high]] = [p[0], p[1]];
                    [if i == 0 { out } else { a }, b, low, high, high + 0.12]
                })
                .collect();
        }
        let last = cover[cover.len() - 1][1];
        let up = match self.roof {
            "flat" => (0.1 * out).max(0.3),
            "pitched" => last - first,
            _ => 0.46 * out,
        };
        let n = (up / 0.62).round().clamp(2., 9.) as usize;
        (0..n)
            .map(|k| {
                let at = |k: usize| {
                    let f = k as f64 / n as f64;
                    [out * (1. - f), first + f * (last - first)]
                };
                let ([a, low], [b, high]) = (at(k), at(k + 1));
                [
                    a,
                    b,
                    low,
                    high,
                    first + up * (k + 1) as f64 / n as f64 + 0.1,
                ]
            })
            .collect()
    }
    /// Stone slabs in steps, with a crest of blocks on the ridge.
    fn dwarven_slabs(&mut self, s: &Span) -> Drawn {
        let [wall, stone, trim, bronze] = ["Wall", "Stone", "Trim", "Bronze"].map(|r| self.mat(r));
        let steps = self.dwarven_steps();
        if steps.is_empty() {
            return Drawn::default();
        }
        let l = s.length;
        let fine = self.q != Quality::Blockout;
        let t = self.thick;
        let mut body = String::new();
        // The bay, then the pieces above the end walls, which reach down to
        // the wall itself.
        let mut spans = vec![([0., l], None)];
        let deep = self.top - 0.05;
        if s.ends[0] {
            spans[0].0[0] = -0.03;
            spans.push(([-t, -0.02], Some(deep)));
        }
        if s.ends[1] {
            spans[0].0[1] = l + 0.03;
            spans.push(([l + 0.02, l + t], Some(deep)));
        }
        let long = (0.11 * self.size[0]).clamp(0.9, 2.6);
        for (k, [a, b, low, high, top]) in steps.iter().copied().enumerate() {
            let c = if fine {
                (0.08 * (a - b)).clamp(0.02, 0.09)
            } else {
                0.
            };
            for side in [-1., 1.] {
                for ([y0, y1], floor) in &spans {
                    let n = if fine {
                        ((y1 - y0) / long).round().clamp(1., 9.) as usize
                    } else {
                        1
                    };
                    let step = (y1 - y0) / n as f64;
                    let joint = |i: usize, r: f64| {
                        y0 + step * (i as f64 + if i == 0 || i == n { 0. } else { 0.5 * r - 0.25 })
                    };
                    let loose: Vec<_> = (0..=n).map(|_| self.rng.unit()).collect();
                    for i in 0..n {
                        let [p, q] = [joint(i, loose[i]), joint(i + 1, loose[i + 1])];
                        let up = if fine { 0.05 * self.rng.unit() } else { 0. };
                        let (z0, z1) = floor.map_or((low - 0.05, high - 0.05), |z| (z, z));
                        let nose = 0.35 * c;
                        let ring = |y: f64, d: f64| {
                            [
                                [b - 0.04, z1],
                                [a, z0],
                                [a + nose - d, top - c - 0.02],
                                [a + nose - c - d, top - d],
                                [b - 0.04, top + up - d],
                            ]
                            .map(|[x, z]| [side * x, y, z])
                            .to_vec()
                        };
                        let mat = if self.rng.unit() < 0.35 {
                            &wall
                        } else {
                            &stone
                        };
                        body += &if fine {
                            let g = 0.4 * c;
                            loft(
                                mat,
                                &[ring(p, c), ring(p + g, 0.), ring(q - g, 0.), ring(q, c)],
                            )
                        } else {
                            loft(mat, &[ring(p, 0.), ring(q, 0.)])
                        };
                    }
                }
                // Bright stones mark every third step.
                if fine && k % 3 == 2 && k + 1 < steps.len() {
                    let e = 0.6 * c;
                    let x = [side * (a - 1.6 * e), side * (a + 1.4 * e)];
                    let y = [
                        spans[0].0[0].min(if s.ends[0] { -t } else { 0. }),
                        spans[0].0[1].max(if s.ends[1] { l + t } else { l }),
                    ];
                    body += &hewn(
                        &trim,
                        [x[0].min(x[1]), y[0], top - 2.4 * c],
                        [x[0].max(x[1]), y[1], top - 0.9 * c],
                        0.3 * e,
                    );
                }
            }
        }
        // The crest.
        let top = steps[steps.len() - 1][4];
        let u = (0.026 * self.size[0]).clamp(0.14, 0.55);
        let y = [
            if s.ends[0] { -t } else { 0. },
            if s.ends[1] { l + t } else { l },
        ];
        if self.roof != "flat" {
            body += &hewn(
                &trim,
                [-1.1 * u, y[0], top - 0.1],
                [1.1 * u, y[1], top + 0.7 * u],
                0.2 * u,
            );
            let n = (l / (4.2 * u)).round().clamp(1., 9.);
            for i in 0..n as usize {
                let m = l * (i as f64 + 0.5) / n;
                let z = top + 0.68 * u;
                let line = [
                    [m - 1.2 * u, z],
                    [m + 1.2 * u, z],
                    [m + 0.8 * u, z + 0.8 * u],
                    [m, z + 1.5 * u],
                    [m - 0.8 * u, z + 0.8 * u],
                ];
                let turn = |s: String| turned(&s, 90.);
                body += &turn(facet(&stone, &line, [-0.7 * u, 0.7 * u], 0.15 * u));
                if fine {
                    let at = lozenge([m, z + 0.62 * u], [0.42 * u, 0.42 * u]);
                    body += &turn(plate(&bronze, &at, [-0.76 * u, 0.76 * u]));
                }
            }
        }
        Drawn {
            solid: String::new(),
            trim: body,
        }
    }

    /// The head of an end wall: a cornice, steps along the roof and a sign, or
    /// the chimney of a forge at a closed end.
    fn dwarven_gable(&mut self, s: &Span) -> Drawn {
        let [wall, stone, trim, bronze, iron, ember, flame] =
            ["Wall", "Stone", "Trim", "Bronze", "Iron", "Ember", "Flame"].map(|r| self.mat(r));
        let rise = self.dwarven_rise();
        let (l, edge) = (s.length, rise.end);
        let steps = self.dwarven_steps();
        if steps.is_empty() || s.low >= edge {
            return Drawn::default();
        }
        let fine = self.q != Quality::Blockout;
        let mid = 0.5 * l;
        let flat = self.roof == "flat";
        let forge = s.ends[1] && s.low == 0. && !s.door && self.size[0] >= 5. && !flat;
        let mut body = self.dwarven_cornice(l, edge, s.low, flat);
        let mut solid = String::new();
        let top = steps[steps.len() - 1][4];
        let k = (0.4 * rise.band).clamp(0.2, 0.7);
        let back = 0.55 * self.thick;
        if !flat {
            for (i, [a, b, _, _, z]) in steps.iter().copied().enumerate() {
                let z = z + 0.55 * k;
                if z < edge + 0.3 * k {
                    continue;
                }
                let mat = if i % 2 == 0 { &wall } else { &stone };
                let y = [-0.3 * rise.out, back];
                for side in [-1., 1.] {
                    let x = [mid + side * a, mid + side * b];
                    let [p, q] = [x[0].min(x[1]), x[0].max(x[1])];
                    body += &hewn(mat, [p, y[0], edge], [q, y[1], z], 0.12 * k);
                    let e = 0.18 * k;
                    let cap = [
                        [p - e * (1. - side) / 2., y[0] - e, z - 0.02],
                        [q + e * (1. + side) / 2., y[1] + e, z + 0.35 * k],
                    ];
                    body += &hewn(&trim, cap[0], cap[1], 0.1 * k);
                }
            }
        }
        let room = top - edge;
        if forge {
            // A breast in steps that carries the shaft over the ridge.
            let w = (0.13 * l).clamp(0.55, 3.2);
            let d = (0.55 * w).clamp(0.4, 1.8);
            let peak = top + 1.6 * w;
            let foot = (0.1 * self.size[2]).clamp(0.3, 1.2);
            let a = 0.55 * edge;
            let mouth = Hole::new(
                "flat",
                1.25 * w,
                0.95 * w,
                foot + 0.2,
                (0.42 * edge).min(foot + 0.2 + 1.1 * w),
            );
            let cut = 0.08 * w;
            solid += &hewn(
                &stone,
                [mid - 1.5 * w, -1.25 * d, -0.3],
                [mid + 1.5 * w, 0.05, foot],
                cut,
            );
            let front = self.wall(&wall, 2.5 * w, a, [-d, -0.4 * d], fine.then_some(mouth), 0.);
            solid += &moved(&front, mid - 1.25 * w);
            solid += &block(
                &stone,
                [mid - 1.24 * w, -0.41 * d, foot - 0.02],
                [mid + 1.24 * w, 0.05, a - 0.01],
            );
            if fine {
                let hole = Hole { mid, ..mouth };
                body += &self.dwarven_mouth(hole, 0.16 * w, [-d - 0.1 * w, 0.05 - d], -0.42 * d);
                body += &block(
                    &ember,
                    [mid - 0.48 * w, -0.5 * d, hole.sill],
                    [mid + 0.48 * w, -0.38 * d, hole.top()],
                );
                body += &self.bars(&iron, hole, [4, 1], 0.05 * w, [-0.75 * d, -0.68 * d]);
            }
            let y = [-1.12 * d, 0.05];
            body += &self.dwarven_stack(
                mid,
                [1.3, 1.16, 1.02].map(|k| k * w),
                [a - 0.02, 0.16 * w],
                y,
                -0.06 * d,
            );
            let z = a + 0.46 * w;
            body += &hewn(
                &wall,
                [mid - 0.92 * w, -0.8 * d, z - 0.02],
                [mid + 0.92 * w, 0.9 * d, edge + 0.4 * room],
                cut,
            );
            let z = edge + 0.4 * room;
            body += &hewn(
                &trim,
                [mid - 1.02 * w, -0.92 * d, z - 0.02],
                [mid + 1.02 * w, 1.02 * d, z + 0.22 * w],
                cut,
            );
            body += &hewn(
                &stone,
                [mid - 0.78 * w, -0.68 * d, z + 0.2 * w],
                [mid + 0.78 * w, 0.78 * d, peak],
                cut,
            );
            for (mat, k, z) in [
                (&bronze, 0.84, [-0.55, -0.35]),
                (&trim, 0.95, [-0.02, 0.2]),
                (&stone, 1.1, [0.18, 0.44]),
            ] {
                let [z0, z1] = z.map(|z| peak + z * w);
                body += &hewn(
                    mat,
                    [mid - k * w, (0.05 - k) * d, z0],
                    [mid + k * w, (0.05 + k) * d, z1],
                    0.5 * cut,
                );
            }
            // The glow of the fire inside.
            body += &block(
                &flame,
                [mid - 0.6 * w, -0.5 * d, peak + 0.4 * w],
                [mid + 0.6 * w, 0.6 * d, peak + 0.47 * w],
            );
            for x in [-0.9, 0.9] {
                for y in [-0.85, 0.85] {
                    let [x, y] = [mid + x * w, (0.05 + y) * d];
                    let e = 0.17 * w;
                    body += &hewn(
                        &stone,
                        [x - e, y - e, peak + 0.42 * w],
                        [x + e, y + e, peak + 0.95 * w],
                        0.4 * cut,
                    );
                }
            }
            if fine {
                let high = a + 0.7 * w;
                if edge - rise.band - high > 1.2 * w {
                    let z = [high, edge - rise.band - 0.2 * w];
                    body += &self.dwarven_tablet(mid, 0.4 * w, z, -0.8 * d, 2);
                }
            }
        } else if !flat && fine && room > 0.8 {
            let at = [mid, edge + 0.46 * room];
            let a = (0.26 * room).min(0.1 * l);
            let y = [-0.3 * rise.out - 0.12 * a, 0.05];
            body += &diamond(&trim, at, [1.35 * a, 1.35 * a], 0.18, y);
            body += &diamond(&bronze, at, [a, a], 0.22, [y[0] - 0.05 * a, y[1]]);
            body += &facet(&ember, &lozenge(at, [0.68 * a, 0.68 * a]), y, 0.2 * a);
            let front = [y[0] - 0.04 * a, y[0] + 0.02];
            body += &self.dwarven_rune(&flame, at, 0.62 * a, 4, front);
        }
        if !flat && !forge {
            // A block with a bronze point on the ridge.
            let r = 1.1 * k;
            let z = top + 0.85 * k;
            let ring = |q: f64, z: f64| -> Vec<[f64; 3]> {
                octagon(q * r, 0.25 * q * r, z)
                    .into_iter()
                    .map(|[x, y, z]| [mid + x, 0.4 * back + y, z])
                    .collect()
            };
            body += &loft(
                &stone,
                &[
                    ring(1., z - 0.4 * k),
                    ring(1., z + 0.5 * r),
                    ring(0.8, z + 0.7 * r),
                ],
            );
            body += &loft(
                &bronze,
                &[
                    ring(0.62, z + 0.68 * r),
                    ring(0.7, z + 1.1 * r),
                    ring(0.05, z + 2.4 * r),
                ],
            );
        }
        Drawn {
            solid: faced(&solid, l),
            trim: faced(&body, l),
        }
    }

    /// A pier in steps around an outer corner. The walls lie towards -X, -Y.
    fn dwarven_edge(&mut self, s: &Span) -> Drawn {
        let [wall, stone, trim, bronze, flame] =
            ["Wall", "Stone", "Trim", "Bronze", "Flame"].map(|r| self.mat(r));
        let rise = self.dwarven_rise();
        let covered = self.roof == "open";
        let edge = rise.end.max(rise.side);
        if s.low > edge - 1.2 {
            return Drawn::default();
        }
        let from = if s.low > 0. { s.low } else { -0.3 };
        let e = 1.12 * rise.out;
        let w = (0.07 * self.size[0]).clamp(0.5, 1.8);
        let foot = (0.1 * self.size[2]).clamp(0.3, 1.2);
        let base = if s.low > 0. { from } else { foot };
        let top = if covered { edge + 0.05 } else { edge };
        let at = |f: f64| base + f * (top - base);
        let c = 0.14 * w;
        let mut solid = String::new();
        let mut body = String::new();
        let part = |mat: &str, k: f64, m: f64, z: [f64; 2]| {
            hewn(mat, [-m * w, -m * w, z[0]], [k * e, k * e, z[1]], c)
        };
        if s.low == 0. {
            solid += &part(&stone, 1.3, 1.15, [from, 0.6 * foot]);
            solid += &part(&trim, 1.12, 1.06, [0.6 * foot - 0.02, foot]);
        }
        let mut first = base - 0.02;
        if s.low > 0. {
            // Above a lower room it grows out of the wall in steps.
            for (k, m) in [(0.3, 0.55), (0.62, 0.78)] {
                let next = first + 0.3 * w.min(e + 0.3);
                body += &part(&trim, k, m, [first, next + 0.02]);
                first = next;
            }
        }
        solid += &part(&stone, 1., 1., [first, at(0.34).max(first + 0.2)]);
        body += &part(&wall, 0.8, 0.9, [at(0.34) - 0.02, at(0.8)]);
        body += &part(&trim, 1., 1., [at(0.8) - 0.02, at(0.87)]);
        body += &part(&stone, 1.18, 1.08, [at(0.87) - 0.02, top]);
        if self.q != Quality::Blockout {
            let h = 0.09 * w;
            for z in [at(0.34) + 1.6 * h, at(0.8) - 1.6 * h] {
                body += &part(&bronze, 0.86, 0.93, [z - h, z + h]);
            }
            // Signs on both faces.
            let x = 0.5 * (0.8 * e - 0.9 * w);
            let [a, b] = [at(0.34) + 3.6 * h, at(0.8) - 3.6 * h];
            let high = (0.42 * w).min(b - a);
            let n = ((b - a) / (1.7 * high)).floor().clamp(1., 5.) as usize;
            if high > 0.15 {
                for i in 0..n {
                    let z = a + (b - a) * (i as f64 + 0.5) / n as f64;
                    let y = [-0.8 * e - 0.02, 0.03 - 0.8 * e];
                    for (yaw, kind) in [(180., 5 + i), (90., 2 + i)] {
                        let x = if yaw == 180. { -x } else { x };
                        let sign = self.dwarven_rune(&flame, [x, z], high, kind, y);
                        body += &turned(&sign, yaw);
                    }
                }
            }
        }
        if !covered {
            // A stepped cap with a point.
            let k = 0.5 * w;
            body += &part(&trim, 1.3, 1.14, [top - 0.02, top + 0.4 * k]);
            body += &part(&stone, 0.8, 0.86, [top + 0.38 * k, top + 1.1 * k]);
            let m = 0.5 * (0.8 * e - 0.86 * w);
            let r = 0.5 * (0.8 * e + 0.86 * w);
            let ring = |q: f64, z: f64| -> Vec<[f64; 3]> {
                octagon(q * r, 0.2 * q * r, z)
                    .into_iter()
                    .map(|[x, y, z]| [m + x, m + y, z])
                    .collect()
            };
            let z = top + 1.08 * k;
            body += &loft(
                &trim,
                &[
                    ring(0.96, z),
                    ring(0.86, z + 0.2 * k),
                    ring(0.2, z + 1.1 * k),
                ],
            );
            body += &loft(
                &bronze,
                &[
                    ring(0.24, z + 0.95 * k),
                    ring(0.24, z + 1.15 * k),
                    ring(0.03, z + 1.7 * k),
                ],
            );
        }
        Drawn { solid, trim: body }
    }

    /// A doorway between two rooms, or a plain wall behind stairs. The
    /// cornice, the foot and the courses go on from the walls beside it.
    fn dwarven_doorway(&mut self, s: &Span) -> Drawn {
        let [wall, stone, trim, ember, bronze] =
            ["Wall", "Stone", "Trim", "Ember", "Bronze"].map(|r| self.mat(r));
        let (l, h, t) = (s.length, s.height, s.thick);
        let [width, _, height] = self.size;
        let fine = self.q != Quality::Blockout;
        let relief = if fine {
            (0.012 * height).clamp(0.03, 0.12)
        } else {
            0.
        };
        let free = self.top.min(height);
        let foot = (0.09 * free).clamp(0.24, 1.2);
        let crest = 0.86 * free;
        let rim = s.hole.map_or(0., |o| {
            let side = (o.mid - o.half).min(l - o.mid - o.half);
            (0.2 * o.half)
                .clamp(0.1, 0.4)
                .min(0.36 * side)
                .min(0.4 * (free - o.top()))
                .max(0.03)
        });
        let edge = s.hole.map(|o| tighter(o, -0.01));
        let mut solid = self.wall(&wall, l, h, [relief, t], edge, 0.);
        let mut body = String::new();
        if let Some(o) = s.hole {
            let back = if s.outside { t + 0.05 } else { t };
            solid += &self.dwarven_ring(&trim, o, 0., rim, [-relief - 0.35 * rim, back]);
            let [a, b] = [o.mid - o.half - 0.02, o.mid + o.half + 0.02];
            solid += &block(&stone, [a, 0., -0.1], [b, t, 0.]);
        }
        if !fine {
            return Drawn { solid, trim: body };
        }
        let unit = (0.1 * height).clamp(0.3, 1.5);
        let blocks = Courses {
            height: unit,
            length: 1.9 * unit,
            relief,
            bevel: 0.7 * relief,
            rough: 0.5,
        };
        let cut = s.hole.map(|o| (o, 0.7 * rim));
        let from = if s.end {
            self.dwarven_corner(&blocks)
        } else {
            0.
        };
        let shift = |(o, r): (Hole, f64)| {
            (
                Hole {
                    mid: o.mid - from,
                    ..o
                },
                r,
            )
        };
        let stones = [&*wall, &wall, &stone];
        let z = if s.end { [0., h - 0.004] } else { [foot, h] };
        let part = self.courses(&stones, l - 2. * from, z, cut.map(shift), &blocks);
        body += &if s.end { moved(&part, from) } else { part };
        // The foot of the wall.
        let inset = if s.end { t - 0.02 } else { 0. };
        let gaps = s.hole.map_or(vec![[inset, l - inset]], |o| {
            let a = o.half + 0.9 * rim;
            vec![[inset, o.mid - a], [o.mid + a, l - inset]]
        });
        for [a, b] in gaps {
            if b - a > 0.05 {
                solid += &hewn(
                    &trim,
                    [a, -0.12 * foot - 0.03, 0.],
                    [b, relief + 0.02, 0.9 * foot],
                    0.12 * foot,
                );
            }
        }
        if s.end {
            // As at the end walls of the style: blocks close the corners.
            let e = t - relief - 0.01;
            for x in [[0.004, e], [l - e, l - 0.004]] {
                solid += &block(&wall, [x[0], -0.02, 0.], [x[1], relief + 0.02, h - 0.01]);
            }
            let front = Front {
                length: l,
                height: h,
                foot,
                crest,
            };
            body += &self.dwarven_seam(front, relief + 0.02);
        }
        let over = s.hole.map_or(0., |o| o.top() + 1.1 * rim);
        if over < crest {
            body += &self.dwarven_frieze([from, l - from], crest + 0.004, free + 0.006);
        }
        if let Some(o) = s.hole {
            // Stepped stones above the lintel, with an ember.
            let room = crest - over;
            let k = (0.8 * rim).min(0.3 * room);
            if k > 0.05 {
                let wide = [1., 0.74, 0.46].map(|k| k * (o.half + 1.5 * rim));
                let y = [-relief - 0.5 * rim, relief + 0.03];
                body += &self.dwarven_stack(o.mid, wide, [over - 0.02, k], y, 0.12 * rim);
                let (at, a) = ([o.mid, over + 1.5 * k], 1.25 * k);
                let y = [y[0] - 0.35 * rim, 0.];
                body += &diamond(&bronze, at, [a, a], 0.3, y);
                body += &facet(&ember, &lozenge(at, [0.6 * a, 0.6 * a]), y, 0.2 * a);
            }
            // The sign of the house fills a high end wall.
            let low = over + 3.2 * k.max(0.);
            let a = (0.4 * (crest - low)).min(0.13 * width);
            if s.end && a > 0.35 {
                let at = [o.mid, 0.5 * (low + crest)];
                let y = -relief - 0.1 * a;
                body += &diamond(&trim, at, [0.8 * a, a], 0.18, [y, 0.]);
                body += &diamond(&bronze, at, [0.56 * a, 0.7 * a], 0.28, [y, 0.]);
                let core = lozenge(at, [0.3 * a, 0.38 * a]);
                body += &facet(&ember, &core, [y, 0.], 0.06 * a);
            }
            // Tablets where the wall beside the door has room for them.
            let inner = if s.end { t } else { 0. };
            for side in [-1., 1.] {
                let edge = o.mid + side * (o.half + 1.2 * rim);
                let wall = if side < 0. { inner } else { l - inner };
                let room = (wall - edge) * side;
                let a = (0.2 * room).min(0.05 * width).min(0.6);
                let most = if s.end { 1.7 } else { 1.2 };
                let z = [1.4 * foot, (0.92 * crest).min(most * o.top())];
                if a > 0.13 && z[1] - z[0] > 4. * a {
                    let at = edge + side * (0.5 * room).min(4. * a);
                    let first = if side < 0. { 1 } else { 5 };
                    let part = self.dwarven_tablet(at, a, z, -relief - 0.005, first);
                    body += &part;
                }
            }
        }
        Drawn { solid, trim: body }
    }
}
