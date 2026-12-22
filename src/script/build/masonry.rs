use super::*;
mod arches;
impl Builder<'_> {
    pub(super) fn masonry(&mut self, cmd: &str, w: &mut Words<'_>) -> Result<()> {
        let stone = palette(w)?;
        match cmd {
            "arcade" | "bridge" => self.arcade(stone, w, cmd == "bridge"),
            "stairs" => self.stairs(stone, w),
            "paving" | "wall" => self.mason(stone, w, cmd == "wall"),
            "roof" => self.roof(stone, w),
            _ => unreachable!(),
        }
    }
    /// Courses use a shared line of joints. The end blocks alternate half lengths.
    fn mason(&mut self, mat: &str, w: &mut Words<'_>, wall: bool) -> Result<()> {
        let nx = w.length(180)?;
        let ny = w.length(180)?;
        let size = w.point()?;
        let (width, step, h) = (size.x, size.y, size.z);
        positive(size.min_element())?;
        let min = size.min_element();
        let gap = w.limited_len("joint", min * 0.04, 0., min * 0.4)?;
        let chip = w.limited_len("chip", min * 0.085, 0., min * 0.19)?;
        let rough = w.limited("wear", 0.15, 0., 0.9)?;
        let offset = w.limited("stagger", 0.5, 0., 0.8)?;
        for iy in 0..ny {
            let start = if iy % 2 == 1 { offset } else { 0. };
            let count = nx + usize::from(start > 0.);
            let mut left = 0.;
            for ix in 0..count {
                let right = if ix + 1 == count {
                    nx as f64 * width
                } else {
                    let cut =
                        (ix as f64 + 1. - start + self.rng.between(-0.15, 0.15) * rough) * width;
                    // A tiny stagger must not give the last stone negative width.
                    cut.min((nx as f64 - start * 0.1) * width)
                };
                let dx = right - left;
                let at = v(
                    (right + left) * 0.5,
                    (iy as f64 + 0.5) * step,
                    -h * 0.5 + self.rng.between(-0.1, 0.1) * min * rough,
                );
                let d = v(dx - gap.min(dx * 0.22), step - gap, h);
                let stone = self.rng.pick(mat);
                let transform = |p: Vec3| if wall { v(p.x, -p.z, p.y) } else { p };
                if chip <= 0. {
                    self.block(stone, transform(at), d, if wall { X * 90. } else { O })?;
                } else {
                    let c = chip.min(d.min_element() * 0.22);
                    let mut corners = [0.; 4];
                    for b in &mut corners {
                        *b = c * (1. + rough * self.rng.between(-0.45, 0.95));
                    }
                    // Short end stones have less room for chipped corners.
                    // Adjacent cuts must still leave an edge on the inset face.
                    let [p, q, r, s] = corners;
                    let fraction = ((p + q).max(r + s) / (d.x - 1.66 * c))
                        .max((q + r).max(s + p) / (d.y - 1.66 * c));
                    if fraction >= 0.995 {
                        corners = corners.map(|k| k * 0.98 / fraction);
                    }
                    let rows = [(-h * 0.5, 0.), (h * 0.5 - c, 0.), (h * 0.5, c * 0.83)].map(
                        |(z, inset)| {
                            let a = d.x * 0.5 - inset;
                            let b = d.y * 0.5 - inset;
                            let [p, q, r, s] = corners;
                            [
                                (-a + p, -b),
                                (a - q, -b),
                                (a, -b + q),
                                (a, b - r),
                                (a - r, b),
                                (-a + s, b),
                                (-a, b - s),
                                (-a, -b + p),
                            ]
                            .iter()
                            .map(|(xx, yy)| transform(at + v(*xx, *yy, z)))
                            .collect()
                        },
                    );
                    self.loft(stone, &rows, "fan")?;
                }
                left = right;
            }
        }
        Ok(())
    }
    fn stairs(&mut self, mat: &str, w: &mut Words<'_>) -> Result<()> {
        let n = w.length(240)?;
        let width = w.dim()?;
        let tread = w.dim()?;
        let dz = w.len("rise", 0.165)?;
        let depth = w.size_len("base", 0.25)?;
        let angle = w.limited("bend", 0., -180., 180.)?.to_radians();
        let rail = w.pop("rail").unwrap_or("none");
        let sides: &[f64] = match rail {
            "none" => &[],
            "left" => &[-1.],
            "right" => &[1.],
            "both" => &[-1., 1.],
            _ => return Err(error("rail needs left, right, both or none")),
        };
        let trim = w.pop("trim").unwrap_or(mat.split('/').next().unwrap());
        let height = w.size_len("height", 0.9)?;
        let litter = w.pop("litter");
        let fallen = if litter.is_some() {
            w.n("leaves", 4, 32)?
        } else {
            0
        };
        let nrail = w.n("every", 2, n)?;
        let radius = w.limited_len("post", 0.09, 0.01, 0.5)?;
        let run = tread * n as f64;
        if angle.abs() > 0.00001 && (run / angle).abs() <= width * 0.5 + radius * 2. {
            return Err(error("inside stair radius is too small"));
        }
        let coordinate = |t: f64, x: f64, z: f64| {
            let a = t * angle;
            if angle.abs() < 0.00001 {
                v(x, run * t, z)
            } else {
                let r = run / angle;
                v(r * (1. - a.cos()) + x * a.cos(), (r - x) * a.sin(), z)
            }
        };
        let section = |t: f64, x: f64, b: f64, z: f64, z2: f64| {
            vec![
                coordinate(t, x - b, z),
                coordinate(t, x + b, z),
                coordinate(t, x + b, z2),
                coordinate(t, x - b, z2),
            ]
        };
        let base = (dz * n as f64).min(0.) - depth;
        for i in 0..n {
            let a = i as f64 / n as f64;
            let b = (i + 1) as f64 / n as f64;
            let h = (i + 1) as f64 * dz;
            let material = self.rng.pick(mat);
            self.loft(
                material,
                &[
                    section(a, 0., width * 0.5, base, h),
                    section(b, 0., width * 0.5, base, h),
                ],
                "fan",
            )?;
            if dz > 0. {
                let nosing = (0.026 / tread).min(0.13) / n as f64;
                self.loft(
                    trim,
                    &[
                        section(a - nosing, 0., width * 0.502, h - dz * 0.29, h),
                        section(a + nosing, 0., width * 0.502, h - dz * 0.29, h),
                    ],
                    "fan",
                )?;
            }
            if let Some(leaves) = litter {
                for _ in 0..fallen {
                    let span = width * 0.5;
                    let x = span * self.rng.between(-0.94, 0.94);
                    let u = a + (b - a) * self.rng.between(0.23, 0.85);
                    let len = self
                        .rng
                        .between(0.066, 0.17_f64.min(tread * 0.62))
                        .min(width * 0.19)
                        .min((run - angle * x) / n as f64 * 0.41);
                    let p = coordinate(u, x, h + len * 0.013);
                    let d = radial(self.rng.unit() * TAU) * len * 0.5;
                    let m = self.rng.pick(leaves);
                    let width = len * self.rng.between(0.35, 0.76);
                    self.leaflet(m, p - d, p + d + Z * len * 0.028, width, Z)?;
                }
            }
        }
        for &side in sides {
            let x = side * width * 0.5;
            let top = |t: f64| t * dz * n as f64 + dz.max(0.);
            for (z, h, w) in [
                (0., height * 0.17, 1.3),
                (height * 0.85, height, 1.47),
                (height, height * 1.04, 1.14),
            ] {
                let rows = (0..=n)
                    .map(|i| {
                        let t = i as f64 / n as f64;
                        section(t, x, w * radius, top(t) + z, top(t) + h)
                    })
                    .collect::<Vec<_>>();
                self.loft(trim, &rows, "fan")?;
            }
            let count = n.div_ceil(nrail);
            let clear_span = (run - angle * x) / count as f64;
            for j in 0..=count {
                let t = j as f64 / count as f64;
                let r = if j == 0 || j == count {
                    1.38 * radius
                } else {
                    radius
                };
                let p = coordinate(t, x, top(t));
                let prof = [
                    [0.14, 0.],
                    [1.23, 0.],
                    [1.23, 0.2],
                    [0.83, 0.25],
                    [0.69, 0.69],
                    [1.21, 0.82],
                    [1.21, 0.88],
                    [0.14, 0.88],
                ]
                .map(|[a, b]| [a * r, b * height]);
                self.lathe(trim, p, &prof, 8)?;
                if j < count {
                    let arc = (0..=8)
                        .map(|i| {
                            let u = i as f64 / 8.;
                            let t = (j as f64 + u) / count as f64;
                            (
                                coordinate(t, x, top(t) + height * (0.62 + 0.24 * (PI * u).sin())),
                                (radius * 0.68).min(clear_span * 0.19),
                            )
                        })
                        .collect::<Vec<_>>();
                    self.tube(trim, &arc, 6, 1, 0., 0.)?;
                }
            }
        }
        Ok(())
    }
    fn roof(&mut self, mat: &str, w: &mut Words<'_>) -> Result<()> {
        let length = w.dim()?;
        let span = w.dim()?;
        let rise = w.dim()?;
        let rows = w.n("rows", 6, 40)?;
        let cols = w.n("cols", 12, 140)?;
        let both = w.flag("gable")?;
        let rake = rise.atan2(span).to_degrees();
        let pitch = span.hypot(rise);
        let trim = w.pop("trim").unwrap_or(mat.split('/').next().unwrap());
        for slope in 0..=usize::from(both) {
            let s = if slope == 0 { 1. } else { -1. };
            let point = |u: f64, t: f64| v(u * length, span * (1. - s * (1. - t)), rise * t);
            let dw = length / cols as f64;
            let dh = pitch / rows as f64;
            let thick = dh.min(dw) * 0.115;
            self.block(
                trim,
                point(0.5, 0.5) - Z * thick,
                v(length, pitch, thick * 1.5),
                X * (s * rake),
            )?;
            for j in 0..rows {
                for i in 0..cols {
                    let p = point(
                        (i as f64 + 0.5) / cols as f64,
                        (j as f64 + 0.49) / rows as f64,
                    ) + Z * (self.rng.between(0.56, 0.91) * thick);
                    let m = self.rng.pick(mat);
                    self.block(m, p, v(dw * 0.977, dh * 1.12, thick), X * (s * (rake - 3.)))?;
                }
            }
            let r = thick * 0.91;
            self.rod(trim, point(0., 0.), point(1., 0.), r, 9)?;
            for j in 0..=cols {
                let t = j as f64 / cols as f64;
                self.rod(
                    trim,
                    point(t, 0.) + Z * thick,
                    point(t, 1.) + Z * thick,
                    r * 0.56,
                    7,
                )?;
            }
        }
        self.rod(trim, v(0., span, rise), v(length, span, rise), 0.11, 12)
    }
}
