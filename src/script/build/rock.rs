//! Large rock shells around a planned free space. Relief always leads away
//! from that space, so the inner dimensions of the script are kept. A shell
//! consists of thick closed panels with common edges.
use super::*;

fn lattice(x: i64, y: i64, z: i64, seed: u32) -> f64 {
    let mut h = seed ^ 0x9e37_79b9;
    for (v, k) in [
        (x, 0x8da6_b343_u32),
        (y, 0xd816_3841),
        (z, 0xcb1a_b31f),
        (0, 0x85eb_ca6b),
    ] {
        h = (h ^ (v as u32).wrapping_mul(k)).wrapping_mul(0x5bd1_e995);
        h ^= h >> 15;
    }
    h as f64 / 4_294_967_296.
}
/// Smooth value noise in 0..1.
fn noise(p: Vec3, seed: u32) -> f64 {
    let c = p.to_array().map(f64::floor);
    let [x, y, z] = c.map(|v| v as i64);
    let q = p.to_array();
    let [a, b, d] = std::array::from_fn(|i| {
        let t = q[i] - c[i];
        t * t * (3. - 2. * t)
    });
    let mix = |u: f64, v: f64, t: f64| u + (v - u) * t;
    let row = |j, k| mix(lattice(x, j, k, seed), lattice(x + 1, j, k, seed), a);
    let slab = |k| mix(row(y, k), row(y + 1, k), b);
    mix(slab(z), slab(z + 1), d)
}
/// Broad bays, sharp ribs and small breaks in 0..1. `size` in metres.
fn relief(p: Vec3, size: f64, seed: u32) -> f64 {
    let q = p / size;
    let rib = |k: f64, salt: u32| (2. * noise(q * k, seed ^ salt) - 1.).abs();
    noise(q, seed) * 0.4 + rib(2.1, 71) * 0.38 + rib(5.3, 409) * 0.22
}
fn power(x: f64, e: f64) -> f64 {
    libm::pow(x.max(0.), e)
}
/// Direction to a point on the unit superellipse, almost a rounded rectangle.
fn outline(a: f64, e: f64) -> [f64; 2] {
    let (s, c) = libm::sincos(a);
    let r = power(power(c.abs(), e) + power(s.abs(), e), -1. / e);
    [c * r, s * r]
}
fn knots(a: f64, b: f64, n: usize) -> impl Iterator<Item = f64> {
    (0..n).map(move |i| a + (b - a) * i as f64 / n as f64)
}
fn pieces(length: f64, size: f64, max: usize) -> usize {
    ((length / size).round() as usize).clamp(1, max)
}
/// Value at cell `t` of a grid with `n` cells between two knots.
fn cell(us: &[f64], n: usize, t: f64) -> f64 {
    let (i, a) = (t as usize / n, t as usize % n);
    if a == 0 {
        us[i]
    } else {
        us[i] + (us[i + 1] - us[i]) * a as f64 / n as f64
    }
}
/// Divides the parts at the foot of a wall into ranges of whole cells. Every
/// part gets an upright collision box. The box of a slanting part stands
/// `gap` metres in front of it, so the most slanting ones become shorter.
fn finer(gaps: &[Option<f64>], n: usize, mut extra: usize) -> Vec<[usize; 2]> {
    let mut cuts: Vec<_> = gaps.iter().map(|g| (g.unwrap_or(0.), 1)).collect();
    while extra > 0 {
        let far = |c: &(f64, usize)| if c.1 < n { c.0 / c.1 as f64 } else { 0. };
        let Some(c) = cuts.iter_mut().max_by(|a, b| far(a).total_cmp(&far(b))) else {
            break;
        };
        if far(c) < 0.4 {
            break;
        }
        c.1 += 1;
        extra -= 1;
    }
    let mut all = vec![];
    for (i, (_, k)) in cuts.into_iter().enumerate() {
        if gaps[i].is_some() {
            all.extend((0..k).map(|j| [i * n + j * n / k, i * n + (j + 1) * n / k]));
        }
    }
    all
}
/// Parts of one rock with its finer foot. The rest is left for the script.
const PARTS: usize = 240;
const PLAN: f64 = 3.4;
const DOME: f64 = 2.7;

/// Materials for the shell, the floor and loose or hanging stones.
struct Skin<'a> {
    shell: &'a str,
    floor: &'a str,
    loose: &'a str,
}
impl<'a> Skin<'a> {
    fn parse(mat: &'a str) -> Self {
        let mut s = mat.split('/');
        let shell = s.next().unwrap_or(mat);
        let floor = s.next().unwrap_or(shell);
        Self {
            shell,
            floor,
            loose: s.next().unwrap_or(shell),
        }
    }
}

impl Builder<'_> {
    pub(super) fn rock(&mut self, cmd: &str, w: &mut Words<'_>) -> Result<()> {
        let mat = palette(w)?;
        let skin = Skin::parse(mat);
        let size = w.point()?;
        positive(size.min_element())?;
        if size.min_element() < 2. || size.max_element() > 2000. {
            return Err(error("use width,depth,height of 2..2000 m"));
        }
        match cmd {
            "cavern" => self.cavern(&skin, size, w),
            "gorge" => self.gorge(&skin, size, w),
            _ => self.ridge(&skin, size, w),
        }
    }

    /// Panels between knots `us` and `vs`, each with `cells` faces. The
    /// surface returns a point on the visible side and one behind it.
    fn sheet(
        &mut self,
        mat: &str,
        [us, vs]: [&[f64]; 2],
        [nu, nv]: [usize; 2],
        surface: impl Fn(f64, f64) -> [Vec3; 2],
        skip: impl Fn(usize, usize) -> bool,
    ) -> Result<()> {
        // The end of a panel is the start of its neighbour to the last bit.
        let at = |k: &[f64], i: usize, a: usize, n: usize| {
            if a == n {
                k[i + 1]
            } else {
                k[i] + (k[i + 1] - k[i]) * a as f64 / n as f64
            }
        };
        for i in 0..us.len() - 1 {
            for j in 0..vs.len() - 1 {
                if skip(i, j) {
                    continue;
                }
                let rows: Vec<_> = (0..=nu)
                    .map(|a| {
                        let row: Vec<_> = (0..=nv)
                            .map(|b| surface(at(us, i, a, nu), at(vs, j, b, nv)))
                            .collect();
                        let back = row.iter().rev().map(|p| p[1]);
                        row.iter().map(|p| p[0]).chain(back).collect::<Vec<_>>()
                    })
                    .collect();
                self.loft(mat, &rows, "strip")?;
            }
        }
        Ok(())
    }

    /// Uneven floor. Its highest points lie at height 0.
    fn footing(&mut self, mat: &str, x: [f64; 2], y: [f64; 2], n: usize, seed: u32) -> Result<()> {
        let [w, d] = [x, y].map(|[a, b]| b - a);
        let size = (w.max(d) / 8.).max(4.);
        let [us, vs] = [(x, w), (y, d)].map(|([a, b], len)| {
            knots(a, b, pieces(len, size, 6))
                .chain([b])
                .collect::<Vec<_>>()
        });
        self.sheet(
            mat,
            [&vs, &us],
            [n, n],
            |y, x| {
                let p = v(x, y, 0.);
                [p - Z * (0.09 * relief(p, 3.1, seed)), p - Z * 0.8]
            },
            |_, _| false,
        )
    }

    fn cavern(&mut self, skin: &Skin<'_>, size: Vec3, w: &mut Words<'_>) -> Result<()> {
        let rough = w.limited("rough", 0.5, 0., 1.)?;
        let n = w.n("cells", 6, 16)?;
        let openings = w.whole("openings", 1, 4)?;
        let [width, depth, height] = size.to_array();
        let small = width.min(depth);
        if width.max(depth) > 16. * small || height > 6. * small {
            return Err(error(
                "a cave may be 16 times as long and 6 times as high as its narrow side",
            ));
        }
        let mouth = w.limited_len(
            "mouth",
            (small * 0.24).clamp(1.6, 9.).min(small * 0.5),
            0.6,
            small * 0.6,
        )?;
        let tall = w.limited_len(
            "clear",
            (mouth * 0.95).clamp(2.2, 9.).min(height * 0.6),
            0.5,
            height * 0.7,
        )?;
        let passage = w.limited_len("passage", mouth * 1.3, 0.5, 60.)?;
        let drops = w.whole("drops", ((width * depth / 38.) as usize).clamp(6, 30), 30)?;
        let pillars = w.whole("pillars", 0, 8)?;
        let stones = w.whole("stones", (((width + depth) / 3.5) as usize).min(24), 24)?;
        let seed = self.rng.0;
        let half = v(0.5 * width, 0.5 * depth, height);
        let depth_of = rough.max(0.05) * 0.24 * small.min(2. * height);
        let grain = small.min(2. * height) * 0.36;
        let thick = (0.05 * small).clamp(0.5, 3.) + 0.4 * depth_of;
        let dome = |a: f64, u: f64| {
            let [x, y] = outline(a, PLAN);
            let [k, h] = outline(u * 0.5 * PI, DOME);
            let p = v(half.x * k * x, half.y * k * y, half.z * h);
            let out = v(p.x / half.x / half.x, p.y / half.y / half.y, 0.) * height
                + Z * (power(h, DOME) / height * height);
            (p, out.try_normalize().unwrap_or(Z))
        };
        // Move every point along its ray from the middle. However strong the
        // relief is, the surface then never folds back over itself.
        let shell = |a: f64, u: f64| {
            let (p, out) = dome(a, u);
            let push = depth_of * relief(p, grain, seed);
            let reach = p.dot(out);
            [push, push + thick].map(|d| {
                let mut q = p * (1. + d / reach);
                if u == 0. {
                    q.z = -0.6;
                }
                q
            })
        };
        // Grid lines follow the edges of each opening.
        let gates: Vec<_> = [-0.5 * PI, 0.5 * PI, 0., PI][..openings]
            .iter()
            .map(|&a| {
                let [across, reach] = if a.abs() == 0.5 * PI {
                    [half.x, half.y]
                } else {
                    [half.y, half.x]
                };
                let t = (0.5 * mouth / across).min(0.7);
                // Angle of the superellipse, where both axes have length 1.
                let delta = libm::atan(t / power(1. - power(t, PLAN), 1. / PLAN));
                (a, delta, reach)
            })
            .collect();
        let mut stops: Vec<_> = gates.iter().flat_map(|&(a, d, _)| [a - d, a + d]).collect();
        stops.sort_by(f64::total_cmp);
        if stops.is_empty() {
            stops.push(-PI);
        }
        stops.push(stops[0] + TAU);
        let panel = (PI * (width + depth) * 0.5 / 16.).max(1.6);
        let mut us = vec![];
        for s in stops.windows(2) {
            let steps = 1 + ((s[1] - s[0]) * 0.25 * (width + depth) / panel) as usize;
            // Straight parts of the outline need no more than the corners.
            us.extend(knots(s[0], s[1], steps.min(16)));
        }
        us.push(stops[stops.len() - 1]);
        let lintel = libm::asin(1.).min(libm::atan2(
            tall / height,
            power(1. - power(tall / height, DOME), 1. / DOME),
        )) / (0.5 * PI);
        const CROWN: f64 = 0.9;
        let mut vs: Vec<_> = knots(0., lintel, pieces(tall, panel, 2)).collect();
        let low = vs.len();
        vs.extend(knots(lintel, CROWN, 3));
        vs.push(CROWN);
        self.sheet(skin.shell, [&us, &vs[low..]], [n, n], shell, |_, _| false)?;
        // The crown closes the remaining ring with one thick lid.
        let edge: Vec<_> = us
            .windows(2)
            .flat_map(|s| knots(s[0], s[1], n))
            .map(|a| {
                let (s, c) = libm::sincos(a);
                (shell(a, CROWN), v(c, s, 0.) * (0.02 * small))
            })
            .collect();
        let peak = depth_of * relief(Z * height, grain, seed);
        // A round middle keeps the last faces of a long narrow cave wide.
        let ring = |k: usize, t: f64| {
            let middle = Z * (height + peak + if k == 1 { thick } else { 0. });
            edge.iter()
                .map(|(p, round)| {
                    let q = p[k].lerp(middle + *round, t);
                    q + Z * ((middle.z - p[k].z) * t * (1. - t))
                })
                .collect::<Vec<_>>()
        };
        self.loft(
            skin.shell,
            &[
                ring(0, 1.),
                ring(0, 0.5),
                ring(0, 0.),
                ring(1, 0.),
                ring(1, 1.),
            ],
            "fan",
        )?;
        let spare = depth_of + thick;
        self.footing(
            skin.floor,
            [-half.x - spare, half.x + spare],
            [-half.y - spare, half.y + spare],
            n,
            seed ^ 5,
        )?;
        for &(a, _, reach) in &gates {
            let [x, y] = outline(a, PLAN).map(|v| (v * 1e9).round() / 1e9);
            let out = v(x, y, 0.);
            let side = v(-y, x, 0.);
            let end = reach + spare + passage;
            let us = [reach, end];
            let vs: Vec<_> = (0..=6).map(|i| f64::from(i) / 6.).collect();
            self.sheet(
                skin.shell,
                [&vs, &us],
                [n.div_ceil(2); 2],
                |b, t| {
                    let [c, s] = outline(b * PI, 4.);
                    let q = side * (0.5 * mouth * c) + Z * (tall * s);
                    let away = q.try_normalize().unwrap_or(Z);
                    let base = out * t + q;
                    let mut p = base
                        + away
                            * (0.05
                                + 0.35 * rough * relief(base, mouth * 0.6, seed) * mouth.min(3.));
                    let mut back = base + away * (thick + 1.5);
                    if b == 0. || b == 1. {
                        p.z = -0.6;
                        back.z = -0.6;
                    }
                    [p, back]
                },
                |_, _| false,
            )?;
            let wide = 0.5 * mouth + 1.2;
            let [a, b] = [reach + spare - 0.05, end + 0.3].map(|t| out * t);
            let lo = (a - side * wide)
                .min(b - side * wide)
                .min(a + side * wide)
                .min(b + side * wide);
            let hi = (a - side * wide)
                .max(b - side * wide)
                .max(a + side * wide)
                .max(b + side * wide);
            self.footing(skin.floor, [lo.x, hi.x], [lo.y, hi.y], n, seed ^ 5)?;
        }
        // The way from one opening to the next stays free.
        let lane = 0.6 * mouth;
        let blocked = |p: Vec3, r: f64| {
            (openings > 0 && p.x.abs() < lane + r) || (openings > 2 && p.y.abs() < lane + r)
        };
        let ceiling = |x: f64, y: f64| {
            let k = power(
                power(x.abs() / half.x, PLAN) + power(y.abs() / half.y, PLAN),
                1. / PLAN,
            );
            height * power(1. - power(k, DOME), 1. / DOME)
        };
        // Sides and steps of hanging and standing stones.
        let fine = [7.max(n), 1 + n / 5];
        for i in 0..drops {
            let group = i / 5;
            let mut g = Rng(seed ^ (group as u32).wrapping_mul(7919) ^ 77);
            let a = g.between(0., TAU);
            let k = g.between(0.15, 0.78);
            let [cx, cy] = outline(a, PLAN);
            let spread = 0.07 * small;
            let x = half.x * k * cx + self.rng.between(-spread, spread);
            let y = half.y * k * cy + self.rng.between(-spread, spread);
            let top = ceiling(x, y);
            let long = (height * self.rng.between(0.07, 0.3)).min(top - 2.4_f64.max(0.45 * height));
            if long < 0.15 {
                continue;
            }
            let r = long * self.rng.between(0.1, 0.17);
            let lean = v(self.rng.between(-0.1, 0.1), self.rng.between(-0.1, 0.1), 0.) * long;
            let root = v(x, y, top);
            self.spike(
                skin.loose,
                &[
                    (root + Z * (depth_of + 0.3), r * 1.9),
                    (root, r * 1.25),
                    (root + lean * 0.4 - Z * long * 0.45, r * 0.55),
                    (root + lean - Z * long, r * 0.07),
                ],
                fine[0],
                fine[1],
                rough,
            )?;
            let up = long * self.rng.between(0.3, 0.6);
            if i % 2 == 0 && !blocked(root, r * 2.) {
                let foot = v(x, y, -0.2);
                self.spike(
                    skin.loose,
                    &[
                        (foot - Z * 0.4, r * 1.8),
                        (foot, r * 1.8),
                        (foot + Z * (0.2 + up * 0.3), r * 1.1),
                        (foot + Z * (0.2 + up), r * 0.2),
                    ],
                    fine[0],
                    fine[1],
                    rough,
                )?;
            }
        }
        for i in 0..pillars {
            let a = TAU * (i as f64 + 0.5) / pillars as f64;
            let [cx, cy] = outline(a, PLAN);
            let k = self.rng.between(0.42, 0.56);
            let r = 0.035 * small * self.rng.between(0.8, 1.3);
            let mut p = v(half.x * k * cx, half.y * k * cy, 0.);
            if blocked(p, r * 1.6) {
                p.x = (lane + r * 1.7) * if p.x < 0. { -1. } else { 1. };
            }
            let top = ceiling(p.x, p.y);
            self.spike(
                skin.loose,
                &[
                    (p - Z * 0.7, r * 1.7),
                    (p - Z * 0.3, r * 1.7),
                    (p + Z * top * 0.16, r * 1.1),
                    (p + Z * top * 0.5, r * 0.8),
                    (p + Z * top * 0.85, r * 1.2),
                    (p + Z * (top + depth_of + 0.3), r * 2.1),
                ],
                2 * fine[0],
                2 * fine[1],
                rough,
            )?;
        }
        for _ in 0..stones {
            let a = self.rng.between(0., TAU);
            let [cx, cy] = outline(a, PLAN);
            let r = (0.02 * small).clamp(0.2, 1.4) * self.rng.between(0.5, 1.5);
            let k = self.rng.between(0.9, 1.0);
            let p = v(half.x * k * cx, half.y * k * cy, r * 0.25);
            if !blocked(p, r * 1.4) {
                self.stone(skin.loose, p, r)?;
            }
        }
        // Closed parts at the foot, between the openings.
        let gaps: Vec<_> = us
            .windows(2)
            .map(|s| {
                let mid = 0.5 * (s[0] + s[1]);
                let near = |a: f64, d: f64| (mid - a).abs() < d;
                let open = |&(a, d, _): &(f64, f64, f64)| near(a, d) || near(a + TAU, d);
                let d = (dome(s[1], 0.).0 - dome(s[0], 0.).0).abs();
                (!gates.iter().any(open)).then_some(d.x.min(d.y))
            })
            .collect();
        let spare = PARTS.saturating_sub(self.body.parts.len()) / low;
        let closed = gaps.iter().flatten().count();
        for [a, b] in finer(&gaps, n, spare.saturating_sub(closed).min(40)) {
            self.sheet(
                skin.shell,
                [&[a as f64, b as f64], &vs[..=low]],
                [b - a, n],
                |t, u| shell(cell(&us, n, t), u),
                |_, _| false,
            )?;
        }
        Ok(())
    }

    /// Level rings one above the other, given from either end. Grooves run
    /// down the sides like flowstone. `n` steps between two given rings.
    fn spike(
        &mut self,
        mat: &str,
        line: &[(Vec3, f64)],
        sides: usize,
        n: usize,
        rough: f64,
    ) -> Result<()> {
        let mut line = line.to_vec();
        line.sort_by(|a, b| a.0.z.total_cmp(&b.0.z));
        let last = line.len() - 1;
        let wide = line.iter().fold(0_f64, |r, p| r.max(p.1));
        let seed = (self.rng.unit() * 4e9) as u32;
        let ring = |p: Vec3, r: f64, even: bool| {
            (0..sides)
                .map(|i| {
                    let (s, c) = libm::sincos(TAU * i as f64 / sides as f64);
                    // The caps at both ends have to be convex.
                    let k = if even {
                        1.
                    } else {
                        let long = p.z / wide;
                        let groove = noise(v(2.6 * c, 2.6 * s, 0.35 * long), seed) - 0.5;
                        let lump = noise(v(1.3 * c, 1.3 * s, 1.1 * long), seed ^ 9) - 0.5;
                        1. + (0.3 + 0.5 * rough) * groove + (0.2 + 0.5 * rough) * lump
                    };
                    p + v(c, s, 0.) * (r * k)
                })
                .collect::<Vec<_>>()
        };
        let mut rings = vec![];
        for (j, w) in line.windows(2).enumerate() {
            // Radii pass through every given value without overshooting.
            let short = (w[1].0.z - w[0].0.z).abs() < 0.8 * wide;
            let n = if short { 1 } else { n };
            for a in 0..n {
                let t = a as f64 / n as f64;
                let ease = t * t * (3. - 2. * t);
                let r = w[0].1 + (w[1].1 - w[0].1) * (0.5 * t + 0.5 * ease);
                rings.push(ring(w[0].0.lerp(w[1].0, t), r, j == 0 && a == 0));
            }
        }
        rings.push(ring(line[last].0, line[last].1, true));
        self.loft(mat, &rings, "fan")
    }

    fn stone(&mut self, mat: &str, p: Vec3, r: f64) -> Result<()> {
        let size = v(
            r * self.rng.between(0.9, 1.4),
            r * self.rng.between(0.8, 1.2),
            r * self.rng.between(0.6, 0.9),
        );
        self.outcrop(mat, size, p, 9, 0.2, 1)
    }

    fn gorge(&mut self, skin: &Skin<'_>, size: Vec3, w: &mut Words<'_>) -> Result<()> {
        let rough = w.limited("rough", 0.5, 0., 1.)?;
        let n = w.n("cells", 6, 16)?;
        let bends = w.whole("bends", 2, 12)?;
        let [width, depth, height] = size.to_array();
        let sway = w.len(
            "sway",
            (0.7 * width).min(0.16 * depth / bends.max(1) as f64),
        )?;
        let slope = w.limited("slope", 0.22, 0., 1.5)?;
        let ledges = w.whole("ledges", 4, 12)?;
        let stones = w.whole("stones", ((depth / 6.) as usize).min(40), 48)?;
        range(sway, 0., depth)?;
        let seed = self.rng.0;
        let phase = PI * bends as f64 / depth;
        // Middle of the way and half its extent along X. Every point keeps its
        // own Y, so even steep slopes in narrow bends never fold.
        let way = |y: f64| {
            let (s, c) = libm::sincos((y + 0.5 * depth) * phase);
            let slant = sway * phase * c;
            (
                v(sway * s, y, 0.),
                0.5 * width * (1. + slant * slant).sqrt(),
            )
        };
        let depth_of = rough * 0.3 * width.min(height);
        let grain = 0.6 * width.min(height);
        let thick = (0.45 * width).max(2.);
        let us: Vec<_> = {
            let k = pieces(depth, (width * 0.35).max(3.), 20);
            knots(-0.5 * depth, 0.5 * depth, k)
                .chain([0.5 * depth])
                .collect()
        };
        let vs = [0., (3. / height).min(0.25), 0.5, 0.76, 1.];
        // Two walls of four rows, two rows of floor and the stones.
        let rest = 10 * (us.len() - 1) + stones;
        for sign in [-1., 1.] {
            let wall = |z: f64, y: f64| {
                let (c, half) = way(y);
                let out = X * sign;
                let bottom = z == 0.;
                // Horizontal beds with a shelf on top of each one.
                let p = c + out * half + Z * (z * height);
                let tilt = 0.6 * noise(p / (grain * 3.), seed ^ 21);
                let step = if ledges > 0 {
                    let q = z * ledges as f64 + tilt;
                    let f = q.floor();
                    ((f + power(q - f, 5.)) - tilt).max(0.) / ledges as f64
                } else {
                    z
                };
                let push = slope * height * step + depth_of * relief(p, grain, seed);
                let mut front = p + out * push;
                let mut back = c + out * (half + slope * height + depth_of + thick) + Z * p.z;
                if bottom {
                    front.z = -0.6;
                    back.z = -0.6;
                }
                [front, back]
            };
            let extra = PARTS.saturating_sub(rest) / 2;
            let gaps: Vec<_> = us
                .windows(2)
                .map(|s| {
                    let [a, b] = [s[0], s[1]].map(|y| way(y).0.x + sign * way(y).1);
                    Some((b - a).abs().min(s[1] - s[0]))
                })
                .collect();
            for [a, b] in finer(&gaps, n, extra.min(20)) {
                let along = [a as f64, b as f64];
                let foot = |z: f64, t: f64| wall(z, cell(&us, n, t));
                if sign > 0. {
                    let grid: [&[f64]; 2] = [&along, &vs[..2]];
                    self.sheet(
                        skin.shell,
                        grid,
                        [b - a, n],
                        |t, z| foot(z, t),
                        |_, _| false,
                    )?;
                } else {
                    let grid: [&[f64]; 2] = [&vs[..2], &along];
                    self.sheet(skin.shell, grid, [n, b - a], foot, |_, _| false)?;
                }
            }
            let vs = &vs[1..];
            if sign > 0. {
                self.sheet(
                    skin.shell,
                    [&us, vs],
                    [n, n],
                    |y, z| wall(z, y),
                    |_, _| false,
                )?;
            } else {
                self.sheet(skin.shell, [vs, &us], [n, n], wall, |_, _| false)?;
            }
        }
        let spare = depth_of + 0.1 * slope * height + 0.5;
        self.sheet(
            skin.floor,
            [&us, &[-1., 0., 1.]],
            [n, n],
            |y, t| {
                let (c, half) = way(y);
                let p = c - X * (t * (half + spare));
                [p - Z * (0.09 * relief(p, 3.1, seed ^ 5)), p - Z * 0.8]
            },
            |_, _| false,
        )?;
        for _ in 0..stones {
            let y = self.rng.between(-0.48, 0.48) * depth;
            let sign = if self.rng.unit() < 0.5 { -1. } else { 1. };
            let r = (0.035 * width).clamp(0.2, 2.) * self.rng.between(0.5, 1.6);
            let (c, half) = way(y);
            let p = c + X * (sign * half * self.rng.between(0.84, 1.04)) + Z * (r * 0.25);
            self.stone(skin.loose, p, r)?;
        }
        Ok(())
    }

    /// A ring of mountains around open ground.
    fn ridge(&mut self, skin: &Skin<'_>, size: Vec3, w: &mut Words<'_>) -> Result<()> {
        let rough = w.limited("rough", 0.6, 0., 1.)?;
        let n = w.n("cells", 6, 16)?;
        let [width, depth, height] = size.to_array();
        let band = w.limited_len("band", 1.7 * height, 0.2 * height, 2000.)?;
        let sink = w.len("sink", 0.6)?;
        range(sink, 0., 500.)?;
        let seed = self.rng.0;
        let us: Vec<_> = knots(-PI, PI, 40).chain([PI]).collect();
        // A steep foot shows where the open ground ends. It reaches above
        // the ground, which may lie as high as the foot is sunk.
        let base = (2. * sink + 2.5).min(0.38 * height);
        let step = (0.35 * base / band).min(0.1);
        let foot = |a: f64| {
            // The closing edge uses the same angle as the first one.
            let [x, y] = outline(if a == PI { -PI } else { a }, PLAN);
            (v(0.5 * width * x, 0.5 * depth * y, 0.), v(x, y, 0.))
        };
        let surface = |a: f64, t: f64| {
            let (foot, out) = foot(a);
            let p = foot + out * (band * t);
            let q = foot / (1.7 * height);
            let crest = 1. - (2. * noise(q, seed ^ 3) - 1.).abs();
            let peak = 0.4 + 0.5 * crest * crest + 0.25 * noise(q * 2.7, seed ^ 13);
            let rise = if t < 0.62 {
                power(t / 0.62, 1.35)
            } else {
                1. - 0.75 * (t - 0.62) / 0.38
            };
            let cut = relief(p, 0.75 * height, seed) * rough;
            let bank = (t / step).min(1.) * (0.85 + 0.4 * noise(p / 4., seed ^ 29));
            let z = base * bank + (height - base) * rise * peak * (1.1 - 0.7 * cut);
            // Only the foot reaches into the ground. Boxes around the rock
            // above it then stay over the head of a player at the edge.
            let below = if t > step { 0.8 * base } else { -1. };
            [p + Z * (z - sink), p + Z * (below - sink)]
        };
        let gaps: Vec<_> = us
            .windows(2)
            .map(|s| {
                let d = (foot(s[1]).0 - foot(s[0]).0).abs();
                Some(d.x.min(d.y))
            })
            .collect();
        // Both lower rows follow the corners in short pieces.
        for [a, b] in finer(&gaps, n, 40) {
            let ends = [a as f64, b as f64];
            let at = |t, u| surface(cell(&us, n, t), u);
            self.sheet(skin.shell, [&ends, &[0., step]], [b - a, 2], at, |_, _| {
                false
            })?;
            let above = |t, u: f64| at(t, u.max(step + 1e-9));
            self.sheet(
                skin.shell,
                [&ends, &[step, 0.2]],
                [b - a, n],
                above,
                |_, _| false,
            )?;
        }
        self.sheet(
            skin.shell,
            [&us, &[0.2, 0.62]],
            [n, 2 * n],
            surface,
            |_, _| false,
        )?;
        self.sheet(skin.shell, [&us, &[0.62, 1.]], [n, n], surface, |_, _| {
            false
        })?;
        Ok(())
    }
}
