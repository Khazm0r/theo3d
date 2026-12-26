//! World-space sweeps, closed river ribbons and layered botanical forms.
use super::*;
mod growth;
mod land;
pub(crate) mod pool;
mod water;
fn vec_arg(value: &Value) -> Result<Vec3> {
    Ok(Vec3::from_array(
        serde_json::from_value(value.clone()).map_err(|_| error("invalid shape transform"))?,
    ))
}
/// Transform model-space contact centres back into the current shape.
/// The proxy radius is rotation invariant in plan view.
fn local_rock(ops: &[Value], rock: (Vec3, f64, f64)) -> Result<(Vec3, f64, f64)> {
    let (mut p, mut r, mut h) = rock;
    for op in ops.iter().rev() {
        if let Some(q) = op.get("move") {
            p -= vec_arg(q)?
        }
        if let Some(q) = op.get("rotate") {
            let e = vec_arg(q)?;
            for (axis, deg) in [(Z, e.z), (Y, e.y), (X, e.x)] {
                let (s, c) = libm::sincos(-deg.to_radians());
                p = p * c + axis.cross(p) * s + axis * axis.dot(p) * (1. - c);
            }
        }
        if let Some(q) = op.get("scale") {
            let k = vec_arg(q)?.x;
            p /= k;
            r /= k;
            h /= k;
        }
    }
    Ok((p, r, h))
}
fn guide_frame(guide: &[(Vec3, f64)], index: usize, last: Vec3) -> (Vec3, Vec3) {
    let before = guide[index.saturating_sub(1)].0;
    let after = guide[(index + 1).min(guide.len() - 1)].0;
    let t = (after - before).try_normalize().unwrap_or(Z);
    let r = (last - t * t.dot(last))
        .try_normalize()
        .unwrap_or_else(|| t.any_orthonormal_vector());
    (r, t.cross(r))
}

impl Builder<'_> {
    pub(super) fn garden(&mut self, cmd: &str, w: &mut Words<'_>) -> Result<()> {
        let mat = palette(w)?;
        match cmd {
            "root" | "branch" => self.root(mat, w, cmd == "branch"),
            "fern" => self.fern(mat, w),
            "fir" => self.fir(mat, w),
            "crown" => self.crown(mat, w),
            "ivy" => self.ivy(mat, w),
            "brook" | "fall" => self.river(mat, w, cmd == "fall"),
            "boulder" => self.boulder(mat, w),
            "pool" => self.pool(mat, w),
            "bed" => self.bed(mat, w),
            "cascade" => self.cascade(mat, w),
            "reeds" => self.reeds(mat, w),
            "apron" | "strata" | "snag" | "shrub" | "driftwood" | "columns" | "crust" | "plume" => {
                self.country(cmd, mat, w)
            }
            _ => unreachable!(),
        }
    }
    fn root(&mut self, mat: &str, w: &mut Words<'_>, branch: bool) -> Result<()> {
        let mut pts = forms::path(w)?;
        let growth = growth::Growth::parse(w, self)?;
        growth.conform(&mut pts)?;
        let core = mat.split('/').next().unwrap();
        let grain = w.pop("grain").unwrap_or(mat);
        let moss = w.pop("moss");
        let ridges = w.n("ribs", if branch { 0 } else { 6 }, 32)?;
        let fibres = w.n("fibres", 0, 96)?;
        let steps = w.n("steps", 3, 16)?;
        let twist = w.limited("twist", 46., -720., 720.)?;
        let sides = w.n("sides", if branch { 9 } else { 17 }, 64)?;
        let groove = w.limited("flute", 0.17, 0., 0.46)?;
        growth.core(self, core, &pts, (sides, steps), groove, twist)?;
        self.vine(sides, None);
        let mut last = X;
        let frames = pts
            .iter()
            .enumerate()
            .map(|(i, _)| {
                let f = guide_frame(&pts, i, last);
                last = f.0;
                f
            })
            .collect::<Vec<_>>();
        let trace = |angle: f64, thick: f64, rng: &mut Rng, up: bool| {
            let mut rows = Vec::with_capacity(pts.len());
            for (i, &(p, r)) in pts.iter().enumerate() {
                let (x, y) = frames[i];
                let t = i as f64 / (pts.len() - 1) as f64;
                let a = angle + twist.to_radians() * t * 0.68 + rng.between(-0.15, 0.15);
                let vec = if up {
                    (Z + x * 0.25).normalize()
                } else {
                    x * a.cos() + y * a.sin()
                };
                let rad = r * thick * (0.37 + (PI * t).sin() * 0.72) * rng.between(0.82, 1.14);
                let off = growth.section(vec, x, y);
                rows.push((p + off * r * (if up { 0.91 } else { 0.95 }), rad));
            }
            rows
        };
        for j in 0..ridges {
            let a = TAU * (j as f64 + self.rng.between(0., 0.47)) / ridges as f64;
            let r = self.rng.between(0.075, 0.245);
            let mut line = trace(a, r, &mut self.rng, false);
            if growth.active() {
                growth.inlay(&mut line, &pts, &mut self.rng, j);
            }
            let m = self.rng.pick(grain);
            self.tube(m, &line, 7, steps, 0.15, twist * 0.54)?;
        }
        // Thin cords catch glancing light between the primary ridges.
        // Each strand has a separate drift and width but keeps the core guide.
        for j in 0..fibres {
            let a = TAU * (j as f64 + self.rng.unit() * 0.8) / fibres as f64;
            let r = self.rng.between(0.014, 0.086);
            let pitch = self.rng.between(-0.54, 0.54);
            let mut line = trace(a, r, &mut self.rng, false);
            for (i, (p, rad)) in line.iter_mut().enumerate() {
                let f = i as f64 / (pts.len() - 1) as f64;
                let (x, y) = frames[i];
                let d = *p - pts[i].0;
                let axis = d.dot(y).atan2(d.dot(x)) + pitch * (f - 0.44);
                let zone = 0.981 + self.rng.between(-0.038, 0.058);
                *p = pts[i].0
                    + pts[i].1 * zone * growth.section(x * axis.cos() + y * axis.sin(), x, y);
                *rad *= self.rng.between(0.76, 1.22);
            }
            let m = self.rng.pick(grain);
            self.tube(m, &line, 6, steps, 0.17, twist * 0.26)?;
        }
        if let Some(name) = moss {
            let line = trace(0., 0.26, &mut self.rng, true);
            if growth.active() {
                growth.moss(self, name, &pts, &line)?;
            } else {
                self.tube(name, &line, 9, steps, 0.28, 30.)?;
                for j in 1..pts.len() - 1 {
                    let s = pts[j].1;
                    self.sphere(name, line[j].0, v(0.44, 0.37, 0.16) * s, O, 8)?;
                }
            }
        }
        growth.forks(self, core, &pts, steps)
    }
    fn boulder(&mut self, mat: &str, w: &mut Words<'_>) -> Result<()> {
        let r = w.point()?;
        positive(r.min_element())?;
        let n = w.n("sides", 9, 44)?.max(5);
        let noise = w.limited("wear", 0.27, 0., 0.6)?;
        let layers = w.n("layers", 0, 6)?;
        let mut pos = O;
        let mut scale = 1.;
        for op in &self.ops {
            if let Some(move_by) = op.get("move") {
                pos = vec_arg(move_by)?;
            }
            if let Some(f) = op.get("scale") {
                scale = vec_arg(f)?.x;
            }
        }
        self.body
            .rocks
            .push((pos, (r.x * r.y).sqrt() * scale, r.z * scale));
        self.outcrop(mat, r, O, n, noise, layers)
    }
    pub(super) fn outcrop(
        &mut self,
        mat: &str,
        r: Vec3,
        center: Vec3,
        n: usize,
        noise: f64,
        layers: usize,
    ) -> Result<()> {
        let mut angles = vec![];
        for j in 0..n {
            angles.push((
                TAU * (j as f64 + self.rng.between(-0.16, 0.16)) / n as f64,
                self.rng.between(1. - noise, 1. + noise * 0.5),
            ));
        }
        let mut rows = vec![];
        let mut sections = vec![(-0.93, 0.65, 0.), (-0.49, 1., 0.)];
        if layers > 0 {
            // A narrow recess below an overhanging lip. Preserve the angular
            // silhouette throughout each layer instead of stacking slabs.
            for j in 0..layers {
                let z = -0.42 + 0.74 * (j as f64 + self.rng.between(0.18, 0.73)) / layers as f64;
                // Concentrate the lip on one fractured face. A continuous
                // annular groove around every course reads like turned wood.
                let side = self.rng.between(0., TAU);
                sections.push((z, self.rng.between(0.82, 0.93), side));
                sections.push((
                    z + 0.17 / layers as f64,
                    self.rng.between(0.983, 1.035),
                    side,
                ));
            }
        }
        sections.extend([(0.38, 0.96, 0.), (0.85, 0.76, 0.), (1., 0.44, 0.)]);
        let lean = if layers > 0 {
            radial(self.rng.between(0., TAU)) * noise
        } else {
            O
        };
        for (z, k, face) in sections {
            let ring = angles
                .iter()
                .map(|&(a, rr)| {
                    // Fan caps must be convex. Keep the faceted sides irregular.
                    let f = if z == -0.93 || z == 1. {
                        k
                    } else if layers > 0 {
                        let lip = if face != 0. {
                            0.982 + (k - 0.982) * (0.5 + 0.5 * (a - face).cos()).powi(2)
                        } else {
                            k
                        };
                        let drift = 0.11
                            * noise
                            * ((a * 3.17 + 2.71 * z).sin() + 0.53 * (a * 5.7 - z).cos());
                        (lip + drift)
                            * rr
                            * self.rng.between(1. - noise * 0.058, 1. + noise * 0.058)
                    } else {
                        k * rr * self.rng.between(1. - noise * 0.36, 1. + noise * 0.36)
                    };
                    let q = radial(a) * f;
                    let ripple = if layers > 0 && z != -0.93 && z != 1. {
                        noise * 0.19 * (a * 3.0 + z * 0.51 + lean.x * 6.).sin()
                    } else {
                        0.
                    };
                    center + r * (q + Z * (z + lean.dot(q) + ripple) + X * z * noise * 0.7)
                })
                .collect::<Vec<_>>();
            rows.push(ring)
        }
        let m = self.rng.pick(mat);
        self.loft(m, &rows, "fan")
    }
    /// Two tapered sections along a curved leaf. A raised central vein gives
    /// lighting a real fold while retaining a closed, well-conditioned mesh.
    pub(super) fn leaflet(
        &mut self,
        m: &str,
        start: Vec3,
        end: Vec3,
        width: f64,
        normal: Vec3,
    ) -> Result<()> {
        let axis = (end - start)
            .try_normalize()
            .ok_or_else(|| error("leaf needs two distinct points"))?;
        let cross = axis
            .cross(normal)
            .try_normalize()
            .unwrap_or_else(|| axis.any_orthonormal_vector());
        let up = cross.cross(axis);
        let rows = [(0., 0.075), (0.37, 1.), (0.76, 0.58), (1., 0.055)].map(|(t, k)| {
            let p = start.lerp(end, t) + up * width * (t * PI).sin() * 0.24;
            let s = cross * width * k * 0.5;
            let h = up * (width * k * 0.125).max(0.00003);
            vec![p - s, p + h, p + s, p - h * 0.38]
        });
        self.loft(m, &rows, "fan")
    }
    /// A whorl of bent branches carries paired foliage and optional snow.
    /// The branch axes, not a stack of cones, determine the silhouette.
    fn fir(&mut self, mat: &str, w: &mut Words<'_>) -> Result<()> {
        let h = w.dim()?;
        let tiers = w.n("tiers", 10, 22)?.max(3);
        let arms = w.n("arms", 7, 14)?.max(3);
        let pairs = w.n("pairs", 2, 6)?;
        let stem = w.pop("stem").unwrap_or("Bark");
        let snow = w.pop("snow");
        self.tube(
            stem,
            &[
                (Z * (-0.036 * h), 0.041 * h),
                (Z * (0.23 * h), 0.027 * h),
                (Z * (0.7 * h), 0.016 * h),
                (Z * h, 0.002 * h),
            ],
            14,
            3,
            0.085,
            35.,
        )?;
        for i in 0..tiers {
            let t = i as f64 / tiers as f64;
            let z = h * (0.163 + 0.834 * t);
            let arm = h * (0.215 - 0.18 * t);
            let phase = 2.39996323 * i as f64;
            for k in 0..arms {
                let v =
                    radial(phase + (k as f64 + self.rng.between(-0.15, 0.15)) * TAU / arms as f64);
                let side = v.cross(Z);
                let p = Z * (z + h * self.rng.between(-0.015, 0.015));
                let len = arm * self.rng.between(0.73, 1.21);
                let q = p + len * (v + Z * (-0.31 + 0.96 * t + self.rng.between(-0.09, 0.13)));
                let mid = p.lerp(q, 0.62) - Z * (0.109 * len);
                self.tube(
                    stem,
                    &[(p, 0.032 * len), (mid, 0.018 * len), (q, 0.007 * len)],
                    5,
                    1,
                    0.,
                    0.,
                )?;
                let m = self.rng.pick(mat);
                self.leaflet(m, p, q, 0.53 * len, Z)?;
                for j in 0..pairs {
                    let f = 0.25 + 0.51 * j as f64 / pairs as f64;
                    let a = p.lerp(q, f);
                    for sign in [-1., 1.] {
                        let b = a + len
                            * (v * (0.61 - 0.19 * f)
                                + side * sign * (0.39 - 0.18 * f)
                                + Z * self.rng.between(-0.33, 0.03));
                        let m = self.rng.pick(mat);
                        self.leaflet(m, a, b, 0.32 * len, Z + side * 0.41 * sign)?;
                    }
                }
                if let Some(snow) = snow {
                    let a = p.lerp(q, 0.09) + Z * len * 0.019;
                    let b = p.lerp(q, 0.94) + Z * len * 0.036;
                    self.leaflet(snow, a, b, 0.47 * len, Z)?;
                }
            }
        }
        Ok(())
    }

    /// Branch tips grow from a shared centre. Each folded leaf starts on a
    /// twig, so a change of seed cannot detach a cluster from its support.
    fn crown(&mut self, mat: &str, w: &mut Words<'_>) -> Result<()> {
        let p = w.point()?;
        let r = w.dim()?;
        let stem = w.pop("stem").unwrap_or("Bark");
        let n = w.n("twigs", 9, 36)?;
        let leaves = w.n("leaves", 8, 32)?;
        let size = w.limited("length", 0.31, 0.03, 1.)?;
        for i in 0..n {
            let a = (i as f64 * 2.39996323) + self.rng.between(-0.19, 0.19);
            let dir = radial(a);
            let tip =
                p + r * (dir * self.rng.between(0.5, 0.96) + Z * self.rng.between(-0.29, 0.63));
            let bend = p.lerp(tip, 0.55) + Z * (0.14 * r);
            self.tube(
                stem,
                &[(p, 0.036 * r), (bend, 0.023 * r), (tip, 0.008 * r)],
                6,
                1,
                0.,
                0.,
            )?;
            for j in 0..leaves {
                let t = 0.16 + 0.84 * (j as f64 + self.rng.unit()) / leaves as f64;
                let start = if t < 0.55 {
                    p.lerp(bend, t / 0.55)
                } else {
                    bend.lerp(tip, (t - 0.55) / 0.45)
                };
                let outward =
                    radial(a + self.rng.between(0.38, 1.52) * if j % 2 == 0 { 1. } else { -1. });
                let len = r * size * self.rng.between(0.59, 1.19);
                let end = start + (outward + Z * self.rng.between(-0.71, 0.31)) * len;
                let m = self.rng.pick(mat);
                self.leaflet(m, start, end, 0.49 * len, Z + dir * 0.49)?;
            }
        }
        Ok(())
    }
    fn fern(&mut self, mat: &str, w: &mut Words<'_>) -> Result<()> {
        let h = w.dim()?;
        let n = w.n("fronds", 6, 32)?;
        let leaves = w.n("pairs", 6, 24)?;
        let stem = w.pop("stem").unwrap_or(mat.split('/').next().unwrap());
        for j in 0..n {
            let a = (j as f64 + self.rng.between(-0.17, 0.17)) * TAU / n as f64;
            let size = h * self.rng.between(0.62, 1.23);
            let heading = radial(a);
            let side = Z.cross(heading);
            let lift = self.rng.between(0.32, 0.9);
            let run = self.rng.between(0.44, 1.18);
            let strand = |s: f64| {
                (heading * s * run
                    + side * 0.05 * (s * PI).sin()
                    + Z * (s * lift + 0.36 * (s * PI).sin()))
                    * size
            };
            let stemline = (0..=6)
                .map(|k| {
                    let s = k as f64 / 6.;
                    (strand(s), size * 0.01 * (1.02 - 0.8 * s))
                })
                .collect::<Vec<_>>();
            self.tube(stem, &stemline, 5, 1, 0., 0.)?;
            for k in 0..leaves {
                let t = 0.13 + 0.8 * k as f64 / leaves as f64;
                let width = size * 0.14 * ((1. - t) * PI * 0.73).sin();
                let start = strand(t);
                for sign in [-1., 1.] {
                    let end = strand(t + 0.088)
                        + side * sign * width * self.rng.between(0.8, 1.24)
                        + Z * size * self.rng.between(0.01, 0.068);
                    let m = self.rng.pick(mat);
                    self.leaflet(m, start, end, 0.49 * width, Z - heading * 0.16)?;
                }
            }
        }
        Ok(())
    }
    fn ivy(&mut self, mat: &str, w: &mut Words<'_>) -> Result<()> {
        let points = forms::path(w)?;
        let count = w.n("leaves", 16, 160)?;
        let stem = w.pop("stem").unwrap_or("Bark");
        let size = w.size_len("size", 0.16)?;
        self.tube(stem, &points, 6, 3, 0., 0.)?;
        // Leaves hide a small distance between the stem and the wall.
        self.vine(6, Some(size * 0.25));
        for i in 0..count {
            let t = (i as f64 + self.rng.unit()) * (points.len() - 1) as f64 / count as f64;
            let j = t.floor() as usize;
            let p = points[j].0.lerp(points[j + 1].0, t.fract());
            let side = if i % 2 == 0 { 1. } else { -1. };
            let s = size * self.rng.between(0.48, 1.38);
            let q = p + v(
                side * self.rng.between(0.37, 1.),
                self.rng.between(-0.44, 0.36),
                self.rng.between(-1., 0.39),
            ) * s;
            let m = self.rng.pick(mat);
            let normal = -Y + Z * self.rng.unit();
            self.leaflet(m, p, q, s * 0.67, normal)?;
        }
        Ok(())
    }
}
