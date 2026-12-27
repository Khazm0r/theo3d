//! What stands between the pieces of a wall: corners, ends, piers, leaves of
//! gates, the inside of towers and what has fallen off.
use super::lay::QUOIN;
use super::*;

/// Blocks stand this much before the wall.
const PROUD: f64 = 0.03;
const FOOT: f64 = -0.3;
/// The top of a broken wall is loose, nothing rests on so much of it.
const LOOSE: f64 = 0.5;
/// Whether something carries a slab over a stretch in X and one in Y.
type Holds<'a> = dyn Fn([f64; 2], [f64; 2]) -> bool + 'a;

/// Where two lines meet, each a point and a direction.
fn cross(p: [f64; 2], a: [f64; 2], q: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    let det = a[0] * b[1] - a[1] * b[0];
    let d = [q[0] - p[0], q[1] - p[1]];
    let t = (d[0] * b[1] - d[1] * b[0]) / det;
    [p[0] + a[0] * t, p[1] + a[1] * t]
}

impl Builder<'_> {
    /// One worked block over a convex outline.
    fn block_on(
        &mut self,
        k: &Work<'_>,
        mat: &str,
        line: &[[f64; 2]],
        [lo, hi]: [f64; 2],
        lift: impl Fn([f64; 2]) -> f64,
    ) -> Result<()> {
        let mid = [0, 1].map(|i| line.iter().map(|p| p[i]).sum::<f64>() / line.len() as f64);
        let c = 0.018;
        let ring = |z: f64, inset: f64| {
            line.iter()
                .map(|p| {
                    let d = [p[0] - mid[0], p[1] - mid[1]];
                    let far = d[0].hypot(d[1]);
                    let t = 1. - inset / far;
                    let q = [mid[0] + d[0] * t, mid[1] + d[1] * t];
                    v(q[0], q[1], z + lift(q))
                })
                .collect::<Vec<_>>()
        };
        let rings = if k.coarse > 0 {
            vec![ring(lo, 0.), ring(hi, 0.)]
        } else {
            vec![ring(lo, c), ring(lo + c, 0.), ring(hi - c, 0.), ring(hi, c)]
        };
        self.prism(mat, rings)
    }
    /// Lower and upper edge of the blocks that are still there.
    fn rows(&self, k: &Work<'_>, high: f64, full: f64, loss: f64) -> Vec<[f64; 2]> {
        let size = QUOIN.max(k.high / 14.);
        let n = ((high - FOOT) / size).round().max(1.) as usize;
        let z = steps(FOOT, high, n);
        z.windows(2)
            .enumerate()
            .take_while(|(i, p)| {
                let mut rng = k.rng("quoin", *i);
                loss <= 1. - (p[1] / full + rng.between(-0.04, 0.04)).min(0.995)
            })
            .map(|(_, p)| [p[0] + 0.004, p[1] - 0.004])
            .collect()
    }
    fn block_mat(k: &Work<'_>, i: usize) -> String {
        let pick = k.rng("block", i).unit();
        k.mat(if pick < 0.6 { 3 } else { 1 }).to_owned()
    }
    /// Blocks around the corner of two walls. X runs along the second one.
    pub(super) fn corner(&mut self, k: &Work<'_>, w: &mut Words<'_>) -> Result<()> {
        let turn = w.limited("turn", 90., -170., 170.)?;
        let before = w.limited("before", 0., -2., 2.)?;
        if turn.abs() < 1. {
            return Err(error("a corner needs turn= of at least one degree"));
        }
        let (s, c) = libm::sincos(turn.to_radians());
        let s_ = turn.signum();
        let half = 0.5 * k.thick + PROUD;
        // Directions of both walls and their outer sides.
        let (a, b) = ([c, -s], [1., 0.]);
        let (na, nb) = ([s, c], [0., 1.]);
        let off = |n: [f64; 2], d: f64| [n[0] * d, n[1] * d];
        let out = cross(off(na, -s_ * half), a, off(nb, -s_ * half), b);
        // Each wall runs on to the outer side of the other one.
        let end = |inner: ([f64; 2], [f64; 2]), outer: ([f64; 2], [f64; 2])| {
            cross(inner.0, inner.1, outer.0, outer.1)
        };
        let e_b = end((off(nb, s_ * half), b), (off(na, -s_ * half), a));
        let e_a = end((off(na, s_ * half), a), (off(nb, -s_ * half), b));
        // Without its walls a corner would be left as a pole.
        let loss = [-0.2, -0.1, 0., 0.1, 0.2].map(|u| k.decay.loss((k.cell + u).max(0.)));
        let loss = loss.into_iter().fold(0., f64::max);
        let rows = self.rows(k, k.high, k.high + 0.2, loss);
        // It can be left without the walls that are solid around it.
        let top = rows.last().map_or(0., |r| r[1]);
        if k.decay.ruin > 0. && top > 0.12 {
            let r = 0.5 * k.thick;
            self.hull(k, [-r, -r, FOOT], [r, r, top], 0.);
        }
        for (i, z) in rows.into_iter().enumerate() {
            let mut rng = k.rng("arm", i);
            let arm = k.long * rng.between(0.85, 1.1);
            let mat = Self::block_mat(k, i);
            let line = if i % 2 == 0 {
                let far = arm + out[0].max(e_b[0]);
                vec![out, [far, out[1]], [far, e_b[1]], e_b]
            } else {
                let along = |p: [f64; 2]| -(p[0] * a[0] + p[1] * a[1]);
                let far = arm + along(out).max(along(e_a));
                let at = |p: [f64; 2]| {
                    let d = far - along(p);
                    [p[0] - a[0] * d, p[1] - a[1] * d]
                };
                vec![out, at(out), at(e_a), e_a]
            };
            let slope = if i % 2 == 0 { k.slope } else { before };
            let dir = if i % 2 == 0 { b } else { a };
            self.block_on(k, &mat, &line, z, |p| {
                slope * (p[0] * dir[0] + p[1] * dir[1])
            })?;
        }
        Ok(())
    }
    /// Blocks at the free end of a wall, which runs on along X.
    pub(super) fn quoins(&mut self, k: &Work<'_>) -> Result<()> {
        let half = 0.5 * k.thick + PROUD;
        let loss = k.decay.loss(k.cell);
        for (i, z) in (self.rows(k, k.high, k.high + 0.2, loss).into_iter()).enumerate() {
            let mut rng = k.rng("arm", i);
            let far = k.long * if i % 2 == 0 { 1. } else { 0.6 } * rng.between(0.9, 1.1);
            let mat = Self::block_mat(k, i);
            let line = [[-PROUD, -half], [far, -half], [far, half], [-PROUD, half]];
            self.block_on(k, &mat, &line, z, |p| k.slope * p[0])?;
        }
        Ok(())
    }
    /// A square pier with a cap, for gates.
    pub(super) fn pier(&mut self, k: &Work<'_>) -> Result<()> {
        let half = 0.5 * k.long;
        let rows = self.rows(k, k.high, k.high + 0.1, k.decay.loss(k.cell));
        let whole = rows.len() == ((k.high - FOOT) / QUOIN.max(k.high / 14.)).round() as usize;
        let top = rows.last().map_or(0., |r| r[1]);
        for (i, z) in rows.into_iter().enumerate() {
            let cut = half * if i % 2 == 0 { 0.3 } else { -0.35 };
            let sides = [[-half, cut - 0.004], [cut + 0.004, half]];
            for (j, [a, b]) in sides.into_iter().enumerate() {
                let mat = Self::block_mat(k, 2 * i + j);
                let line = [[a, -half], [b, -half], [b, half], [a, half]];
                self.block_on(k, &mat, &line, z, |_| 0.)?;
            }
        }
        if whole {
            let r = half + 0.06;
            let square = |r: f64, z: f64| {
                [(-r, -r), (r, -r), (r, r), (-r, r)]
                    .map(|(x, y)| v(x, y, z))
                    .to_vec()
            };
            let z = k.high;
            let mat = k.mat(3).to_owned();
            self.prism(
                &mat,
                vec![
                    square(r - 0.03, z - 0.01),
                    square(r, z + 0.03),
                    square(r, z + 0.1),
                    square(0.35 * r, z + 0.1 + 0.42 * r),
                    square(0.12 * r, z + 0.12 + 0.46 * r),
                ],
            )?;
        }
        if top > 0.1 {
            let high = if whole { k.high + 0.1 } else { top };
            self.hull(k, [-half, -half, FOOT], [half, half, high], 0.);
        }
        Ok(())
    }
    /// One leaf of a gate, hinged at the origin and closed along X.
    pub(super) fn wing(&mut self, k: &Work<'_>) -> Result<()> {
        let (l, t, h) = (k.long, k.thick, k.high);
        if k.decay.loss(k.cell) > 0.25 || k.decay.ruin > 0.7 {
            return Ok(());
        }
        let low = 0.07;
        let [wood, board, iron] = [0, 1, 3].map(|i| k.mat(i).to_owned());
        if k.kind == "iron" {
            let metal = iron;
            for z in [low + 0.03, 0.55 * h, h - 0.12] {
                self.bar(&metal, v(0., 0., z), v(l, 0., z), [0.012, 0.035])?;
            }
            for x in [0.018, l - 0.018] {
                self.bar(&metal, v(x, 0., low), v(x, 0., h), [0.036, 0.036])?;
            }
            let n = (l / 0.12).round().max(2.) as usize;
            for x in &steps(0., l, n)[1..n] {
                let up = h + 0.1 * (PI * x / l).sin();
                self.bar(&metal, v(*x, 0., low), v(*x, 0., up), [0.016, 0.016])?;
                self.spear(k, &metal, v(*x, 0., up), 0.02)?;
            }
        } else if k.kind == "rails" {
            for i in 0..5 {
                let z = low + (h - low - 0.1) * libm::pow(i as f64 / 4., 0.85) + 0.04;
                self.bar(&board, v(0., 0., z), v(l, 0., z), [0.028, 0.085])?;
            }
            for x in [0.045, l - 0.04] {
                self.bar(&wood, v(x, 0., low), v(x, 0., h), [0.055, 0.075])?;
            }
            let (a, b) = (v(0.08, 0.024, low + 0.08), v(l - 0.08, 0.024, h - 0.1));
            self.bar(&board, a, b, [0.022, 0.08])?;
        } else {
            let n = (l / 0.16).round().max(2.) as usize;
            let round = if k.kind == "town" {
                0.
            } else {
                0.1 * h.min(1.6)
            };
            for i in 0..n {
                let mut rng = k.rng("board", i);
                let [a, b] = [i, i + 1].map(|i| l * i as f64 / n as f64);
                let top = |x: f64| h - round * (1. - (PI * x / l).sin());
                let d = 0.5 * t.min(0.045) + rng.between(-0.003, 0.003);
                let ring = |y: f64| {
                    [
                        (a + 0.004, low),
                        (b - 0.004, low),
                        (b - 0.004, top(b)),
                        (a + 0.004, top(a)),
                    ]
                    .map(|(x, z)| v(x, y, z))
                    .to_vec()
                };
                self.prism(&wood, vec![ring(-d), ring(d)])?;
            }
            let y = 0.5 * t.min(0.045) + 0.02;
            let (z0, z1) = (low + 0.16 * h, h - round - 0.14 * h);
            for z in [z0, z1] {
                self.bar(&board, v(0.02, y, z), v(l - 0.02, y, z), [0.04, 0.11])?;
                let strap = v(0.75 * l, -y + 0.012, z);
                self.bar(&iron, v(-0.03, -y + 0.012, z), strap, [0.008, 0.05])?;
            }
            let (a, b) = (v(0.06, y, z0 + 0.06), v(l - 0.08, y, z1 - 0.06));
            self.bar(&board, a, b, [0.034, 0.1])?;
        }
        self.hull(k, [0., -0.04, low], [l, 0.04, h], 0.);
        Ok(())
    }
    /// The inside of a tower: solid up to its room, a floor, a roof. In a ruin
    /// it follows the four walls around it.
    pub(super) fn heart(&mut self, k: &Work<'_>) -> Result<()> {
        // `thick` is the height of the room above the walk here.
        let (half, walk, top) = (0.5 * k.long, k.thick, k.high);
        let [main, slab] = [4, 3].map(|i| k.mat(i).to_owned());
        let inner = half - 0.2;
        // Middle of the walls, which run around it one after the other.
        let ring = half + 0.075;
        let left = |face: usize, s: f64| {
            let u = face as f64 + ((s + ring) / (2. * ring)).clamp(0., 1.);
            (1. - k.decay.loss(k.cell + u)) * (top + masonry::MERLON)
        };
        let least = |z: f64| {
            let all = (0..4).flat_map(|f| steps(-ring, ring, 24).into_iter().map(move |s| (f, s)));
            k.decay.ruin <= 0. || all.into_iter().all(|(f, s)| left(f, s) >= z)
        };
        let whole = least(walk + LOOSE);
        let n = if whole { 1 } else { 12 };
        let xs = steps(-inner, inner, n);
        let square = Work {
            slope: 0.,
            miter: [0.; 2],
            ..Work {
                mats: k.mats.clone(),
                ..*k
            }
        };
        // The filling has slid out where a wall no longer holds it.
        let foot = |x: f64, y: f64| {
            let sides = [[x, y], [y, -x], [-x, -y], [-y, x]].into_iter().enumerate();
            let slope = sides.map(|(f, [out, s])| left(f, s) + 0.9 * (inner - out));
            slope.fold(walk, f64::min)
        };
        let rough = |i: usize, j: usize| {
            let z = foot(xs[i], xs[j]);
            if whole || z >= walk {
                walk - 0.02
            } else {
                z - 0.3 * hash(k.seed, i as i64, j as i64)
            }
        };
        self.filling(&square, &main, [&xs, &xs], -1.2, rough)?;
        if whole {
            self.hull(k, [-inner, -inner, -1.2], [inner, inner, walk], 0.);
        } else {
            // Steps low enough that nobody stands far above the slope.
            let at = steps(-inner, inner, 6);
            for (y, x) in at
                .windows(2)
                .flat_map(|y| at.windows(2).map(move |x| (y, x)))
            {
                let rows = [1. / 6., 0.5, 5. / 6.];
                let places = rows.iter().flat_map(|a| rows.map(|b| [*a, b]));
                let sum: f64 = places
                    .map(|[a, b]| foot(x[0] + a * (x[1] - x[0]), y[0] + b * (y[1] - y[0])))
                    .sum();
                let z = sum / 9. - 0.15;
                if z > 0. {
                    self.hull(k, [x[0], y[0], -1.2], [x[1], y[1], z], 0.);
                }
            }
        }
        // Slabs, all of them or those that something still carries.
        let mut plate = |z: f64, holds: Option<&Holds<'_>>| -> Result<()> {
            let m = match holds {
                None if k.coarse > 0 => 1,
                None => 5,
                Some(_) => ((2. * inner / 0.9).ceil() as usize).max(5),
            };
            let at = steps(-inner, inner, m);
            for (j, y) in at.windows(2).enumerate() {
                for (i, x) in at.windows(2).enumerate() {
                    if holds.is_some_and(|h| !h([x[0], x[1]], [y[0], y[1]])) {
                        continue;
                    }
                    let mat = Self::block_mat(k, j * m + i);
                    let line = [[x[0], y[0]], [x[1], y[0]], [x[1], y[1]], [x[0], y[1]]];
                    let thin = line.map(|p| p.map(|v| v * 0.998));
                    self.block_on(k, &mat, &thin, [z - 0.14, z], |_| 0.)?;
                    if holds.is_some() && z > top {
                        let mid = v(0.5 * (x[0] + x[1]), 0.5 * (y[0] + y[1]), z - 0.27);
                        let size = v(x[1] - x[0], y[1] - y[0], 0.2);
                        self.block(&slab, mid, size, O)?;
                        self.hull(k, [x[0], y[0], z - 0.35], [x[1], y[1], z], 0.);
                    }
                }
            }
            Ok(())
        };
        if whole {
            plate(walk + 0.05, None)?;
        } else {
            let on = |x: [f64; 2], y: [f64; 2]| {
                x.iter()
                    .all(|x| y.iter().all(|y| foot(*x, *y) >= walk - 1e-6))
            };
            plate(walk + 0.05, Some(&on))?;
        }
        if least(top + LOOSE) {
            plate(top + 0.05, None)?;
            self.block(
                &slab,
                v(0., 0., top - 0.22),
                v(2. * inner, 2. * inner, 0.2),
                O,
            )?;
            self.hull(
                k,
                [-inner, -inner, top - 0.3],
                [inner, inner, top + 0.05],
                0.,
            );
        } else {
            // A broken roof is a ledge along the walls that still reach it.
            let on = |x: [f64; 2], y: [f64; 2]| {
                let stands = |f: usize, a: f64, b: f64| {
                    let mut all = steps(a.min(b) - 0.25, a.max(b) + 0.25, 8).into_iter();
                    all.all(|s| left(f, s) >= top + LOOSE)
                };
                let edge = inner - 1e-6;
                x[1] > edge && stands(0, y[0], y[1])
                    || y[1] > edge && stands(1, -x[0], -x[1])
                    || x[0] < -edge && stands(2, -y[0], -y[1])
                    || y[0] < -edge && stands(3, x[0], x[1])
            };
            plate(top + 0.05, Some(&on))?;
        }
        Ok(())
    }
    /// Stones, bricks or timber below a broken wall.
    pub(super) fn heap(&mut self, k: &Work<'_>) -> Result<()> {
        let (a, b, h) = (0.5 * k.long, 0.5 * k.thick, k.high);
        let timber = matches!(k.kind, "rails" | "planks" | "wattle" | "palisade" | "beams");
        let n = if k.kind == "shards" {
            [44, 22, 9]
        } else {
            [26, 14, 7]
        }[k.coarse];
        for i in 0..n {
            let mut rng = k.rng("fallen", i);
            let most = if k.kind == "shards" { 44. } else { 26. };
            let far = libm::sqrt((i as f64 + 0.5) / most);
            let t = i as f64 * 2.399_963 + rng.between(-0.4, 0.4);
            let (s, c) = libm::sincos(t);
            let (x, y) = (a * far * c, b * far * s);
            let ground = h * (1. - far * far) * 0.75;
            let turn = v(
                rng.between(-28., 28.),
                rng.between(-28., 28.),
                rng.between(0., 360.),
            );
            let pick = rng.unit();
            let size = h * rng.between(0.34, 0.8) * (1.1 - 0.5 * far);
            if timber {
                if i >= 9 {
                    break;
                }
                let mat = k.mat(usize::from(pick < 0.6)).to_owned();
                // Logs, boards, rails and rods.
                let [wide, flat] = match k.kind {
                    "palisade" | "beams" => [0.5, 0.42],
                    "planks" => [0.4, 0.07],
                    "rails" => [0.24, 0.17],
                    _ => [0.08, 0.08],
                }
                .map(|v| v * h);
                let long = a * rng.between(0.7, 1.5);
                let up = 0.5 * flat + 0.06 * h * i as f64;
                let turn = v(0., rng.between(-5., 5.), rng.between(-40., 40.));
                self.block(&mat, v(0.4 * x, y, up), v(long, wide, flat), turn)?;
                continue;
            }
            if k.kind == "shards" {
                // Plates of plaster, broken tiles and stumps of beams.
                let (mat, shape) = if pick < 0.42 {
                    let wide = rng.between(0.16, 0.36);
                    (0, v(wide, wide * rng.between(0.5, 0.9), 0.035))
                } else if pick < 0.78 {
                    (1 + i % 2, v(rng.between(0.14, 0.26), 0.16, 0.02))
                } else {
                    (3, v(rng.between(0.3, 0.8), 0.1, 0.08))
                };
                let mat = k.mat(mat).to_owned();
                let turn = v(0.8 * turn.x, 0.8 * turn.y, turn.z);
                self.block(&mat, v(x, y, 0.8 * ground + 0.04), shape, turn)?;
                continue;
            }
            if matches!(k.kind, "brick" | "plaster") && i % 3 > 0 {
                let mat = k.mat(if k.kind == "brick" { 0 } else { 4 }).to_owned();
                let at = v(x, y, ground + 0.03);
                self.block(&mat, at, v(0.23, 0.11, 0.07), turn)?;
                continue;
            }
            let mat = k
                .mat(if pick < 0.55 {
                    0
                } else if pick < 0.8 {
                    1
                } else {
                    2
                })
                .to_owned();
            let shape = v(
                size * rng.between(1.1, 1.7),
                size * rng.between(0.9, 1.2),
                size,
            );
            self.lump(
                k,
                &mat,
                v(x, y, ground + 0.12 * size),
                shape,
                turn,
                &mut rng,
            )?;
        }
        if !timber && k.coarse == 0 {
            // Rubble and earth between the stones, and moss on them.
            let core = k.mat(4).to_owned();
            self.sphere(
                &core,
                v(0., 0., -0.05 * h),
                v(0.8 * a, 0.8 * b, 0.62 * h),
                O,
                12,
            )?;
            let moss = k.mat(5).to_owned();
            for i in 0..5 {
                let mut rng = k.rng("moss", i);
                let (s, c) = libm::sincos(TAU * rng.unit());
                let far = rng.between(0.2, 0.75);
                let at = v(a * far * c, b * far * s, h * 0.68 * (1. - far * far));
                self.sphere(
                    &moss,
                    at,
                    v(0.16 * a.min(1.), 0.14 * b.min(1.), 0.2 * h),
                    O,
                    8,
                )?;
            }
        }
        Ok(())
    }
}
