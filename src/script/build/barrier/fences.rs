//! Fences of wood and iron, palisades and hedges. A piece brings the post at
//! its start, the last one of a line stands alone.
use super::*;

impl Builder<'_> {
    /// An upright post that starts below the ground.
    fn post(
        &mut self,
        k: &Work<'_>,
        mat: &str,
        x: f64,
        [wide, high]: [f64; 2],
        salt: usize,
    ) -> Result<()> {
        let mut rng = k.rng("post", salt);
        let loss = k.loss(x);
        let keep = 1. - 0.85 * loss;
        let mut tilt = |amount: f64| (0.012 + amount * loss) * rng.between(-1., 1.);
        let lean = [tilt(0.16), tilt(0.22)];
        let base = k.at(x, 0., 0.);
        let up = if loss > 0.35 { high * keep } else { high };
        let n = if k.coarse > 0 { 4 } else { 8 };
        let ring = |z: f64, r: f64, salt: i64| {
            (0..n)
                .map(|i| {
                    let (s, c) = libm::sincos(TAU * (i as f64 + 0.5) / n as f64);
                    // A square section with worked edges.
                    let m = c.abs().max(s.abs());
                    let q = r / if n == 4 { m } else { 0.55 * m + 0.45 };
                    let rough = if up < high && salt == 9 {
                        0.18_f64.min(1.6 * wide) * hash(k.seed, i as i64, x as i64)
                    } else {
                        0.
                    };
                    let z = z - rough;
                    base + v(q * c + lean[0] * z.max(0.), q * s + lean[1] * z.max(0.), z)
                })
                .collect::<Vec<_>>()
        };
        let r = 0.5 * wide;
        let mut rings = vec![ring(-0.4, r, 0), ring(up - 0.045, 0.94 * r, 9)];
        if up >= high {
            rings.push(ring(up, 0.6 * r, 0));
        }
        self.prism(mat, rings)
    }
    /// The last post of a line, or a thicker one beside a gate.
    pub(super) fn stake(&mut self, k: &Work<'_>) -> Result<()> {
        if k.kind == "iron" {
            let mat = k.mat(0).to_owned();
            return self.standard(k, &mat, 0., k.high);
        }
        let mat = k.mat(0).to_owned();
        self.post(k, &mat, 0., [k.thick, k.high], 0)
    }
    /// A split or sawn rail along the fence with a little sag.
    fn rail(
        &mut self,
        k: &Work<'_>,
        mat: &str,
        [a, b]: [f64; 2],
        [y, z]: [f64; 2],
        [thick, tall]: [f64; 2],
        rng: &mut Rng,
    ) -> Result<()> {
        let n = if k.coarse > 0 { 4 } else { 6 };
        let m = if k.coarse > 0 { 1 } else { 3 };
        let end = rng.between(-0.02, 0.02);
        let rings = (0..=m)
            .map(|j| {
                let t = j as f64 / m as f64;
                let x = a + (b - a) * t;
                let sag = -0.03 * (PI * t).sin() + end * t;
                (0..n)
                    .map(|i| {
                        let (s, c) = libm::sincos(TAU * (i as f64 + 0.5) / n as f64);
                        let r = 1. + 0.16 * hash(k.seed, i as i64, (z * 100.) as i64);
                        k.at(x, y + 0.62 * thick * c * r, z + sag + 0.62 * tall * s * r)
                    })
                    .collect()
            })
            .collect();
        self.prism(mat, rings)
    }
    fn wall_box(&mut self, k: &Work<'_>, half: f64, high: f64) {
        // A broken fence lets people through where most of it is gone.
        let n = if k.decay.ruin > 0. { 3 } else { 1 };
        let xs = steps(0., k.long, n);
        for p in xs.windows(2) {
            let loss = k.loss(0.5 * (p[0] + p[1]));
            if loss < 0.5 {
                self.hull(
                    k,
                    [p[0], -half, -0.4],
                    [p[1], half, high * (1. - 0.5 * loss)],
                    k.slope,
                );
            }
        }
    }
    pub(super) fn rails(&mut self, k: &Work<'_>) -> Result<()> {
        let [wood, board] = [0, 1].map(|i| k.mat(i).to_owned());
        self.post(k, &wood, 0., [k.thick, k.high], 0)?;
        let n = if k.high > 0.9 { 3 } else { 2 };
        for i in 0..n {
            let mut rng = k.rng("rail", i);
            let z = k.high * (0.86 - 0.29 * i as f64 * 3. / n as f64);
            let off = rng.unit();
            let gone = 1.15 * k.loss(0.5 * k.long);
            if gone > 0.25 + 0.75 * off {
                continue;
            }
            // One end has come loose first.
            if gone > 0.1 + 0.5 * off {
                let far = 0.94 * k.long;
                let (a, b) = (k.at(0., 0.05, z), k.at(far, 0.35, 0.05));
                self.bar(&board, a, b, [0.05, 0.09])?;
                continue;
            }
            let side = 0.012 * rng.between(-1., 1.);
            self.rail(
                k,
                &board,
                [-0.05, k.long + 0.05],
                [side, z],
                [0.06, 0.11],
                &mut rng,
            )?;
        }
        self.wall_box(k, 0.5 * k.thick, k.high);
        Ok(())
    }
    pub(super) fn planks(&mut self, k: &Work<'_>) -> Result<()> {
        let [wood, board] = [0, 1].map(|i| k.mat(i).to_owned());
        let (l, h) = (k.long, k.high);
        self.post(k, &wood, 0., [k.thick, 0.97 * h], 0)?;
        let back = 0.5 * k.thick;
        for (i, z) in [0.2 * h, 0.78 * h].into_iter().enumerate() {
            let mut rng = k.rng("rail", i);
            if k.loss(0.5 * l) < 0.35 + 0.6 * rng.unit() {
                self.rail(
                    k,
                    &board,
                    [-0.03, l + 0.03],
                    [-0.6 * back, z],
                    [0.045, 0.08],
                    &mut rng,
                )?;
            }
        }
        let n = (l / 0.155).round() as usize;
        for i in 0..n {
            let mut rng = k.rng("board", i);
            let step = l / n as f64;
            let x = (i as f64 + 0.5) * step;
            let wide = 0.5 * step - rng.between(0.004, 0.011);
            let up = h + rng.between(-0.035, 0.03);
            let tilt = rng.between(-0.008, 0.008);
            let (gone, broken) = (rng.unit(), rng.between(0.25, 0.8));
            let y = -back - 0.012 - rng.between(0., 0.004);
            let low = 0.05 + rng.between(-0.015, 0.02);
            let loss = 1.2 * k.loss(x);
            if loss > 0.2 + 0.8 * gone {
                continue;
            }
            let short = loss > 0.08 + 0.75 * gone;
            let up = if short { up * broken } else { up };
            let point = if short { rng.between(-0.09, 0.09) } else { 0. };
            let peak = if short { 0.03 } else { 0.075 };
            let mut line = vec![
                [-wide, low],
                [wide, low],
                [wide, up - peak + point],
                [-wide, up - peak - point],
            ];
            line.insert(3, [0.3 * wide, up]);
            let ring = |y: f64| {
                line.iter()
                    .map(|[a, z]| {
                        let p = k.at(x, y, 0.);
                        p + v(a + tilt * z, 0., *z)
                    })
                    .collect::<Vec<_>>()
            };
            let mat = if rng.unit() < 0.7 {
                &wood
            } else {
                &k.mat(2).to_owned()
            };
            self.prism(mat, vec![ring(y - 0.012), ring(y + 0.012)])?;
        }
        self.wall_box(k, back + 0.02, h);
        Ok(())
    }
    pub(super) fn wattle(&mut self, k: &Work<'_>) -> Result<()> {
        let [stake, rod] = [0, 1].map(|i| k.mat(i).to_owned());
        let other = k.mat(4).to_owned();
        let bays = 6;
        let step = k.long / bays as f64;
        for i in 0..bays {
            let mut rng = k.rng("stake", i);
            let up = k.high + rng.between(0.03, 0.16);
            let x = i as f64 * step;
            self.post(k, &stake, x, [0.05, up], i)?;
        }
        // Rods pass the stakes on alternating sides.
        let r = if k.coarse > 0 { 0.032 } else { 0.021 };
        let rows = ((k.high - 0.05) / (1.86 * r)) as usize;
        for j in 0..rows {
            let mut rng = k.rng("rod", j);
            let z = 0.04 + r + j as f64 * 1.86 * r;
            let side = if j % 2 == 0 { 1. } else { -1. };
            let thick = r * rng.between(0.88, 1.12);
            let color = rng.unit();
            let n = 2 * bays;
            let there = |i: usize| {
                let x = i as f64 * 0.5 * step;
                let ragged = hash(k.seed, i as i64 / 2, j as i64 / 2);
                k.loss(x) <= 1. - (z / k.high + 0.2 * (ragged - 0.5)).min(0.99)
            };
            let mut from = 0;
            for i in 0..=n + 1 {
                if i <= n && there(i) {
                    continue;
                }
                if i > from + 1 {
                    let pts: Vec<_> = (from..i)
                        .map(|i| {
                            let x = i as f64 * 0.5 * step;
                            // Over the stakes in front or behind, straight between.
                            let y = match i % 4 {
                                0 => side,
                                2 => -side,
                                _ => 0.,
                            };
                            (k.at(x, y * (0.026 + 0.6 * r), z), thick)
                        })
                        .collect();
                    let mat = if color < 0.7 { &rod } else { &other };
                    let sides = if k.coarse > 0 { 3 } else { 5 };
                    self.tube(mat, &pts, sides, 1, 0., 0.)?;
                }
                from = i + 1;
            }
        }
        self.wall_box(k, 0.07, k.high);
        Ok(())
    }
    pub(super) fn palisade(&mut self, k: &Work<'_>) -> Result<()> {
        let l = k.long;
        let n = (l / k.thick).round().max(1.) as usize;
        let step = l / n as f64;
        for i in 0..n {
            let mut rng = k.rng("log", i);
            let x = (i as f64 + 0.5) * step;
            let r = 0.5 * step * rng.between(0.98, 1.16);
            let up = k.high * rng.between(0.95, 1.05);
            let lean = [0.012, 0.018].map(|a| rng.between(-a, a));
            let y = rng.between(-0.02, 0.02);
            let (gone, broken) = (rng.unit(), rng.between(0.2, 0.75));
            let color = rng.unit();
            let loss = 1.15 * k.loss(x);
            if loss > 0.3 + 0.7 * gone {
                continue;
            }
            let short = loss > 0.1 + 0.6 * gone;
            let top = if short { up * broken } else { up };
            let tilt = if loss > 0.1 {
                0.1 * loss * (gone - 0.5) * 4.
            } else {
                0.
            };
            let sides = [9, 6, 4][k.coarse];
            let base = k.at(x, y, 0.);
            let ring = |z: f64, r: f64, jag: f64| {
                (0..sides)
                    .map(|a| {
                        let (s, c) = libm::sincos(TAU * a as f64 / sides as f64);
                        let q = r * (1. + 0.07 * hash(k.seed, a as i64, i as i64));
                        let z = z + jag * (hash(k.seed, a as i64, 50 + i as i64) - 0.5);
                        let h = z.max(0.);
                        base + v(q * c + lean[0] * h, q * s + (lean[1] + tilt) * h, z)
                    })
                    .collect::<Vec<_>>()
            };
            let mut rings = vec![ring(-0.6, r, 0.)];
            if short {
                rings.extend([ring(top - 0.2, 0.96 * r, 0.), ring(top, 0.75 * r, 0.24)]);
            } else {
                rings.extend([
                    ring(0.5 * top, 0.98 * r, 0.),
                    ring(top - 2.1 * r, 0.92 * r, 0.03),
                    ring(top, 0.12 * r, 0.),
                ]);
            }
            let mat = k.mat(if color < 0.6 { 0 } else { 2 }).to_owned();
            self.prism(&mat, rings)?;
        }
        // Beams on the inner side hold the logs together.
        let beam = k.mat(1).to_owned();
        for (i, z) in [0.28, 0.72].into_iter().enumerate() {
            let mut rng = k.rng("beam", i);
            if k.loss(0.5 * l) < 0.25 + 0.6 * rng.unit() {
                let y = 0.5 * k.thick + 0.05;
                self.rail(
                    k,
                    &beam,
                    [-0.04, l + 0.04],
                    [y, z * k.high],
                    [0.1, 0.13],
                    &mut rng,
                )?;
            }
        }
        self.wall_box(k, 0.5 * k.thick, k.high);
        Ok(())
    }
    /// The tip of an iron bar.
    pub(super) fn spear(&mut self, k: &Work<'_>, mat: &str, at: Vec3, r: f64) -> Result<()> {
        if k.coarse > 0 {
            return Ok(());
        }
        let rings = [(-0.004, 0.55), (0.02, 1.25), (0.05, 1.), (0.115, 0.12)]
            .map(|(z, q)| {
                (0..4)
                    .map(|i| at + radial(TAU * i as f64 / 4.) * (q * r) + Z * z)
                    .collect::<Vec<_>>()
            })
            .to_vec();
        self.prism(mat, rings)
    }
    /// A square iron post with a ball.
    fn standard(&mut self, k: &Work<'_>, mat: &str, x: f64, high: f64) -> Result<()> {
        let p = k.at(x, 0., 0.);
        self.bar(mat, p - Z * 0.2, p + Z * (high + 0.08), [0.055, 0.055])?;
        if k.coarse == 0 {
            self.block(mat, p + Z * (high + 0.09), v(0.085, 0.085, 0.025), O)?;
            self.sphere(mat, p + Z * (high + 0.145), Vec3::splat(0.048), O, 10)?;
        }
        Ok(())
    }
    pub(super) fn iron(&mut self, k: &Work<'_>) -> Result<()> {
        // A low wall carries the railing.
        let low = (0.26 * k.high).min(0.5);
        let sill = low + 0.13;
        let base = Work {
            kind: "ashlar",
            mats: vec![k.mat(1), k.mat(2), k.mat(1), k.mat(3), k.mat(4), k.mat(5)],
            high: low,
            // The iron rusts away long before the stones fall.
            decay: Decay {
                ruin: 0.55 * k.decay.ruin,
                ..k.decay
            },
            ..*k
        };
        self.stones(
            &Work {
                coarse: k.coarse.min(1),
                ..base
            },
            &mut Words::default(),
        )?;
        let metal = k.mat(0).to_owned();
        let (l, h) = (k.long, k.high);
        if k.loss(0.) < 0.8 {
            self.standard(k, &metal, 0., h)?;
        }
        let rails = [sill + 0.09, h - 0.24, h - 0.1];
        let lost = k.loss(0.5 * l);
        for z in rails {
            if lost < 0.55 {
                let (a, b) = (k.at(0., 0., z), k.at(l, 0., z));
                self.bar(&metal, a, b, [0.014, 0.034])?;
            }
        }
        let n = (l / 0.125).round() as usize;
        for i in 1..n {
            let mut rng = k.rng("bar", i);
            let x = l * i as f64 / n as f64;
            let (gone, bend) = (rng.unit(), rng.between(-1., 1.));
            let loss = 1.2 * k.loss(x);
            if loss > 0.12 + 0.88 * gone || lost >= 0.55 {
                continue;
            }
            let a = k.at(x, 0., sill - 0.03);
            let off = v(0.5, 1., 0.) * (0.3 * loss * bend);
            let b = k.at(x, 0., h) + off;
            self.bar(&metal, a, b, [0.018, 0.018])?;
            self.spear(k, &metal, b, 0.021)?;
            // Rings between the two upper rails.
            if k.coarse == 0 && loss <= 0. {
                let mid = k.at(x + 0.5 * l / n as f64, 0., h - 0.17);
                let d = json!({"torus":{"major":0.047,"minor":0.0065,"segments":10,"rings":4}});
                self.shape(&metal, d, mid, X * 90., Vec3::ONE)?;
            }
        }
        if lost < 0.4 {
            self.hull(k, [0., -0.03, low], [l, 0.03, h], k.slope);
        }
        Ok(())
    }
    /// A clipped hedge. Its whole surface is one mesh of small leaves.
    pub(super) fn hedge(&mut self, k: &Work<'_>) -> Result<()> {
        let (l, h) = (k.long, k.high);
        let size = [0.075, 0.17, 0.5][k.coarse];
        let half = 0.5 * k.thick;
        let nx = ((l / size) as usize).max(2);
        // From the foot in front over the top to the foot behind.
        let round = 0.16_f64.min(0.6 * half);
        let mut line: Vec<[f64; 2]> = vec![];
        let corners = [
            [-0.8 * half, 0.02],
            [-half, 0.25 * h],
            [-0.94 * half, h - round],
            [-0.94 * half + 0.7 * round, h],
            [0.94 * half - 0.7 * round, h],
            [0.94 * half, h - round],
            [half, 0.25 * h],
            [0.8 * half, 0.02],
        ];
        for p in corners.windows(2) {
            let long = (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1]);
            let n = (long / size).round().max(1.) as usize;
            for i in 0..n {
                let t = i as f64 / n as f64;
                line.push([0, 1].map(|j| p[0][j] + (p[1][j] - p[0][j]) * t));
            }
        }
        line.push(corners[7]);
        let m = line.len();
        let open = [!k.join[0], !k.join[1]];
        let shape = |power: f64| {
            let body = |i: usize, j: usize| -> Vec3 {
                // Every other row is shifted, so that no rows of squares show.
                let inner = f64::from(u8::from(i > 0 && i < nx && j > 0 && j + 1 < m));
                let rough = [4, 5].map(|s| hash(k.seed.wrapping_add(s), i as i64, j as i64) - 0.5);
                let shift = power * inner * (0.25 * [1., -1.][j % 2] + 0.36 * rough[0]);
                let x = l * (i as f64 + shift) / nx as f64;
                // Neighbours meet in the same outline.
                let calm = (x.min(l - x) / 0.3).clamp(0., 1.);
                let turn = f64::from(k.seed % 89);
                let bulge = 0.03
                    * power
                    * calm
                    * (libm::sin(3.1 * x + turn + 0.21 * j as f64)
                        + libm::sin(7.3 * x - 0.5 * j as f64 + 2. * turn));
                let keep = (1. - 0.9 * k.loss(x)).max(0.12);
                let ragged = 1. + 0.1 * k.loss(x) * calm * libm::sin(9. * x + 5. * turn);
                let mut place = line[j];
                if inner > 0. {
                    let to = line[if rough[1] < 0. { j - 1 } else { j + 1 }];
                    place = [0, 1]
                        .map(|e| place[e] + (to[e] - place[e]) * 0.4 * power * rough[1].abs());
                }
                let [y, z] = place;
                let r = 1. + bulge / half;
                let wide = 0.45 + 0.55 * keep;
                k.at(x, y * r * wide, z * keep * ragged + bulge * z / h)
            };
            let mut points: Vec<Vec3> = vec![];
            for i in 0..=nx {
                points.extend((0..m).map(|j| body(i, j)));
            }
            let id = |i: usize, j: usize| (i * m + j) as u32;
            let mut faces: Vec<[u32; 3]> = vec![];
            let corners =
                |i: usize, j: usize| [id(i, j), id(i, j + 1), id(i + 1, j + 1), id(i + 1, j)];
            let normals: Vec<Vec3> = (0..nx * (m - 1))
                .map(|n| {
                    let p = corners(n / (m - 1), n % (m - 1)).map(|i| points[i as usize]);
                    (p[3] - p[1]).cross(p[2] - p[0])
                })
                .collect();
            // Each square becomes a leaf that stands out to one side.
            let mut leaf = |points: &mut Vec<Vec3>, i: usize, j: usize| {
                let q = corners(i, j);
                let p = q.map(|i| points[i as usize]);
                let normal = normals[i * (m - 1) + j];
                let long = normal.length();
                if long < 1e-9 || k.coarse == 2 || power == 0. {
                    faces.extend([[q[0], q[1], q[2]], [q[0], q[2], q[3]]]);
                    return;
                }
                let mid = (p[0] + p[1] + p[2] + p[3]) * 0.25;
                // A pressed square carries a small leaf.
                let reach = size.min(0.5 * long / (p[2] - p[0]).length().max(1e-6));
                let salt = |s: u32| hash(k.seed.wrapping_add(s), i as i64, j as i64);
                let [a, b, c] = [1, 2, 3].map(salt);
                let along = (p[1] - p[0]) * (0.8 * (a - 0.5)) + (p[3] - p[0]) * (0.8 * (b - 0.5));
                let mut tip = along + normal / long * (power * reach * (0.15 + 0.95 * c));
                // It stays on its side of the edges that it shares.
                let beside = [
                    (i > 0).then(|| (i - 1) * (m - 1) + j),
                    (j + 2 < m).then_some(i * (m - 1) + j + 1),
                    (i + 1 < nx).then_some((i + 1) * (m - 1) + j),
                    (j > 0).then(|| i * (m - 1) + j - 1),
                ];
                for (e, other) in beside.into_iter().enumerate() {
                    let up =
                        other.map_or(normal, |n| normal / long + normals[n].normalize_or_zero());
                    let (from, to) = (p[e], p[(e + 1) % 4]);
                    let across = (to - from).cross(up).normalize_or_zero();
                    let base = (mid - from).dot(across);
                    let far = (mid + tip - from).dot(across);
                    // Shares of the distance between the middle and the edge.
                    if far * base.signum() < 0.12 * base.abs() {
                        tip *= 0.88 * base.abs() / (base - far).abs();
                    }
                }
                points.push(mid + tip);
                let tip = points.len() as u32 - 1;
                faces.extend((0..4).map(|e| [q[e], q[(e + 1) % 4], tip]));
            };
            for i in 0..nx {
                for j in 0..m - 1 {
                    leaf(&mut points, i, j);
                }
            }
            // Both ends close around their middle, free ones bulge out.
            for (end, bushy) in [(0, open[0]), (nx, open[1])] {
                let out = if end == 0 { -1. } else { 1. };
                let mid = (0..m).map(|j| points[end * m + j]).sum::<Vec3>() / m as f64;
                let mut ring: Vec<u32> = (0..m).map(|j| id(end, j)).collect();
                let mut close = |a: u32, b: u32, c: u32| {
                    faces.push(if end == 0 { [a, c, b] } else { [a, b, c] });
                };
                for (step, share) in [0.72, 0.4].into_iter().enumerate().filter(|_| bushy) {
                    let from = points.len() as u32;
                    for j in 0..m {
                        let rough = hash(k.seed, j as i64, 900 + step as i64);
                        let far = out * size * (0.5 + 0.8 * step as f64 + 0.9 * rough);
                        let p = points[end * m + j];
                        points.push(mid + (p - mid) * share + X * far);
                    }
                    let next: Vec<u32> = (0..m as u32).map(|j| from + j).collect();
                    for j in 0..m {
                        let i = (j + 1) % m;
                        close(ring[j], ring[i], next[i]);
                        close(ring[j], next[i], next[j]);
                    }
                    ring = next;
                }
                let bulge = if bushy { 2. * out * size } else { 0. };
                points.push(mid + X * bulge);
                let tip = points.len() as u32 - 1;
                for j in 0..m {
                    close(ring[j], ring[(j + 1) % m], tip);
                }
            }
            for i in 0..nx {
                let q = [id(i, 0), id(i + 1, 0), id(i + 1, m - 1), id(i, m - 1)];
                faces.extend([[q[0], q[1], q[2]], [q[0], q[2], q[3]]]);
            }
            let quads: Vec<_> = (0..nx * (m - 1))
                .map(|n| corners(n / (m - 1), n % (m - 1)))
                .collect();
            let middles: Vec<_> = quads
                .iter()
                .map(|q| q.map(|i| points[i as usize]).into_iter().sum::<Vec3>() * 0.25)
                .collect();
            let volume: f64 = faces
                .iter()
                .map(|t| {
                    let [a, b, c] = t.map(|i| points[i as usize]);
                    a.dot(b.cross(c))
                })
                .sum();
            if volume < 0. {
                faces.iter_mut().for_each(|t| t.reverse());
            }
            let mesh = theo_geom::Mesh {
                vertices: points,
                triangles: faces,
            };
            (mesh, normals, middles)
        };
        // Where a broken hedge gets too tight for its leaves they are smaller.
        let mut made = shape(1.);
        for power in [0.5, 0.2, 0.] {
            if made.0.clone().validate().is_ok() {
                break;
            }
            made = shape(power);
        }
        let (mesh, normals, middles) = made;
        let ends = [0, nx].map(|end| mesh.vertices[end * m..(end + 1) * m].to_vec());
        let points: Vec<_> = mesh.vertices.into_iter().map(point).collect();
        let faces = mesh.triangles;
        let mat = k.mat((k.seed % 2) as usize).to_owned();
        self.body.nature = Nature::Soft;
        self.solid(
            &mat,
            json!({"mesh":{"vertices":points,"triangles":faces}}),
            O,
        )?;
        // Sprigs break the outline.
        let free = open.iter().filter(|o| **o).count();
        let sprigs = ((45. * l) as usize).saturating_sub(70 * free);
        for i in 0..if k.coarse == 0 { sprigs } else { 0 } {
            let mut rng = k.rng("sprig", i);
            let n = ((rng.unit() * normals.len() as f64) as usize).min(normals.len() - 1);
            let (p, normal) = (middles[n], normals[n].normalize_or_zero());
            let side = v(
                rng.between(-1., 1.),
                rng.between(-1., 1.),
                rng.between(-0.5, 0.9),
            );
            let end = p + (side * 0.6 + normal * rng.between(0.3, 0.9)) * rng.between(0.06, 0.11);
            let wide = rng.between(0.032, 0.052);
            let mat = k.mat(usize::from(rng.unit() < 0.7)).to_owned();
            self.leaflet(&mat, p, end, wide, Z + side * 0.4)?;
        }
        // A free end is as leafy as the sides.
        for (e, ring) in ends.iter().enumerate().filter(|e| open[e.0]) {
            let out = X * if e == 0 { -1. } else { 1. };
            let mid = ring.iter().copied().sum::<Vec3>() / m as f64;
            for i in 0..if k.coarse == 0 { 70 } else { 0 } {
                let mut rng = k.rng("end", 2 * i + e);
                let edge = ring[((rng.unit() * m as f64) as usize).min(m - 1)];
                let far = rng.unit().sqrt();
                let p = mid + (edge - mid) * (0.95 * far) + out * (1.3 * size * (1. - far * far));
                let side = v(0., rng.between(-1., 1.), rng.between(-0.7, 0.9)).normalize_or(Z);
                let end = p + (side + out * 0.4) * rng.between(0.12, 0.2);
                let mat = k.mat(usize::from(rng.unit() < 0.6)).to_owned();
                self.leaflet(&mat, p, end, rng.between(0.1, 0.15), out - side * 0.4)?;
            }
        }
        // Stems show at the foot.
        if k.coarse == 0 {
            let stem = k.mat(2).to_owned();
            for i in 0..5 {
                let mut rng = k.rng("stem", i);
                let x = (i as f64 + rng.between(0.2, 0.8)) * l / 5.;
                let y = 0.35 * half * rng.between(-1., 1.);
                let (a, b) = (
                    k.at(x, y, -0.15),
                    k.at(x, y, 0.3 * h * (1. - 0.8 * k.loss(x))),
                );
                self.rod(&stem, a, b, 0.025, 6)?;
            }
        }
        self.wall_box(k, 0.9 * half, h);
        Ok(())
    }
}
