//! Slender trunks of fused stems that part into curved ribs like the crown of
//! a tree, tall openings with flowing tracery, vines in relief on pale walls,
//! a floor of leaf-shaped slabs and lamps like seed pods.
use super::openings::Hooks;
use super::*;
mod outside;

pub(super) const STYLE: Style = Style {
    name: "elven",
    prefix: "ThElven",
    arch: "pointed",
    roof: "vault",
    windows: "tall",
    bay: 0.28,
    columns: 9.,
    thick: [0.04, 0.36, 2.4],
    lamp: ("fff3dc", 0.79),
    materials: r#"mat ThElvenWall b8c2b8 detail=marble contrast=.25 rough=.7 smooth=34
mat ThElvenTrim ccccc1 detail=marble contrast=.25 rough=.55 smooth=50
mat ThElvenColumn caccc1 detail=marble contrast=.3 edges=.2 rough=.5 smooth=60
mat ThElvenShell 98aea2 detail=marble contrast=.25 rough=.75 smooth=40
mat ThElvenFloor d2d6cb detail=marble contrast=.35 rough=.26 smooth=30
mat ThElvenInlay a2b4a3 detail=marble contrast=.35 rough=.24 smooth=30
mat ThElvenLeaf 7d9469 detail=foliage frequency=3 contrast=.3 bump=.05 rough=.6 smooth=60
mat ThElvenGold d6c48c detail=metal bump=.2 rough=.34 metal=.85 smooth=40
mat ThElvenLight ffe0a0 glow=1.8,1.35,.45 rough=.4
mat ThElvenFront d9d4c1 detail=plaster contrast=.3 age=.2 rough=.8 smooth=34
mat ThElvenTile 5b7a69 detail=hewn bump=.3 edges=.2 rough=.6 smooth=24
mat ThElvenMoss 72906f detail=hewn bump=.3 edges=.2 rough=.6 smooth=24"#,
    hooks: Hooks {
        doorway: Some(|k, s| k.elven_doorway(s)),
        facade: Some(|k, s| k.elven_facade(s)),
        corner: Some(|k, s| k.elven_corner(s)),
        eaves: Some(|k, s| k.elven_eaves(s)),
        gable: Some(|k, s| k.elven_gable(s)),
        roof: Some(|k, s| k.elven_cover(s)),
        rail: Some(|k, long| k.elven_banister(long)),
        side: Some(|k, d| k.elven_side(d)),
        ..Hooks::NONE
    },
};

type Point = [f64; 3];
/// The way into the wall behind a relief.
const WALL: Point = [0., 1., 0.];

fn mix(a: Point, b: Point, t: f64) -> Point {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}
/// A round stem through points with their radius.
fn stem(mat: &str, line: &[(Point, f64)], sides: usize) -> String {
    let line: Vec<_> = line
        .iter()
        .map(|(p, r)| format!("{},{}", show(*p), neat(*r)))
        .collect();
    format!("  tube {mat} {} steps=1 sides={sides}\n", line.join(" "))
}
/// A stem in relief: round towards the room, with a flat side towards the wall,
/// which lies in the direction `back`. The line must not run along `back`.
fn relief(mat: &str, line: &[(Point, f64)], sides: usize, back: Point) -> String {
    let cross = |a: Point, b: Point| -> Point {
        let v: Point = std::array::from_fn(|k| {
            let (m, n) = ((k + 1) % 3, (k + 2) % 3);
            a[m] * b[n] - a[n] * b[m]
        });
        let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-9);
        v.map(|x| x / l)
    };
    let last = line.len() - 1;
    // As many corners as a whole stem has on its visible part.
    let count = (0.55 * sides as f64).round() as usize;
    let ring = |i: usize| {
        let (p, q) = (line[i.saturating_sub(1)].0, line[(i + 1).min(last)].0);
        let ahead: Point = std::array::from_fn(|k| q[k] - p[k]);
        let side = cross(ahead, back);
        let out = cross(ahead, side);
        let (at, r) = line[i];
        let corner = |k: usize| -> Point {
            let share = k as f64 / count as f64;
            let (b, a) = libm::sincos(std::f64::consts::PI * (1.16 * share - 0.08));
            std::array::from_fn(|j| at[j] + r * (a * side[j] + b * out[j]))
        };
        (0..=count).map(corner).collect::<Vec<_>>()
    };
    let rings: Vec<_> = (0..=last).map(ring).collect();
    // In a sharp bend the rings would cross each other.
    let ahead = |i: usize| {
        let go = |a: Point, b: Point| -> Point { std::array::from_fn(|k| b[k] - a[k]) };
        let way = go(line[i].0, line[i + 1].0);
        let long = way.iter().map(|x| x * x).sum::<f64>();
        let mut pairs = rings[i].iter().zip(&rings[i + 1]);
        pairs.all(|(a, b)| {
            let step = go(*a, *b);
            step.iter().zip(way).map(|(a, b)| a * b).sum::<f64>() > 0.1 * long
        })
    };
    if !(0..last).all(ahead) {
        return stem(mat, line, sides);
    }
    let rings: Vec<_> = rings
        .iter()
        .map(|r| r.iter().map(|p| show(*p)).collect::<Vec<_>>().join("|"))
        .collect();
    format!("  loft {mat} {}\n", rings.join(" "))
}
/// A soft curve that leaves `a` along `u` and arrives at `b` along `v`.
fn sway(a: Point, u: Point, b: Point, v: Point, n: usize) -> Vec<Point> {
    (0..=n)
        .map(|i| {
            let t = i as f64 / n as f64;
            let (q, s) = (t * t, t * t * t);
            std::array::from_fn(|k| {
                a[k] * (2. * s - 3. * q + 1.)
                    + u[k] * (s - 2. * q + t)
                    + b[k] * (3. * q - 2. * s)
                    + v[k] * (s - q)
            })
        })
        .collect()
}
/// A folded leaf along a curve, with `across` for its width. Its midrib
/// stands out on the side where a leaf that bends over has its back.
fn blade(mat: &str, line: &[Point], across: Point, width: f64) -> String {
    let n = line.len() - 1;
    let rings: Vec<_> = (0..=n)
        .map(|i| {
            let t = i as f64 / n as f64;
            // Widest below the middle, then a long tip.
            let w = width * (0.14 + 1.6 * t * (1. - t) * (2.1 - 1.3 * t)) * (1. - 0.9 * t * t * t);
            let (p, q) = (line[i.saturating_sub(1)], line[(i + 1).min(n)]);
            let d: Point = std::array::from_fn(|k| q[k] - p[k]);
            let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-9);
            let up: Point = std::array::from_fn(|k| {
                let (m, n) = ((k + 1) % 3, (k + 2) % 3);
                (across[m] * d[n] - across[n] * d[m]) / l
            });
            // Small leaves need more decimals than a wall.
            let edge = [[-0.5, 0.], [0., 0.16], [0.5, 0.], [0., -0.05]];
            // The fold on the back of a small leaf is too fine to be seen.
            let edge = &edge[..if width < 0.25 { 3 } else { 4 }];
            let edge = edge.iter().map(|[a, b]| {
                show(std::array::from_fn(|k| {
                    line[i][k] + across[k] * a * w + up[k] * b * w
                }))
            });
            edge.collect::<Vec<_>>().join("|")
        })
        .collect();
    format!("  loft {mat} {}\n", rings.join(" "))
}
/// Leaves on alternate sides of a stem, in the plane across `normal`.
fn foliage(mat: &str, line: &[Point], normal: Point, size: f64, n: usize) -> String {
    let last = line.len() - 1;
    (0..n)
        .map(|i| {
            let v = (i as f64 + 1.) / n as f64 * last as f64;
            let k = (v as usize).min(last - 1);
            let (a, b) = (line[k], line[k + 1]);
            let p = mix(a, b, v - k as f64);
            let d: Point = std::array::from_fn(|j| b[j] - a[j]);
            let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-9);
            // The last leaf continues the stem.
            let side = if i + 1 == n {
                0.
            } else if i % 2 == 0 {
                1.
            } else {
                -1.
            };
            let tip: Point = std::array::from_fn(|j| {
                let (m, n) = ((j + 1) % 3, (j + 2) % 3);
                let out = (normal[m] * d[n] - normal[n] * d[m]) / l;
                p[j] + size * (0.72 * d[j] / l + 0.68 * side * out + 0.12 * normal[j])
            });
            format!(
                "  leaf {mat} {} {} {} normal={}\n",
                show(p),
                show(tip),
                neat(0.42 * size),
                show(normal)
            )
        })
        .collect()
}
/// Length of the line between two neighbours.
fn long(p: &[[f64; 2]]) -> f64 {
    let [x, z] = [0, 1].map(|k| p[1][k] - p[0][k]);
    (x * x + z * z).sqrt()
}
/// Points at equal distances along a line.
fn even(line: &[[f64; 2]], n: usize) -> Vec<[f64; 2]> {
    let all: f64 = line.windows(2).map(long).sum();
    let (mut k, mut before) = (0, 0.);
    (0..=n)
        .map(|i| {
            let at = all * i as f64 / n as f64;
            while k + 2 < line.len() && before + long(&line[k..k + 2]) < at {
                before += long(&line[k..k + 2]);
                k += 1;
            }
            let t = ((at - before) / long(&line[k..k + 2])).clamp(0., 1.);
            [0, 1].map(|j| line[k][j] + (line[k + 1][j] - line[k][j]) * t)
        })
        .collect()
}

/// The opening of a splayed wall at a share of its depth.
fn seat(o: Hole, splay: f64, deep: f64) -> Hole {
    let k = splay * (1. - deep);
    let [spring, rise] = if o.rise > 0. {
        [o.spring, o.rise + k]
    } else {
        [o.spring + k, 0.]
    };
    Hole {
        half: o.half + k,
        sill: o.sill - k.min(0.6 * o.sill),
        spring,
        rise,
        ..o
    }
}

/// Height of the arch of an opening at a distance from its middle.
fn arch(o: Hole, x: f64) -> f64 {
    let end = o.point / (1. + o.point);
    let c = (x / o.half + o.point) / (1. + o.point);
    o.spring + o.rise * ((1. - c * c).max(0.) / (1. - end * end)).sqrt()
}

/// Sizes that several parts of the hall share.
#[derive(Clone, Copy)]
struct Grove {
    /// Radius of a trunk, and of the stems on the walls.
    trunk: f64,
    post: f64,
    /// Where trunks and wall stems part into ribs.
    fork: f64,
    low: f64,
    /// From the middle to the stems whose ribs cross the hall.
    reach: f64,
}

impl Kit<'_> {
    pub(super) fn elven(&mut self) {
        // Ten rooms and their roofs have to fit into one world.
        if self.housed() && self.q == Quality::Hero {
            self.q = Quality::Standard;
        }
        let [width, _, height] = self.size;
        let (t, half) = (self.thick, self.half);
        let [wall, trim, shell] = ["Wall", "Trim", "Shell"].map(|r| self.mat(r));
        let depth = (0.025 * width).clamp(0.12, 0.7).min(0.08 * height);
        if self.columns > 0 {
            // People also pass between the columns of the lowest rooms.
            self.rise = self.rise.min((height - 1.95) / 0.62);
            self.top = height - self.rise;
        }
        match self.roof {
            "beams" => {
                self.top = height + depth;
                self.ceiling = self.top;
            }
            "pitched" => {
                self.top = height + 0.5 * depth;
                self.ceiling = self.top + (0.34 * width).min(0.3 * height).max(0.35);
            }
            _ => {}
        }
        let crown = if self.columns > 0 {
            self.elven_sky(self.aisle)
        } else {
            self.top.min(height)
        };
        let trunk = (0.03 * crown)
            .min(0.1 * self.bay)
            .min(0.5 * t)
            .clamp((0.0012 * height).max(0.07), 0.03 * width.max(8.));
        let reach = if self.columns > 0 {
            self.aisle
        } else {
            half[0]
        };
        let fork = |z: f64| (0.54 * z).max(z - 1.6 * reach.max(0.5 * self.bay));
        let g = Grove {
            trunk,
            post: if self.columns > 0 { 0.5 } else { 0.7 } * trunk,
            fork: fork(crown),
            low: fork(self.top.min(height)),
            reach,
        };
        self.elven_walls(g);
        self.elven_ends(g);
        self.slab(&trim);
        self.elven_floor();
        if self.columns > 0 {
            self.elven_trunk(g);
        }
        self.elven_ribs(g);
        self.elven_canopy(g);
        match self.roof {
            "vault" | "pitched" => self.elven_shell(&shell),
            "beams" => self.elven_net(&shell, &trim),
            "flat" => self.lid(&wall),
            _ => self.elven_crest(&trim),
        }
        let body = self.elven_pods();
        self.fixtures(&body);
    }

    /// Lower side of the ceiling over a point across the hall.
    fn elven_sky(&self, x: f64) -> f64 {
        let u = (x.abs() / self.half[0]).min(1.);
        match self.roof {
            "vault" => {
                let p = if self.arch == "pointed" { 0.35 } else { 0. };
                let (c, end) = ((u + p) / (1. + p), p / (1. + p));
                self.top + self.rise * ((1. - c * c) / (1. - end * end)).sqrt()
            }
            "pitched" => {
                // The slopes swing up towards the ridge.
                let s = 1. - x.abs() / (self.half[0] + self.thick);
                self.top + (self.ceiling - self.top) * s * (0.62 + 0.38 * s)
            }
            "beams" => self.top,
            _ => self.size[2],
        }
    }
    /// How far a rib has come across and up after a share of its way. Two of
    /// them together form the arch that the script asks for.
    fn elven_bend(&self, t: f64) -> [f64; 2] {
        let p: f64 = if self.arch == "pointed" { 0.6 } else { 0. };
        let end = (p / (1. + p)).acos();
        let (s, c) = libm::sincos(t * end);
        if self.arch == "flat" {
            [1. - c.max(0.).sqrt(), s.sqrt()]
        } else {
            [(1. + p) * (1. - c), s / end.sin()]
        }
    }
    /// A rib from a fork to the ceiling above (x, y).
    fn elven_rib(&self, a: Point, to: [f64; 2], r: [f64; 2]) -> Vec<(Point, f64)> {
        self.elven_bow(a, to, r, self.q.pick(4, 8, 14))
    }
    fn elven_bow(&self, a: Point, [x, y]: [f64; 2], r: [f64; 2], n: usize) -> Vec<(Point, f64)> {
        let top = self.elven_sky(x) - 0.5 * r[1];
        (0..=n)
            .map(|i| {
                let t = i as f64 / n as f64;
                let [h, v] = self.elven_bend(t);
                let at = [a[0] + (x - a[0]) * h, a[1] + (y - a[1]) * h];
                let thick = r[0] + (r[1] - r[0]) * t;
                let z = (a[2] + (top - a[2]) * v).min(self.elven_sky(at[0]) - 0.5 * thick);
                ([at[0], at[1], z], thick)
            })
            .collect()
    }

    /// Side walls: windows between stems, vines in relief, foot and frieze.
    fn elven_walls(&mut self, g: Grove) {
        let [wall, trim, column, shell, leaf] =
            ["Wall", "Trim", "Column", "Shell", "Leaf"].map(|r| self.mat(r));
        let (bay, t, top) = (self.bay, self.thick, self.top);
        let free = top.min(self.size[2]);
        let fine = self.q != Quality::Blockout;
        let hole = self.window(0.4 * bay, 0.12, 0.88);
        // Without windows the same tracery lies in front of a green panel.
        let blind = (hole.is_none() && fine).then(|| {
            let sill = (0.14 * free).clamp(0.3, 2.6);
            Hole::new(self.arch, 0.5 * bay, 0.4 * bay, sill, 0.88 * free)
        });
        let over = hole.map_or(top, |h| top - h.top());
        let splay = (0.35 * t).min(0.04 * bay).min(0.5 * over);
        let inner = 0.45 * t;
        let mut body = self.wall(&wall, bay, top, [0., t], hole, splay);
        if let Some(o) = blind {
            body = self.wall(&wall, bay, top, [0., inner], Some(o), 0.)
                + &block(&shell, [0., inner, 0.], [bay, t, top]);
        }
        self.model("Bay", true, &body);
        self.sides("Bay");

        let foot = (0.07 * free).clamp(0.16, 0.9);
        let mut s = self.elven_foot(&trim, [0., bay], foot);
        let rim = (0.02 * bay).clamp(0.025, 0.12);
        if let Some(o) = hole.or(blind).filter(|_| fine) {
            let off = if hole.is_some() { splay } else { 0. } + 1.3 * rim;
            s += &self.elven_braid([&trim, &trim], o, off, foot, [rim, -0.3 * rim]);
            let (seat, y) = if hole.is_some() {
                (seat(o, splay, 0.62), 0.62 * t)
            } else {
                (o, inner - 0.5 * rim)
            };
            s += &self.elven_tracery([&trim, &leaf], seat, [0.68 * rim, y], hole.is_none());
            // Below a high window there is room for a green panel.
            if self.windows == "high" {
                let below = Hole::new(
                    self.arch,
                    o.mid,
                    2. * o.half,
                    0.95 * foot,
                    o.sill - splay - 0.03 * free,
                );
                s += &self.elven_panel([&shell, &trim, &leaf], below, rim);
            }
            // Vines climb between the frame and the stems of the wall.
            let a = 2.2 * g.post;
            let b = o.mid - o.half - off - 1.4 * rim;
            if b - a > 0.12 {
                for side in [-1., 1.] {
                    let x = 0.5 * bay + side * (0.5 * bay - 0.5 * (a + b));
                    let wide = (0.4 * (b - a)).min(0.12 * free);
                    let high = o.spring.max(0.6 * free);
                    s += &self.elven_vine([&column, &leaf], x, wide, side, [0.9 * foot, high]);
                }
            }
        }
        self.model("Face", false, &s);
        self.sides("Face");
        if fine {
            let body = self.elven_frieze([&trim, &leaf], bay, free);
            self.model("Frieze", false, &body);
            self.sides("Frieze");
        }
        if let Some(o) = hole.filter(|_| self.glass) {
            // Even the thinnest twigs lie in front of the glass.
            let body = self.pane(seat(o, splay, 0.62), 0.62 * t + 0.1 * rim);
            self.model("Glass", false, &body);
            self.sides("Glass");
        }
    }
    /// A row of small leaves below the upper edge of a wall.
    fn elven_frieze(&self, [trim, leaf]: [&str; 2], l: f64, z: f64) -> String {
        let h = (0.05 * z).clamp(0.08, 0.7);
        let n = (l / (0.62 * h)).round().clamp(4., 90.);
        let step = l / n;
        let mut s = String::new();
        for (at, r) in [(z - 1.5 * h, 0.1), (z - 0.1 * h, 0.13)] {
            let r = r * h;
            s += &relief(trim, &[([0., 0., at], r), ([l, 0., at], r)], 8, WALL);
        }
        for (mat, x, tall, wide) in [(trim, 0.5, 1.2, 0.8), (leaf, 1., 0.95, 0.5)] {
            let n = if x == 1. { n - 1. } else { n };
            s += &format!(
                "  leaf {mat} {} {} {} normal=0,-1,0 repeat={n} by={}\n",
                show([x * step, -0.02 * h, z - 1.45 * h]),
                show([x * step, -0.16 * h, z - 1.45 * h + tall * h]),
                neat(wide * step),
                show([step, 0., 0.])
            );
        }
        s
    }
    /// A soft moulding along the foot of a wall.
    fn elven_foot(&self, mat: &str, [a, b]: [f64; 2], h: f64) -> String {
        let d = 0.28 * h;
        let line = [
            [1., 0.],
            [1., 0.3],
            [0.93, 0.42],
            [0.62, 0.56],
            [0.32, 0.7],
            [0.22, 0.84],
            [0.27, 0.93],
            [0.18, 1.],
        ];
        let rings = line.map(|[k, z]| {
            let (y, z) = (-k * d, if z == 0. { -0.01 } else { z * h });
            vec![[a, y, z], [b, y, z], [b, 0.02, z], [a, 0.02, z]]
        });
        loft(mat, &rings)
    }
    /// Two stems that grow out of the floor in front of the wall's `foot` and
    /// wind around each other along an opening.
    fn elven_braid(
        &self,
        mats: [&str; 2],
        o: Hole,
        off: f64,
        foot: f64,
        [r, y]: [f64; 2],
    ) -> String {
        let path = Hole { sill: 0., ..o }.path(24, off);
        let turns = (path.windows(2).map(long).sum::<f64>() / (13. * r))
            .round()
            .clamp(2., 40.);
        let n = turns as usize * self.q.pick(4, 8, 12);
        let line = even(&path, n);
        let mut s = String::new();
        for (k, mat) in mats.into_iter().enumerate() {
            let way: Vec<_> = (0..=n)
                .map(|i| {
                    let (a, b) = (line[i.saturating_sub(1)], line[(i + 1).min(n)]);
                    let d = [b[0] - a[0], b[1] - a[1]];
                    let l = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1e-6);
                    let angle =
                        std::f64::consts::PI * (2. * turns * i as f64 / n as f64 + k as f64);
                    let (p, q) = libm::sincos(angle);
                    let [x, z] = line[i];
                    let root = (1. - z / (1.5 * foot)).max(0.);
                    let point = [
                        x - d[1] / l * 0.62 * r * p,
                        y - 0.5 * r * q - 0.32 * foot * root,
                        (z + d[0] / l * 0.62 * r * p).max(-0.01),
                    ];
                    (point, 0.6 * r * (1. + 0.5 * root * root))
                })
                .collect();
            s += &relief(mat, &way, self.q.pick(5, 7, 10), WALL);
        }
        s
    }
    /// Slender trees side by side in an opening. Every trunk and branch ends
    /// as a twig with a leaf below the arch, because a stem that runs into the
    /// slanted wall looks cut off. High windows get more branches, wide ones
    /// more trees.
    fn elven_tracery(
        &self,
        [mat, leaf]: [&str; 2],
        o: Hole,
        [r, y]: [f64; 2],
        blind: bool,
    ) -> String {
        let tall = o.top() - o.sill;
        let trees = (2. * o.half / (0.62 * tall)).round().clamp(1., 6.);
        let wide = 2. * o.half / trees;
        // The share of the height that a branch needs on its way out.
        let way = (1.05 * wide / tall).min(0.62);
        let tiers = ((0.86 - way) / (0.8 * way)).round().clamp(1., 9.);
        // Many branches carry one leaf each, so that a wall stays light.
        let leaves = if trees * (tiers + 1.) > 10. { 1 } else { 3 };
        let n = self.q.pick(5, 10, 16);
        let sides = self.q.pick(5, 7, 10);
        let size = 0.11 * wide;
        // Leaves need room below a sloping arch.
        let free = |x: f64| arch(o, (x - o.mid).abs() + 0.6 * size) - size;
        let draw = |line: &[(Point, f64)]| {
            if blind {
                relief(mat, line, sides, WALL)
            } else {
                stem(mat, line, sides)
            }
        };
        let mut s = String::new();
        for tree in 0..trees as usize {
            let x = o.mid - o.half + (tree as f64 + 0.5) * wide;
            let high = free(x) - o.sill;
            let thick = |v: f64| r * (1.15 - v);
            let line: Vec<_> = (0..=n)
                .map(|i| {
                    let v = i as f64 / n as f64;
                    // A splayed sill lies lower on the side of the room.
                    let z = if i == 0 { -0.4 * r } else { v * high };
                    ([x, y, o.sill + z], thick(v))
                })
                .collect();
            s += &draw(&line);
            let line: Vec<_> = line[n - 1..].iter().map(|p| p.0).collect();
            s += &foliage(leaf, &line, [0., -1., 0.], size, 1);
            for tier in 0..=tiers as usize {
                let from = 0.14 + (0.86 - way) * tier as f64 / tiers;
                let low = o.sill + from * high;
                for side in [-1., 1.] {
                    // The last two stay close to the trunk below the arch.
                    let (to, up) = if tier == tiers as usize {
                        let to = x + side * 0.25 * wide;
                        (to, free(to).min(o.sill + 0.97 * high))
                    } else {
                        let up = low + 0.92 * way * high;
                        let edge = o.reach(up + 0.6 * size, 0.) - 0.9 * size;
                        let to = (o.mid - edge).max((o.mid + edge).min(x + side * 0.39 * wide));
                        (to, up)
                    };
                    // No room for a twig under the end of an arch.
                    if side * (to - x) < 0.12 * wide || up < low + 0.1 * high {
                        continue;
                    }
                    let line: Vec<_> = (0..=n)
                        .map(|i| {
                            let t = i as f64 / n as f64;
                            let out = t * t * (2.3 - 1.3 * t);
                            let at = [x + (to - x) * out, y, low + (up - low) * t];
                            (at, 0.85 * thick(from) * (1. - 0.84 * t))
                        })
                        .collect();
                    s += &draw(&line);
                    let line: Vec<_> = line[n / 3..].iter().map(|p| p.0).collect();
                    s += &foliage(leaf, &line, [0., -1., 0.], size, self.few(leaves));
                }
            }
        }
        s
    }
    /// A climbing vine in relief with leaves on both sides.
    fn elven_vine(
        &self,
        [mat, leaf]: [&str; 2],
        x: f64,
        wide: f64,
        side: f64,
        z: [f64; 2],
    ) -> String {
        let r = (0.09 * wide).clamp(0.01, 0.08);
        let tall = z[1] - z[0];
        let waves = (tall / (5. * wide)).round().clamp(1., 6.);
        let n = waves as usize * self.q.pick(4, 10, 16);
        let line: Vec<_> = (0..=n)
            .map(|i| {
                let v = i as f64 / n as f64;
                let c = (std::f64::consts::TAU * waves * v).sin();
                let k = 0.5 * wide * (1. - 0.4 * v);
                let at = [x + side * k * c, -0.1 * r, z[0] + v * tall];
                (at, r * (1. - 0.6 * v))
            })
            .collect();
        let way: Vec<_> = line.iter().map(|p| p.0).collect();
        let count = 6 * waves as usize + 1;
        relief(mat, &line, self.q.pick(5, 7, 10), WALL)
            + &foliage(leaf, &way, [0., -1., 0.], 0.62 * wide, self.few(count))
    }
    /// Stems that rise from one point and bend over like a fountain.
    fn elven_spray(
        &self,
        [mat, leaf]: [&str; 2],
        at: [f64; 2],
        [wide, tall]: [f64; 2],
        r: f64,
    ) -> String {
        let arms = self.q.pick(2, 4, 5);
        let n = self.q.pick(6, 12, 20);
        let [x, z] = at;
        let mut s = String::new();
        for side in [-1., 1.] {
            for i in 0..arms {
                let k = i as f64 / (arms - 1) as f64;
                let (up, out) = libm::sincos(std::f64::consts::FRAC_PI_2 * (0.16 + 0.74 * k));
                let end = [x + side * wide * out, 0., z + tall * up];
                let way = sway(
                    [x + side * 0.7 * r * (1. - k), 0., z],
                    [side * 0.1 * wide * out, 0., tall * (0.9 + 0.5 * up)],
                    end,
                    [
                        side * 0.9 * wide * (0.35 + out),
                        0.,
                        -0.7 * tall * (1.1 - up),
                    ],
                    n,
                );
                let line: Vec<_> = way
                    .iter()
                    .enumerate()
                    .map(|(j, p)| (*p, r * (1. - 0.72 * j as f64 / n as f64)))
                    .collect();
                s += &relief(mat, &line, self.q.pick(5, 7, 10), WALL);
                let size = 0.06 * (wide + tall);
                s += &foliage(leaf, &way[n / 3..], [0., -1., 0.], size, self.few(9));
            }
        }
        s
    }

    /// Both ends: a portal, or a great window that opens like a tree.
    fn elven_ends(&mut self, g: Grove) {
        let [wall, trim, shell, leaf, gold] =
            ["Wall", "Trim", "Shell", "Leaf", "Gold"].map(|r| self.mat(r));
        let [width, _, height] = self.size;
        let (t, fine) = (self.thick, self.q != Quality::Blockout);
        let l = self.end_length();
        let high = self.ends_top();
        let mid = 0.5 * l;
        let mut gate = self.door(0.2, 1.3, 5., 1.9);
        gate.half = gate.half.min(0.38 * width);
        self.gate.set(Some(gate));
        let sill = if self.windows == "high" {
            0.48 * height
        } else {
            (0.13 * height).clamp(0.9, 3.)
        };
        // Wider ones would no longer count as a closed wall for `plan`.
        let wide = (0.28 * width).min(1.25 * (0.84 * height - sill));
        let view = Hole::new(self.arch, mid, wide, sill, 0.84 * height);
        self.view = (self.windows != "none").then_some(view);
        let gates = self.gates();
        let foot = (0.07 * self.top.min(height)).clamp(0.16, 0.9);
        let inner = 0.45 * t;
        let edges = [0.5 * t, l - 0.5 * t];
        for (part, faced, open) in [("Door", "Gate", true), ("End", "Back", false)] {
            if gates.iter().all(|a| *a != open) {
                continue;
            }
            let clear = open || self.windows != "none";
            let o = if open { gate } else { view };
            let body = if clear {
                self.wall(&wall, l, high, [0., t], Some(o), 0.)
            } else {
                self.wall(&wall, l, high, [0., inner], Some(o), 0.)
                    + &block(&shell, [0., inner, 0.], [l, t, high])
            };
            self.model(part, true, &body);
            let rim = (0.06 * o.half).clamp(0.045, 0.2);
            let mut s = String::new();
            if open {
                s += &self.elven_foot(&trim, [edges[0], o.mid - o.half], foot);
                s += &self.elven_foot(&trim, [o.mid + o.half, edges[1]], foot);
                s += &self.frame(&trim, o, -0.01, 1.3 * rim, [-0.05, t + 0.05]);
            } else {
                s += &self.elven_foot(&trim, edges, foot);
                s += &self.frame(&trim, o, -0.01, 1.1 * rim, [-0.04, 0.3 * t]);
            }
            if fine {
                let at = [rim, -0.05 - 0.3 * rim];
                s += &self.elven_braid([&trim, &gold], o, 1.6 * rim, foot, at);
                if !open {
                    let y = if clear { 0.5 * t } else { inner - 0.4 * rim };
                    s += &self.elven_tree([&trim, &leaf], o, [0.75 * rim, y], !clear);
                    if self.windows == "high" {
                        let top = o.sill - 0.03 * height;
                        let below = Hole::new(self.arch, mid, 2. * o.half, 0.95 * foot, top);
                        s += &self.elven_panel([&shell, &trim, &leaf], below, rim);
                    }
                }
                // Stems spread over the wall above the opening.
                let up = o.top() + 2.4 * rim;
                let room = 0.92 * self.elven_sky(0.).min(high) - up;
                if room > 0.08 * height {
                    let size = [(0.6 * g.reach).min(2.4 * room), room];
                    s += &self.elven_spray([&gold, &leaf], [mid, up], size, 0.6 * rim);
                }
            }
            self.model(faced, false, &s);
            for (near, _) in [true, false].into_iter().zip(gates).filter(|a| a.1 == open) {
                self.end(part, near);
                self.end(faced, near);
            }
        }
        if fine {
            let half = gates.map(|open| {
                let o = if open { gate } else { view };
                o.half + 3.6 * (0.06 * o.half).clamp(0.045, 0.2)
            });
            self.elven_flanks(g, half, foot);
        }
    }
    /// Blind windows on the end walls beside a door or window that covers
    /// `half` of the width, or vines where the wall is too narrow for them.
    fn elven_flanks(&mut self, g: Grove, half: [f64; 2], foot: f64) {
        let [trim, shell, column, leaf] = ["Trim", "Shell", "Column", "Leaf"].map(|r| self.mat(r));
        let end = self.half[0] - 2.4 * g.post;
        let aisle = self.columns > 0;
        let span = |i: usize| {
            if aisle {
                let [a, b] = [-2.2, 2.2].map(|k| self.aisle + k * g.trunk);
                vec![[half[i], a], [b, end]]
            } else {
                vec![[half[i], end]]
            }
        };
        let spans = [span(0), span(1)];
        // Without columns the ribs above leave more height in the middle.
        let tall = if aisle {
            0.86 * g.fork
        } else {
            let [a, b] = spans[0][0];
            let x = b - 0.3 * (b - a).min(0.5 * self.size[2]);
            let n = self.q.pick(4, 9, 16);
            let rib = self.elven_bow([g.reach, 0., g.fork], [0., 0.], [0.; 2], n);
            let under = rib.iter().rev().find(|(p, _)| p[0] >= x);
            0.8 * under.map_or(g.fork, |(p, _)| p[2])
        };
        let least = spans
            .iter()
            .flatten()
            .map(|[a, b]| b - a)
            .fold(f64::MAX, f64::min);
        let part = if least > 1. && tall > 2. {
            let wide = (0.52 * least).min(0.3 * tall);
            let o = Hole::new(self.arch, 0., wide, 0.95 * foot, tall);
            let body = self.elven_panel([&shell, &trim, &leaf], o, (0.02 * tall).min(0.1));
            self.model("Panel", false, &body)
        } else {
            let wide = (0.4 * least).min(0.12 * tall);
            let body = self.elven_vine([&column, &leaf], 0., wide, 1., [0.9 * foot, tall]);
            wide > 0.05 && self.model("Panel", false, &body)
        };
        if !part {
            return;
        }
        let y = self.half[1];
        for (spans, (y, yaw)) in spans.iter().zip([(-y, 180.), (y, 0.)]) {
            for [a, b] in spans {
                let n = ((b - a) / (0.62 * tall)).round().clamp(1., 9.);
                for i in 0..n as usize {
                    let x = a + (b - a) * (i as f64 + 0.5) / n;
                    for x in [-x, x] {
                        self.text += &self.site.put("Panel", x, y, yaw);
                    }
                }
            }
        }
    }
    /// A blind window: a green panel with a tree in relief.
    fn elven_panel(&self, [shell, trim, leaf]: [&str; 3], o: Hole, r: f64) -> String {
        let n = self.q.pick(6, 10, 16);
        plate(shell, &o.path(n, 0.), [-0.012, 0.02])
            + &self.frame(trim, o, -0.01, 1.5 * r, [-0.05, 0.02])
            + &self.elven_tracery([trim, leaf], o, [0.6 * r, -0.02], true)
    }
    /// Tracery of a wide window: stems rise together, part one by one and end
    /// as twigs along the frame.
    fn elven_tree(&self, [mat, leaf]: [&str; 2], o: Hole, [r, y]: [f64; 2], blind: bool) -> String {
        let tall = o.top() - o.sill;
        let count = self.q.pick(3, 5, 6);
        let n = self.q.pick(8, 20, 32);
        let size = 0.13 * o.half;
        let mut s = String::new();
        let ease = |v: f64| {
            let v = v.clamp(0., 1.);
            v * v * (1.7 - 0.7 * v)
        };
        for side in [-1., 1.] {
            for i in 0..count {
                let k = i as f64 / (count - 1) as f64;
                let (from, to) = (0.04 + 0.42 * k, 0.4 + 0.52 * k);
                // The last leaf needs room below the frame.
                let edge = o.reach(o.sill + to * tall + size, 0.) - size;
                let start = (0.16 * (1. - k) + 0.02) * o.half;
                let end = edge.max(start);
                let line: Vec<_> = (0..=n)
                    .map(|j| {
                        let v = to * j as f64 / n as f64;
                        let z = o.sill + v * tall;
                        let out = ease((v - from) / (to - from));
                        let x = o.mid + side * (start + (end - start) * out);
                        ([x, y, z], r * (1. - 0.3 * v) * (1. - 0.84 * out))
                    })
                    .collect();
                let sides = self.q.pick(5, 8, 12);
                s += &if blind {
                    relief(mat, &line, sides, WALL)
                } else {
                    stem(mat, &line, sides)
                };
                let way: Vec<_> = line[n / 2..].iter().map(|p| p.0).collect();
                s += &foliage(leaf, &way, [0., -1., 0.], size, self.few(4));
            }
        }
        s
    }

    /// Slabs like leaves, in two tones, with a fine pale seam between them.
    fn elven_floor(&mut self) {
        if self.q == Quality::Blockout {
            return;
        }
        let [floor, inlay, gold] = ["Floor", "Inlay", "Gold"].map(|r| self.mat(r));
        let (width, bay, half) = (self.size[0], self.bay, self.half[0]);
        let waves = (bay / (0.16 * width).clamp(0.9, 8.)).round().clamp(1., 3.) as usize;
        let long = bay / waves as f64;
        let across = 2 * (width / (0.54 * long)).round().clamp(2., 20.) as usize;
        let a = 0.5 * width / across as f64;
        let n = if self.housed() {
            self.few(5)
        } else {
            self.q.pick(4, 8, 12)
        };
        let seam = (0.018 * long).clamp(0.006, 0.03);
        // An opening for stairs lies on whole centimetres. No section of a
        // slab does, or a cut would run along it.
        let odd = |y: f64| {
            if y > 1e-6 && y < bay - 1e-6 {
                y + 0.0013
            } else {
                y
            }
        };
        let mut s = block(&gold, [-half, 0.002, -0.1], [half, bay - 0.002, -0.004]);
        for i in 0..=across {
            // Each second row of leaves starts half a leaf later.
            let mid = 2. * a * i as f64 - half;
            let mat = if i % 2 == 0 { &floor } else { &inlay };
            for k in 0..=waves {
                let shift = if i % 2 == 0 { 0. } else { -0.5 };
                let line: Vec<_> = (0..=2 * n)
                    .map(|j| {
                        let v = j as f64 / (2 * n) as f64;
                        let c = (std::f64::consts::TAU * v).cos();
                        let w = (a * (1. - c) - 0.5 * seam).max(0.002);
                        ((k as f64 + shift + v) * long, w)
                    })
                    .filter(|(y, _)| *y >= -1e-9 && *y <= bay + 1e-9)
                    .collect();
                if line.len() < 2 {
                    continue;
                }
                let rings: Vec<_> = line
                    .iter()
                    .map(|(y, w)| {
                        let y = &odd(*y);
                        let [p, q] = [mid - w, mid + w].map(|x| x.clamp(-half, half));
                        let q = q.max(p + 0.001);
                        // The lower side in the ground is only an edge.
                        vec![[p + 0.53 * (q - p), *y, -0.095], [q, *y, 0.], [p, *y, 0.]]
                    })
                    .collect();
                s += &loft(mat, &rings);
            }
        }
        // Along the way through the hall each slab holds a smaller leaf.
        for i in 0..=across {
            let mid = 2. * a * i as f64 - half;
            if mid.abs() > 0.13 * width + 0.01 {
                continue;
            }
            let (mat, shift) = if i % 2 == 0 {
                (&inlay, 0.)
            } else {
                (&floor, 0.5)
            };
            for k in 0..waves - i % 2 {
                let rings: Vec<_> = (0..=2 * n)
                    .map(|j| {
                        let v = j as f64 / (2 * n) as f64;
                        let c = (std::f64::consts::TAU * v).cos();
                        let w = (0.5 * a * (1. - c)).max(0.002);
                        let y = odd((k as f64 + shift + 0.2 + 0.6 * v) * long);
                        let [p, q] = [mid - w, mid + w];
                        vec![[mid + 0.06 * w, y, -0.095], [q, y, 0.004], [p, y, 0.004]]
                    })
                    .collect();
                s += &loft(mat, &rings);
            }
        }
        self.model("Paving", false, &s);
        self.bays("Paving", 0., 0.);
    }

    /// Eight stems grown together, with roots, turning on their way up.
    fn elven_trunk(&mut self, g: Grove) {
        let mat = self.mat("Column");
        let r = g.trunk;
        let k = 8;
        let count = k * self.q.pick(2, 6, 10);
        let turn = |z: f64| 0.75 * std::f64::consts::PI * (z / g.fork - 1.);
        let lobe = |phase: f64| (std::f64::consts::PI * k as f64 * phase).cos().abs();
        let ring = |z: f64, wide: f64, deep: f64| -> Vec<Point> {
            (0..count)
                .map(|i| {
                    let phase = i as f64 / count as f64;
                    let q = r * wide * (1. - deep * (1. - lobe(phase)));
                    let (b, a) = libm::sincos(std::f64::consts::TAU * phase + turn(z));
                    [a * q, b * q, z]
                })
                .collect()
        };
        // Width and depth of the grooves. The roots reach up to `foot`.
        let foot = 2.6 * r;
        let girth = |z: f64| {
            if z < foot {
                let v = (z / foot).max(0.);
                let e = (1. - v) * (1. - v);
                [1. + 0.9 * e * (1.2 - 0.2 * v), 0.17 + 0.3 * e]
            } else {
                let v = (z - foot) / (g.fork - foot);
                [1. - 0.42 * v * (1. - v) + 0.1 * v * v * v, 0.17]
            }
        };
        let [low, high] = [self.q.pick(2, 6, 10), self.q.pick(3, 11, 22)];
        let mut rings: Vec<_> = (0..=low + high)
            .map(|i| {
                let z = if i <= low {
                    foot * i as f64 / low as f64
                } else {
                    foot + (g.fork - foot) * (i - low) as f64 / high as f64
                };
                let [wide, deep] = girth(z);
                ring(if i == 0 { -0.01 } else { z }, wide, deep)
            })
            .collect();
        // Caps need a round edge.
        rings.insert(0, ring(-0.01, 0.7, 0.));
        rings.push(ring(g.fork, 0.7, 0.));
        self.model("Trunk", false, &loft(&mat, &rings));

        // People stop at a core of boxes inside the trunk. One box around it
        // would block the floor between the roots. The levels follow the
        // roots in equal steps, then the shaft beside and above a person.
        let steps = (r / 0.12).ceil().clamp(1., 8.);
        let mut levels: Vec<_> = (0..=steps as usize)
            .map(|i| foot * (1. - (1. - i as f64 / steps).sqrt()))
            .collect();
        if foot < 1.6 && g.fork > 2.8 {
            levels.push(2.2);
        }
        levels.push(g.fork - 0.1 * r);
        let spare = self.q.pick(0.8, 0.94, 0.97);
        let mut s = String::new();
        for level in levels.windows(2) {
            for angle in [0.26, 0.785, 1.31] {
                let (y, x) = libm::sincos(angle);
                // The largest box of this shape whose corners stay below the
                // bark and whose sides stay below the grooves, which turn.
                let mut size = f64::MAX;
                for i in 0..=48 {
                    let z = level[0] + (level[1] - level[0]) * i as f64 / 48.;
                    let [wide, deep] = girth(z);
                    for angle in [angle, -angle] {
                        let lobe = lobe((angle - turn(z)) / std::f64::consts::TAU);
                        size = size.min(r * wide * (1. - deep * (1. - lobe)));
                    }
                    for j in 0..k {
                        let phase = (j as f64 + 0.5) / k as f64;
                        let (b, a) = libm::sincos(std::f64::consts::TAU * phase + turn(z));
                        let q = r * wide * (1. - deep);
                        size = size.min(q * (a.abs() / x).max(b.abs() / y));
                    }
                }
                let [x, y] = [x, y].map(|v| v * size * spare);
                s += &block(&mat, [-x, -y, level[0]], [x, y, level[1]]);
            }
        }
        // People would stand inside the deep roots of a large trunk, so each
        // of these gets boxes of its own, as far as the limit for a world
        // allows with many columns.
        let most = 1200 / (self.bays + 1);
        let inside = |x: f64, y: f64, z: f64| {
            let (b, a) = libm::sincos(turn(z));
            let (u, v) = (a * x + b * y, a * y - b * x);
            let (q, c, d) = (u * u + v * v, u * u - v * v, 2. * u * v);
            let [wide, deep] = girth(z);
            // The cosine of four times the angle, as in `lobe`.
            let lobe = ((c * c - d * d) / (q * q)).abs();
            q.sqrt() < spare * r * wide * (1. - deep * (1. - lobe))
        };
        for level in levels.windows(2) {
            let [wide, deep] = girth(level[0]);
            let gap = r * wide * deep;
            if gap < 0.36 || level[0] > 1.8 || s.lines().count() + k > most {
                break;
            }
            let tip = r * girth(level[1])[0];
            for j in 0..k {
                let angle =
                    std::f64::consts::TAU * j as f64 / k as f64 + turn(0.5 * (level[0] + level[1]));
                let (b, a) = libm::sincos(angle);
                let mut best = [0.; 4];
                for i in 1..=8 {
                    let c = tip - 0.1 * i as f64 * gap;
                    let fits = |h: f64| {
                        (0..=6).all(|n| {
                            let z = level[0] + (level[1] - level[0]) * n as f64 / 6.;
                            let [wide, deep] = girth(z);
                            let q = spare * r * wide * (1. - deep);
                            (0..9).all(|n| {
                                let [x, y] = [n % 3, n / 3].map(|v| (v as f64 - 1.) * h);
                                inside(a * c + x, b * c + y, z)
                            }) && (0..k).all(|n| {
                                // A box must not bridge a groove either.
                                let phase = (n as f64 + 0.5) / k as f64;
                                let (d, e) = libm::sincos(std::f64::consts::TAU * phase + turn(z));
                                (e * q - a * c).abs().max((d * q - b * c).abs()) > h
                            })
                        })
                    };
                    let mut h = 0.5 * tip;
                    while h > 0.02 && !fits(h) {
                        h *= 0.94;
                    }
                    // Far out and large, so that little of the root is left.
                    if h > 0.02 && c + 2. * h > best[0] {
                        best = [c + 2. * h, a * c, b * c, h];
                    }
                }
                let [_, x, y, h] = best;
                if h > 0. {
                    s += &block(&mat, [x - h, y - h, level[0]], [x + h, y + h, level[1]]);
                }
            }
        }
        self.model("Column", true, &s);
        let (x, y) = (self.aisle, self.half[1]);
        for part in ["Trunk", "Column"] {
            for x in [-x, x] {
                self.text += &self.site.row(part, self.bays + 1, x, -y, self.bay, 0.);
            }
        }
    }

    /// Ribs across the hall on every line between two bays and at both ends,
    /// with the leaves around their forks.
    fn elven_ribs(&mut self, g: Grove) {
        let [trim, column, leaf, gold] = ["Trim", "Column", "Leaf", "Gold"].map(|r| self.mat(r));
        let sides = self.q.pick(5, 8, 12);
        let fine = self.q != Quality::Blockout;
        let (half, aisle) = (self.half[0], self.aisle);
        let mid = 0.5 * (aisle + half);
        let r = [0.4 * g.trunk, 0.2 * g.trunk];
        let p = g.post;
        let mats = [trim.as_str(), leaf.as_str(), gold.as_str()];
        let buds = [leaf.as_str(), gold.as_str()];
        let mut s = String::new();
        for side in [-1., 1.] {
            let foot = [side * (half - 0.5 * p), 0., g.low - 0.1 * p];
            if self.columns > 0 {
                let a = 0.6 * g.trunk;
                let from = |d: f64| [side * (aisle + d * a), 0., g.fork - 0.1 * r[0]];
                s += &stem(&column, &self.elven_rib(from(-1.), [0., 0.], r), sides);
                let r = [r[0], 0.6 * r[0]];
                let to = [side * mid, 0.];
                s += &stem(&column, &self.elven_rib(from(1.), to, r), sides);
                s += &stem(
                    &column,
                    &self.elven_rib(foot, to, [0.8 * p, 0.5 * p]),
                    sides,
                );
                if fine {
                    let at = [side * aisle, 0., g.fork];
                    s += &self.elven_calyx(mats, at, g.trunk, 0.);
                    s += &self.elven_bud(buds, to, 1.5 * r[1]);
                }
            } else {
                let r = [0.8 * p, 0.4 * p];
                s += &stem(&column, &self.elven_rib(foot, [0., 0.], r), sides);
            }
            // Three stems on the wall carry the ribs.
            for (y, w) in [(0., 1.), (-1.35, 0.72), (1.35, 0.72)] {
                let x = side * (half - if y == 0. { 0.35 * p } else { 0. });
                let line = [
                    (0., 1.9),
                    (0.03, 1.55),
                    (0.08, 1.15),
                    (0.16, 0.95),
                    (0.6, 0.85),
                    (1., 1.),
                ]
                .map(|(v, k)| ([x, y * p * (0.6 + 0.4 * k), v * g.low - 0.01], w * k * p));
                s += &relief(&column, &line, sides, [side, 0., 0.]);
            }
            if fine {
                s += &self.elven_calyx(mats, [side * half, 0., g.low], 1.75 * p, side);
            }
        }
        if fine {
            s += &self.elven_bud(buds, [0., 0.], 2.2 * r[1]);
        }
        self.model("Rib", false, &s);
        let y = self.half[1];
        self.text += &self.site.row("Rib", self.bays + 1, 0., -y, self.bay, 0.);
    }
    /// Leaves open around a fork. On a wall only those towards the room.
    fn elven_calyx(&self, [trim, leaf, gold]: [&str; 3], at: Point, r: f64, wall: f64) -> String {
        let n = self.q.pick(3, 6, 10);
        let [x, y, z] = at;
        let mut s = if wall == 0. {
            format!(
                "  hoop {gold} {} {} {} sides={}\n",
                show([x, y, z - 2.7 * r]),
                neat(0.95 * r),
                neat(0.09 * r),
                self.q.pick(10, 20, 32)
            )
        } else {
            // Its other half would lie inside the wall.
            let n = self.q.pick(6, 10, 16);
            let line: Vec<_> = (0..=n)
                .map(|i| {
                    let turn = std::f64::consts::PI * (1.1 * i as f64 / n as f64 - 0.05);
                    let (b, a) = libm::sincos(turn);
                    let q = 0.95 * r;
                    ([x - wall * b * q, y + a * q, z - 2.7 * r], 0.09 * r)
                })
                .collect();
            stem(gold, &line, 6)
        };
        for (row, (mat, low, up, out, wide)) in
            [(trim, 2.75, 0.35, 2., 1.15), (leaf, 2.2, 1.25, 1.7, 0.7)]
                .into_iter()
                .enumerate()
        {
            for i in 0..8 {
                let angle = std::f64::consts::FRAC_PI_4 * (i as f64 + 0.5 * row as f64);
                let (b, a) = libm::sincos(angle);
                if a * wall > 0.1 {
                    continue;
                }
                let at = |q: f64, h: f64| [x + a * q * r, y + b * q * r, z + h * r];
                let line = sway(
                    at(0.9, -low),
                    [0.1 * a * r, 0.1 * b * r, (low + up) * 1.25 * r],
                    at(out, up),
                    [2.4 * a * r, 2.4 * b * r, -1.6 * r],
                    n,
                );
                s += &blade(mat, &line, [-b, a, 0.], wide * r);
            }
        }
        s
    }
    /// A bud with four leaves hides the place where ribs meet.
    fn elven_bud(&self, [leaf, gold]: [&str; 2], [x, y]: [f64; 2], r: f64) -> String {
        let z = self.elven_sky(x);
        let line = [
            [0.03, -1.9],
            [0.3, -1.5],
            [0.72, -0.9],
            [0.8, -0.4],
            [0.5, 0.2],
        ];
        let mut s = lathe(
            gold,
            [x, y, z],
            &line.map(|p| p.map(|v| v * r)),
            self.q.pick(6, 10, 18),
        );
        for i in 0..4 {
            let (b, a) = libm::sincos(std::f64::consts::FRAC_PI_2 * (i as f64 + 0.5));
            let at = |q: f64, h: f64| [x + a * q * r, y + b * q * r, z + h * r];
            let line = sway(
                at(0.3, -0.2),
                [0.8 * a * r, 0.8 * b * r, -1.6 * r],
                at(2.5, -0.9),
                [2. * a * r, 2. * b * r, 0.6 * r],
                self.q.pick(3, 5, 8),
            );
            s += &blade(leaf, &line, [-b, a, 0.], 1.3 * r);
        }
        s
    }
    /// The ribs between two lines, which part again on their way.
    fn elven_canopy(&mut self, g: Grove) {
        let [column, leaf, gold] = ["Column", "Leaf", "Gold"].map(|r| self.mat(r));
        let (bay, half, aisle) = (self.bay, self.half[0], self.aisle);
        let sides = self.q.pick(5, 7, 10);
        let buds = [leaf.as_str(), gold.as_str()];
        let (cols, p) = (self.columns > 0, g.post);
        let reach = g.reach;
        let r = if cols {
            [0.4 * g.trunk, 0.2 * g.trunk]
        } else {
            [0.75 * p, 0.4 * p]
        };
        let (mid, centre) = (0.5 * (aisle + half), 0.5 * bay);
        let q = r[1];
        // Single precision is too coarse for tiny leaves far above the floor.
        let thin = 2e-4 * self.size[2];
        let fine = self.q != Quality::Blockout && q > 1.6 * thin;
        let ridge = self.elven_sky(0.) - 0.5 * q;
        let mut s = stem(
            &column,
            &[([0., 0., ridge], q), ([0., bay, ridge], q)],
            sides,
        );
        for side in [-1., 1.] {
            for (y, d) in [(0., 1.), (bay, -1.)] {
                let wall = |a: f64, b: f64| [side * (half - a * p), y + d * b * p, g.low];
                let trunk = |a: f64, b: f64| {
                    let [a, b] = [a, b].map(|v| v * g.trunk);
                    [side * (aisle + a), y + d * b, g.fork - 0.1 * r[0]]
                };
                let mut ribs = vec![(wall(0.2, 1.3), [half, centre], [0.7 * p, 0.5 * p])];
                if cols {
                    ribs.push((trunk(0., 0.6), [aisle, centre], r));
                    ribs.push((trunk(0.44, 0.44), [mid, centre], [r[0], 0.6 * r[0]]));
                    ribs.push((wall(0.4, 0.8), [mid, centre], [0.7 * p, 0.45 * p]));
                    ribs.push((trunk(-0.44, 0.44), [0., centre], r));
                } else {
                    ribs.push((wall(0.4, 0.8), [0., centre], r));
                }
                let mut main = vec![];
                for (from, [x, y], r) in ribs {
                    main = self.elven_rib(from, [side * x, y], r);
                    s += &stem(&column, &main, sides);
                }
                // Thinner ribs leave the last one. One of them meets its
                // neighbour, the other ends in leaves.
                for (v, to, tip) in [
                    (0.45, [side * 0.5 * reach, centre], 0.8),
                    (0.62, [side * 0.15 * reach, y + d * 0.22 * bay], 0.2),
                ] {
                    let way = self.elven_twig(&main, v, to, [0.75, (tip * q).max(thin)]);
                    s += &stem(&column, &way, sides);
                    if fine {
                        let way: Vec<_> = way[way.len() / 3..].iter().map(|p| p.0).collect();
                        s += &foliage(&leaf, &way, [0., 0., -1.], 3.6 * q, self.few(5));
                    }
                }
            }
            if fine {
                s += &self.elven_bud(buds, [side * 0.5 * reach, centre], 1.4 * q);
                if cols {
                    s += &self.elven_bud(buds, [side * mid, centre], 1.6 * q);
                    s += &self.elven_bud(buds, [side * aisle, centre], 1.6 * q);
                }
            }
        }
        if fine {
            s += &self.elven_bud(buds, [0., centre], 2.2 * q);
        }
        self.model("Canopy", false, &s);
        self.bays("Canopy", 0., 0.);
    }
    /// A thinner rib that leaves another one after a share `v` of its way and
    /// ends below the ceiling at `to`. `r` is its first radius as a share of
    /// the rib below, then the last one.
    fn elven_twig(
        &self,
        rib: &[(Point, f64)],
        v: f64,
        to: [f64; 2],
        r: [f64; 2],
    ) -> Vec<(Point, f64)> {
        let last = (rib.len() - 1) as f64;
        let i = (v * last).round() as usize;
        let ((a, thick), b) = (rib[i], rib[i + 1].0);
        let r = [r[0] * thick, r[1]];
        let end = [to[0], to[1], self.elven_sky(to[0]) - 0.5 * r[1]];
        let k = 1.1 * last * (1. - v);
        let from = std::array::from_fn(|j| (b[j] - a[j]) * k);
        let ahead = [
            1.2 * (end[0] - a[0]),
            1.2 * (end[1] - a[1]),
            0.3 * (end[2] - a[2]),
        ];
        let n = self.q.pick(3, 7, 12);
        sway(a, from, end, ahead, n)
            .into_iter()
            .enumerate()
            .map(|(i, mut p)| {
                let r = r[0] + (r[1] - r[0]) * i as f64 / n as f64;
                p[2] = p[2].min(self.elven_sky(p[0]) - 0.5 * r);
                (p, r)
            })
            .collect()
    }

    /// Shell of a vault or of two slopes that swing up to the ridge.
    fn elven_shell(&mut self, mat: &str) {
        let n = 2 * self.q.pick(5, 12, 18);
        let vault = self.roof == "vault";
        let (bay, t) = (self.bay, self.thick);
        let (out, eave) = if vault {
            (self.half[0], 0.)
        } else {
            (
                self.half[0] + t,
                // The roof of a building has eaves of its own.
                if self.housed() {
                    0.
                } else {
                    (0.02 * self.size[0] + 0.1).min(self.overhang)
                },
            )
        };
        let cover = if vault {
            t.min(0.6)
        } else {
            (0.012 * out).clamp(0.08, 0.3)
        };
        let line: Vec<_> = (0..=n)
            .map(|i| {
                let v = 2. * i as f64 / n as f64 - 1.;
                // Closer points where a vault meets the wall.
                let x = if vault {
                    (std::f64::consts::FRAC_PI_2 * v).sin()
                } else {
                    v
                };
                let [a, b] = if vault {
                    [x * out, x * (out + cover)]
                } else {
                    [x * (out + eave); 2]
                };
                [[a, self.elven_sky(a)], [b, self.elven_sky(a) + cover]]
            })
            .collect();
        let sheet = |lo: usize, hi: usize, low: f64, high: f64, y: [f64; 2]| {
            let rings: Vec<_> = line[lo..=hi]
                .iter()
                .map(|[p, q]| {
                    let at = |k: f64| [p[0] + (q[0] - p[0]) * k, p[1] + (q[1] - p[1]) * k];
                    let ([a, b], [c, d]) = (at(low), at(high));
                    vec![[a, y[0], b], [a, y[1], b], [c, y[1], d], [c, y[0], d]]
                })
                .collect();
            loft(mat, &rings)
        };
        let solid: String = (0..n)
            .map(|i| sheet(i, i + 1, 0.1, 1., [0., bay]))
            .collect();
        self.model("Roof", true, &solid);
        self.bays("Roof", 0., 0.);
        // One smooth surface below the pieces that carry the collision.
        let body = sheet(0, n, 0., 0.2, [0., bay]);
        self.model("Shell", false, &body);
        self.bays("Shell", 0., 0.);
        if !vault {
            let wall = self.mat("Wall");
            let rings: Vec<_> = (0..=n)
                .map(|i| {
                    let x = (2. * i as f64 / n as f64 - 1.) * out;
                    let z = self.elven_sky(x) + 0.3 * cover;
                    let (x, low) = (x + out, self.top - 0.01);
                    vec![[x, 0., low], [x, t, low], [x, t, z], [x, 0., z]]
                })
                .collect();
            self.model("Gable", true, &loft(&wall, &rings));
            self.end("Gable", true);
            self.end("Gable", false);
        }
    }
    /// A net of swinging ribs below a green ceiling, its meshes like leaves.
    fn elven_net(&mut self, shell: &str, trim: &str) {
        let (bay, half, h) = (self.bay, self.half[0], self.size[2]);
        let out = half + self.thick;
        let waves = (bay / (0.3 * self.size[0]).min(1.2 * h))
            .round()
            .clamp(1., 4.);
        let across = 2 * (half / (0.25 * bay / waves)).round().clamp(2., 16.) as usize;
        let a = half / across as f64;
        let w = (0.09 * a).max(0.02);
        let n = waves as usize * self.q.pick(6, 12, 20);
        let mut s = block(shell, [-out, 0., self.top], [out, bay, self.top + 0.25]);
        for i in 0..across {
            let side = if i % 2 == 0 { 1. } else { -1. };
            let mid = (2. * i as f64 + 1.) * a - half;
            let rings: Vec<_> = (0..=n)
                .map(|k| {
                    let v = k as f64 / n as f64;
                    let x = mid + side * a * (std::f64::consts::TAU * waves * v).cos();
                    let z = h + if i % 2 == 0 { 0. } else { 0.01 };
                    let y = v * bay;
                    let up = self.top + 0.02;
                    vec![
                        [x - w, y, up],
                        [x - 0.6 * w, y, z],
                        [x + 0.6 * w, y, z],
                        [x + w, y, up],
                    ]
                })
                .collect();
            s += &loft(trim, &rings);
        }
        self.model("Roof", true, &s);
        self.bays("Roof", 0., 0.);
        self.cap(shell, self.top, self.top + 0.24);
    }
    /// Without a roof the ribs cross below the sky and the walls end in leaves.
    fn elven_crest(&mut self, trim: &str) {
        let h = self.size[2];
        let tall = (0.075 * h).clamp(0.25, 1.6);
        self.coping(trim, 0.25 * tall, 0.06);
        if self.q == Quality::Blockout {
            return;
        }
        // The end walls have their own row between the corners.
        let l = self.end_length();
        for (part, l) in [("Crest", self.bay), ("Crown", l)] {
            let n = (l / (0.62 * tall)).round().clamp(1., 120.);
            let step = l / n;
            let foot = h + 0.2 * tall;
            let (mut s, y) = (String::new(), 0.5 * self.thick);
            for (x, k) in [(0.5, 1.), (1., 0.62)] {
                let n = if x == 1. { n - 1. } else { n };
                if n < 1. {
                    continue;
                }
                s += &format!(
                    "  leaf {trim} {} {} {} normal=0,-1,0 repeat={n} by={}\n",
                    show([x * step, y, foot]),
                    show([x * step, y, foot + k * tall]),
                    neat(0.8 * k * step),
                    show([step, 0., 0.])
                );
            }
            self.model(part, false, &s);
        }
        self.sides("Crest");
        self.end("Crown", true);
        self.end("Crown", false);
    }

    /// Seed pods on bent stems below a thin cord.
    fn elven_pods(&self) -> String {
        let [gold, leaf, light] = ["Gold", "Leaf", "Light"].map(|r| self.mat(r));
        let [width, _, h] = self.size;
        let z = self.lamp();
        let r = (0.02 * width).min(0.05 * h).clamp(0.08, 0.6);
        // Below a low ceiling the pods are smaller and hang side by side.
        let room = self.elven_sky(3.6 * r).min(h) - z;
        let r = r.min(room / 7.4);
        let spread = ((room / r - 6.1) / 3.4).min(1.);
        let sides = self.q.pick(6, 12, 20);
        let node = z + (5.6 + 3.4 * spread) * r;
        let mut s = beam(
            &gold,
            [0., 0., node - 0.05 * r],
            [0., 0., self.ceiling + 0.02],
            0.1 * r,
            0.1 * r,
        );
        // Radius of a pod at a share of its height.
        let bulge = |v: f64| 3.3 * v * (1. - v) * (1.35 - 0.7 * v) + 0.03;
        for i in 0..4 {
            let k = if i == 0 { 1.25 } else { 1. } * r;
            let (b, a) = libm::sincos(std::f64::consts::TAU * i as f64 / 3.);
            let far = if i == 0 { 0. } else { 2.6 * r };
            let low = z + [0., 1.6, 2.7, 3.8][i] * spread * r;
            let [x, y] = [a * far, b * far];
            // A glowing seed between slim ribs.
            let n = self.q.pick(4, 9, 14);
            let seed: Vec<_> = (0..=n)
                .map(|j| {
                    let v = j as f64 / n as f64;
                    [0.68 * bulge(v) * k, 3. * v * k]
                })
                .collect();
            s += &lathe(&light, [x, y, low + 0.5 * k], &seed, sides);
            let ribs = self.q.pick(3, 6, 8);
            for j in 0..ribs {
                let (d, c) = libm::sincos(std::f64::consts::TAU * j as f64 / ribs as f64);
                let line: Vec<_> = (0..=n)
                    .map(|j| {
                        let v = j as f64 / n as f64;
                        let q = 0.84 * bulge(v) * k;
                        ([x + c * q, y + d * q, low + 4. * v * k], 0.05 * k)
                    })
                    .collect();
                s += &stem(&gold, &line, self.q.pick(4, 4, 5));
            }
            for j in 0..self.q.pick(0, 5, 6) {
                let turn = j as f64 / self.q.pick(1., 5., 6.);
                let (d, c) = libm::sincos(std::f64::consts::TAU * turn);
                let at = |q: f64, h: f64| [x + c * q * k, y + d * q * k, low + h * k];
                let line = sway(
                    at(0.06, 4.05),
                    [1.2 * c * k, 1.2 * d * k, 0.3 * k],
                    at(1.12, 2.75),
                    [0.5 * c * k, 0.5 * d * k, -1.2 * k],
                    self.q.pick(3, 5, 8),
                );
                s += &blade(&leaf, &line, [-d, c, 0.], 0.7 * k);
            }
            let end = [x, y, low + 3.95 * k];
            let line = if i == 0 {
                vec![end, [0., 0., node]]
            } else {
                let up = [1.2 * a * r, 1.2 * b * r, 3. * r];
                sway([0., 0., node], up, end, [0., 0., -4. * r], 10)
            };
            let line: Vec<_> = line.into_iter().map(|p| (p, 0.06 * r)).collect();
            s += &stem(&gold, &line, 5);
        }
        s
    }
}
