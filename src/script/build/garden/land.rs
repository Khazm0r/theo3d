//! Shapes of whole landscapes: far country, banded rock, bare trees, dry
//! shrubs, driftwood, basalt columns and the crust on lava.
use super::super::barrier::Hull;
use super::*;
use crate::generate::{basin::noise, downs::Downs, relief::smooth};

/// What the limbs of one tree share.
struct Wood<'a> {
    bark: &'a str,
    beard: Option<&'a str>,
    levels: usize,
    crooked: f64,
}

/// Whether a cell between two rows of a skin turns over, seen from above.
fn folded(a: &[([f64; 2], f64)], b: &[([f64; 2], f64)]) -> bool {
    let over = |p: [f64; 2], q: [f64; 2], r: [f64; 2]| {
        let [u, w] = [q, r].map(|o| [o[0] - p[0], o[1] - p[1]]);
        u[0] * w[1] - u[1] * w[0] <= 0.02 * u[0].hypot(u[1]) * w[0].hypot(w[1])
    };
    a.windows(2)
        .zip(b.windows(2))
        .any(|(a, b)| over(a[0].0, b[0].0, b[1].0) || over(a[0].0, b[1].0, a[1].0))
}
impl Builder<'_> {
    pub(super) fn country(&mut self, cmd: &str, mat: &str, w: &mut Words<'_>) -> Result<()> {
        match cmd {
            "apron" => self.apron(mat, w),
            "downs" => self.downs(mat, w),
            "strata" => self.strata(mat, w),
            "snag" => self.snag(mat, w),
            "shrub" => self.shrub(mat, w),
            "driftwood" => self.driftwood(mat, w),
            "columns" => self.columns(mat, w),
            "plume" => self.plume(mat, w),
            _ => self.crust(mat, w),
        }
    }

    /// The same landscape far beyond the ground, in ever larger steps.
    fn apron(&mut self, mat: &str, w: &mut Words<'_>) -> Result<()> {
        let [width, depth] = w.unit.list(w.next("width,depth")?)?;
        let word = w.pop("land").ok_or_else(|| error("apron needs land="))?;
        let land = super::super::super::compile::land::read(word)?;
        let reach = w.limited_len("reach", 600., 10., 8000.)?;
        let cell = w.limited_len("cell", 2., 0.2, 50.)?;
        let around = w.n("cells", 240, 720)?.max(24);
        let part = |v: f64| ((around as f64 * v / (2. * (width + depth))) as usize).max(4);
        let (nx, ny) = (part(width), part(depth));
        let count = w.whole("rings", 36, 200)?.max(8) as i32;
        let grow = (1. + reach / (2. * cell)).powf(1. / f64::from(count));
        let mut rows = vec![];
        for k in -1..=count {
            let out = if k < 0 {
                -2. * cell
            } else {
                2. * cell * (grow.powi(k) - 1.)
            };
            let [x, y] = [0.5 * width + out, 0.5 * depth + out];
            let line = |n: usize, i: usize| 2. * i as f64 / n as f64 - 1.;
            let mut ring: Vec<[f64; 2]> = vec![];
            ring.extend((0..nx).map(|i| [x * line(nx, i), -y]));
            ring.extend((0..ny).map(|i| [x, y * line(ny, i)]));
            ring.extend((0..nx).map(|i| [-x * line(nx, i), y]));
            ring.extend((0..ny).map(|i| [-x, -y * line(ny, i)]));
            let step = (2. * cell * grow.powi(k.max(0)) * (grow - 1.)).max(cell);
            // Its inner edge hides below the ground.
            let down = if k < 0 { 1.2 } else { 0.03 };
            let row = ring.into_iter().map(|[x, y]| {
                let z = land.far(x, y, step) - down;
                [v(x, y, z), v(x, y, z - 3.)]
            });
            rows.push(row.collect::<Vec<_>>());
        }
        self.slab(mat, &rows, true, false)
    }

    /// Wooded hills around a ground, in ever larger steps from its edge.
    fn downs(&mut self, mat: &str, w: &mut Words<'_>) -> Result<()> {
        let size = w.point()?;
        positive(size.min_element())?;
        let reach = w.limited_len("reach", 3. * size.z, 10., 4000.)?;
        let around = w.n("cells", 320, 720)?.max(24);
        let count = w.whole("rings", 30, 100)?.max(8) as i32;
        let foot = w.pop("foot").unwrap_or("0").split('/');
        let unit = w.unit;
        let foot = foot.map(|s| unit.len(s)).collect::<Result<Vec<_>>>()?;
        let hills = Downs {
            size: [size.x, size.y],
            tall: size.z,
            reach,
            seed: self.rng.0,
            foot,
        };
        let long = hills.around();
        // The first metres are steep and need small steps.
        let mut outs = vec![-1., 0.7, 1.4, 2.1, 2.8, 3.5, 4.5];
        let first = outs.len() as i32;
        let grow = (reach / 4.5).powf(1. / f64::from((count - first).max(4)));
        while outs[outs.len() - 1] * grow < 1.001 * reach {
            outs.push(outs[outs.len() - 1] * grow);
        }
        let rows: Vec<Vec<[Vec3; 2]>> = outs
            .iter()
            .map(|out| {
                let row = (0..around).map(|i| {
                    let (p, _) = hills.edge(long * i as f64 / around as f64);
                    // The corners of the ground stay corners.
                    let k = [size.x, size.y].map(|v| 1. + 2. * out / v);
                    let [x, y] = [p[0] * k[0], p[1] * k[1]];
                    let z = hills.height(x, y) - if *out < 0. { 0.7 } else { 0. };
                    [v(x, y, z), v(x, y, z - 3.)]
                });
                row.collect()
            })
            .collect();
        self.slab(mat, &rows, true, false)
    }

    /// A rock of level beds. Hard ones stand out over the soft ones between.
    fn strata(&mut self, mat: &str, w: &mut Words<'_>) -> Result<()> {
        let size = w.point()?;
        positive(size.min_element())?;
        let n = w.n("sides", 26, 64)?.max(8);
        let beds = w.n("beds", 8, 24)?.max(2);
        let lean = w.limited("lean", 0.35, 0., 0.9)?;
        let rough = w.limited("rough", 0.5, 0., 1.)?;
        let dip = w.limited("dip", 4., -30., 30.)?.to_radians();
        let salt = self.rng.0;
        let mats: Vec<&str> = mat.split('/').collect();
        // Buttresses and gullies run through all beds.
        let sides: Vec<(f64, f64)> = (0..n)
            .map(|j| {
                let a = TAU * (j as f64 + self.rng.between(-0.24, 0.24)) / n as f64;
                let (s, c) = libm::sincos(a);
                let bay = 0.26 * noise(1.3 * c + 7., 1.3 * s, salt)
                    + 0.2 * noise(3.4 * c, 3.4 * s + 9., salt ^ 5)
                    - 0.16 * rough * (1. - 2.2 * noise(5.1 * c, 5.1 * s, salt ^ 9).abs()).max(0.);
                (a, 1. + bay)
            })
            .collect();
        // A flat rock leans less, its beds must not meet at the low side.
        let steep = dip.tan().abs().min(size.z / size.x.max(size.y));
        let slope = radial(self.rng.between(0., TAU)) * steep.copysign(dip);
        let mut levels = vec![0.];
        for _ in 0..beds {
            let last = levels[levels.len() - 1];
            levels.push(last + self.rng.between(0.45, 1.6));
        }
        let all = levels[beds];
        let mut hard = self.rng.unit() < 0.5;
        for k in 0..beds {
            let [z0, z1] = [levels[k], levels[k + 1]].map(|t| t / all);
            let mid = 0.5 * (z0 + z1);
            hard = !hard || self.rng.unit() < 0.2;
            let wide = (1. - lean * libm::pow(mid, 1.4))
                * if hard { 1. } else { 0.9 }
                * self.rng.between(0.95, 1.04);
            let shift = v(
                self.rng.between(-0.04, 0.04),
                self.rng.between(-0.04, 0.04),
                0.,
            );
            // Gullies fade towards the foot and cut the top.
            let bay = |r: f64| 1. + (r - 1.) * (0.7 + 0.6 * mid);
            // The round rings of both ends stay within the deepest gully, or
            // the ends would fold over the sides.
            let core = sides.iter().map(|s| bay(s.1)).fold(1., f64::min);
            let ring = |t: f64, k2: f64, fine: f64| -> Vec<Vec3> {
                let z = z0 + (z1 - z0) * t;
                sides
                    .iter()
                    .enumerate()
                    .map(|(j, &(a, r))| {
                        let (s, c) = libm::sincos(a);
                        let chip = noise(j as f64 * 0.83, k as f64 * 2.7 + 1.3 * t, salt ^ 0x71);
                        let r = if k2 < 0.5 { core } else { bay(r) };
                        let r = r * wide * k2 * (1. + fine * 0.13 * rough * chip) * 0.5;
                        let p = v(size.x * (c * r + shift.x), size.y * (s * r + shift.y), 0.);
                        // Every ring lies in a plane of its own, so that no
                        // face can reach through another ring.
                        p + Z * (z * (size.z + slope.dot(p)))
                    })
                    .collect()
            };
            let last = k + 1 == beds;
            let low = -0.06 / (z1 - z0).max(0.02) * 0.4;
            // A round ring in the middle of each end, seen from which nothing of
            // the outline hides behind another part of it.
            let mut rows = vec![
                ring(low, 0.3, 0.),
                ring(low, 0.93, 1.),
                ring(0.1, 0.985, 1.),
            ];
            if hard {
                rows.push(ring(0.55, 1.03, 1.3));
            }
            rows.extend([ring(0.86, 1., 1.), ring(1., 0.95, 1.)]);
            if last {
                rows.push(ring(1.12, 0.72, 0.6));
                rows.push(ring(1.2, 0.36, 0.));
            } else {
                rows.push(ring(1., 0.3, 0.));
            }
            let m = if hard { 0 } else { mats.len().min(2) - 1 };
            let m = if self.rng.unit() < 0.25 {
                mats.len() - 1
            } else {
                m
            };
            self.loft(mats[m], &rows, "fan")?;
        }
        Ok(())
    }

    /// A dead tree: bare crooked limbs with broken ends.
    fn snag(&mut self, mat: &str, w: &mut Words<'_>) -> Result<()> {
        let height = w.dim()?;
        positive(height)?;
        let limbs = w.n("limbs", 7, 24)?;
        let thick = w.size_len("thick", 0.045 * height)?;
        let roots = w.whole("roots", 5, 14)?;
        // Wide feet of trees that stand in water.
        let flare = w.limited("flare", 1.6, 1., 5.)?;
        let lean = w.limited("lean", 5., 0., 40.)?;
        let firm = w.flag("firm")?;
        let bark = mat.split('/').next().unwrap_or(mat);
        let wood = Wood {
            bark,
            beard: w.pop("beard"),
            levels: w.n("levels", 3, 4)?,
            crooked: w.limited("crooked", 0.5, 0., 1.)?,
        };
        let away = radial(self.rng.between(0., TAU)) * lean.to_radians().tan();
        let mut line = vec![
            (-Z * 0.4, thick * flare * 1.05),
            (Z * 0.02 * height, thick * flare),
        ];
        let mut p = O;
        for i in 1..=6 {
            let t = i as f64 / 6.;
            let bend = v(self.rng.between(-1., 1.), self.rng.between(-1., 1.), 0.);
            p = Z * (t * height) + away * (height * t * t) + bend * (0.022 * height * wood.crooked);
            let wide = 1. - 0.72 * t + (flare - 1.) * libm::exp(-9. * t);
            line.push((p, thick * wide));
        }
        self.tube(bark, &line, 18, 3, 0.16, 30.)?;
        self.jag(bark, p, thick * 0.28)?;
        if firm {
            // Nobody bumps into the air between the limbs.
            for k in line.windows(2).take(5) {
                let r = Vec3::new(1., 1., 0.) * (0.85 * k[0].1.max(k[1].1));
                let (lo, hi) = (k[0].0.min(k[1].0) - r, k[0].0.max(k[1].0) + r);
                self.body.extra.hulls.push(Hull { lo, hi, slope: 0. });
            }
        }
        for i in 0..roots {
            let a = TAU * (i as f64 + self.rng.between(-0.3, 0.3)) / roots as f64;
            let long = thick * flare * self.rng.between(1.7, 3.1);
            let side = radial(a + self.rng.between(-0.3, 0.3));
            let r = thick * flare * self.rng.between(0.28, 0.42);
            let foot = thick * flare;
            self.tube(
                bark,
                &[
                    (radial(a) * (0.45 * foot) + Z * (1.3 * foot), r * 0.7),
                    (radial(a) * (0.95 * foot) + Z * (0.45 * foot), r),
                    (side * (foot + 0.55 * long) + Z * (0.12 * foot), r * 0.72),
                    (side * (foot + long) - Z * 0.35, r * 0.3),
                ],
                10,
                3,
                0.,
                0.,
            )?;
        }
        let turn = self.rng.between(0., TAU);
        for i in 0..limbs {
            let t = 0.36 + 0.6 * (i as f64 + self.rng.unit()) / limbs as f64;
            let k = 1. + t * 6.;
            let j = (k as usize).min(line.len() - 2);
            let from = line[j].0.lerp(line[j + 1].0, k - j as f64);
            let a = turn + 2.4 * i as f64 + self.rng.between(-0.4, 0.4);
            let up = self.rng.between(0.25, 1.0) + 0.5 * t;
            let long = height * (0.52 - 0.33 * t) * self.rng.between(0.65, 1.15);
            let dir = (radial(a) + Z * up).normalize();
            self.limb(&wood, from, dir, long, thick * (1. - 0.72 * t) * 0.55, 1)?;
        }
        Ok(())
    }
    /// A splintered end.
    fn jag(&mut self, mat: &str, p: Vec3, r: f64) -> Result<()> {
        for _ in 0..3 {
            let a = radial(self.rng.between(0., TAU));
            let up = a * self.rng.between(0., 0.8) + Z * self.rng.between(1.5, 5.);
            let q = p + a * (0.35 * r);
            self.rod_to(mat, &[(q - Z * r, 0.5 * r), (q + up * r, 0.08 * r)], 4)?;
        }
        Ok(())
    }
    fn rod_to(&mut self, mat: &str, line: &[(Vec3, f64)], sides: usize) -> Result<()> {
        self.tube(mat, line, sides, 1, 0., 0.)
    }
    fn limb(
        &mut self,
        wood: &Wood<'_>,
        from: Vec3,
        dir: Vec3,
        long: f64,
        thick: f64,
        level: usize,
    ) -> Result<()> {
        let n = [4, 3, 2, 2][level.min(4) - 1];
        let mut line = vec![(from, thick)];
        let mut way = dir;
        for i in 1..=n {
            let side = v(
                self.rng.between(-1., 1.),
                self.rng.between(-1., 1.),
                self.rng.between(-0.7, 0.8),
            );
            way = (way + side * (0.62 * wood.crooked)).normalize();
            let last = line[line.len() - 1].0;
            let t = i as f64 / n as f64;
            line.push((last + way * (long / n as f64), thick * (1. - 0.8 * t)));
        }
        let sides = [7, 5, 4, 3][level.min(4) - 1];
        self.tube(
            wood.bark,
            &line,
            sides,
            if level == 1 { 2 } else { 1 },
            0.,
            0.,
        )?;
        if let Some(beard) = wood.beard.filter(|_| level < 3) {
            for _ in 0..if level == 1 { 3 } else { 1 } {
                let k = self.rng.between(0.8, n as f64 - 0.05);
                let p = line[k as usize].0.lerp(line[k as usize + 1].0, k.fract());
                let long = (long * self.rng.between(0.25, 0.6)).clamp(0.2, 1.6);
                self.strand(beard, p, long)?;
            }
        }
        if level < wood.levels {
            let kids = if level == 1 { 4 } else { 3 };
            for i in 0..kids {
                let k = (n as f64) * (0.3 + 0.66 * (i as f64 + self.rng.unit()) / kids as f64);
                let j = (k as usize).min(n - 1);
                let p = line[j].0.lerp(line[j + 1].0, k - j as f64);
                let along = (line[j + 1].0 - line[j].0).normalize();
                let out = v(
                    self.rng.between(-1., 1.),
                    self.rng.between(-1., 1.),
                    self.rng.between(-0.4, 1.),
                );
                let out = (out - along * out.dot(along)).normalize_or(X);
                let dir = (along * 0.75 + out).normalize();
                let r = thick * (1. - 0.8 * k / n as f64) * 0.6;
                let long = long * self.rng.between(0.36, 0.6);
                self.limb(wood, p, dir, long, r.max(0.004), level + 1)?;
            }
        }
        Ok(())
    }
    /// Moss that hangs down in a torn strip.
    fn strand(&mut self, mat: &str, p: Vec3, long: f64) -> Result<()> {
        let turn = self.rng.between(0., PI);
        let wide = long * self.rng.between(0.04, 0.085);
        let sway = radial(self.rng.between(0., TAU)) * (0.1 * long);
        let rings: Vec<Vec<Vec3>> = [0.3, 0.9, 0.75, 1., 0.4, 0.06]
            .iter()
            .enumerate()
            .map(|(i, k)| {
                let t = i as f64 / 5.;
                let k = k * self.rng.between(0.75, 1.25);
                let c = p + sway * (t * t) + Z * (0.03 - long * t);
                let x = radial(turn + 0.9 * t) * (wide * k);
                let y = Z.cross(x) * 0.22;
                vec![c - x, c - y, c + x]
            })
            .collect();
        self.loft(mat, &rings, "fan")
    }

    /// Many thin stems from one foot, the second material for a few leaves.
    fn shrub(&mut self, mat: &str, w: &mut Words<'_>) -> Result<()> {
        let height = w.dim()?;
        positive(height)?;
        let stems = w.n("stems", 16, 80)?;
        let leaves = w.whole("leaves", 0, 12)?;
        let spread = w.limited("spread", 0.8, 0.1, 2.)?;
        let mut mats = mat.split('/');
        let bark = mats.next().unwrap_or(mat);
        let green = mats.next().unwrap_or(bark);
        for i in 0..stems {
            let a = 2.4 * i as f64 + self.rng.between(-0.3, 0.3);
            let out = spread * (i as f64 / stems as f64).sqrt();
            let long = height * self.rng.between(0.6, 1.) * (1.1 - 0.3 * out);
            let side = radial(a);
            let foot = side * (0.05 * height * self.rng.unit()) - Z * 0.05;
            let r = 0.011 * height.sqrt() * self.rng.between(0.7, 1.2);
            let knee = foot + (side * (0.55 * out) + Z).normalize() * (0.4 * long);
            let bend = v(self.rng.between(-1., 1.), self.rng.between(-1., 1.), 0.) * 0.12;
            let tip = knee + (side * out + Z * 0.9 + bend * 2.).normalize() * (0.6 * long);
            self.rod_to(bark, &[(foot, r), (knee, 0.7 * r), (tip, 0.2 * r)], 4)?;
            for _ in 0..3 {
                let t = self.rng.between(0.05, 0.8);
                let p = knee.lerp(tip, t);
                let to = radial(a + self.rng.between(-1.7, 1.7)) + Z * self.rng.between(0.2, 1.3);
                let q = p + to.normalize() * (long * self.rng.between(0.14, 0.36));
                self.rod_to(bark, &[(p, 0.45 * r), (q, 0.14 * r)], 3)?;
                if leaves > 0 {
                    let size = 0.05 * height.sqrt() * self.rng.between(0.8, 1.2);
                    self.garland(green, p.lerp(q, 0.25), q, size, leaves)?;
                }
            }
        }
        Ok(())
    }
    /// Pairs of small leaves along a twig, each turned against the last.
    fn garland(&mut self, mat: &str, p: Vec3, q: Vec3, size: f64, n: usize) -> Result<()> {
        let along = (q - p).normalize_or(Z);
        let x = along.any_orthonormal_vector();
        let y = along.cross(x);
        let mut turn = self.rng.between(0., TAU);
        let end = p.distance(q) + 0.6 * size;
        let mut rings = vec![];
        for i in 0..n {
            let wide = size * self.rng.between(0.75, 1.2) * (1. - 0.35 * i as f64 / n as f64);
            let (s, c) = libm::sincos(turn);
            let (a, b) = (x * c + y * s, y * c - x * s);
            for (t, k) in [(0., 0.1), (0.5, 1.)] {
                let c = p + along * (end * (i as f64 + t) / n as f64);
                // The halves of a pair rise to the tip like a bowl. The next
                // pair stands across it.
                let up = along * (0.3 * end / n as f64 * k);
                let (long, thin) = (wide * k, 0.1 * wide);
                let ([m, n], [u, v]) = if i % 2 == 0 {
                    ([long, thin], [up, O])
                } else {
                    ([thin, long], [O, up])
                };
                rings.push(vec![
                    c - a * m + u,
                    c - b * n + v,
                    c + a * m + u,
                    c + b * n + v,
                ]);
            }
            turn += self.rng.between(-0.35, 0.35);
        }
        rings.push(vec![q + along * (0.6 * size); 4]);
        let (s, c) = libm::sincos(turn);
        let (a, b) = (x * c + y * s, y * c - x * s);
        let last = rings.len() - 1;
        for (p, d) in rings[last].iter_mut().zip([-a, -b, a, b]) {
            *p += d * (0.08 * size);
        }
        self.loft(mat, &rings, "fan")
    }

    /// A washed out trunk, with broken ends, limbs and the last of its bark.
    fn driftwood(&mut self, mat: &str, w: &mut Words<'_>) -> Result<()> {
        let long = w.dim()?;
        positive(long)?;
        let thick = w.size_len("thick", 0.05 * long)?;
        let limbs = w.whole("limbs", 4, 12)?;
        let mut mats = mat.split('/');
        let wood = mats.next().unwrap_or(mat);
        let bark = mats.next();
        // It grew in bends and lies on the lowest of them.
        let mut way: f64 = 0.;
        let mut p = X * (-0.5 * long);
        let mut line = vec![];
        let arch = long * self.rng.between(0., 0.05);
        let n = 8;
        for i in 0..=n {
            let t = i as f64 / n as f64;
            let r = thick * (1. - 0.5 * t) * self.rng.between(0.88, 1.12);
            line.push((p.with_z(0.6 * thick + arch * (PI * t).sin()), r));
            way = 0.7 * way + self.rng.between(-0.34, 0.34);
            p += v(way.cos(), way.sin(), 0.) * (long / n as f64);
        }
        self.tube(wood, &line, 12, 2, 0.2, 30.)?;
        let out = (line[n].0 - line[n - 1].0).normalize();
        self.splinters(wood, line[n].0, out, line[n].1)?;
        let back = (line[0].0 - line[1].0).normalize();
        if self.rng.unit() < 0.55 {
            // The root plate, half of it worn away.
            let root = Wood {
                bark: wood,
                beard: None,
                levels: 3,
                crooked: 0.75,
            };
            for i in 0..7 {
                let a = TAU * i as f64 / 7. + self.rng.between(-0.3, 0.3);
                let dir = back * self.rng.between(0.3, 0.9) + v(0., a.cos(), a.sin());
                let far = thick * self.rng.between(2., 5.);
                let from = line[0].0 - back * (0.3 * thick);
                self.limb(&root, from, dir.normalize(), far, 0.42 * thick, 2)?;
            }
        } else {
            self.splinters(wood, line[0].0, back, line[0].1)?;
        }
        let limb = Wood {
            bark: wood,
            beard: None,
            levels: 3,
            crooked: 0.55,
        };
        for i in 0..limbs {
            let k = 2. + 5.6 * (i as f64 + self.rng.unit()) / limbs as f64;
            let j = (k as usize).min(n - 1);
            let (a, b) = (line[j], line[j + 1]);
            let from = a.0.lerp(b.0, k.fract());
            let along = (b.0 - a.0).normalize();
            let turn = self.rng.between(-0.25, PI + 0.25);
            let side = Z.cross(along) * turn.cos() + Z * turn.sin();
            let dir = (along * self.rng.between(0.6, 1.5) + side).normalize();
            let r = a.1 * self.rng.between(0.32, 0.55);
            if self.rng.unit() < 0.4 {
                // Snapped off close to the trunk.
                let tip = from + dir * (a.1 * self.rng.between(1.5, 3.2));
                self.tube(wood, &[(from, 1.15 * r), (tip, 0.8 * r)], 7, 2, 0.1, 0.)?;
                self.splinters(wood, tip, dir, 0.8 * r)?;
            } else {
                let far = long * self.rng.between(0.14, 0.36);
                self.limb(&limb, from, dir, far, r, 2)?;
            }
        }
        let Some(bark) = bark else { return Ok(()) };
        for _ in 0..4 {
            let j = self.rng.between(0., n as f64 - 0.01) as usize;
            let turn = self.rng.between(0., TAU);
            let half = self.rng.between(0.35, 0.8);
            let [s, e] = [self.rng.between(0., 0.25), self.rng.between(0.65, 1.)];
            let (a, b) = (line[j], line[j + 1]);
            let along = (b.0 - a.0).normalize();
            let x = Z.cross(along).normalize_or(Y);
            let y = along.cross(x);
            let rings: Vec<Vec<Vec3>> = (0..5)
                .map(|i| {
                    let t = s + (e - s) * i as f64 / 4.;
                    let c = a.0.lerp(b.0, t);
                    let r = a.1 + (b.1 - a.1) * t;
                    // Torn at both ends.
                    let half = half * [0.7, 0.9, 1., 0.8, 0.55][i] * self.rng.between(0.8, 1.15);
                    (0..7)
                        .map(|k| {
                            let o = turn + half * (k as f64 / 3. - 1.);
                            c + (x * o.cos() + y * o.sin()) * (1.06 * r)
                        })
                        .collect()
                })
                .collect();
            self.loft(bark, &rings, "fan")?;
        }
        Ok(())
    }
    /// The torn end of a trunk or limb.
    fn splinters(&mut self, mat: &str, p: Vec3, along: Vec3, r: f64) -> Result<()> {
        let x = along.any_orthonormal_vector();
        let y = along.cross(x);
        let turn = self.rng.between(0., TAU);
        for i in 0..7 {
            let a = turn + TAU * i as f64 / 6.;
            let far = if i == 6 { 0. } else { 0.56 * r };
            let foot = p + (x * a.cos() + y * a.sin()) * far;
            // One side tore out longer than the other.
            let long = r * (0.7 + 1.1 * (1. + (a - turn).cos()) * self.rng.between(0.3, 1.));
            let tip = foot + along * long - (foot - p) * self.rng.between(-0.1, 0.4);
            let line = [
                (foot - along * r, 0.42 * r),
                (foot + along * (0.2 * r), 0.36 * r),
                (tip, 0.05 * r),
            ];
            self.rod_to(mat, &line, 5)?;
        }
        Ok(())
    }

    /// Basalt columns: a group that is highest in the middle and broken off.
    fn columns(&mut self, mat: &str, w: &mut Words<'_>) -> Result<()> {
        let [rx, ry, high] = w.point()?.to_array();
        positive(rx.min(ry).min(high))?;
        let r = w.size_len("thick", 0.3)?;
        let lean = w.limited("lean", 0., -40., 40.)?.to_radians().tan();
        let salt = self.rng.0;
        let mats: Vec<&str> = mat.split('/').collect();
        let [dx, dy] = [1.732 * r, 1.5 * r];
        let [nx, ny] = [(rx / dx) as i32 + 1, (ry / dy) as i32 + 1];
        if nx * ny > 60 {
            return Err(error("use thicker columns or a smaller group"));
        }
        for j in -ny..=ny {
            for i in -nx..=nx {
                let x = dx * (f64::from(i) + 0.5 * f64::from(j & 1));
                let y = dy * f64::from(j);
                let far = (x / rx).hypot(y / ry) + 0.24 * noise(0.7 * x / r, 0.7 * y / r, salt);
                if far > 1. {
                    continue;
                }
                // Whole steps of the group broke off together.
                let step = noise(x / (3.4 * r) + 3., y / (3.4 * r), salt ^ 7);
                let top = high * (1. - 0.75 * far * far) * (1. + 0.42 * step)
                    + 0.6 * r * self.rng.between(-1., 1.);
                let c = v(x, y, 0.);
                let tilt = [0; 2].map(|_: i32| self.rng.between(-0.12, 0.12));
                let turn = self.rng.between(-0.04, 0.04);
                let ring = |z: f64, k: f64, cut: f64| -> Vec<Vec3> {
                    (0..6)
                        .map(|q| {
                            let o = radial(PI / 6. + TAU * f64::from(q) / 6. + turn) * (r * k);
                            let up = cut * (tilt[0] * o.x + tilt[1] * o.y);
                            c + o + Z * (z + up) + X * (lean * z)
                        })
                        .collect()
                };
                let top = top.max(0.25 * r);
                let rows = [
                    ring(-0.5, 0.975, 0.),
                    ring(top - 0.12 * r, 0.975, 1.),
                    ring(top, 0.84, 1.),
                ];
                let m = mats[(self.rng.unit() * mats.len() as f64) as usize % mats.len()];
                self.loft(m, &rows, "fan")?;
            }
        }
        Ok(())
    }

    /// Cooled crust that drifts on lava: plates of every size, frozen together
    /// at the banks, small and rare in the middle. It is one skin that dips
    /// below the surface wherever the lava is open.
    fn crust(&mut self, mat: &str, w: &mut Words<'_>) -> Result<()> {
        use crate::generate::hash;
        let share = w.limited("share", 0.7, 0., 1.)?;
        let plates = w.n("plates", 500, 2000)?.max(20) as f64;
        let plan = pool::parse(w, self.rng.0, "")?.plan()?;
        let b = &plan.basin;
        let salt = b.seed ^ 0x6c61;
        let end = plan.stations.last().map_or(0., |s| s.run);
        let river = end > 0.;
        let [lo, hi] = plan.frame();
        // Half of the usual width, a pool or fan of a river is wider.
        let wide = if river {
            let mut all: Vec<_> = plan.stations.iter().map(|s| s.half).collect();
            all.sort_by(f64::total_cmp);
            all[all.len() / 2]
        } else {
            plan.reach()
        };
        let size = if river {
            [end, 2.2 * wide]
        } else {
            [hi[0] - lo[0], hi[1] - lo[1]]
        };
        let step = (0.3 * wide)
            .clamp(0.7, 3.6)
            .max((size[0] * size[1] / plates).sqrt());
        let [n, m] = size.map(|v| (4.5 * v / step).ceil().max(4.) as usize);
        let chance = |[i, j]: [i32; 2], k: u32| {
            let h = hash(salt ^ (i as u32).wrapping_mul(0x8029_db1d) ^ k);
            f64::from(hash(h ^ (j as u32).wrapping_mul(0x9e37_79b9))) / 4_294_967_296.
        };
        let heart = |c: [i32; 2]| {
            [0, 1].map(|k| (f64::from(c[k]) + 0.5 + 0.8 * (chance(c, k as u32) - 0.5)) * step)
        };
        let deep = |p: [f64; 2]| (plan.spot(p).inside / wide).clamp(0., 1.);
        // The end of a stream has nearly cooled down.
        let cool = |p: [f64; 2]| {
            let far = |s: &crate::generate::basin::Station| {
                (s.at[0] - p[0]).powi(2) + (s.at[1] - p[1]).powi(2)
            };
            let near = plan
                .stations
                .iter()
                .min_by(|a, b| far(a).total_cmp(&far(b)));
            near.map_or(0., |s| smooth(0.86, 1., s.run / end))
        };
        let mut known = std::collections::BTreeMap::new();
        let thick = step.min(1.6);
        let sink = -0.16 * step.min(1.2);
        let mut plate = |p: [f64; 2], inside: f64| -> f64 {
            let [x, y] = p.map(|v| (v / step).floor() as i32);
            let mut near = [(f64::INFINITY, [0; 2]); 25];
            for (k, slot) in near.iter_mut().enumerate() {
                let c = [x + (k % 5) as i32 - 2, y + (k / 5) as i32 - 2];
                let q = heart(c);
                let size = 0.42 * step * (chance(c, 3) - 0.5);
                *slot = (libm::hypot(p[0] - q[0], p[1] - q[1]) - size, c);
            }
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut cold = |c: [i32; 2]| {
                *known.entry(c).or_insert_with(|| {
                    let q = heart(c);
                    let far = noise(q[0] / (3.5 * step), q[1] / (3.5 * step), salt);
                    let mid = deep(q);
                    (
                        chance(c, 5) < 1.3 * share + 0.4 * far - 0.85 * mid + 0.75 * cool(q),
                        mid,
                    )
                })
            };
            let (first, own) = near[0];
            let (solid, mid) = cold(own);
            if !solid {
                return sink;
            }
            // Away from the next crack. Beside a bank many are closed.
            let mut edge = f64::INFINITY;
            for (d, c) in &near[1..9] {
                let pair = (own[0] ^ c[0], own[1] ^ c[1]);
                let bond = chance([pair.0 + own[0] + c[0], pair.1 + own[1] + c[1]], 9);
                if !(cold(*c).0 && bond < 0.75 - 0.9 * mid) {
                    edge = edge.min(0.5 * (d - first));
                }
            }
            let gap = step * (0.03 + 0.17 * (inside / wide).clamp(0., 1.));
            let q = heart(own);
            let tilt = [6, 7].map(|k| 0.16 * (chance(own, k) - 0.5));
            let high = (0.06 + 0.1 * chance(own, 8)) * thick
                + (tilt[0] * (p[0] - q[0]) + tilt[1] * (p[1] - q[1])) * 0.6
                + 0.07 * thick * noise(2.3 * p[0] / thick, 2.3 * p[1] / thick, salt ^ 3);
            let up = smooth(0., 0.13 * step, edge - gap);
            sink + (high.max(0.02 * thick) - sink) * up
        };
        // The places of all rows, each across its station.
        let lane = |i: usize, share: f64| -> Vec<([f64; 2], f64)> {
            let st = pool::station(&plan, i as f64 / n as f64 * end);
            let across = (0..=m).map(|j| (2. * j as f64 / m as f64 - 1.) * 1.1 * share * st.half);
            let one = |o: f64| (pool::beside(&plan, &st, o), st.half - o.abs());
            across.map(one).collect()
        };
        let places: Vec<Vec<([f64; 2], f64)>> = if river {
            let mut share = vec![1.; n + 1];
            let mut all: Vec<_> = (0..=n).map(|i| lane(i, 1.)).collect();
            // A wide fan that ends in a bend would fold there. Its rows get
            // narrower until none crosses the next, at worst down to a line.
            for _ in 0..60 {
                let folds = (0..n).filter(|&i| folded(&all[i], &all[i + 1]));
                let rows: std::collections::BTreeSet<_> = folds.flat_map(|i| [i, i + 1]).collect();
                if rows.is_empty() {
                    break;
                }
                for i in rows {
                    share[i] *= 0.85;
                    all[i] = lane(i, share[i]);
                }
            }
            all
        } else {
            let at = |k: usize, i: usize, n: usize| lo[k] + i as f64 / n as f64 * size[k];
            let row = |i| (0..=m).map(move |j| [at(0, i, n), at(1, j, m)]);
            let deep = |p| (p, plan.spot(p).inside);
            (0..=n).map(|i| row(i).map(deep).collect()).collect()
        };
        let mut rows = Vec::with_capacity(n + 1);
        for (i, places) in places.iter().enumerate() {
            let level = if river {
                pool::station(&plan, i as f64 / n as f64 * end).level
            } else {
                0.
            };
            let z = level - b.drop;
            let row = places.iter().map(|&(p, inside)| {
                let top = z + plate(p, inside);
                [v(p[0], p[1], top), v(p[0], p[1], z - 0.5 * step.min(1.2))]
            });
            rows.push(row.collect::<Vec<_>>());
        }
        self.slab(mat, &rows, false, false)
    }

    /// Smoke that rises and leans away with the wind, in heaps that swell.
    fn plume(&mut self, mat: &str, w: &mut Words<'_>) -> Result<()> {
        let [r, high, _] = w.point()?.to_array();
        positive(r.min(high))?;
        let lean = w.limited("lean", 0.5, -2., 2.)?;
        let heaps = w.n("heaps", 70, 200)?;
        let salt = self.rng.0;
        for i in 0..heaps {
            let t = (i as f64 + self.rng.unit()) / heaps as f64;
            let wide = r * (0.5 + 1.9 * t.powf(0.8));
            // Large ones carry the column, small ones roll around it.
            let own = wide
                * if i % 3 == 0 {
                    0.8
                } else {
                    self.rng.between(0.22, 0.54)
                };
            let out = if i % 3 == 0 {
                0.2
            } else {
                self.rng.between(0.6, 0.95)
            };
            let c =
                X * (lean * high * t * t) + Z * (high * t) + radial(2.4 * i as f64) * (wide * out);
            let (n, rows) = (18, 11);
            let shift = 3.7 * i as f64;
            let rings: Vec<Vec<Vec3>> = (0..=rows)
                .map(|j| {
                    let b = PI * (0.04 + 0.92 * f64::from(j) / f64::from(rows));
                    (0..n)
                        .map(|k| {
                            let a = TAU * f64::from(k) / f64::from(n);
                            let dir = v(a.cos() * b.sin(), a.sin() * b.sin(), -b.cos());
                            let q = [dir.x + 0.6 * dir.z, dir.y - 0.8 * dir.z];
                            let swell = 0.22 * noise(1.9 * q[0] + shift, 1.9 * q[1], salt)
                                + 0.1 * noise(4.3 * q[0], 4.3 * q[1] + shift, salt ^ 5);
                            c + dir * (own * (1. + swell * b.sin()))
                        })
                        .collect()
                })
                .collect();
            self.loft(mat, &rings, "fan")?;
        }
        Ok(())
    }
}
