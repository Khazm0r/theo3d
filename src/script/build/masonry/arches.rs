use super::*;

/// Two mirrored elliptic arcs. The centres of a pointed arch are offset
/// across the bay. Frame, spandrel, ribs and tracery share their spring line.
#[derive(Clone, Copy)]
struct Bay {
    center: Vec3,
    r: f64,
    rise: f64,
    depth: f64,
    joint: f64,
    point: f64,
}
impl Bay {
    fn curve(&self, t: f64, offset: f64) -> Vec3 {
        let side = if t < 0.5 { -1. } else { 1. };
        let end = (self.point / (1. + self.point)).acos();
        let a = (1. - (t * 2. - 1.).abs()) * end;
        let x = (1. + self.point) * a.cos() - self.point;
        self.center
            + v(
                side * x * (self.r + offset),
                0.,
                a.sin() / end.sin() * (self.rise + offset),
            )
    }
    fn section(&self, t: f64, inset: f64, thickness: f64, depth: f64) -> Vec<Vec3> {
        let a = self.curve(t, inset);
        let b = self.curve(t, inset + thickness);
        vec![a - Y * depth, b - Y * depth, b + Y * depth, a + Y * depth]
    }
    fn edge(
        &self,
        b: &mut Builder<'_>,
        mat: &str,
        n: usize,
        offset: f64,
        radius: f64,
    ) -> Result<()> {
        for side in 0..2 {
            let path = (0..=n)
                .map(|i| {
                    let t = (side as f64 + i as f64 / n as f64) * 0.5;
                    (self.curve(t, offset) - Y * self.depth * 0.52, radius)
                })
                .collect::<Vec<_>>();
            b.tube(mat, &path, 7, 1, 0., 0.)?;
        }
        Ok(())
    }
    fn spandrel(&self, b: &mut Builder<'_>, mat: &str, t: f64, end: f64) -> Result<()> {
        let a = self.curve(t, self.joint);
        let c = self.curve(end, self.joint);
        let height = self.center.z + self.rise + 1.5 * self.joint;
        let side = Y * self.depth * 0.4;
        let row = |p: Vec3| {
            vec![
                p - side,
                p + side,
                p.with_z(height) + side,
                p.with_z(height) - side,
            ]
        };
        b.loft(mat, &[row(a), row(c)], "fan")
    }
}
impl Builder<'_> {
    pub(in super::super) fn arcade(
        &mut self,
        mat: &str,
        w: &mut Words<'_>,
        bridge: bool,
    ) -> Result<()> {
        let n = w.length(64)?;
        let span = w.dim()?;
        let shaft = w.dim()?;
        let rise = w.size_len("rise", span * if bridge { 0.4 } else { 0.78 })?;
        let depth = w.size_len("depth", span * if bridge { 0.68 } else { 0.18 })?;
        let pier = w.limited_len("pier", 0.17 * span, 0.04 * span, 0.55 * span)?;
        let joint = w.limited_len("rim", span * 0.078, 0.01 * span, 0.2 * span)?;
        let point = w.limited("point", if bridge { 0. } else { 0.65 }, 0., 2.)?;
        let steps = w.n("stones", 8, 30)?.max(2);
        let trim = w.pop("trim").unwrap_or(mat.split('/').next().unwrap());
        let lace = w.flag("tracery")?;
        let glass = w.pop("glass");
        let open = w.flag("open")?;
        let rail = w.flag("rail")?;
        let h = shaft + rise + joint * 1.5;
        let radius = pier * 0.36;
        let sides = w.n("sides", 12, 48)?;
        for j in 0..=n {
            let origin = X * (span * j as f64);
            let block = self.rng.pick(mat);
            if bridge {
                self.block(block, origin + Z * (shaft * 0.5), v(pier, depth, shaft), O)?;
            } else {
                let band = (radius * 1.8).min(shaft * 0.2);
                let profile = [
                    [0.06, 0.],
                    [1.24, 0.],
                    [1.24, band * 0.3],
                    [1.02, band * 0.32],
                    [1.14, band * 0.55],
                    [0.92, band * 0.85],
                    [0.85, band],
                    [0.74, shaft - band],
                    [1.02, shaft - band * 0.94],
                    [0.97, shaft - band * 0.78],
                    [1.28, shaft - band * 0.35],
                    [1.28, shaft],
                    [0.06, shaft],
                ]
                .map(|[a, z]| [a * radius, z]);
                self.lathe(block, origin, &profile, sides)?;
                if lace {
                    for side in [-1., 1.] {
                        let p = origin + v(side * radius * 0.69, -radius * 0.57, 0.);
                        self.rod(trim, p, p + Z * shaft, radius * 0.31, 7)?;
                    }
                }
            }
            for z in [0., shaft] {
                self.block(
                    trim,
                    origin + Z * z,
                    v(pier * 1.1, depth * 1.12, joint * 0.61),
                    O,
                )?;
            }
        }
        for j in 0..n {
            let mid = span * (j as f64 + 0.5);
            let bay = Bay {
                center: v(mid, 0., shaft),
                r: (span - joint * 2.) * 0.5,
                rise,
                depth,
                joint,
                point,
            };
            let segments = steps * 2;
            for k in 0..segments {
                let t = k as f64 / segments as f64;
                let end = (k + 1) as f64 / segments as f64;
                let gap = 0.007 / segments as f64;
                let thick = joint * self.rng.between(0.98, 1.05);
                let d = depth * 0.5 + self.rng.between(0., joint * 0.05);
                let material = self.rng.pick(mat);
                self.loft(
                    material,
                    &[
                        bay.section(t + gap, 0., thick, d),
                        bay.section(end - gap, 0., thick, d),
                    ],
                    "fan",
                )?;
                if !open {
                    bay.spandrel(self, material, t, end)?;
                }
            }
            bay.edge(self, trim, steps, 0., joint * 0.2)?;
            bay.edge(self, trim, steps, joint * 0.94, joint * 0.105)?;
            if let Some(color) = glass {
                self.block(
                    color,
                    v(mid, depth * 0.26, shaft * 0.5),
                    v(span - pier * 0.3, span * 0.016, shaft),
                    O,
                )?;
                let rows = (0..=segments)
                    .map(|i| {
                        let p =
                            bay.curve(i as f64 / segments as f64, joint * 0.1) + Y * (depth * 0.26);
                        let q = p.with_z(shaft - joint * 0.1);
                        let dy = Y * (span * 0.008);
                        vec![p - dy, p + dy, q + dy, q - dy]
                    })
                    .collect::<Vec<_>>();
                self.loft(color, &rows, "fan")?;
            }
            if lace {
                let r = 0.021 * span;
                let f = bay.center - Y * depth * 0.43;
                self.rod(trim, f - Z * shaft, f + Z * joint, r, 9)?;
                for side in [-1., 1.] {
                    let small = Bay {
                        center: bay.center + X * (bay.r * 0.5 * side),
                        r: bay.r * 0.5,
                        rise: rise * 0.57,
                        point: 0.87,
                        ..bay
                    };
                    small.edge(self, trim, steps * 2, 0., r)?;
                    self.rod(
                        trim,
                        f + X * (bay.r * side) - Z * shaft,
                        f + X * (bay.r * side),
                        r * 0.82,
                        8,
                    )?;
                }
                let rosette = f + Z * rise * 0.65;
                let ring = |this: &mut Self, p: Vec3, a: f64, r: f64| {
                    this.shape(
                        trim,
                        json!({"torus":{"major":a,"minor":r,"segments":24,"rings":6}}),
                        p,
                        X * 90.,
                        Vec3::ONE,
                    )
                };
                let rad = (rise * 0.156).min(span * 0.123);
                ring(self, rosette, rad, r * 0.58)?;
                if rad > r * 2. {
                    for a in 0..3 {
                        let ang = TAU * a as f64 / 3.;
                        ring(
                            self,
                            rosette + (X * ang.sin() + Z * ang.cos()) * (rad * 0.52),
                            rad * 0.43,
                            r * 0.31,
                        )?;
                    }
                }
            }
            let key = bay.curve(0.5, joint * 0.55) - Y * depth * 0.53;
            self.block(trim, key, v(joint * 0.75, joint * 0.61, joint * 1.73), O)?;
        }
        let length = span * n as f64;
        for (z, k, d) in [(0., 0.46, 0.98), (0.5, 0.38, 1.1)] {
            self.block(
                trim,
                v(0.5 * length, 0., h + z * joint),
                v(length + pier, depth * d, k * joint),
                O,
            )?;
        }
        if rail {
            let top = h + joint * 0.7;
            let height = 0.86_f64.min(0.38 * span);
            let rail_length = length + pier;
            for side in [-1., 1.] {
                let y = side * depth * 0.45;
                self.block(
                    trim,
                    v(length * 0.5, y, top + height),
                    v(rail_length, 0.22 * height, 0.18 * height),
                    O,
                )?;
                let count = ((rail_length / height * 2.6).ceil() as usize).clamp(2, 512);
                for i in 0..=count {
                    let a = v(i as f64 / count as f64 * length, y, top);
                    let r = height * (if i % 3 == 0 { 0.105 } else { 0.061 });
                    self.rod(trim, a, a + Z * height, r, 7)?;
                }
            }
        }
        Ok(())
    }
}
