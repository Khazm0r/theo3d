//! Shapes of round rooms. Everything that belongs to a wall is drawn for one
//! that looks along +Y, seen from the middle of the room, and placed once per
//! wall. What stands on the edge between two walls has that edge on +Y.
use super::super::openings::{Drawn, Plain};
use super::*;

/// How far battlements stand out from the wall below them.
pub(super) const JUT: f64 = 0.32;
type P3 = [f64; 3];

/// Between two distances from the middle and two heights, as wide as a wall.
fn quad(mat: &str, y: [f64; 2], z: [f64; 2], slope: f64) -> String {
    let ring = |z: f64| {
        let [a, b] = y.map(|y| y * slope);
        let mut r = vec![[-a, y[0], z], [a, y[0], z], [b, y[1], z], [-b, y[1], z]];
        if a < 1e-6 {
            r.remove(0);
        }
        r
    };
    loft(mat, &[ring(z[0]), ring(z[1])])
}
/// A bar along a wall: its section in Y and Z, mitred on both edges.
fn mould(mat: &str, section: &[[f64; 2]], slope: f64) -> String {
    let ring = |k: f64| {
        section
            .iter()
            .map(|[y, z]| [k * y * slope, *y, *z])
            .collect()
    };
    loft(mat, &[ring(-1.), ring(1.)])
}
fn torus(mat: &str, at: P3, r: f64, thin: f64, sides: usize) -> String {
    format!(
        "  hoop {mat} {} {} {} sides={sides}\n",
        show(at),
        neat(r),
        neat(thin)
    )
}
/// The options and the lines of a finished model.
pub(super) fn parts(name: &str, body: &str) -> (String, String) {
    let text = &body["model ".len() + name.len()..body.len() - "end\n".len()];
    let (options, body) = text.split_once('\n').unwrap_or(("", ""));
    (options.to_owned(), body.to_owned())
}
/// A floor in strips that end inside of the walls, around square openings.
pub(super) fn strips(
    mat: &str,
    half: f64,
    t: f64,
    round: &Round,
    holes: &[Rect],
    z: [f64; 2],
) -> String {
    let far = half + 0.7 * t;
    let n = (2. * far / 0.45).ceil() as usize;
    let mut s = String::new();
    // Half the width of the room `y` metres from its middle.
    let wide = |y: f64| {
        (0..round.sides)
            .map(|k| {
                let (s, c) = libm::sincos(round.face(k).to_radians());
                if c > 1e-6 {
                    (far - y * s) / c
                } else {
                    f64::INFINITY
                }
            })
            .fold(f64::INFINITY, f64::min)
    };
    for i in 0..n {
        let [a, b] = [i, i + 1].map(|i| 2. * far * i as f64 / n as f64 - far);
        let x = wide(a).min(wide(b));
        let all: Vec<_> = holes.iter().map(|h| h.0).collect();
        for [p, q, r, s_] in super::super::house::around_all([-x, x, a, b], &all) {
            s += &block(mat, [p, r, z[0]], [q, s_, z[1]]);
        }
    }
    s
}

impl Kit<'_> {
    /// The part of a floor or ceiling before one wall. `gap` is where an
    /// opening along the wall begins. Its box is a rectangle, so beside an
    /// opening several short ones follow the slanted sides.
    pub(super) fn sector(
        &self,
        mat: &str,
        [half, rim]: [f64; 2],
        gap: Option<f64>,
        split: bool,
        z: [f64; 2],
        slope: f64,
    ) -> String {
        let mut s = String::new();
        let mut fill = |a: f64, b: f64| {
            let n = if split {
                ((b - a) / 0.4).ceil().max(1.)
            } else {
                1.
            };
            for i in 0..n as usize {
                let at = |i: usize| a + (b - a) * i as f64 / n;
                s += &quad(mat, [at(i), at(i + 1)], z, slope);
            }
        };
        match gap {
            Some(g) => {
                if g > 0.5 {
                    fill(0., g);
                }
                s += &quad(mat, [half, half + rim], z, slope);
            }
            None => fill(0., half + rim),
        }
        s
    }
    /// Paving in rings around the middle, or boards in a wooden house.
    pub(super) fn rings(&mut self, p: &Plain, to: f64, slope: f64, variant: usize) -> String {
        if to < 0.5 {
            return String::new();
        }
        self.rng = Rng(seed("rings", 77 + variant as u32));
        let wood = matches!(self.style.name, "timber" | "nordic");
        let row = if wood {
            0.24
        } else {
            (0.11 * to).clamp(0.42, 0.8)
        };
        let first = 0.34f64.min(0.4 * to);
        let n = ((to - first) / row).round().max(1.) as usize;
        let (joint, deep) = (0.007, 0.012);
        let mut s = quad(&p.trim, [0., first - joint], [-0.12, 0.], slope);
        for i in 0..n {
            let [a, b] = [i, i + 1].map(|i| first + (to - first) * i as f64 / n as f64);
            let long = (a + b) * slope;
            let m = if wood {
                1.
            } else {
                (long / (1.5 * row)).round().max(1.)
            } as usize;
            // Joints of every other ring lie on the edges between two walls.
            let mut at: Vec<f64> = (0..=m).map(|k| 2. * k as f64 / m as f64 - 1.).collect();
            for v in &mut at[1..m] {
                *v += self.rng.between(-0.24, 0.24) / m as f64;
            }
            for w in at.windows(2) {
                let low = -0.007 * self.rng.unit();
                let mat = if !wood && self.rng.unit() < 0.2 {
                    &p.base
                } else {
                    &p.floor
                };
                let ring = |e: f64, z: f64| {
                    let [y0, y1] = [a + joint + e, b - joint - e];
                    let x = |y: f64, k: f64, side: f64| y * slope * k + side * (joint + e);
                    vec![
                        [x(y0, w[0], 1.), y0, z],
                        [x(y0, w[1], -1.), y0, z],
                        [x(y1, w[1], -1.), y1, z],
                        [x(y1, w[0], 1.), y1, z],
                    ]
                };
                s += &loft(
                    mat,
                    &[ring(0., -0.12), ring(0., low - deep), ring(deep, low)],
                );
            }
        }
        s
    }
    /// A turned drop where beams or ribs meet.
    pub(super) fn boss(&self, p: &Plain, h: f64, r: f64) -> String {
        let sides = self.q.pick(8, 16, 24);
        let line = [
            [0.02, -1.5],
            [0.2, -1.42],
            [0.34, -1.25],
            [0.3, -1.1],
            [0.62, -0.92],
            [0.7, -0.7],
            [0.66, -0.55],
            [1., -0.4],
            [1., 0.05],
            [0.02, 0.05],
        ];
        lathe(&p.trim, [0., 0., h], &line.map(|v| v.map(|v| v * r)), sides)
    }
    /// Fills the gap between the ends of two walls.
    pub(super) fn wedge(&self, p: &Plain, half: f64, t: f64, slope: f64, z: [f64; 2]) -> String {
        let cos = 1. / (1. + slope * slope).sqrt();
        let (r, far) = (half / cos, (half + t) / cos);
        let wide = t * slope * cos;
        let ring = |z: f64| {
            vec![
                [-0.05, r + 0.05, z],
                [0.05, r + 0.05, z],
                [wide, r + t * cos - 0.005, z],
                [0., far - 0.01, z],
                [-wide, r + t * cos - 0.005, z],
            ]
        };
        loft(&p.wall, &[ring(z[0]), ring(z[1])])
    }
    /// A curved panel of a vault above one wall.
    pub(super) fn dome_inside(
        &self,
        p: &Plain,
        half: f64,
        t: f64,
        spring: f64,
        h: f64,
        slope: f64,
    ) -> String {
        let n = self.q.pick(5, 8, 12);
        let thin = t.min(0.3);
        let rings: Vec<_> = (0..=n)
            .map(|i| {
                let (s, c) = libm::sincos(0.5 * std::f64::consts::PI * i as f64 / n as f64);
                let c = c.max(0.004);
                let [a, b] = [0., thin].map(|k| [(half + k) * c, spring + (h - spring + k) * s]);
                let x = [a, b].map(|q| q[0] * slope + 0.002);
                vec![
                    [-x[0], a[0], a[1]],
                    [x[0], a[0], a[1]],
                    [x[1], b[0], b[1]],
                    [-x[1], b[0], b[1]],
                ]
            })
            .collect();
        // The foot of the panel rests on the wall.
        let foot = quad(
            &p.wall,
            [half + 0.01, half + t],
            [spring - 0.02, spring + 0.25],
            slope,
        );
        loft(&p.wall, &rings) + &foot
    }
    pub(super) fn dome_rib(&self, p: &Plain, half: f64, spring: f64, h: f64, slope: f64) -> String {
        let n = self.q.pick(5, 10, 16);
        let r = (0.035 * half).clamp(0.08, 0.2);
        let k = (1. + slope * slope).sqrt();
        let section = [
            [-1., 0.5],
            [-1., -0.4],
            [-0.55, -1.1],
            [0.55, -1.1],
            [1., -0.4],
            [1., 0.5],
        ];
        let rings: Vec<_> = (0..=n)
            .map(|i| {
                let (s, c) = libm::sincos(0.5 * std::f64::consts::PI * i as f64 / n as f64);
                let thin = 1. - 0.45 * i as f64 / n as f64;
                section
                    .map(|[x, d]| {
                        let d = d * r * thin;
                        [
                            x * r * thin,
                            (half * k + d) * c,
                            spring + (h - spring + d) * s,
                        ]
                    })
                    .to_vec()
            })
            .collect();
        // It grows out of a corbel.
        let (y, b) = (half * k, 1.35 * r);
        let ring = |e: f64, z: f64| {
            vec![
                [-e, y - 1.5 * e, z],
                [e, y - 1.5 * e, z],
                [e, y + 0.05, z],
                [-e, y + 0.05, z],
            ]
        };
        let foot = [
            ring(0.25 * b, spring - 3.4 * b),
            ring(0.6 * b, spring - 2. * b),
            ring(0.95 * b, spring - 0.8 * b),
            ring(1.1 * b, spring - 0.5 * b),
            ring(1.1 * b, spring + 0.1 * b),
        ];
        loft(&p.trim, &rings) + &loft(&p.trim, &foot)
    }
    /// An iron arm with a small fire bowl, on an edge between two walls.
    pub(super) fn sconce(&self, p: &Plain, z: f64) -> String {
        let flame = self.mat(match self.style.name {
            "stone" => "HouseGlow",
            "industrial" | "timber" | "elven" | "station" => "Light",
            "nordic" => "Ember",
            _ => "Flame",
        });
        let iron = match self.style.name {
            "stone" => self.mat("HouseIron"),
            "temple" => self.mat("Gold"),
            "desert" => self.mat("Brass"),
            "elven" => self.mat("Gold"),
            "station" => self.mat("Metal"),
            "industrial" => self.mat("Steel"),
            _ => self.mat("Iron"),
        };
        let y = -0.42;
        let sides = self.q.pick(6, 10, 14);
        block(&p.trim, [-0.08, -0.07, z - 0.42], [0.08, 0.06, z - 0.02])
            + &beam(&iron, [0., -0.05, z - 0.3], [0., y, z - 0.08], 0.035, 0.035)
            + &beam(&iron, [0., -0.05, z - 0.08], [0., y, z - 0.08], 0.03, 0.03)
            + &lathe(
                &iron,
                [0., y, z],
                &[
                    [0.02, -0.14],
                    [0.05, -0.1],
                    [0.11, -0.03],
                    [0.13, 0.06],
                    [0.11, 0.06],
                    [0.08, 0.01],
                    [0.02, -0.01],
                ],
                sides,
            )
            + &lathe(
                &flame,
                [0., y, z],
                &[
                    [0.02, 0.],
                    [0.075, 0.03],
                    [0.085, 0.1],
                    [0.05, 0.2],
                    [0.012, 0.31],
                ],
                sides,
            )
    }
    /// A wall in the stones or boards of the style with a small window.
    pub(super) fn loophole(&mut self, s: &Span) -> Drawn {
        let p = self.plain();
        let (l, h, t) = (s.length, s.height, s.thick);
        let fine = self.q != Quality::Blockout;
        let [tall, long, joint] = p.courses();
        let relief = if fine { joint } else { 0. };
        let solid = self.wall(&p.wall, l, h, [relief, t], s.hole, 0.1);
        let mut trim = String::new();
        if relief > 0. {
            let c = Courses {
                height: tall,
                length: long,
                relief,
                bevel: 0.6 * relief,
                rough: 0.6,
            };
            trim += &self.courses(&[&p.wall], l, [0., h], s.hole.map(|o| (o, 0.16)), &c);
        }
        if let Some(o) = s.hole {
            trim += &self.frame(&p.trim, o, 0.09, 0.14, [-0.05, relief + 0.05]);
            let x = o.half + 0.24;
            trim += &block(
                &p.trim,
                [o.mid - x, -0.09, o.sill - 0.24],
                [o.mid + x, relief + 0.05, o.sill - 0.1],
            );
            trim += &self.bars(&p.joist, o, [2, 3], 0.025, [0.7 * t, 0.7 * t + 0.03]);
        }
        Drawn { solid, trim }
    }

    /// One step. Its box carries a slope, so it is as high as the rise.
    pub(super) fn tread(&self, p: &Plain, r: [f64; 2], turn: f64, rise: f64) -> String {
        let ring = |lap: f64, z: f64| self.step_ring(r, turn, lap, [z, z]);
        let body = rise - 0.045;
        loft(&p.stairs, &[ring(0., 0.), ring(0., body)])
            + &loft(
                &p.trim,
                &[
                    ring(0.022, body),
                    ring(0.028, body + 0.012),
                    ring(0.028, rise - 0.014),
                    ring(0.016, rise),
                ],
            )
    }
    /// The outline of a step, `lap` metres larger at its front. The heights
    /// are those of its front and its back edge.
    fn step_ring(&self, [r0, r1]: [f64; 2], turn: f64, lap: f64, z: [f64; 2]) -> Vec<P3> {
        let side = turn.signum();
        let half = 0.5 * turn.abs().to_radians();
        let at = |r: f64, k: f64, lap: f64| {
            let (s, c) = libm::sincos(k * half);
            [
                side * r * c,
                r * s - lap,
                z[0] + (z[1] - z[0]) * (0.5 + 0.5 * k),
            ]
        };
        let r0 = r0 - 0.4 * lap;
        vec![
            at(r0, -1., lap),
            at(r1, -1., lap),
            at(r1, 0., 0.),
            at(r1, 1., 0.),
            at(r0, 1., 0.),
        ]
    }
    /// The smooth underside of a step that starts at height `z`.
    pub(super) fn soffit(&self, p: &Plain, r: [f64; 2], turn: f64, rise: f64, z: f64) -> String {
        let deep = |k: f64| (k - SOFFIT).max(-z);
        let side = turn.signum();
        let half = 0.5 * turn.abs().to_radians();
        if z < 0.01 {
            return String::new();
        }
        let ring = |k: f64| {
            let (s, c) = libm::sincos((2. * k - 1.) * half);
            let low = deep(k * rise);
            let at = |r: f64, z: f64| [side * r * c, r * s, z];
            // A rounded edge towards the middle.
            let mut line = vec![at(r[0], 0.004), at(r[1], 0.004), at(r[1], low)];
            // It winds more and more towards the middle.
            let first = r[0] + 0.07;
            let n = (r[1] / first).log2().round().clamp(1., 4.);
            for i in 1..=n as usize {
                let k = 1. - i as f64 / n;
                line.push(at(first * (r[1] / first).powf(k), low));
            }
            line.push(at(r[0], low + 0.05));
            line
        };
        loft(&p.stairs, &[ring(0.), ring(0.5), ring(1.)])
    }
    /// A post on the inner end of a step and its part of the handrail.
    pub(super) fn baluster(&self, p: &Plain, r: f64, turn: f64, rise: f64, last: bool) -> String {
        let side = turn.signum();
        let half = 0.5 * turn.abs().to_radians();
        let r = r + 0.07;
        let at = |k: f64, z: f64| {
            let (s, c) = libm::sincos(k * half);
            [side * r * c, r * s, z]
        };
        let sides = self.q.pick(4, 6, 8);
        let [x, y, _] = at(0., 0.);
        let post = [
            [0.005, rise - 0.01],
            [0.034, rise - 0.01],
            [0.034, rise + 0.08],
            [0.02, rise + 0.12],
            [0.027, rise + 0.42],
            [0.02, rise + 0.74],
            [0.032, rise + 0.8],
            [0.032, rise + 0.92],
            [0.005, rise + 0.92],
        ];
        let end = if last { 0.5 } else { 1.02 };
        lathe(&p.joist, [x, y, 0.], &post, sides)
            + &beam(
                &p.joist,
                at(-1.02, 0.5 * rise + 0.92),
                at(end, (0.5 + 0.5 * end) * rise + 0.5 * rise + 0.92),
                0.085,
                0.07,
            )
    }
    /// The post in the middle of narrow stairs.
    pub(super) fn newel(&self, p: &Plain, r: f64, [low, high]: [f64; 2]) -> String {
        let r = r + 0.02;
        let n = ((high - low) / 0.55).round().max(1.) as usize;
        let mut line = vec![[0.02, low]];
        for i in 0..n {
            let [a, b] = [i, i + 1].map(|i| low + (high - low) * i as f64 / n as f64);
            line.extend([[r - 0.012, a], [r, a + 0.02], [r, b - 0.02], [r - 0.012, b]]);
        }
        if high < 1.5 {
            line.extend([
                [r + 0.05, high],
                [r + 0.05, high + 0.07],
                [0.6 * r, high + 0.12],
                [0.75 * r, high + 0.22],
                [0.02, high + 0.3],
            ]);
        } else {
            line.push([0.02, high]);
        }
        line.dedup_by(|b, a| (a[0] - b[0]).abs() + (a[1] - b[1]).abs() < 1e-6);
        lathe(&p.trim, [0.; 3], &line, self.q.pick(8, 14, 20))
    }

    /// Dressed stones or a post on an outer edge.
    pub(super) fn pillar(&self, p: &Plain, out: f64, slope: f64, [low, high]: [f64; 2]) -> String {
        let k = (1. + slope * slope).sqrt();
        let edge = out * k;
        let mat = self.outer(p)[1].clone();
        let wood = matches!(self.style.name, "timber" | "nordic");
        let block = |a: f64, b: f64, wide: f64| {
            // Along both walls, each `wide` metres from the edge.
            let ring = |e: f64, z: f64| {
                let w = wide - e;
                let (x, y) = (w / k, w * slope / k);
                let d = 0.13 - e;
                let (dx, dy) = (d * slope / k, d / k);
                vec![
                    [-x, edge - y - 0.06, z],
                    [x, edge - y - 0.06, z],
                    [x + dx, edge - y + dy, z],
                    [0., edge + d * k, z],
                    [-x - dx, edge - y + dy, z],
                ]
            };
            loft(
                &mat,
                &[
                    ring(0.016, a),
                    ring(0., a + 0.016),
                    ring(0., b - 0.016),
                    ring(0.016, b),
                ],
            )
        };
        if wood || self.q == Quality::Blockout {
            return block(low, high, 0.13);
        }
        let n = ((high - low) / 0.42).round().max(1.) as usize;
        (0..n)
            .map(|i| {
                let [a, b] = [i, i + 1].map(|i| low + (high - low) * i as f64 / n as f64);
                block(a, b, if i % 2 == 0 { 0.34 } else { 0.22 })
            })
            .collect()
    }
    /// Materials of the wall, its corners and the roof outdoors.
    fn outer(&self, p: &Plain) -> [String; 3] {
        let [a, b, c] = match self.style.name {
            "stone" => ["HouseStone", "HousePale", "HouseTile"],
            "castle" => ["Ashlar", "Dressed", "Slate"],
            "temple" => ["Wall", "Trim", "Roof"],
            "industrial" => ["Clinker", "Concrete", "Deck"],
            "timber" => ["Plaster", "Post", "Shingle"],
            "elven" => ["Front", "Trim", "Tile"],
            "dwarven" => ["Stone", "Trim", "Stone"],
            "desert" => ["Plaster", "Trim", "Tile"],
            "station" => ["Panel", "Shade", "Metal"],
            "nordic" => ["Wall", "Post", "Shingle"],
            "underworld" => ["Stone", "Bone", "Thorn"],
            _ => return [p.wall.clone(), p.trim.clone(), p.base.clone()],
        };
        [a, b, c].map(|r| self.mat(r))
    }
    /// A band around the tower between two floors.
    pub(super) fn belt(&self, p: &Plain, out: f64, slope: f64, h: f64) -> String {
        let [wall, trim, _] = self.outer(p);
        let y = |d: f64| out + d;
        let back = quad(
            &wall,
            [out - 0.2, y(0.06)],
            [h - 0.06, h + STOREY + 0.02],
            slope,
        );
        let low = [
            [y(-0.1), h - 0.1],
            [y(0.08), h - 0.1],
            [y(0.15), h],
            [y(0.15), h + 0.09],
            [y(-0.1), h + 0.09],
        ];
        let high = [
            [y(-0.1), h + 0.08],
            [y(0.16), h + 0.08],
            [y(0.21), h + 0.13],
            [y(0.21), h + 0.2],
            [y(-0.1), h + 0.32],
        ];
        back + &mould(&trim, &low, slope) + &mould(&trim, &high, slope)
    }
    /// Stones that carry the parapet, as many as leave a hand between them.
    pub(super) fn corbels(&self, p: &Plain, out: f64, slope: f64) -> String {
        let [_, trim, _] = self.outer(p);
        let long = 2. * out * slope;
        let n = (long / 0.62).round().max(2.) as usize;
        let mut s = String::new();
        for i in 0..n {
            let x = long * ((i as f64 + 0.5) / n as f64 - 0.5);
            for (z, d) in [(-0.92, 0.12), (-0.7, 0.2), (-0.48, 0.3)] {
                let line = [
                    [out - 0.05, z],
                    [out + 0.6 * d, z],
                    [out + d, z + 0.09],
                    [out + d, z + 0.23],
                    [out - 0.05, z + 0.23],
                ];
                let ring = |x: f64| line.iter().map(|[y, z]| [x, *y, *z]).collect();
                s += &loft(&trim, &[ring(x - 0.1), ring(x + 0.1)]);
            }
        }
        let y = out + JUT;
        s + &mould(
            &trim,
            &[
                [out - 0.1, -0.27],
                [y, -0.27],
                [y + 0.07, -0.18],
                [y + 0.07, -0.08],
                [y, 0.],
                [out - 0.1, 0.],
            ],
            slope,
        )
    }
    /// A parapet with a merlon on the wall and halves on both edges.
    pub(super) fn battlement(&self, p: &Plain, out: f64, slope: f64) -> String {
        let [wall, trim, _] = self.outer(p);
        let y = [out + JUT - 0.34, out + JUT];
        let mut s = quad(&wall, y, [-0.02, 0.95], slope);
        let long = 2. * y[1] * slope;
        let n = (long / 1.5).round().max(1.);
        let step = long / n;
        let cap = |x: [f64; 2], z: f64| {
            let e = 0.05;
            let mid = 0.5 * (y[0] + y[1]);
            let ring = |x: f64| {
                vec![
                    [x, y[0] - e, z],
                    [x, y[1] + e, z],
                    [x, y[1] + e, z + 0.06],
                    [x, mid, z + 0.2],
                    [x, y[0] - e, z + 0.06],
                ]
            };
            loft(&trim, &[ring(x[0] - e), ring(x[1] + e)])
        };
        for i in 0..n as usize {
            let x = step * (i as f64 + 0.5) - 0.5 * long;
            let w = 0.27 * step;
            match self.style.name {
                "desert" | "dwarven" => {
                    for (k, z) in [(1., 0.95), (0.66, 1.25), (0.33, 1.52)] {
                        s += &block(
                            &wall,
                            [x - k * w, y[0], z - 0.01],
                            [x + k * w, y[1], z + 0.29],
                        );
                    }
                }
                "elven" | "underworld" => {
                    let line = [
                        [x - w, 0.94],
                        [x + w, 0.94],
                        [x + 0.8 * w, 1.4],
                        [x, 1.95],
                        [x - 0.8 * w, 1.4],
                    ];
                    s += &plate(&wall, &line, y);
                }
                _ => {
                    s += &block(&wall, [x - w, y[0], 0.94], [x + w, y[1], 1.7]);
                    s += &cap([x - w, x + w], 1.7);
                }
            }
        }
        // The sill between two merlons.
        s += &mould(
            &trim,
            &[
                [y[0] - 0.04, 0.93],
                [y[1] + 0.05, 0.93],
                [y[1] + 0.05, 0.98],
                [y[1] - 0.05, 1.03],
                [y[0] - 0.04, 1.03],
            ],
            slope,
        );
        s
    }

    /// Height of a pointed roof above the wall as a share of its radius.
    fn point(&self) -> f64 {
        match self.style.name {
            "elven" | "underworld" => 3.,
            "nordic" => 2.2,
            "dwarven" => 1.5,
            "timber" => 2.,
            _ => 1.9,
        }
    }
    /// The line of a pointed roof: distance from the middle and height.
    fn slope_line(&self, out: f64, h: f64) -> Vec<[f64; 2]> {
        let tall = self.point() * out;
        let eave = out + 0.38;
        // It gets flatter towards the eaves.
        vec![
            [eave, h - 0.12],
            [0.86 * out, h + 0.24 * out + 0.1],
            [0.62 * out, h + 0.4 * tall],
            [0.045, h + tall],
        ]
    }
    /// One side of a pointed roof in rows of slates, and its hip.
    pub(super) fn spire(
        &mut self,
        p: &Plain,
        out: f64,
        slope: f64,
        h: f64,
        variant: usize,
    ) -> [String; 2] {
        self.rng = Rng(seed("spire", 5 + variant as u32));
        let [_, trim, slate] = self.outer(p);
        let line = self.slope_line(out, h);
        let mut way = vec![0.];
        for w in line.windows(2) {
            way.push(way[way.len() - 1] + (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]));
        }
        let whole = way[way.len() - 1];
        let at = |s: f64, up: f64| {
            let i = (1..line.len() - 1).rfind(|i| way[*i] <= s).unwrap_or(0);
            let k = (s - way[i]) / (way[i + 1] - way[i]);
            let (a, b) = (line[i], line[i + 1]);
            let [dy, dz] = [b[0] - a[0], b[1] - a[1]];
            let l = dy.hypot(dz);
            [a[0] + k * dy + up * dz / l, a[1] + k * dz - up * dy / l]
        };
        // Boards below the slates, seen from inside of an open roof.
        let mut rings = vec![];
        for [y, z] in &line {
            let x = y * slope;
            rings.push(vec![
                [-x, *y, *z],
                [x, *y, *z],
                [x, *y, z - 0.12],
                [-x, *y, z - 0.12],
            ]);
        }
        let mut s = loft(&p.joist, &rings);
        let row = 0.34f64.max(whole / 26.);
        let n = if self.q == Quality::Blockout {
            0
        } else {
            (whole / row).round() as usize
        };
        for i in 0..n {
            let [a, b] = [i, i + 1].map(|i| whole * i as f64 / n as f64);
            let b = (b + 0.4 * row).min(whole);
            let ([ya, _], [yb, _]) = (at(a, 0.), at(b, 0.));
            let m = (2. * ya * slope / (1.15 * row)).round().max(1.) as usize;
            let shift = if i % 2 == 0 { 0. } else { 0.5 };
            let mut cuts: Vec<f64> = vec![-1.];
            for k in 0..m {
                let v = 2. * (k as f64 + shift + self.rng.between(-0.1, 0.1)) / m as f64 - 1.;
                if v > -1. + 0.5 / m as f64 && v < 1. - 0.5 / m as f64 {
                    cuts.push(v);
                }
            }
            cuts.push(1.);
            for w in cuts.windows(2) {
                let drop = 0.05 * row * self.rng.unit();
                let thick = 0.03 * self.rng.between(0.8, 1.3);
                let a = (a - drop).max(0.);
                let point = |s: f64, k: f64, side: f64, up: f64| {
                    let [y, z] = at(s, up);
                    [y * slope * k + side * 0.005, y, z]
                };
                let ring = |k: f64, side: f64| {
                    vec![
                        point(a, k, side, 0.004),
                        point(b, k, side, 0.002),
                        point(a, k, side, thick + 0.012),
                    ]
                };
                if (w[1] - w[0]) * yb * slope > 0.02 {
                    s += &loft(&slate, &[ring(w[0], 1.), ring(w[1], -1.)]);
                }
            }
        }
        let k = (1. + slope * slope).sqrt();
        let hip: Vec<_> = line
            .iter()
            .map(|[y, z]| {
                let r = 0.05f64.min(0.8 * y + 0.01);
                format!("0,{},{},{}", neat(y * k + 0.01), neat(z + 0.02), neat(r))
            })
            .collect();
        let hip = format!(
            "  tube {trim} {} steps=1 sides={}\n",
            hip.join(" "),
            self.q.pick(4, 6, 8)
        );
        // Rafters below the eaves.
        let y = out + 0.36;
        let foot = beam(
            &p.joist,
            [0., out - 0.1, h - 0.02],
            [0., y * k, h - 0.2],
            0.11,
            0.13,
        );
        // The wall ends in a moulding.
        let [_, _, _] = [0; 3];
        s += &mould(
            &trim,
            &[
                [out - 0.2, h - 0.22],
                [out + 0.1, h - 0.22],
                [out + 0.18, h - 0.1],
                [out + 0.12, h + 0.04],
                [out - 0.2, h + 0.04],
            ],
            slope,
        );
        [s, hip + &foot]
    }
    /// One side of a round roof on a low drum.
    pub(super) fn dome(&self, p: &Plain, out: f64, slope: f64, h: f64, foot: f64) -> [String; 2] {
        let [wall, trim, roof] = self.outer(p);
        let n = self.q.pick(6, 12, 20);
        let base = foot + 0.32;
        let r = 0.93 * out;
        // Slightly drawn in at its foot, with a point at the top.
        let line: Vec<[f64; 2]> = (0..=n)
            .map(|i| {
                let k = i as f64 / n as f64;
                let (s, c) = libm::sincos(k * 0.5 * std::f64::consts::PI);
                let bulge = 0.045 * libm::sin(k * std::f64::consts::PI);
                [
                    (r * (c + bulge)).max(0.03),
                    base + r * (1.02 * s + 0.16 * k * k * k),
                ]
            })
            .collect();
        let rings: Vec<_> = line
            .iter()
            .map(|[y, z]| {
                let x = y * slope;
                let b = (y - 0.14).max(0.01);
                vec![
                    [-x, *y, *z],
                    [x, *y, *z],
                    [b * slope, b, z - 0.05],
                    [-b * slope, b, z - 0.05],
                ]
            })
            .collect();
        let mut s = loft(&roof, &rings);
        s += &quad(&wall, [out - 0.35, out], [h - 0.02, foot + 0.02], slope);
        s += &mould(
            &trim,
            &[
                [out - 0.3, h - 0.18],
                [out + 0.09, h - 0.18],
                [out + 0.2, h],
                [out + 0.2, foot],
                [out + 0.06, foot + 0.1],
                [out - 0.3, foot + 0.1],
            ],
            slope,
        );
        s += &quad(&wall, [out - 0.42, out - 0.04], [foot, base + 0.02], slope);
        let k = (1. + slope * slope).sqrt();
        let rib: Vec<_> = line
            .iter()
            .map(|[y, z]| {
                format!(
                    "0,{},{},{}",
                    neat(y * k),
                    neat(*z),
                    neat(0.045f64.min(0.6 * y + 0.01))
                )
            })
            .collect();
        let rib = format!(
            "  tube {trim} {} steps=1 sides={}\n",
            rib.join(" "),
            self.q.pick(4, 6, 8)
        );
        [s, rib]
    }
    /// A flat roof behind a low edge.
    pub(super) fn lid_round(
        &self,
        p: &Plain,
        out: f64,
        slope: f64,
        h: f64,
        foot: f64,
    ) -> [String; 2] {
        let [wall, trim, roof] = self.outer(p);
        let mut s = quad(&roof, [0., out - 0.1], [foot - 0.02, foot + 0.12], slope);
        s += &quad(&wall, [out - 0.3, out], [h - 0.02, foot + 0.5], slope);
        s += &mould(
            &trim,
            &[
                [out - 0.36, foot + 0.48],
                [out + 0.08, foot + 0.48],
                [out + 0.08, foot + 0.56],
                [out, foot + 0.62],
                [out - 0.36, foot + 0.62],
            ],
            slope,
        );
        [s, String::new()]
    }
    /// The point of a roof.
    pub(super) fn finial(&self, p: &Plain, out: f64, h: f64, foot: f64, top: Top) -> String {
        let [_, trim, _] = self.outer(p);
        let z = match top {
            Top::Spire => h + self.point() * out - 0.15,
            Top::Dome => foot + 0.32 + 0.93 * out * 1.18 - 0.08,
            _ => return String::new(),
        };
        let k = (0.1 * out).clamp(0.25, 0.6);
        let line = [
            [0.02, -0.4],
            [0.5, -0.4],
            [0.42, 0.1],
            [0.2, 0.3],
            [0.2, 0.5],
            [0.45, 0.75],
            [0.2, 1.05],
            [0.1, 1.2],
            [0.09, 1.9],
            [0.22, 2.1],
            [0.02, 2.7],
        ];
        lathe(
            &trim,
            [0., 0., z],
            &line.map(|v| v.map(|v| v * k)),
            self.q.pick(6, 10, 16),
        ) + &torus(&trim, [0., 0., z + 1.3 * k], 0.16 * k, 0.05 * k, 10)
    }
}
