//! The outside of an underworld building and its doorways: walls of basalt
//! shards above embers, bone ribs that climb over ragged roofs, and spires.
use super::super::dwarven::outside::{faced, placed};
use super::super::openings::{Drawn, Hooks, Span};
use super::*;

pub(super) const HOOKS: Hooks = Hooks {
    doorway: Some(|k, s| k.underworld_doorway(s)),
    facade: Some(|k, s| k.underworld_facade(s)),
    corner: Some(|k, s| k.underworld_spires(s)),
    eaves: Some(|k, s| k.underworld_eaves(s)),
    gable: Some(|k, s| k.underworld_gable(s)),
    roof: Some(|k, s| k.underworld_slates(s)),
    whole: None,
    rail: Some(|k, long| k.underworld_rail(long)),
    side: Some(|k, d| k.underworld_side(d)),
    ..Hooks::NONE
};

/// Six uneven corners of a splinter around its middle.
const SPLINTER: [[f64; 2]; 6] = [
    [0.9, 0.16],
    [0.34, 0.92],
    [-0.5, 0.8],
    [-1., 0.04],
    [-0.42, -0.86],
    [0.52, -0.78],
];
/// A splinter of rock from its foot to its tip, `r` wide.
fn splinter(mat: &str, a: [f64; 3], b: [f64; 3], r: f64, turn: f64) -> String {
    let rows = [
        (0., 1.12, 0.),
        (0.3, 1., 0.1),
        (0.62, 0.74, 0.2),
        (0.86, 0.4, 0.2),
        (1., 0.03, 0.),
    ];
    // A short one stays level, so that its rings keep apart.
    let tilt = 0.35 * (norm(go(b, -1., a)) / (5. * r)).min(1.);
    let rings: Vec<Vec<_>> = rows
        .iter()
        .map(|(f, k, lean)| {
            let p = go(a, *f, go(b, -1., a));
            let (s, c) = libm::sincos(turn + 0.5 * f);
            SPLINTER
                .iter()
                .map(|[u, v]| {
                    let [u, v] = [(u * k + 0.5 * lean) * r, v * k * r];
                    // The edges break off at different heights.
                    let z = if *f > 0. && *f < 0.9 { tilt * u } else { 0. };
                    [p[0] + u * c - v * s, p[1] + u * s + v * c, p[2] + z]
                })
                .collect()
        })
        .collect();
    loft(mat, &rings)
}
fn mix(a: [f64; 2], b: [f64; 2], f: f64) -> [f64; 2] {
    [0, 1].map(|i| a[i] + f * (b[i] - a[i]))
}

/// The edge of the roof above side walls and end walls, and a measure for
/// everything that stands out.
struct Edge {
    side: f64,
    end: f64,
    out: f64,
}

/// The cracks whose glow does not show in an opening.
pub(super) fn clear(cracks: &[f64], l: f64, hole: Option<(Hole, f64)>, bay: f64) -> Vec<f64> {
    let step = (0.125 * bay).clamp(0.28, 1.).min(0.25 * l);
    let free =
        |c: &f64| hole.is_none_or(|(o, off)| (c * l - o.mid).abs() > o.half + off + 2.4 * step);
    cracks.iter().copied().filter(free).collect()
}
fn norm(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

impl Kit<'_> {
    fn underworld_edge(&self) -> Edge {
        let [w, _, h] = self.size;
        let cover = self.underworld_cover();
        let side = match self.roof {
            "vault" => self.top + 0.25,
            _ => cover.first().map_or(h + 0.3, |p| p[1]),
        };
        let end = if self.roof == "vault" { h } else { side };
        Edge {
            side,
            end,
            out: (0.036 * w).clamp(0.22, 0.8),
        }
    }
    fn underworld_cover(&self) -> Vec<[f64; 2]> {
        let swell = if self.roof == "vault" {
            self.underworld_swell()
        } else {
            0.
        };
        self.cover_line(self.top + 0.3, swell)
    }
    /// Depth of the shards on the outside.
    fn underworld_crust(&self) -> f64 {
        (0.034 * self.size[0]).clamp(0.18, 0.42)
    }
    /// The shards of the hall on another wall, from one height to another.
    fn underworld_skin(
        &mut self,
        l: f64,
        [from, to]: [f64; 2],
        hole: Option<(Hole, f64)>,
        cracks: &[f64],
    ) -> String {
        let back = self.underworld_crust();
        let bay = (1.7 * self.bay).max(3.2);
        let cracks = clear(cracks, l, hole, bay);
        // The shards measure themselves by the height of their wall.
        let keep = (self.top, self.size[2], self.bay);
        (self.top, self.size[2]) = (to - from, to - from);
        // They are broader than inside, like columns of basalt.
        self.bay = bay;
        let hole = hole.map(|(o, off)| {
            let o = Hole {
                sill: if o.sill > 0. { o.sill - from } else { 0. },
                spring: o.spring - from,
                ..o
            };
            (o, off)
        });
        let s = self.underworld_shards([0., l], to - from, back, hole, &cracks);
        (self.top, self.size[2], self.bay) = keep;
        placed(&s, 0., [0., 0.02 - back, from])
    }

    /// One bay from outside.
    fn underworld_facade(&mut self, s: &Span) -> Drawn {
        let [wall, stone, bone] = ["Wall", "Stone", "Bone"].map(|r| self.mat(r));
        let fine = self.q != Quality::Blockout;
        let covered = self.roof == "open";
        let edge = self.underworld_edge();
        let to = if s.end { edge.end } else { edge.side };
        let (l, low) = (s.length, s.low);
        let crust = self.underworld_crust();
        let from = low.max(0.);
        if to - from < 0.3 {
            // A strip too low for shards.
            let from = from.min(to - 0.1);
            let body = block(&stone, [0., -0.03, from], [l, 0.05, to]);
            return Drawn {
                solid: String::new(),
                trim: faced(&body, l),
            };
        }
        let hole = s.hole.map(|o| Hole {
            mid: l - o.mid,
            ..o
        });
        let mut solid = String::new();
        let mut body = String::new();
        let rim = hole.map_or(0., |o| (0.2 * o.half).clamp(0.07, 0.4));
        if low == 0. {
            // Down to the storey below, and a box that keeps people away.
            let gaps = hole.filter(|_| s.door).map_or(vec![[0., l]], |o| {
                vec![[0., o.mid - o.half - rim], [o.mid + o.half + rim, l]]
            });
            for [a, b] in gaps {
                if b - a > 0.02 {
                    solid += &block(&stone, [a, -crust - 0.06, -0.3], [b, 0.05, 0.03]);
                    solid += &block(&stone, [a, -0.6 * crust, 0.02], [b, 0.05, 0.12 * to]);
                }
            }
        }
        if fine {
            // A bay without a window has a slit that glows, and a crack if
            // there is room.
            let plain = l > 1.4 && hole.is_none();
            let slit = plain && to - from > 2.;
            let share = if plain && (!slit || l > 2.6) {
                &[0.17][..]
            } else {
                &[]
            };
            let mut cut = hole.map(|o| (o, 0.5 * rim));
            if slit {
                let (o, part) = self.underworld_slit(l, [from, to]);
                body += &part;
                cut = Some(o);
            }
            body += &self.underworld_skin(l, [from, to], cut, share);
            if low == 0. {
                // Embers glow behind broken stones along the ground.
                let ember = self.mat("Ember");
                let gaps = hole.filter(|_| s.door).map_or(vec![[0., l]], |o| {
                    let a = o.half + 0.5 * rim;
                    vec![[0., o.mid - a], [o.mid + a, l]]
                });
                for [a, b] in gaps {
                    if b - a > 0.05 {
                        body += &block(&ember, [a, -0.62 * crust, 0.], [b, 0.02, 0.15]);
                        body += &self.underworld_rubble([a, b], crust);
                    }
                }
            }
        }
        if covered {
            // A broken ledge ends the storey.
            body += &self.underworld_ledges(l, to - 0.12, crust + 0.12);
        }
        // A rib of bone climbs along the start of the bay.
        if l > 1.4 && to - from > 1.6 {
            let line = self.underworld_climb([from, to], edge.out, low == 0.);
            let parts = pieces(&line, &[from + 0.25 * (to - from)]);
            let foot = rib(&stone, &bone, &parts[0]);
            if low == 0. {
                solid += &foot;
            } else {
                body += &foot;
            }
            body += &rib(&stone, &bone, &parts[1]);
            if fine {
                body += &self.underworld_barbs(&line, 0.8 * edge.out, from + 1.2, 7.);
            }
        }
        if let Some(o) = hole {
            if s.door {
                let [a, b] = self.underworld_maw(o, [l, to], rim);
                solid += &a;
                body += &b;
            } else if fine {
                let claws = self.underworld_mouth(o, rim, 0.04, 0.);
                body += &placed(&claws, 0., [0., 0.02 - crust, 0.]);
                body += &self.frame(&wall, o, -0.01, rim, [-crust, 0.1]);
            }
        }
        Drawn {
            solid: faced(&solid, l),
            trim: faced(&body, l),
        }
    }
    /// A narrow opening before cold light, with bars of bone and claws.
    fn underworld_slit(&mut self, l: f64, [from, to]: [f64; 2]) -> ((Hole, f64), String) {
        let [bone, ember, core] = ["Bone", "Ember", "Core"].map(|r| self.mat(r));
        let crust = self.underworld_crust();
        let tall = to - from;
        let wide = (0.3 * l).min(0.17 * tall);
        let arch = if self.arch == "flat" {
            "flat"
        } else {
            "pointed"
        };
        let o = Hole::new(arch, 0.5 * l, wide, from + 0.36 * tall, from + 0.8 * tall);
        let rim = (0.36 * o.half).clamp(0.06, 0.3);
        let claws = self.underworld_mouth(o, rim, 0.04, 0.);
        let mut s = placed(&claws, 0., [0., 0.02 - crust, 0.]);
        let [a, b] = [o.mid - o.half - 0.02, o.mid + o.half + 0.02];
        let z = [o.sill - 0.02, o.top() + 0.02];
        s += &block(&ember, [a, -0.05, z[0]], [b, 0.03, z[1]]);
        let w = 0.3 * o.half;
        s += &block(&core, [o.mid - w, -0.06, z[0]], [o.mid + w, 0., o.spring]);
        s += &self.frame(&bone, o, -0.012, 0.85 * rim, [-crust - 0.04, 0.03]);
        for x in [-0.36, 0.36] {
            let x = o.mid + x * o.half;
            let bend = 0.25 * (o.mid - x);
            let y = -0.8 * crust;
            s += &thorn(
                &bone,
                [x, y, o.sill - 0.05],
                [x + bend, y, o.spring + 0.7 * o.rise],
                [-0.8 * bend, -0.3 * crust, 0.],
                0.13 * o.half + 0.004,
            );
        }
        ((o, 0.5 * rim), s)
    }
    /// The line of an outer rib at X = 0, from the ground to the eaves.
    fn underworld_climb(&self, [from, to]: [f64; 2], out: f64, ground: bool) -> Vec<Section> {
        let n = self.q.pick(4, 9, 14);
        let crust = self.underworld_crust();
        let tall = to - from;
        let wide = 0.72 * out;
        (0..=n)
            .map(|i| {
                let f = i as f64 / n as f64;
                let z = from - if ground { 0.1 } else { 0. } + f * (tall + 0.1);
                // It leans away at its foot and again below the roof.
                let foot = if ground { (1. - f).powi(4) } else { 0. };
                // Between them it swells like a rib of a chest.
                let deep =
                    crust + out * (0.6 + 1.3 * foot + 0.7 * libm::sin(PI * f) + 0.5 * f.powi(5));
                let w = wide
                    * (1. + 0.7 * foot)
                    * if ground {
                        1.
                    } else {
                        0.4 + 0.6 * (4. * f).min(1.)
                    };
                [[0., 0.04, z], [w, 0., 0.], [0., -deep, 0.]]
            })
            .collect()
    }
    /// Broken stones along the foot of the wall.
    fn underworld_rubble(&mut self, [a, b]: [f64; 2], crust: f64) -> String {
        let mats = ["Stone", "Thorn"].map(|r| self.mat(r));
        let n = ((b - a) / 0.55).round().clamp(1., 24.) as usize;
        let w = (b - a) / n as f64;
        let mut s = String::new();
        for i in 0..n {
            let z = self.rng.between(0.14, 0.34);
            let [p, q] = [0.02, 0.98].map(|f| a + (i as f64 + f) * w);
            let [u, v] = [0.; 2].map(|_: f64| self.rng.between(0.1, 0.3) * w);
            let y = -crust - self.rng.between(0.02, 0.09);
            let ring = |k: f64, z: f64| {
                let y = y + 0.04 * k;
                vec![
                    [p + k * u, -0.3 * crust, z],
                    [p + k * u, y + 0.04, z],
                    [p + 0.3 * w, y, z],
                    [q - 0.3 * w, y + 0.01, z],
                    [q - k * v, y + 0.05, z],
                    [q - k * v, -0.3 * crust, z],
                ]
            };
            s += &loft(
                &mats[i % 2],
                &[ring(0., -0.1), ring(0.2, 0.6 * z), ring(0.9, z)],
            );
        }
        s
    }
    /// Uneven stones in a row along the wall, their upper edge near `z`.
    fn underworld_ledges(&mut self, l: f64, z: f64, out: f64) -> String {
        let mat = self.mat("Stone");
        let n = (l / 0.9).round().clamp(1., 40.) as usize;
        let mut rings = vec![];
        for i in 0..n {
            let [a, b] = [0.004, 0.996].map(|f| (i as f64 + f) * l / n as f64);
            let [p, q] = [
                out * self.rng.between(0.75, 1.1),
                z + self.rng.between(-0.05, 0.06),
            ];
            let ring = |x: f64, p: f64, q: f64| {
                vec![
                    [x, 0.05, q],
                    [x, -p, q],
                    [x, -0.9 * p, q - 0.16],
                    [x, 0.05, q - 0.3],
                ]
            };
            rings.extend([
                ring(a, p, q),
                ring(b, 0.9 * p, q + self.rng.between(-0.04, 0.04)),
            ]);
        }
        loft(&mat, &rings)
    }

    /// A door in the mouth of a beast: claws around it, tusks that meet above
    /// the way in, and cold flames on thorns. Solid parts, then the rest.
    fn underworld_maw(&mut self, o: Hole, [l, top]: [f64; 2], rim: f64) -> [String; 2] {
        let [stone, bone, iron, flame, thorn_mat, core] =
            ["Stone", "Bone", "Iron", "Flame", "Thorn", "Core"].map(|r| self.mat(r));
        let crust = self.underworld_crust();
        let fine = self.q != Quality::Blockout;
        let more = if (o.mid - 0.5 * l).abs() < 1e-6 && l < 1.2 * self.half[0] {
            0.35 * (self.half[0] + self.thick - 0.5 * l)
        } else {
            0.
        };
        let side = o.mid.min(l - o.mid) - o.half + more;
        let mut solid = String::new();
        let mut s = self.frame(&bone, o, -0.004, 0.7 * rim, [-crust - 0.04, 0.02]);
        if fine {
            // It stays above the heads of people.
            let claws = self.underworld_mouth(o, 1.25 * rim, 0.04, 2.4);
            s += &placed(&claws, 0., [0., -crust - 0.02, 0.]);
        }
        // Tusks start beside the door and lean over it.
        let n = self.q.pick(5, 12, 18);
        let high = (o.top() + 0.42 * (top - o.top()) + 0.25).min(1.5 * o.top());
        for (k, reach, up, far) in [(0, 0.45, 1., 1.2), (1, 0.95, 0.72, 0.8)] {
            if side < 0.5 && k > 0 {
                continue;
            }
            for way in [-1., 1.] {
                let x = o.half + 1.3 * rim + reach * side.min(1.6);
                let r = (0.13 * o.half + 0.05) * if k == 0 { 1. } else { 0.8 };
                let deep = crust + far * (0.5 * o.half + 0.3);
                let line: Vec<Section> = (0..=n)
                    .map(|i| {
                        let f = i as f64 / n as f64;
                        let a = arc(
                            [
                                [x, -0.12],
                                [1.18 * x, 0.8 * up * high],
                                [0.12 * x + 0.5 * k as f64 * x, up * high],
                            ],
                            f,
                        );
                        let b = arc(
                            [
                                [x, -0.12],
                                [1.18 * x, 0.8 * up * high],
                                [0.12 * x + 0.5 * k as f64 * x, up * high],
                            ],
                            (f + 0.02).min(1.02),
                        );
                        let [u, v] = unit([b[0] - a[0], b[1] - a[1]]);
                        let w = r * (1.25 - 1.15 * f * f);
                        let y = -deep - 0.5 * far * libm::sin(PI * f) * 0.5;
                        [
                            [o.mid + way * (a[0] + 0.8 * w * v), y, a[1] - 0.8 * w * u],
                            [0., way * w, 0.],
                            [-way * 1.9 * w * v, 0., 1.9 * w * u],
                        ]
                    })
                    .collect();
                let parts = pieces(&line, &[1.]);
                solid += &rib(&bone, &stone, &parts[0]);
                s += &rib(&bone, &stone, &parts[1]);
            }
        }
        if fine {
            // Fangs hang from a lintel of rock.
            let z = o.top() + 1.9 * rim;
            let w = o.half + 1.2 * rim;
            let m = (2. * w / 0.34).round().clamp(3., 13.) as usize;
            for i in 0..m {
                let u = 2. * (i as f64 + 0.5) / m as f64 - 1.;
                let long = (0.3 + 0.35 * u * u) * self.rng.between(0.8, 1.2) * (1. + 0.3 * o.half);
                let at = [
                    o.mid + u * w,
                    -crust - 0.12,
                    z + 0.45 * (1. - u * u) * o.half,
                ];
                s += &splinter(
                    &thorn_mat,
                    [at[0], at[1] + 0.05, at[2] - 0.12],
                    [at[0] + 0.1 * u, at[1] - 0.22 * long, at[2] + 1.2 * long],
                    0.6 * w / m as f64 + 0.03,
                    i as f64,
                );
            }
            // Stands of thorns with a flame.
            let x = o.half + 1.3 * rim + 0.7 * side.min(1.6);
            for way in [-1., 1.] {
                let at = [o.mid + way * x, -crust - 1.05 * o.half - 0.75];
                let h = (0.42 * o.top()).clamp(0.9, 1.6);
                for i in 0..3 {
                    let (b, a) = libm::sincos(TAU * (i as f64 + 0.25) / 3.);
                    let p = |w: f64, z: f64| [at[0] + a * w * 0.3, at[1] + b * w * 0.3, z];
                    s += &thorn(
                        &iron,
                        p(0.9, -0.05),
                        p(1.05, h + 0.28),
                        [-0.24 * a, -0.24 * b, 0.],
                        0.05,
                    );
                }
                s += &cylinder(&iron, [at[0], at[1], h - 0.03], 0.2, 0.07, 8, "");
                s += &underworld_flame(&flame, [at[0], at[1], h], 0.15, 10);
                // A solid foot, so that nobody walks through it.
                solid += &cylinder(&stone, [at[0], at[1], 0.02], 0.26, 0.2, 6, "");
            }
        }
        // A cracked slab with a glowing seam before the door.
        let w = o.half + 0.7;
        let deep = -crust - 1.2 * o.half - 0.5;
        for (a, b) in [(-w, -0.02), (0.02, w)] {
            solid += &block(
                &stone,
                [o.mid + a, deep - 0.15 * a, -0.3],
                [o.mid + b, 0.02, 0.022],
            );
        }
        s += &block(
            &core,
            [o.mid - 0.03, deep + 0.02, -0.03],
            [o.mid + 0.03, -crust, 0.008],
        );
        [solid, s]
    }

    /// The edge of the roof: rock that hangs over the wall in splinters.
    fn underworld_eaves(&mut self, s: &Span) -> Drawn {
        let edge = self.underworld_edge();
        let [stone, thorn_mat] = ["Stone", "Thorn"].map(|r| self.mat(r));
        if self.roof == "open" || s.low >= edge.side - 0.05 {
            return Drawn::default();
        }
        let l = s.length;
        let z = edge.side;
        let near = s.low > z - 1.2;
        let out = if near {
            0.05
        } else {
            self.underworld_crust() + 0.45 * edge.out
        };
        let mut body = block(&stone, [0., -0.04, s.low.max(z - 0.5)], [l, 0.35, z + 0.03]);
        body += &self.underworld_ledges(l, z + 0.06, out);
        if !near && self.q != Quality::Blockout {
            let n = (l / (1.1 * edge.out)).round().clamp(2., 16.) as usize;
            for i in 0..n {
                let x = (i as f64 + 0.5) * l / n as f64;
                let long = edge.out * self.rng.between(0.7, 1.7);
                body += &splinter(
                    &thorn_mat,
                    [x, -0.4 * out, z - 0.02],
                    [
                        x + 0.2 * long * self.rng.between(-1., 1.),
                        -out - 0.4 * long,
                        z + 0.8 * long,
                    ],
                    0.3 * edge.out,
                    self.rng.between(0., 3.),
                );
            }
        }
        Drawn {
            solid: String::new(),
            trim: faced(&body, l),
        }
    }

    /// Points of the roof from the eaves to the ridge, and the ceiling below.
    fn underworld_ridge(&self) -> Vec<[f64; 3]> {
        let cover = self.underworld_cover();
        let Some(&[_, first]) = cover.first() else {
            return vec![];
        };
        let out = self.half[0] + self.thick;
        if self.roof == "vault" {
            // The skin of the vault, drawn up to a sharp ridge.
            let last = cover.len() - 1;
            return cover
                .iter()
                .enumerate()
                .map(|(i, [x, z])| {
                    let f = i as f64 / last as f64;
                    let x = if i == 0 { out } else { *x };
                    [x, z + 0.1 + 0.16 * out * f.powi(3), *z]
                })
                .collect();
        }
        let top = cover[cover.len() - 1][1];
        let up = match self.roof {
            "flat" => 0.12 * out,
            "pitched" => 0.3 * out,
            _ => (0.82 * out).min(1.1 * self.size[2]),
        };
        let n = self.q.pick(3, 6, 8);
        (0..=n)
            .map(|i| {
                let f = i as f64 / n as f64;
                let low = first + f * (top - first);
                // Steeper towards the ridge, like a tent.
                [
                    out * (1. - f),
                    low + 0.1 + up * (0.62 * f + 0.38 * f * f),
                    low,
                ]
            })
            .collect()
    }
    /// A dark shell under ragged slates, ribs of bone across and spines along
    /// the ridge.
    fn underworld_slates(&mut self, s: &Span) -> Drawn {
        let [wall, stone, bone, thorn_mat, core] =
            ["Wall", "Stone", "Bone", "Thorn", "Core"].map(|r| self.mat(r));
        let line = self.underworld_ridge();
        if line.is_empty() {
            return Drawn::default();
        }
        let edge = self.underworld_edge();
        let fine = self.q != Quality::Blockout;
        let (l, t) = (s.length, self.thick);
        let mut body = String::new();
        let mut spans = vec![([0., l], None)];
        if s.ends[0] {
            spans[0].0[0] = -0.03;
            spans.push(([0.02 - t, -0.02], Some(self.top - 0.05)));
        }
        if s.ends[1] {
            spans[0].0[1] = l + 0.03;
            spans.push(([l + 0.02, l + t - 0.02], Some(self.top - 0.05)));
        }
        for p in line.windows(2) {
            for side in [-1., 1.] {
                for (y, floor) in &spans {
                    let ring = |y: f64| {
                        let [a, b] = [p[0], p[1]];
                        [
                            [a[0], floor.unwrap_or(a[2] - 0.05)],
                            [a[0], a[1]],
                            [b[0], b[1]],
                            [b[0], floor.unwrap_or(b[2] - 0.05)],
                        ]
                        .map(|[x, z]| [side * x, y, z])
                        .to_vec()
                    };
                    body += &loft(&thorn_mat, &y.map(ring));
                }
            }
        }
        // Lengths along the slope.
        let mut marks = vec![0.];
        for p in line.windows(2) {
            let d = [p[1][0] - p[0][0], p[1][1] - p[0][1]];
            marks.push(marks[marks.len() - 1] + (d[0] * d[0] + d[1] * d[1]).sqrt());
        }
        let long = marks[marks.len() - 1];
        // A point of the slope and its way outwards.
        let on = |at: f64| -> ([f64; 2], [f64; 2]) {
            let i = marks[1..]
                .iter()
                .position(|m| at <= *m)
                .unwrap_or(line.len() - 2);
            let f = (at - marks[i]) / (marks[i + 1] - marks[i]);
            let [a, b] = [i, i + 1].map(|i| [line[i][0], line[i][1]]);
            let [u, v] = unit([b[0] - a[0], b[1] - a[1]]);
            (mix(a, b, f), [v, -u])
        };
        let y = [
            if s.ends[0] { -t } else { 0. },
            if s.ends[1] { l + t } else { l },
        ];
        if fine {
            let rows = (long / (0.075 * self.size[0]).clamp(0.55, 1.3))
                .round()
                .clamp(2., 14.);
            let step = long / rows;
            let wide = 0.78 * step;
            let n = ((y[1] - y[0]) / wide).round().clamp(2., 14.) as usize;
            let w = (y[1] - y[0]) / n as f64;
            for side in [-1., 1.] {
                for k in 0..rows as usize {
                    let shift = if k % 2 == 0 { 0. } else { 0.5 };
                    for i in 0..n + k % 2 {
                        let a = (y[0] + (i as f64 - shift) * w).max(y[0]);
                        let b = (y[0] + (i as f64 + 1. - shift) * w).min(y[1]);
                        let [low, tip] = [0.12, 0.62].map(|f| f * step * self.rng.between(0.3, 1.));
                        let from = k as f64 * step;
                        let end = (from + 1.12 * step).min(long);
                        let m = a + (b - a) * self.rng.between(0.35, 0.65);
                        let lift = 0.05 + 0.05 * self.rng.unit();
                        let g = 0.012;
                        // Points of the slate: along the ridge, up the slope,
                        // and how far it stands off there.
                        let shape = [
                            (a + g, from - low, 1.),
                            (m, from - tip, 1.15),
                            (b - g, from - 0.6 * low, 1.),
                            (b - g, end, 0.1),
                            (a + g, end, 0.1),
                        ];
                        let ring = |k: f64| -> Vec<[f64; 3]> {
                            shape
                                .iter()
                                .map(|(y, at, off)| {
                                    let (p, [u, v]) = on(at.max(0.));
                                    // The lowest row hangs over the edge.
                                    let more = at.min(0.);
                                    let d = k * (off * (0.08 * step + lift)) + (k - 1.) * 0.03;
                                    let x = p[0] + d * u - 0.9 * more;
                                    [side * x, *y, p[1] + d * v + 0.5 * more]
                                })
                                .collect()
                        };
                        let mat = match self.rng.unit() {
                            r if r < 0.42 => &stone,
                            r if r < 0.6 => &wall,
                            _ => &thorn_mat,
                        };
                        body += &loft(mat, &[ring(0.), ring(1.)]);
                    }
                }
            }
        }
        // Ribs where two bays meet. Their tips hang over the eaves.
        let r = 0.62 * edge.out;
        let n = self.q.pick(5, 14, 20);
        for side in [-1., 1.] {
            let tip = [line[0][0] + 1.5 * edge.out, line[0][1] - 0.9 * edge.out];
            let mut rib_line: Vec<Section> = vec![[
                [side * tip[0], 0., tip[1]],
                [0., 0.08 * r, 0.],
                [side * 0.12 * r, 0., 0.05 * r],
            ]];
            rib_line.push([
                [
                    side * (line[0][0] + 0.9 * edge.out),
                    0.,
                    line[0][1] - 0.35 * edge.out,
                ],
                [0., 0.4 * r, 0.],
                [side * 0.55 * r, 0., 0.45 * r],
            ]);
            for i in 0..=n {
                let f = i as f64 / n as f64;
                let (p, [u, v]) = on(f * long);
                let k = r * (1.35 - 0.35 * f);
                rib_line.push([
                    [side * (p[0] - 0.06 * u), 0., p[1] - 0.06 * v],
                    [0., 0.5 * r, 0.],
                    [side * k * u, 0., k * v],
                ]);
            }
            body += &rib(&stone, &bone, &rib_line);
            if fine {
                body += &self.underworld_barbs(&rib_line[2..], 0.95 * edge.out, 0., 9.);
            }
        }
        // Spines along the ridge above a glowing seam.
        let z = line[line.len() - 1][1];
        let e = 0.3 * edge.out;
        body += &block(
            &core,
            [-0.6 * e, y[0], z - 0.1],
            [0.6 * e, y[1], z + 0.5 * e],
        );
        let n = ((y[1] - y[0]) / (1.5 * edge.out)).round().clamp(2., 12.) as usize;
        for i in 0..n {
            let m = y[0] + (i as f64 + 0.5) * (y[1] - y[0]) / n as f64;
            let half = 0.4 * (y[1] - y[0]) / n as f64;
            let ring = |y: f64, k: f64| {
                [
                    [-1.7, -1.2],
                    [-1.1, 0.5],
                    [0., 1.4],
                    [1.1, 0.5],
                    [1.7, -1.2],
                ]
                .map(|[x, up]| [x * k * e, y, z + (up * k + 0.3) * e])
                .to_vec()
            };
            body += &loft(
                &stone,
                &[
                    ring(m - half, 0.7),
                    ring(m - 0.4 * half, 1.),
                    ring(m + 0.4 * half, 1.),
                    ring(m + half, 0.7),
                ],
            );
            if fine {
                let tall =
                    edge.out * if i % 2 == 0 { 2.3 } else { 1.4 } * self.rng.between(0.85, 1.15);
                body += &thorn(
                    &bone,
                    [0., m, z + e],
                    [0., m + 0.35 * tall, z + e + tall],
                    [0., -0.16 * tall, 0.],
                    0.85 * e,
                );
            }
        }
        Drawn {
            solid: String::new(),
            trim: body,
        }
    }

    /// Splinters of rock stand like flames along the end of a roof, around a
    /// split that glows.
    fn underworld_gable(&mut self, s: &Span) -> Drawn {
        let [wall, stone, thorn_mat, ember, core] =
            ["Wall", "Stone", "Thorn", "Ember", "Core"].map(|r| self.mat(r));
        let edge = self.underworld_edge();
        let line = self.underworld_ridge();
        if line.is_empty() || s.low >= edge.end {
            return Drawn::default();
        }
        let l = s.length;
        let mid = 0.5 * l;
        let z = edge.end;
        let near = s.low > z - 1.2;
        let crust = self.underworld_crust();
        let out = if near { 0.05 } else { crust + 0.3 * edge.out };
        let roof = |x: f64| {
            let x = (x - mid).abs();
            let i = line[1..]
                .iter()
                .position(|p| x >= p[0])
                .unwrap_or(line.len() - 2);
            let (a, b) = (line[i], line[i + 1]);
            let f = ((a[0] - x) / (a[0] - b[0])).clamp(0., 1.);
            a[1] + f * (b[1] - a[1])
        };
        let ridge = roof(mid);
        let mut body = block(
            &stone,
            [0.02, -0.04, s.low.max(z - 0.4)],
            [l - 0.02, 0.4 * self.thick, z + 0.05],
        );
        body += &self.underworld_ledges(l, z + 0.04, out);
        let n = 2 * ((0.5 * l / (1.5 * edge.out)).round().clamp(2., 9.) as usize);
        let step = l / n as f64;
        let fine = self.q != Quality::Blockout;
        for i in 0..n {
            // Two layers: broad slabs behind, narrow splinters before them.
            let [a, b] = [i, i + 1].map(|i| i as f64 * step);
            let m = 0.5 * (a + b);
            let f = 1. - (m - mid).abs() / mid;
            let high = roof(m).max(roof(if m < mid { b } else { a })).max(z);
            let tip = high + edge.out * (0.7 + 1.6 * f * f) * self.rng.between(0.75, 1.3);
            let lean = 0.35 * step * (m - mid) / mid;
            let front = -0.35 * out - 0.12 * self.rng.unit();
            let rows = [
                [z - 0.1, a - 0.02, b + 0.02, front],
                [
                    z + 0.55 * (high - z) + 0.02,
                    a - 0.02,
                    b + 0.02,
                    front + 0.03,
                ],
                [
                    high + 0.05,
                    a + 0.08 * step + lean * 0.3,
                    b - 0.08 * step + 0.3 * lean,
                    front + 0.08,
                ],
                [tip, m + lean - 0.02, m + lean + 0.02, front + 0.16],
            ];
            let mat = if i % 3 == 1 { &wall } else { &stone };
            body += &shard(mat, &rows, 0.3, 0.45 * self.thick);
            if fine && !near {
                let x = b;
                if i + 1 < n && (x - mid).abs() > 0.3 * step {
                    let tall = ((roof(x) - z).max(0.) + edge.out) * self.rng.between(0.35, 0.8);
                    body += &splinter(
                        &thorn_mat,
                        [x, -0.7 * out, z - 0.15],
                        [x + 0.6 * lean, -0.9 * out - 0.05 * tall, z + tall],
                        0.24 * step,
                        i as f64,
                    );
                }
            }
        }
        let room = ridge - z;
        if fine && room > 0.8 && !near {
            // Cracks run down from the top, a long one in the middle.
            let y = -0.35 * out - 0.17;
            for (x, low, high) in [(0., 0.06, 0.92), (-0.13, 0.12, 0.55), (0.11, 0.3, 0.72)] {
                let w = (0.028 * room).min(0.09) * if x == 0. { 1. } else { 0.6 };
                let k = 9;
                let hot: Vec<_> = (0..=k)
                    .map(|j| {
                        let f = j as f64 / k as f64;
                        let bend = if j % 2 == 0 { 1. } else { -1. } * self.rng.between(0.4, 1.3);
                        let gap = (4. * f * (1. - f) + 0.1) * self.rng.between(0.7, 1.3);
                        let at = low + f * (high - low);
                        [
                            z + at * room,
                            mid + x * (1.2 - at) * l * 0.5 + 1.5 * bend * w,
                            w * gap,
                        ]
                    })
                    .collect();
                let wide: Vec<_> = hot
                    .iter()
                    .map(|[z, x, w]| [*z, *x, 1.5 * w + 0.03])
                    .collect();
                body += &vein(&thorn_mat, &wide, [y - 0.05, 0.]);
                body += &vein(&ember, &hot, [y - 0.07, 0.]);
                let thin: Vec<_> = hot.iter().map(|[z, x, w]| [*z, *x, 0.45 * w]).collect();
                body += &vein(&core, &thin, [y - 0.08, 0.]);
            }
        }
        Drawn {
            solid: String::new(),
            trim: faced(&body, l),
        }
    }

    /// A group of spires around an outer corner. The walls lie towards -X, -Y.
    fn underworld_spires(&mut self, s: &Span) -> Drawn {
        let [wall, stone, bone, thorn_mat, core] =
            ["Wall", "Stone", "Bone", "Thorn", "Core"].map(|r| self.mat(r));
        let edge = self.underworld_edge();
        let top = edge.end.max(edge.side);
        if s.low > top - 1.2 {
            return Drawn::default();
        }
        let ground = s.low == 0.;
        let covered = self.roof == "open";
        let from = if ground { -0.3 } else { s.low };
        let r = (0.055 * self.size[0]).clamp(0.4, 1.3);
        let tall = top - s.low;
        let tip = top + if covered { 0.25 } else { 0.34 * tall + 1.2 * r };
        let at = 0.1 * r;
        let mut solid = splinter(
            &stone,
            [at, at, from],
            [at + 0.5 * r, at + 0.5 * r, tip],
            1.15 * r,
            0.6,
        );
        let mut body = String::new();
        let foot = if ground { from } else { s.low + 0.1 * tall };
        for (i, (x, y, k, f)) in [
            (1.05, -0.35, 0.62, 0.62),
            (-0.35, 1.05, 0.58, 0.74),
            (0.95, 0.8, 0.42, 0.36),
        ]
        .into_iter()
        .enumerate()
        {
            let mat = if i == 1 { &wall } else { &thorn_mat };
            let high = s.low + f * (tip - s.low);
            let part = splinter(
                mat,
                [x * r, y * r, foot],
                [1.35 * x * r, 1.35 * y * r, high],
                k * r,
                1.7 * i as f64,
            );
            if ground && i < 2 {
                solid += &part;
            } else {
                body += &part;
            }
        }
        if self.q != Quality::Blockout {
            // A rib leans on the spire, and embers show between the stones.
            let n = self.q.pick(4, 10, 16);
            let line: Vec<Section> = (0..=n)
                .map(|i| {
                    let f = i as f64 / n as f64;
                    let z = s.low + 0.02 + f * 0.86 * (tip - s.low);
                    let d = 1.15 * r * (1. - 0.45 * f)
                        + if ground {
                            0.7 * r * (1. - f).powi(4)
                        } else {
                            0.
                        };
                    let k = std::f64::consts::FRAC_1_SQRT_2;
                    let w = 0.2 * r * (1.15 - f);
                    [
                        [(0.55 * d) * k, (0.55 * d) * k, z],
                        [-w * k, w * k, 0.],
                        [0.62 * d * k, 0.62 * d * k, 0.],
                    ]
                })
                .collect();
            body += &rib(&stone, &bone, &line);
            body += &self.underworld_barbs(&line, 0.55 * r, s.low + 1.5, 8.);
            for (x, y) in [(0.62, 0.12), (0.12, 0.62)].into_iter().filter(|_| ground) {
                let a = [x * r * 1.5, y * r * 1.5, s.low.max(0.) + 0.02];
                body += &splinter(&core, a, [a[0], a[1], s.low + 0.3 * tall], 0.3 * r, 0.4);
            }
        }
        Drawn { solid, trim: body }
    }

    /// A doorway between two rooms, or shards without an opening behind
    /// stairs. End walls keep their corners, half piers and claws.
    fn underworld_doorway(&mut self, s: &Span) -> Drawn {
        let [wall, bone, stone] = ["Wall", "Bone", "Stone"].map(|r| self.mat(r));
        let (l, h, t) = (s.length, s.height, s.thick);
        let [width, _, height] = self.size;
        let fine = self.q != Quality::Blockout;
        let back = if fine { (0.36 * t).min(0.45) } else { 0. };
        let out = (0.033 * width)
            .min(0.075 * height)
            .min(0.2 * self.bay)
            .clamp(0.1, 0.8);
        let far = if s.outside { t + 0.05 } else { t };
        let mut solid;
        let mut body = String::new();
        // Trim leaves the whole opening free.
        let wide = s.hole.map(|o| Hole {
            half: o.half + 0.025,
            spring: o.spring + 0.025,
            ..o
        });
        if let (Some(o), true) = (wide, s.end) {
            [solid, body] = self.underworld_end(o, true, [s.from, l, h], [back, out], far);
        } else {
            solid = self.wall(&wall, l, h, [back, t], wide, 0.);
            if fine {
                let rim = wide.map_or(0., |o| (0.13 * o.half).clamp(0.09, 0.5));
                let (a, b) = if s.end {
                    (t - 0.02, l - t + 0.02)
                } else {
                    (0., l)
                };
                let gaps = wide.map_or(vec![[a, b]], |o| {
                    let half = o.half + 0.3 * rim;
                    vec![[a, o.mid - half], [o.mid + half, b]]
                });
                for x in gaps {
                    solid += &self.underworld_ledge(x, h, back);
                }
                if s.end {
                    for x in [0., l - t] {
                        solid += &block(&wall, [x, 0., 0.], [x + t, 0.5 * (back + t), h]);
                    }
                }
                // Behind stairs the wall keeps its split, which needs no room.
                let split = (s.end && wide.is_none() && l > self.end_length() - 1e-3)
                    .then(|| self.underworld_split());
                let edge = split.map_or(0., |o| (0.13 * o.half).clamp(0.09, 0.5));
                let cut = wide
                    .map(|o| (o, 0.5 * rim))
                    .or(split.map(|o| (o, 0.5 * edge)));
                let span = if s.end {
                    [0.5 * t, l - 0.5 * t]
                } else {
                    [0., l]
                };
                let top = if s.end { h - 0.01 } else { self.top };
                let cracks = clear(&[0.2, 0.86], l, cut, self.bay);
                body += &self.underworld_face(span, top, back, cut, &cracks);
                if let Some(o) = wide {
                    body += &self.underworld_mouth(o, rim, back, 2.4);
                }
                if let Some(o) = split {
                    body += &self.underworld_fissure(o, back);
                    body += &self.underworld_mouth(o, edge, back, 2.4);
                    body += &self.underworld_bones(o, false, edge, [a, b], (&[], 0.), out);
                }
            }
            if let Some(o) = wide {
                let rim = (0.13 * o.half).clamp(0.09, 0.5);
                body += &self.frame(&bone, o, -0.016, 0.7 * rim, [back - 0.02, far]);
            }
        }
        if let Some(o) = s.hole {
            let [a, b] = [o.mid - o.half - 0.03, o.mid + o.half + 0.03];
            solid += &block(&stone, [a, 0., -0.1], [b, t, 0.]);
        }
        Drawn { solid, trim: body }
    }
}
