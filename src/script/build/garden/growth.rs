//! Directional root growth. Controls are local to the model, before its
//! repeat/scale/rotation. A spherical guide is a contact approximation, not CSG.
use super::*;

pub(super) struct Growth {
    count: usize,
    flatten: f64,
    reach: Option<f64>,
    floor: Option<f64>,
    around: Vec<(Vec3, f64)>,
}

impl Growth {
    pub fn parse(w: &mut Words<'_>, b: &Builder<'_>) -> Result<Self> {
        let count = w.n("forks", 0, 24)?;
        let flatten = w.limited("flatten", if count > 0 { 0.32 } else { 0. }, 0., 0.82)?;
        let unit = w.unit;
        let reach = w.pop("reach").map(|a| positive(unit.len(a)?)).transpose()?;
        let floor = w.pop("floor").map(|a| unit.len(a)).transpose()?;
        if count == 0 && (reach.is_some() || floor.is_some()) {
            return Err(error("reach and floor require forks"));
        }
        let mut around = Vec::new();
        let contacts = w.pop("around");
        if contacts == Some("auto") {
            if b.body.rocks.is_empty() || b.body.rocks.len() > 128 {
                return Err(error(
                    "around=auto needs 1..128 earlier boulders in this model",
                ));
            }
            for &rock in &b.body.rocks {
                let (p, r, h) = local_rock(&b.ops, rock)?;
                around.push((p, r.min(h * 1.14)));
            }
        } else if let Some(s) = contacts {
            for item in s.split('|') {
                if around.len() >= 12 {
                    return Err(error("use at most 12 contact spheres"));
                }
                let [x, y, z, r] = unit.list(item)?;
                around.push((v(x, y, z), positive(r)?));
            }
        }
        Ok(Self {
            count,
            flatten,
            reach,
            floor,
            around,
        })
    }
    pub fn active(&self) -> bool {
        self.count > 0 || self.flatten > 0. || !self.around.is_empty()
    }
    /// Insert a contact even when a long span crosses a stone between two
    /// guides. Keep the limits independent of the number of input stones.
    pub fn conform(&self, pts: &mut Vec<(Vec3, f64)>) -> Result<()> {
        if self.around.is_empty() {
            return Ok(());
        }
        let mut line = Vec::new();
        for pair in pts.windows(2) {
            let (a, ra) = pair[0];
            let (c, rc) = pair[1];
            let span = c - a;
            let len = span.length();
            let axis = span / len;
            let mut candidates = Vec::new();
            for &(center, radius) in &self.around {
                let t = (center - a).dot(axis) / len;
                if !(0.07..=0.93).contains(&t) {
                    continue;
                }
                let r = ra * (1. - t) + rc * t;
                let clear = radius + r * 0.76;
                let p = a.lerp(c, t);
                let d = p - center;
                if d.length_squared() >= clear * clear {
                    continue;
                }
                let sky = (Z - axis * axis.z).try_normalize().unwrap_or(X);
                let offset = (d + sky * clear * 0.12).try_normalize().unwrap_or(sky);
                candidates.push((t, center + offset * clear, r));
                if len > clear * 3.8 {
                    for u in [t - 1.42 * clear / len, t + 1.42 * clear / len] {
                        if (0.07..=0.93).contains(&u) {
                            candidates.push((u, a.lerp(c, u), ra * (1. - u) + rc * u));
                        }
                    }
                }
            }
            line.push((a, ra));
            candidates.sort_by(|x, y| x.0.total_cmp(&y.0));
            let mut previous = 0.;
            for (t, p, r) in candidates {
                // A new control right against an existing one would pinch
                // the profile, then make the first bark ribs double back.
                // The old control already receives the contact correction.
                if (t - previous).min(1. - t) * len < (0.72 * r).max(0.001) {
                    continue;
                }
                line.push((p, r));
                previous = t;
            }
            if line.len() >= 512 {
                return Err(Diagnostic::limit("guides", 512));
            }
        }
        line.push(*pts.last().unwrap());
        self.fit(&mut line);
        if line.windows(2).any(|s| s[1].0.distance(s[0].0) < 0.00001) {
            return Err(error("coincident root guides after contact"));
        }
        *pts = line;
        Ok(())
    }
    fn fit(&self, pts: &mut [(Vec3, f64)]) {
        for (p, r) in pts {
            for &(center, radius) in &self.around {
                let d = *p - center;
                let clearance = radius + *r * 0.76;
                if d.length_squared() < clearance * clearance {
                    *p = center + d.try_normalize().unwrap_or(Z) * clearance;
                }
            }
        }
    }
    pub fn section(&self, dir: Vec3, x: Vec3, y: Vec3) -> Vec3 {
        if self.flatten == 0. {
            return dir;
        }
        let up = x * x.z + y * y.z;
        dir - up * (dir.z * self.flatten)
    }
    pub fn core(
        &self,
        b: &mut Builder<'_>,
        m: &str,
        pts: &[(Vec3, f64)],
        resolution: (usize, usize),
        flute: f64,
        twist: f64,
    ) -> Result<()> {
        let (sides, steps) = resolution;
        if !self.active() {
            return b.tube(m, pts, sides, steps, flute, twist);
        }
        let path: Vec<_> = pts
            .iter()
            .map(|(p, r)| [rounded(p.x), rounded(p.y), rounded(p.z), rounded(*r)])
            .collect();
        let phase = b.rng.between(0., TAU);
        b.solid(
            m,
            json!({"sweep":{"path":path,"segments":sides,"steps":steps,"fluting":flute,
            "phase":phase,"twist":twist,"limit_bends":true,"flatten":self.flatten}}),
            O,
        )
    }
    // Fade individual bark seams back into the parent instead of
    // terminating every strand at the same cap.
    pub fn inlay(&self, line: &mut [(Vec3, f64)], core: &[(Vec3, f64)], rng: &mut Rng, j: usize) {
        let phase = rng.between(0., TAU);
        let last = line.len() - 1;
        for (i, (p, r)) in line.iter_mut().enumerate() {
            let t = i as f64 / last as f64;
            let f = 0.5 + 0.5 * (phase + t * (4. + (j % 3) as f64)).sin();
            let contact = if i == 0 || i == last {
                0.58
            } else {
                0.76 + 0.27 * f
            };
            *p = core[i].0.lerp(*p, contact);
            *r *= 0.48 + 0.75 * f;
        }
    }
    pub fn moss(
        &self,
        b: &mut Builder<'_>,
        m: &str,
        pts: &[(Vec3, f64)],
        top: &[(Vec3, f64)],
    ) -> Result<()> {
        for (ab, cd) in pts.windows(2).zip(top.windows(2)) {
            let delta = ab[1].0 - ab[0].0;
            let axis = delta
                .try_normalize()
                .ok_or_else(|| error("coincident root guides after contact"))?;
            if axis.z.abs() > 0.92 || b.rng.unit() < 0.22 {
                continue;
            }
            let side = axis.cross(Z).normalize();
            let patches = b.rng.between(3., 7.) as usize;
            let start = b.rng.between(0.13, 0.64);
            for j in 0..patches {
                let t = start + j as f64 * 0.33 / patches as f64;
                let width = ab[0].1 * (1. - t) + ab[1].1 * t;
                let center = cd[0].0.lerp(cd[1].0, t) + side * width * b.rng.between(-0.4, 0.4);
                let r = b.rng.between(0.13, 0.34) * width;
                let m = b.rng.pick(m);
                b.sphere(
                    m,
                    center,
                    v(1.38, 1., 0.48) * r,
                    v(
                        0.,
                        -axis.z.asin().to_degrees(),
                        axis.y.atan2(axis.x).to_degrees(),
                    ),
                    8,
                )?;
            }
        }
        Ok(())
    }
    // Contact projection can bunch control points together or reverse
    // adjacent tangents. Test the actual rounded cross-sections, including
    // fluting, and relax *only* generated offshoots that would fold over.
    // Keep both endpoints, the seed sequence and the number of rings.
    fn sprout(
        &self,
        b: &mut Builder<'_>,
        m: &str,
        curve: &mut [(Vec3, f64)],
        wing: f64,
        fine: bool,
    ) -> Result<()> {
        let (segments, steps, fluting, phase, twist, flatten) = if fine {
            (7, 2, 0.13, 0., wing * 22., 0.)
        } else {
            (
                11,
                3,
                0.21,
                b.rng.between(0., TAU),
                wing * 37.,
                self.flatten,
            )
        };
        let first = curve[0].0;
        let last = curve.last().unwrap().0;
        let end = (curve.len() - 1) as f64;
        for relax in [0., 0.16, 0.38, 0.7, 1.] {
            if relax > 0. {
                for (i, (p, _)) in curve.iter_mut().enumerate().skip(1).take(end as usize - 1) {
                    *p = p.lerp(first.lerp(last, i as f64 / end), relax);
                }
            }
            let path: Vec<_> = curve
                .iter()
                .map(|(p, r)| [rounded(p.x), rounded(p.y), rounded(p.z), rounded(*r)])
                .collect();
            // The final world validation still runs for every part. Bound
            // this extra local trial for unusually dense contact fields.
            if relax < 1. && path.len() <= 32 {
                let profile = theo_geom::Profile::Sweep {
                    path: path.clone(),
                    segments,
                    steps,
                    twist,
                    fluting,
                    phase,
                    limit_bends: true,
                    flatten,
                };
                if profile.mesh().and_then(|mesh| mesh.validate()).is_err() {
                    continue;
                }
            }
            if fine {
                return b.tube(m, curve, segments as usize, steps as usize, fluting, twist);
            }
            b.solid(
                m,
                json!({"sweep":{"path":path,"segments":segments,"steps":steps,"fluting":fluting,
                "phase":phase,"twist":twist,"limit_bends":true,"flatten":flatten}}),
                O,
            )?;
            b.vine(segments as usize, None);
            return Ok(());
        }
        unreachable!()
    }
    pub fn forks(
        &self,
        b: &mut Builder<'_>,
        m: &str,
        pts: &[(Vec3, f64)],
        steps: usize,
    ) -> Result<()> {
        if self.count == 0 {
            return Ok(());
        }
        let mut lengths = vec![0.];
        for pair in pts.windows(2) {
            let span = pair[1].0.distance(pair[0].0);
            if span < 0.00001 {
                return Err(error("coincident root guides after contact"));
            }
            lengths.push(lengths.last().unwrap() + span);
        }
        let len = *lengths.last().unwrap();
        for j in 0..self.count {
            let at = len * (0.09 + 0.77 * (j as f64 + b.rng.unit()) / self.count as f64);
            let k = lengths
                .partition_point(|x| *x <= at)
                .saturating_sub(1)
                .min(pts.len() - 2);
            let t = (at - lengths[k]) / (lengths[k + 1] - lengths[k]);
            let (a, ra) = pts[k];
            let (c, rc) = pts[k + 1];
            // Attach to the tessellated parent, including coarse one-step
            // sweeps. The straight chord can sit outside a curved trunk.
            let p = pts[k.saturating_sub(1)].0;
            let q = pts[(k + 2).min(pts.len() - 1)].0;
            let sample = |u: f64| {
                0.5 * (2. * a
                    + (c - p) * u
                    + (2. * p - 5. * a + 4. * c - q) * u * u
                    + (-p + 3. * a - 3. * c + q) * u * u * u)
            };
            let u = t * steps as f64;
            let x: Vec3 = sample(u.floor() / steps as f64);
            let y = sample((u.floor() + 1.) / steps as f64);
            let base = x.lerp(y, u.fract());
            let axis = (y - x)
                .try_normalize()
                .unwrap_or_else(|| (c - a).normalize());
            let width = ra * (1. - t) + rc * t;
            let wing = if j % 2 == 0 { 1. } else { -1. };
            let side = if axis.z.abs() > 0.84 {
                radial(2.399963 * j as f64 + b.rng.between(-0.3, 0.3))
            } else {
                axis.cross(Z).normalize() * wing
            };
            let length =
                self.reach.unwrap_or(width * 4.8).max(width * 1.25) * b.rng.between(0.73, 1.18);
            let d = (axis * b.rng.between(0.46, 0.93) + side * b.rng.between(0.58, 1.1) - Z * 0.24)
                .normalize();
            let s = d.cross(Z).try_normalize().unwrap_or(X);
            let r = width * b.rng.between(0.28, 0.55);
            let arc = b.rng.between(-0.15, 0.15);
            let mut path = Vec::new();
            for (u, radius) in [
                (0., 0.18),
                (0.22, 1.),
                (0.43, 0.7),
                (0.63, 0.6),
                (0.84, 0.28),
                (1., 0.071),
            ] {
                let mut p = base
                    + d * (length * u)
                    + s * (length * arc * (u * PI * 1.5).sin())
                    + side * (width * (0.22 + (1. - u) * u))
                    + Z * (r * 0.22 * (u * TAU).sin());
                if let Some(floor) = self.floor {
                    // Ease into the soil at the root tip. Do not send high
                    // branches straight through the entire scene to reach it.
                    let end = (floor - 0.09 * r).max(base.z - length * 0.82);
                    p.z = base.z + (end - base.z) * u + 0.38 * r * (u * PI).sin();
                }
                path.push((p, r * radius));
            }
            path[0].0 = base;
            self.conform(&mut path)?;
            // Keep the first ring embedded when a rock touches the fork.
            path[0].0 = base;
            self.sprout(b, m, &mut path, wing, false)?;
            let forks = if b.rng.unit() < 0.46 { 1 } else { 2 };
            for n in 2..2 + forks {
                let k = n * (path.len() - 1) / 5;
                let joint = path[k].0;
                let tip = path[(n + 2) * (path.len() - 1) / 5].0;
                let rr = path[k].1 * b.rng.between(0.32, 0.56);
                let lateral =
                    s * wing * length * b.rng.between(0.12, 0.33) * if n == 2 { 1. } else { -1. };
                let mut tendril = vec![
                    (joint, rr * 0.39),
                    (joint.lerp(tip, 0.22) + lateral * 0.1 + Z * rr * 0.42, rr),
                    (
                        joint.lerp(tip, 0.49) + lateral * 0.31 + Z * rr * 0.44,
                        rr * 0.66,
                    ),
                    (tip + lateral * 0.67, rr * 0.31),
                    (
                        tip + lateral + d * length * 0.12 - Z * rr * 0.35,
                        rr * 0.085,
                    ),
                ];
                if let Some(z) = self.floor {
                    let p = &mut tendril[4].0;
                    p.z = (z - rr * 0.58).max(p.z - 0.18 * length);
                }
                self.conform(&mut tendril)?;
                tendril[0].0 = joint;
                self.sprout(b, m, &mut tendril, wing, true)?;
            }
        }
        Ok(())
    }
}
