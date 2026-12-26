//! A country house from outdoors: field stones between dressed corners,
//! windows with sashes and shutters, tiled gables, chimneys and a wooden
//! porch before the door.
use super::super::masonry::{Roof, Rubble, Sides, left, outwards, seen};
use super::super::openings::{Drawn, Span};
use super::*;

const RELIEF: f64 = 0.05;
const LEAST: f64 = 0.6;
/// Slope of the roofs.
const PITCH: f64 = 0.84;

impl Kit<'_> {
    fn cellar(&self) -> bool {
        self.place.z < -1. && self.place.z + self.size[2] < 0.7
    }
    /// Upper side of whatever lies on the walls.
    fn plate_top(&self) -> f64 {
        let [w, _, h] = self.size;
        match self.roof {
            _ if self.place.covered => h + 0.3,
            "vault" => h + self.thick.min(0.6),
            "pitched" => self.top + (0.01 * w).clamp(0.08, 0.3) + 0.005,
            _ => h + (0.02 * w).clamp(0.2, 1.),
        }
    }
    fn field(&self, h: f64) -> Rubble<'static> {
        let row = (0.075 * h).clamp(0.24, 0.4);
        Rubble {
            mats: &[
                "ThHouseStone",
                "ThHousePale",
                "ThHouseStone",
                "ThHouseDark",
                "ThHouseStone",
            ],
            row,
            long: 1.75 * row,
            relief: RELIEF,
        }
    }

    /// A doorway framed like the windows, between the ribs of the bay.
    pub(super) fn stone_doorway(&mut self, s: &Span) -> Drawn {
        let [wall, trim] = ["Wall", "Trim"].map(|r| self.mat(r));
        let (l, h, t) = (s.length, s.height, s.thick);
        let mut solid = self.wall(&wall, l, h, [0., t], s.hole, 0.);
        let pilaster = (0.05 * self.bay).clamp(0.08, 0.6);
        let bulge = 0.5 * pilaster.min(0.02 * self.size[0]);
        let band = (0.022 * self.top).clamp(0.06, 0.5);
        let rim = s.hole.map_or(0., |o| {
            let room = (o.mid - o.half).min(l - o.mid - o.half);
            (0.15 * o.half).clamp(0.08, 0.4).min(0.8 * room)
        });
        let mut text = String::new();
        let feet = s.hole.map_or(vec![[0., l]], |o| {
            let half = o.half + 0.5 * rim;
            vec![[0., o.mid - half], [o.mid + half, l]]
        });
        // The end walls of this style have a foot only.
        let inset = if s.end { t } else { 0. };
        for [a, b] in feet {
            let (a, b) = (a.max(inset), b.min(l - inset));
            if b - a > 0.01 {
                text += &block(&trim, [a, -1.3 * bulge, 0.], [b, 0.02, 1.3 * band]);
            }
        }
        if !s.end {
            text += &block(&trim, [0., -1.4 * bulge, h - band], [l, 0.02, h]);
            let free = s
                .hole
                .map_or(l, |o| (o.mid - o.half).min(l - o.mid - o.half) - rim);
            if free > pilaster + 0.02 {
                for x in [[0., pilaster], [l - pilaster, l]] {
                    text += &block(&trim, [x[0], -bulge, 1.3 * band], [x[1], 0.02, h - band]);
                }
            }
        }
        if let Some(o) = s.hole {
            let [a, b] = [o.mid - o.half - 0.02, o.mid + o.half + 0.02];
            solid += &block(&trim, [a, 0., -0.1], [b, t, 0.]);
            text += &self.frame(&trim, o, -0.01, rim, [-bulge - 0.02, t]);
        }
        Drawn { solid, trim: text }
    }

    pub(super) fn stone_facade(&mut self, s: &Span) -> Drawn {
        let (l, h) = (s.length, s.height);
        if self.cellar() || h - s.low < LEAST || self.q == Quality::Blockout {
            return Drawn::default();
        }
        let [trim, sash, shutter, timber] =
            ["Trim", "HouseSash", "HouseShutter", "HouseBeam"].map(|r| self.mat(r));
        let hole = seen(l, s.hole);
        let ground = self.place.z.abs() < 0.3 && s.low == 0.;
        // End walls have no windows. Closed shutters stand for them.
        let blind = self.light.filter(|_| {
            let free = s.end && s.hole.is_none() && !self.place.passage && s.low < 0.1;
            free && l > 1.9
        });
        // Corners and the porch need their place beside them.
        let blind = blind.map(|o| {
            let half = o.half.min(0.6).min(0.5 * l - 0.68);
            let rise = o.rise * half / o.half;
            Hole {
                mid: 0.5 * l,
                half,
                rise,
                spring: o.top() - rise,
                ..o
            }
        });
        let low = if ground { 0.42 } else { s.low };
        let rim = hole
            .or(blind)
            .map_or(0., |o| (0.2 * o.half).clamp(0.1, 0.24));
        let cut = hole.or(blind).map(|o| (o, 0.8 * rim));
        let field = self.field(h);
        let mut far = outwards(&self.rubble(&field, l, [low, h], cut, &[]), l, 0., RELIEF);
        if ground {
            // Larger stones below a sloping course.
            let foot = Rubble {
                row: 0.42,
                long: 0.9,
                ..field
            };
            let body = self.rubble(&foot, l, [-0.35, low], cut, &[]);
            far += &outwards(&body, l, 0., RELIEF + 0.08);
            let gap = hole.filter(|_| s.door).map_or(0., |o| o.half + 0.9 * rim);
            let mid = hole.map_or(0., |o| o.mid);
            let parts = if gap > 0. {
                vec![[0., mid - gap], [mid + gap, l]]
            } else {
                vec![[0., l]]
            };
            for [a, b] in parts.into_iter().filter(|[a, b]| b - a > 0.02) {
                let ring = |x: f64| {
                    [
                        [-0.15, -0.03],
                        [0., -0.03],
                        [0., 0.12],
                        [-0.05, 0.1],
                        [-0.15, 0.05],
                    ]
                    .map(|[y, z]| [x, y, low + z])
                    .to_vec()
                };
                far += &outwards(&loft(&trim, &[ring(a), ring(b)]), l, 0., 0.);
            }
        }
        let (mut text, mut solid) = (String::new(), String::new());
        if let Some(o) = hole.or(blind) {
            text += &self.surround(&trim, o, rim, [-RELIEF - 0.035, 0.03]);
        }
        if let Some(o) = blind {
            text += &self.closed(&shutter, o);
            let ring = |x: f64| {
                [[-0.15, -0.1], [0.03, -0.1], [0.03, 0.012], [-0.15, -0.02]]
                    .map(|[y, z]| [x, y, o.sill + z])
                    .to_vec()
            };
            let a = o.half + 1.3 * rim;
            text += &loft(&trim, &[ring(o.mid - a), ring(o.mid + a)]);
        }
        if let Some(o) = hole.filter(|_| !s.door) {
            let [a, b] = [o.mid - o.half, o.mid + o.half];
            let ring = |x: f64| {
                [[-0.17, -0.1], [0.03, -0.1], [0.03, 0.012], [-0.17, -0.02]]
                    .map(|[y, z]| [x, y, o.sill + z])
                    .to_vec()
            };
            text += &loft(&trim, &[ring(a - 1.3 * rim), ring(b + 1.3 * rim)]);
            // A sash with small panes.
            let y = [0.45 * s.thick, 0.45 * s.thick + 0.05];
            text += &self.frame(&sash, o, -0.07, 0.075, y);
            let tall = o.top() - o.sill;
            let rows = (tall / 0.42).round().clamp(2., 9.) as usize;
            let across = 2 * (o.half / 0.42).round().clamp(1., 4.) as usize;
            text += &self.bars(&sash, o, [across, rows], 0.03, [y[0] + 0.01, y[1] - 0.01]);
            text += &block(&sash, [a, y[0], o.sill], [b, y[1], o.sill + 0.06]);
            // Open shutters where the wall has room for them.
            let w = (o.half - 0.02).min(0.8);
            let room = o.mid.min(l - o.mid) - o.half - 0.75 * rim - 0.03;
            if room > w && o.spring - o.sill > 0.5 {
                for k in [-1., 1.] {
                    let near = o.half + 0.75 * rim;
                    let z = [o.sill + 0.02, o.spring + 0.55 * o.rise];
                    let n = (w / 0.16).round().max(2.) as usize;
                    for i in 0..n {
                        let [p, q] =
                            [i, i + 1].map(|i| o.mid + k * (near + w * i as f64 / n as f64));
                        let (p, q) = (p.min(q) + 0.005, p.max(q) - 0.005);
                        text += &block(
                            &shutter,
                            [p, -RELIEF - 0.075, z[0]],
                            [q, -RELIEF - 0.035, z[1]],
                        );
                    }
                    for t in [0.16, 0.84] {
                        let z = z[0] + t * (z[1] - z[0]);
                        let [p, q] = [near + 0.02, near + w - 0.02].map(|v| o.mid + k * v);
                        text += &block(
                            &shutter,
                            [p.min(q), -RELIEF - 0.105, z - 0.06],
                            [p.max(q), -RELIEF - 0.06, z + 0.06],
                        );
                    }
                }
            }
            // Flowers in a box, on the ground floor only.
            if ground && o.half > 0.3 {
                let [box_, leaf, bloom] = ["Bark", "HouseLeaf", "HouseBloom"].map(|r| self.mat(r));
                let (w, z) = (0.92 * o.half, o.sill - 0.13);
                text += &block(
                    &box_,
                    [o.mid - w, -0.42, z - 0.12],
                    [o.mid + w, -0.18, z + 0.1],
                );
                let n = (w * 26.).round() as usize;
                let at = show([o.mid, -0.3, z + 0.15]);
                text += &format!(
                    "  spray {leaf} {n} {},.1,.06 .085,.08,.07 tilt=40 sides=5 at={at}\n",
                    neat(0.94 * w)
                );
                let at = show([o.mid, -0.33, z + 0.21]);
                text += &format!(
                    "  spray {bloom} {} {},.1,.05 .045,.045,.04 tilt=40 sides=5 at={at}\n",
                    n * 2 / 3,
                    neat(0.94 * w)
                );
            }
        }
        if let Some(o) = hole.filter(|_| s.door) {
            let (a, b) = self.wood_porch(o, rim, s, &timber);
            solid += &a;
            text += &b;
        }
        Drawn {
            solid: outwards(&solid, l, 0., 0.),
            trim: far + &outwards(&text, l, 0., 0.),
        }
    }
    /// Two leaves of boards in an arched frame.
    fn closed(&self, mat: &str, o: Hole) -> String {
        let arch = o.curve(16, 0.);
        let high = |x: f64| {
            let pair = arch
                .windows(2)
                .find(|p| p[0][0] <= x + 1e-9 && x <= p[1][0] + 1e-9);
            pair.map_or(o.spring, |p| {
                let t = (x - p[0][0]) / (p[1][0] - p[0][0]).max(1e-9);
                p[0][1] + t * (p[1][1] - p[0][1])
            })
        };
        let n = 2 * (o.half / 0.15).round().max(2.) as usize;
        let mut s = plate(mat, &o.path(16, 0.), [-0.015, 0.01]);
        for i in 0..n {
            let [a, b] = [i, i + 1].map(|i| o.mid - o.half + 2. * o.half * i as f64 / n as f64);
            let gap = if i + 1 == n / 2 { 0.012 } else { 0.005 };
            let (a, b) = (a + 0.005, b - gap);
            let line = [
                [a, o.sill],
                [b, o.sill],
                [b, high(b) - 0.01],
                [a, high(a) - 0.01],
            ];
            s += &plate(mat, &line, [-0.045, -0.01]);
        }
        for t in [0.2, 0.8] {
            let z = o.sill + t * (o.spring - o.sill);
            for k in [-1., 1.] {
                let [p, q] = [0.03, o.half - 0.03].map(|v| o.mid + k * v);
                s += &block(
                    mat,
                    [p.min(q), -0.075, z - 0.05],
                    [p.max(q), -0.03, z + 0.05],
                );
            }
        }
        s
    }
    /// Dressed stones around an opening, long and short at the sides.
    fn surround(&mut self, mat: &str, o: Hole, rim: f64, y: [f64; 2]) -> String {
        let head = Hole {
            sill: o.spring,
            ..o
        };
        let mut s = if o.rise > 0. {
            self.frame(mat, head, -0.01, 1.15 * rim, y)
        } else {
            let a = o.half + 1.5 * rim;
            block(
                mat,
                [o.mid - a, y[0], o.spring],
                [o.mid + a, y[1], o.spring + 1.5 * rim],
            )
        };
        if o.rise > 0. {
            // The keystone.
            let (z, w) = (o.top() - 0.01, 0.34 * rim + 0.04);
            let ring = |y: f64| {
                vec![
                    [o.mid - w, y, z],
                    [o.mid + w, y, z],
                    [o.mid + 1.35 * w, y, z + 1.55 * rim],
                    [o.mid - 1.35 * w, y, z + 1.55 * rim],
                ]
            };
            s += &loft(mat, &[ring(y[0] - 0.035), ring(y[1])]);
        }
        let tall = o.spring - o.sill;
        let n = (tall / 0.34).round().max(1.) as usize;
        for side in [-1., 1.] {
            for k in 0..n {
                let long = if k % 2 == 0 { 1.45 } else { 0.95 };
                let [a, b] = [o.half - 0.01, o.half + long * rim].map(|x| o.mid + side * x);
                let z = [k, k + 1].map(|k| o.sill + tall * k as f64 / n as f64);
                let out = 0.012 * self.rng.unit();
                s += &block(
                    mat,
                    [a.min(b), y[0] - out, z[0] + 0.006],
                    [a.max(b), y[1], z[1]],
                );
            }
        }
        s
    }
    /// Posts with a small tiled gable, open doors and a lantern.
    fn wood_porch(&mut self, o: Hole, rim: f64, s: &Span, timber: &str) -> (String, String) {
        let [trim, tile, door, iron, glow, wall] = [
            "Trim",
            "HouseTile",
            "HouseShutter",
            "HouseIron",
            "HouseGlow",
            "Wall",
        ]
        .map(|r| self.mat(r));
        let room = o.mid.min(s.length - o.mid);
        let half = (o.half + 0.5).min(room.max(o.half + 0.3));
        let deep = (0.8 * o.half + 0.75).clamp(1.2, 2.2);
        let beam_z = o.top() + 1.2 * rim + 0.02;
        let limit = if s.end {
            s.height + 1.2
        } else {
            s.height - 0.15
        };
        let reach = half + 0.3;
        let pitch = PITCH.min((limit - beam_z - 0.2) / reach).max(0.12);
        let mut solid = String::new();
        let mut text = String::new();
        let post = 0.075;
        for k in [-1., 1.] {
            let x = o.mid + k * half;
            solid += &block(
                &trim,
                [x - 0.14, -deep - 0.14, -0.3],
                [x + 0.14, -deep + 0.14, 0.32],
            );
            solid += &block(
                timber,
                [x - post, -deep - post, 0.3],
                [x + post, -deep + post, beam_z],
            );
            text += &block(
                timber,
                [x - post, -deep - 0.2, beam_z],
                [x + post, 0., beam_z + 0.15],
            );
            // Braces to the beam across and to the wall.
            let up = 0.42;
            text += &beam(
                timber,
                [x, -deep, beam_z - up],
                [x - k * up, -deep, beam_z + 0.02],
                0.08,
                0.08,
            );
            text += &beam(
                timber,
                [x, -deep, beam_z - up],
                [x, -deep + up, beam_z + 0.02],
                0.08,
                0.08,
            );
        }
        let z = beam_z + 0.15;
        text += &block(
            timber,
            [o.mid - half - 0.12, -deep - post, beam_z - 0.02],
            [o.mid + half + 0.12, -deep + post, z - 0.02],
        );
        let peak = z + pitch * half;
        if peak - z > 0.3 {
            let line = [
                [o.mid - half, z - 0.03],
                [o.mid + half, z - 0.03],
                [o.mid, peak],
            ];
            text += &plate(timber, &line, [-deep - 0.03, -deep + 0.03]);
            text += &plate(&wall, &line, [-0.06, 0.02]);
        }
        let n = 5;
        for k in [-1., 1.] {
            let at = |t: f64| [o.mid + k * reach * t, peak - pitch * reach * t];
            let ring = |t: f64, y: f64, z: f64| {
                let [x, h] = at(t);
                [x, y, h + z]
            };
            let (a, b) = (-deep - 0.3, -0.02);
            let slab = |t: [f64; 2], low: f64, high: [f64; 2]| {
                [a, b].map(|y| {
                    vec![
                        ring(t[0], y, low),
                        ring(t[1], y, low),
                        ring(t[1], y, high[1]),
                        ring(t[0], y, high[0]),
                    ]
                })
            };
            text += &loft(timber, &slab([0., 1.], 0., [0.05, 0.05]));
            for i in 0..n {
                let t = [i, i + 1].map(|i| i as f64 / n as f64 * 1.03);
                text += &loft(&tile, &slab(t, 0.045, [0.075, 0.12]));
            }
        }
        let [a, b] = [
            [o.mid, -deep - 0.32, peak + 0.09],
            [o.mid, -0.02, peak + 0.09],
        ];
        text += &format!(
            "  tube {tile} {},.09 {},.09 steps=1 sides=8\n",
            show(a),
            show(b)
        );
        // Both leaves stand open.
        let arch = o.curve(12, 0.);
        for k in [-1., 1.].into_iter().filter(|_| !self.hinged) {
            let x = o.mid + k * (o.half + 0.05);
            let mut line = vec![[-0.13, 0.03]];
            for p in arch.iter().filter(|p| k * (p[0] - o.mid) >= -1e-6) {
                line.push([-0.13 - (o.half - (p[0] - o.mid).abs()), p[1] - 0.02]);
            }
            line.push([-0.13 - o.half, 0.03]);
            line[1..].sort_by(|a, b| b[0].total_cmp(&a[0]));
            let ring = |x: f64| line.iter().map(|[y, z]| [x, *y, *z]).collect();
            text += &loft(&door, &[ring(x - 0.03), ring(x + 0.03)]);
            for t in [0.22, 0.78] {
                let z = t * o.spring.max(1.2);
                text += &block(
                    &iron,
                    [x - 0.036, -0.13 - 0.85 * o.half, z - 0.035],
                    [x + 0.036, -0.12, z + 0.035],
                );
            }
            let y = -0.13 - 0.86 * o.half;
            text += &format!("  orb {iron} {} .06,.03,.03 sides=8\n", show([x, y, 1.02]));
        }
        // A lantern below the ridge.
        let at = [o.mid, -deep + 0.45 * deep, beam_z - 0.12];
        text += &beam(
            &iron,
            [at[0], at[1], at[2] + 0.12],
            [at[0], at[1], peak],
            0.02,
            0.02,
        );
        text += &lathe(
            &glow,
            [at[0], at[1], at[2] - 0.16],
            &[[0.02, 0.], [0.06, 0.02], [0.07, 0.2], [0.02, 0.22]],
            8,
        );
        text += &lathe(
            &iron,
            at,
            &[[0.02, 0.04], [0.11, 0.05], [0.03, 0.14], [0.02, 0.14]],
            8,
        );
        text += &lathe(
            &iron,
            [at[0], at[1], at[2] - 0.2],
            &[[0.02, 0.], [0.085, 0.], [0.085, 0.04], [0.02, 0.04]],
            8,
        );
        for (z, more) in [(-0.02, 0.2), (-0.17, 0.55)] {
            let x = half + 0.18 + 0.4 * more;
            solid += &block(
                &trim,
                [o.mid - x, -deep - more, z - 0.2],
                [o.mid + x, 0., z],
            );
        }
        (solid, text)
    }

    pub(super) fn stone_corner(&mut self, s: &Span) -> Drawn {
        if self.cellar() || s.height - s.low < LEAST || self.q == Quality::Blockout {
            return Drawn::default();
        }
        let trim = self.mat("Trim");
        let ground = self.place.z.abs() < 0.3 && s.low == 0.;
        let foot = if ground { 0.42 } else { s.low };
        let mut d = self.quoins(&trim, [foot, s.height], 0.32, 0.56, RELIEF + 0.035);
        if ground {
            d.trim += &self
                .quoins(&trim, [-0.35, foot + 0.02], 0.39, 0.66, RELIEF + 0.12)
                .trim;
        }
        d
    }

    pub(super) fn stone_whole(&mut self, _: &Span) -> Drawn {
        let mut d = Drawn::default();
        if self.cellar() {
            return d;
        }
        let place = self.place.clone();
        let fine = self.q != Quality::Blockout;
        let h = self.size[2];
        let t = self.thick;
        let sides = Sides {
            half: self.half[1],
            out: self.half[0] + t,
            caps: place.caps.map(|c| if c { t } else { 0. }),
        };
        let [wall, trim] = ["Wall", "Trim"].map(|r| self.mat(r));
        let walls: Vec<usize> = (0..4).filter(|k| k % 2 == 1 || place.caps[k / 2]).collect();
        if place.z > 1. && place.raised && fine {
            for &k in &walls {
                let near = place.near[k].iter().filter(|n| n.1 > 1.).map(|n| n.0);
                for [a, b] in left(sides.range(k), near) {
                    let e = if k % 2 == 0 { 0.09 } else { -0.01 };
                    let line = [
                        [-0.02, -0.14],
                        [0.08, -0.14],
                        [0.11, -0.1],
                        [0.11, 0.],
                        [0.01, 0.07],
                        [-0.02, 0.07],
                    ];
                    d.trim += &sides.bar(&trim, k, [a - e, b + e], &line);
                    let field = self.field(h);
                    let body = self.rubble(&field, b - a, [-0.66, -0.12], None, &[]);
                    d.trim += &sides.lay(&body, k, [a, b], RELIEF);
                }
            }
        }
        if self.roof == "open" && !place.covered {
            return d;
        }
        let base = self.plate_top();
        let foot = if self.roof == "pitched" { self.top } else { h };
        for &k in &walls {
            // The side walls below a vault are low.
            let low = if k % 2 == 1 { self.top.min(foot) } else { foot };
            let deep = (0.3 * t).max(0.1);
            d.trim += &sides.block(&wall, k, sides.range(k), [-deep, 0.012], [low - 0.06, base]);
            if fine && foot - low > 0.3 {
                let near = place.near[k].iter().filter(|n| n.1 > h - 0.4).map(|n| n.0);
                for [a, b] in left(sides.range(k), near) {
                    let field = self.field(h);
                    let body = self.rubble(&field, b - a, [low, base], None, &[]);
                    d.trim += &sides.lay(&body, k, [a, b], RELIEF);
                }
            }
        }
        if place.covered {
            self.stone_terrace(&sides, &walls, base, &mut d);
        } else {
            self.stone_roof(&sides, foot, base, &mut d);
        }
        d
    }

    /// Where the room above is smaller, its neighbour is a terrace.
    fn stone_terrace(&mut self, sides: &Sides, walls: &[usize], base: f64, d: &mut Drawn) {
        let [floor, trim, wall] = ["Floor", "Trim", "Wall"].map(|r| self.mat(r));
        let place = self.place.clone();
        let h = self.size[2];
        for [a, b, c, e] in super::super::house::around_all(sides.rect(), &place.above) {
            if b - a > 0.1 && e - c > 0.1 {
                d.solid += &block(&floor, [a, c, base - 0.02], [b, e, base + 0.05]);
            }
        }
        for &k in walls {
            let near = place.near[k].iter().filter(|n| n.1 > h - 0.4).map(|n| n.0);
            let above = place.above.iter().filter_map(|r| sides.touch(k, *r));
            for [a, b] in left(sides.range(k), near.chain(above)) {
                let l = b - a;
                let z = [base - 0.35, base + 0.82];
                let e = if k % 2 == 0 { 0. } else { 0.3 };
                d.solid += &sides.block(&wall, k, [a + e, b - e], [-0.3, 0.], z);
                let field = self.field(h);
                let body = self.rubble(&field, l, z, None, &[]);
                d.trim += &sides.lay(&body, k, [a, b], RELIEF);
                let e = if k % 2 == 0 { 0.1 } else { -0.24 };
                let line = [
                    [-0.36, 0.],
                    [0.1, 0.],
                    [0.1, 0.08],
                    [-0.13, 0.14],
                    [-0.36, 0.08],
                ]
                .map(|[y, v]| [y, z[1] + v]);
                d.trim += &sides.bar(&trim, k, [a - e, b + e], &line);
            }
        }
    }

    /// Gables where the ends are free, hips and lean-tos beside other rooms.
    fn stone_roof(&mut self, sides: &Sides, foot: f64, base: f64, d: &mut Drawn) {
        let [wall, trim, tile, timber, bark, sash, dark] = [
            "Wall",
            "Trim",
            "HouseTile",
            "HouseBoard",
            "HouseBeam",
            "HouseSash",
            "HouseIron",
        ]
        .map(|r| self.mat(r));
        let place = self.place.clone();
        let fine = self.q != Quality::Blockout;
        let h = self.size[2];
        let rect = sides.rect();
        let [a, b, c, e] = rect;
        let [w, l] = [b - a, e - c];
        // Rooms at a side at least as high as this one, and the lowest of them.
        let beside = |k: usize| {
            let list = place.near[k].iter().filter(|n| n.1 > h - 0.4);
            list.fold((0., f64::INFINITY), |(sum, low), n| {
                (sum + n.0[1] - n.0[0], f64::min(low, n.1))
            })
        };
        let mut slopes = [false, true, false, true];
        let mut pitch = PITCH;
        let mut span = 0.5 * w;
        if self.roof == "pitched" {
            let rise = (0.3 * self.size[0]).min(0.26 * h).max(0.3);
            pitch = rise / sides.out;
        } else {
            // Against one higher wall the whole roof leans.
            let lean = |k: usize| {
                let (sum, low) = beside(k);
                let most = (low - base - 0.1) / w;
                (sum > 0.7 * l && most > 0.3).then_some(most)
            };
            for (k, other) in [(1, 3), (3, 1)] {
                if let Some(most) = lean(k).filter(|_| beside(other).0 < 0.1) {
                    slopes[k] = false;
                    pitch = pitch.min(most);
                    span = w;
                }
            }
            for k in [0, 2] {
                let (sum, low) = beside(k);
                slopes[k] = sum > 0. && low < base + pitch * span + 0.1;
            }
        }
        let over = [0, 1, 2, 3].map(|k| {
            let free = beside(k).0 == 0.;
            match (free, k % 2 == 0) {
                _ if self.roof == "pitched" && k % 2 == 1 => {
                    (0.03 * self.size[0] + 0.15).min(self.overhang) + 0.05
                }
                (false, _) => 0.,
                (_, true) if !place.caps[k / 2] => 0.,
                (_, true) => 0.3,
                _ => 0.45_f64.min(0.09 * w + 0.1),
            }
        });
        let roof = Roof {
            rect,
            base,
            pitch,
            slopes,
            over,
        };
        d.trim += &roof.tiles(&tile, &timber, 0.38, 0.03);
        d.trim += &roof.caps(&tile, 0.1);
        for k in 0..4 {
            if slopes[k] {
                if over[k] > 0.2 && fine {
                    // Rafters carry the eaves.
                    let [p, q] = sides.range(k);
                    let n = ((q - p) / 0.7).round().max(1.) as usize;
                    let y = over[k] - 0.05;
                    for i in 0..n {
                        let s = p + (q - p) * (i as f64 + 0.5) / n as f64;
                        let line = [
                            [-0.02, base],
                            [y, base - pitch * y],
                            [y, base - pitch * y - 0.09],
                            [-0.02, base - 0.16],
                        ];
                        d.trim += &sides.bar(&bark, k, [s - 0.045, s + 0.045], &line);
                    }
                    let y = [over[k] - 0.02, over[k] + 0.03];
                    let z = base - pitch * over[k];
                    d.trim += &sides.block(
                        &bark,
                        k,
                        [
                            p - over[(k + 1) % 4].min(0.3),
                            q + over[(k + 3) % 4].min(0.3),
                        ],
                        y,
                        [z - 0.1, z + 0.05],
                    );
                }
                continue;
            }
            if k % 2 == 0 && !place.caps[k / 2] {
                continue;
            }
            let line = roof.upright(k, foot - 0.05);
            if line.len() < 3 {
                continue;
            }
            let t = self.thick;
            let plan: Vec<_> = line.iter().map(|[v, z]| (*v, *z)).collect();
            let ring = |y: f64| -> Vec<[f64; 3]> {
                plan.iter()
                    .map(|(v, z)| match k {
                        0 => [*v, c - y, *z],
                        1 => [b + y, *v, *z],
                        2 => [*v, e + y, *z],
                        _ => [a - y, *v, *z],
                    })
                    .collect()
            };
            // It stands on the wall and closes the attic.
            let front = if beside(k).0 > 0. { -0.004 } else { 0. };
            d.solid += &loft(&wall, &[ring(-0.8 * t), ring(front)]);
            if front < 0. || !fine {
                continue;
            }
            let [from, to] = if k % 2 == 0 { [a, b] } else { [c, e] };
            let long = to - from;
            let peak = plan.iter().map(|p| p.1).fold(0., f64::max);
            let view: Vec<_> = plan
                .iter()
                .map(|(v, z)| [if k < 2 { v - from } else { to - v }, *z])
                .collect();
            // The stones stay a little inside of the slopes.
            let mid = [0.5 * long, foot + 0.3 * (peak - foot)];
            let edges: Vec<_> = (1..view.len())
                .map(|i| {
                    let (p, q) = (view[i], view[(i + 1) % view.len()]);
                    let n =
                        [p[1] - q[1], q[0] - p[0]].map(|v| v / (p[0] - q[0]).hypot(p[1] - q[1]));
                    let far = -(n[0] * p[0] + n[1] * p[1]);
                    let k = (n[0] * mid[0] + n[1] * mid[1] + far).signum();
                    [k * n[0], k * n[1], k * far - 0.02]
                })
                .filter(|e| e[0].abs() < 0.999)
                .collect();
            let tall = peak - base;
            // A window for the attic.
            let attic = (tall > 1.7 && slopes[1] && slopes[3]).then(|| {
                let size = (0.42 * tall).clamp(0.8, 1.7);
                Hole::new(
                    "round",
                    0.5 * long,
                    0.62 * size,
                    base + 0.12 * tall,
                    base + 0.12 * tall + size,
                )
            });
            let field = self.field(h);
            let cut = attic.map(|o| (o, 0.1));
            let stones = self.rubble(&field, long, [foot - 0.02, peak], cut, &edges);
            let whole = [0., long].map(|v| v + sides.range(k)[0]);
            d.trim += &sides.lay(&stones, k, whole, RELIEF);
            if let Some(o) = attic {
                let mut s = self.surround(&trim, o, 0.13, [-RELIEF - 0.035, 0.03]);
                s += &plate(&dark, &o.path(12, 0.), [-0.02, 0.02]);
                s += &self.frame(&sash, o, -0.05, 0.06, [-0.05, 0.]);
                s += &self.bars(&sash, o, [2, 3], 0.03, [-0.045, -0.005]);
                let a = o.half + 0.2;
                s += &block(
                    &trim,
                    [o.mid - a, -0.16, o.sill - 0.1],
                    [o.mid + a, 0.02, o.sill],
                );
                d.trim += &sides.lay(&s, k, whole, 0.);
            }
            // Boards along the edge of the roof.
            for (i, p) in view.iter().enumerate().skip(1) {
                let q = view[(i + 1) % view.len()];
                if (p[0] - q[0]).abs() < 0.05 || p[1].max(q[1]) <= foot {
                    continue;
                }
                let run = (q[0] - p[0]).hypot(q[1] - p[1]);
                let past = |p: [f64; 2], q: [f64; 2], more: f64| {
                    let k = more / run;
                    [p[0] - k * (q[0] - p[0]), p[1] - k * (q[1] - p[1])]
                };
                // Down to the end of the eaves, up to the ridge.
                let more = |[x, z]: [f64; 2]| {
                    let side = if x < 0.5 * long { k + 3 } else { k + 1 };
                    let low = z < peak - 0.05;
                    if low {
                        over[side % 4] * (1. + pitch * pitch).sqrt()
                    } else {
                        0.
                    }
                };
                let (a, b) = (past(*p, q, more(*p)), past(q, *p, more(q)));
                let y = [-over[k] - 0.03, -over[k] + 0.03];
                let ring = |[x, z]: [f64; 2]| {
                    vec![
                        [x, y[0], z - 0.2],
                        [x, y[1], z - 0.2],
                        [x, y[1], z + 0.02],
                        [x, y[0], z + 0.02],
                    ]
                };
                d.trim += &sides.lay(&loft(&bark, &[ring(a), ring(b)]), k, whole, 0.);
            }
        }
        if !fine || place.passage || w * l < 20. {
            return;
        }
        // Chimneys beside the ridge.
        let top = roof.top();
        let small = [0.62, 0.9];
        let both = l > 14.;
        for (k, on) in [(1., true), (-1., both)] {
            if on {
                let x = if span > 0.6 * w {
                    if slopes[1] { a + 0.3 * w } else { b - 0.3 * w }
                } else {
                    0.5 * (a + b) + 0.42 * k
                };
                let y = 0.5 * (c + e) + k * (0.5 * l - 0.22 * l.min(9.));
                let low = roof.at([x, y]) - 0.5;
                let mats = ["HouseDark", "Trim", "HouseTile"].map(|r| self.mat(r));
                let [stone, cap, pot] = [&mats[0], &mats[1], &mats[2]];
                d.trim += &self.chimney([stone, cap, pot], [x, y], [low, top + 0.85], small);
            }
        }
    }
}
