use super::*;
mod bells;

impl Builder<'_> {
    pub(super) fn craft(&mut self, cmd: &str, w: &mut Words<'_>) -> Result<()> {
        let mat = palette(w)?;
        let core = mat.split('/').next().unwrap();
        match cmd {
            "bell" => self.bell(core, w),
            "robe" => self.robe(core, w),
            "rope" => self.rope(mat, w),
            "lantern" => self.lantern(core, w),
            "leaf" => self.leaflet(
                core,
                w.point()?,
                w.point()?,
                w.dim()?,
                w.vector("normal", Z)?,
            ),
            "spray" => self.spray(mat, w),
            "cloth" | "banner" => self.drape(core, w, cmd == "banner"),
            _ => unreachable!(),
        }
    }

    // Closed elliptical profiles with independently flowing pleats. The caps
    // turn inward first, giving the fan a convex boundary even on a deep fold.
    fn robe(&mut self, mat: &str, w: &mut Words<'_>) -> Result<()> {
        let folds = w.n("folds", 8, 28)?;
        let amplitude = w.limited("pleat", 0.115, 0., 0.35)?;
        let drift = w.limited("drift", 44., -180., 180.)?.to_radians();
        let trim = w.pop("trim");
        let n = folds * 6;
        let mut keys = vec![];
        let unit = w.unit;
        while w.has() {
            let [x, y, z, rx, ry] = unit.list(w.next("x,y,z,radius_x,radius_y")?)?;
            if keys.len() >= 64 {
                return Err(Diagnostic::limit("guides", 64));
            }
            if keys
                .last()
                .is_some_and(|(p, _, _): &(Vec3, f64, f64)| p.z >= z)
            {
                return Err(error("robe sections must ascend along Z"));
            }
            keys.push((v(x, y, z), positive(rx)?, positive(ry)?));
        }
        if keys.len() < 2 {
            return Err(error("robe needs at least two sections"));
        }
        let mut rows = vec![];
        for (i, &(p, a, b)) in keys.iter().enumerate() {
            let f = i as f64 / (keys.len() - 1) as f64;
            let ring = |cap: bool| {
                (0..n)
                    .map(|k| {
                        let angle = TAU * k as f64 / n as f64;
                        let r = if cap {
                            0.51
                        } else {
                            let phase = angle * folds as f64
                                + drift * f
                                + 0.69 * (3. * angle + 1.6 * f).cos();
                            1. + amplitude
                                * (phase.sin()
                                    + 0.22 * (phase * 2.).cos()
                                    + 0.13 * (angle * 4. - 3. * f).cos())
                        };
                        p + v(a * angle.cos(), b * angle.sin(), 0.) * r
                    })
                    .collect::<Vec<_>>()
            };
            if i == 0 {
                rows.push(ring(true))
            }
            let hoop = ring(false);
            if let Some(m) = trim.filter(|_| i == 0 || i + 1 == keys.len()) {
                for j in 0..2 {
                    let hem = (0..=n / 2)
                        .map(|k| (hoop[(j * n / 2 + k) % n], (a.min(b) * 0.03).min(0.019)))
                        .collect::<Vec<_>>();
                    self.tube(m, &hem, 6, 1, 0., 0.)?;
                }
            }
            rows.push(hoop);
            if i + 1 == keys.len() {
                rows.push(ring(true))
            }
        }
        self.loft(mat, &rows, "fan")
    }
    fn rope(&mut self, mat: &str, w: &mut Words<'_>) -> Result<()> {
        let pts = forms::path(w)?;
        let turns = w.limited("turns", 3., -64., 64.)?;
        let n = w.n("strands", 3, 12)?;
        let samples = ((turns.abs() * 12.).ceil() as usize).max((pts.len() - 1) * 4);
        let mut frames = vec![];
        let mut last = X;
        for i in 0..=samples {
            let t = i as f64 / samples as f64;
            let local = t * (pts.len() - 1) as f64;
            let j = (local.floor() as usize).min(pts.len() - 2);
            let f = local - j as f64;
            let (a, r) = pts[j];
            let (b, s) = pts[j + 1];
            let diff = (b - a).normalize();
            let axis = (last - diff * diff.dot(last))
                .try_normalize()
                .unwrap_or_else(|| diff.any_orthonormal_vector());
            last = axis;
            frames.push((
                a.lerp(b, f),
                r + (s - r) * f,
                axis,
                diff.cross(axis),
                turns * t * TAU,
            ));
        }
        let k = (PI / n as f64).sin().max(0.35);
        for j in 0..n {
            let phase = TAU * j as f64 / n as f64;
            let twist = frames
                .iter()
                .map(|&(p, r, x, y, theta)| {
                    let (s, c) = (theta + phase).sin_cos();
                    (p + (x * c + y * s) * r / (1. + k), r * k * 1.12 / (1. + k))
                })
                .collect::<Vec<_>>();
            let m = self.rng.pick(mat);
            self.tube(m, &twist, 8, 2, 0.07, turns * 90.)?;
        }
        Ok(())
    }
    fn lantern(&mut self, mat: &str, w: &mut Words<'_>) -> Result<()> {
        let h = w.dim()?;
        let metal = w.pop("trim").unwrap_or("Iron");
        let n = w.n("ribs", 6, 16)?.max(3);
        self.sphere(mat, Z * h * 0.46, v(0.18, 0.18, 0.31) * h, O, 16)?;
        for (z, r) in [(0.19, 0.16), (0.24, 0.17), (0.666, 0.19), (0.7, 0.195)] {
            self.hoop(metal, Z * z * h, r * h, h * 0.017, 20)?;
        }
        for j in 0..n {
            let a = TAU * j as f64 / n as f64;
            let points = [
                (0.11, 0.086),
                (0.24, 0.16),
                (0.49, 0.193),
                (0.67, 0.184),
                (0.84, 0.04),
            ]
            .map(|(z, r)| (circle(a, z, r) * h, 0.013 * h));
            self.tube(metal, &points, 6, 2, 0., 0.)?;
        }
        let rim = [
            [0.021, 0.64],
            [0.207, 0.67],
            [0.211, 0.715],
            [0.146, 0.73],
            [0.033, 0.87],
            [0.014, 0.96],
            [0.011, 0.73],
        ];
        self.lathe(metal, O, &rim.map(|p| p.map(|s| s * h)), n * 2)?;
        self.sphere(metal, Z * 0.1 * h, v(0.063, 0.063, 0.10) * h, O, 10)?;
        self.rod(metal, Z * 0.87 * h, Z * h, h * 0.016, 6)
    }
    fn spray(&mut self, mat: &str, w: &mut Words<'_>) -> Result<()> {
        let count = w.length(2048)?;
        let half = w.point()?;
        let r = w.point()?;
        positive(r.min_element())?;
        let tilt = w.limited("tilt", 25., 0., 180.)?;
        let n = w.n("sides", 6, 32)?.max(6);
        for _ in 0..count {
            let p = Vec3::from_array(std::array::from_fn(|_| self.rng.between(-1., 1.))) * half;
            let size = self.rng.between(0.37, 1.31);
            let rot = v(
                self.rng.between(-tilt, tilt),
                self.rng.between(-tilt, tilt),
                self.rng.between(-180., 180.),
            );
            let m = self.rng.pick(mat);
            self.sphere(m, p, r * size, rot, n)?;
        }
        Ok(())
    }
    fn drape(&mut self, mat: &str, w: &mut Words<'_>, banner: bool) -> Result<()> {
        let span = w.dim()?;
        let length = w.dim()?;
        let folds = w.n("folds", 3, 12)?;
        let fray = w.limited("fray", if banner { 0.12 } else { 0. }, 0., 0.8)?;
        let wind = w.len("wind", -span * 0.18)?;
        let flare = w.limited("flare", 0., -0.8, 4.)?;
        let sag = w.len("sag", 0.07 * length)?;
        let slit = w.limited("notch", if banner { 0.27 } else { 0. }, 0., 0.9)?;
        let trim = w.pop("trim");
        let n = folds * 8;
        let edge = (0..=n)
            .map(|k| {
                let x = (k as f64 / n as f64 - 0.5).abs() * 2.;
                1. - (fray * self.rng.unit() + slit * (1. - x)).min(0.89)
            })
            .collect::<Vec<_>>();
        let mut rings = vec![];
        for j in 0..=10 {
            let f = (j as f64 / 10.) * (1. - (fray + slit).min(0.89));
            let mut ring = vec![];
            for (k, &e) in edge.iter().enumerate() {
                let x = k as f64 / n as f64 - 0.5;
                let t = if j == 10 { e } else { f };
                // Continue the torn fringe along the final tangent. Each
                // tooth can finish at any positive length without folding back.
                let u = if j == 10 {
                    0.9 * (1. - (fray + slit).min(0.89))
                } else {
                    f
                };
                let depth = (x * TAU * folds as f64 + u * 1.35).sin() * span * 0.035 * (0.5 + u)
                    + wind * (t + 0.16 * (u * TAU).sin());
                ring.push(v(
                    x * span * (1. + flare * u),
                    depth,
                    -t * length - sag * (0.25 - x * x) * 4.,
                ));
            }
            ring.extend(
                (0..=n)
                    .rev()
                    .map(|k| ring[k] + Y * span * 0.009)
                    .collect::<Vec<_>>(),
            );
            rings.push(ring);
        }
        self.loft(mat, &rings, "strip")?;
        if let Some(m) = trim {
            for k in [0, n] {
                let seam = rings
                    .iter()
                    .map(|row| (row[k], span * 0.01))
                    .collect::<Vec<_>>();
                self.tube(m, &seam, 6, 1, 0., 0.)?;
            }
        }
        Ok(())
    }
}
