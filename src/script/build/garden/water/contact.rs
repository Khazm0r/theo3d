//! Shallow obstacle approximation. A boulder wholly above/below the
//! running surface cannot generate foam. Sample the nearest reach in XY,
//! not the nearest guide knot, so spacing is independent of tessellation.
use super::*;
pub(super) mod impact;
pub(super) type Section = (Vec3, Vec3, f64, f64);
pub(super) struct Wake {
    p: Vec3,
    r: f64,
    side: Vec3,
    forward: Vec3,
    amplitude: f64,
    edge: f64,
}
impl Wake {
    pub fn new(rock: (Vec3, f64, f64), frames: &[Section], waves: f64) -> Option<Self> {
        let (p, r, h) = rock;
        let mut nearest = None;
        let mut distance = f64::INFINITY;
        for pair in frames.windows(2) {
            let (a, x, wa, _) = pair[0];
            let (b, y, wb, _) = pair[1];
            let line = (b - a).truncate();
            let t = ((p - a).truncate().dot(line) / line.length_squared()).clamp(0., 1.);
            let hit = a.lerp(b, t);
            let d = (hit - p).truncate().length();
            if d < distance {
                distance = d;
                nearest = Some((
                    hit,
                    x.lerp(y, t).normalize_or_zero(),
                    wa * (1. - t) + wb * t,
                ));
            }
        }
        let (hit, side, width) = nearest?;
        let relative = (hit.z - p.z) / h;
        if relative.abs() >= 0.97 || r < 0.008 || side == O {
            return None;
        }
        let scale = (1. - relative.powi(2)).sqrt();
        let r = r * scale;
        let offset = (p - hit).dot(side);
        if distance >= width * 0.5 + r * 0.55 || distance > offset.abs() + r {
            return None;
        }
        let edge = if offset.abs() + r * 0.85 >= width * 0.5 {
            offset.signum()
        } else {
            0.
        };
        Some(Self {
            p: v(p.x, p.y, hit.z),
            side,
            r,
            edge,
            forward: Z.cross(side),
            amplitude: (r * 0.18).min(0.022 + waves),
        })
    }
    pub fn height(&self, p: Vec3) -> f64 {
        let d = (p - self.p) / self.r;
        if d.length_squared() > 27. {
            return 0.;
        }
        let x = d.dot(self.side).abs();
        let y = d.dot(self.forward);
        let ring = (x * x + y * y).sqrt() - 1.;
        let bow = 1. / (1. + ring * ring * 23.) * (0.6 - 0.4 * y.clamp(-1., 1.));
        let wake = if y > 0. {
            let ridge = x - 1. - y * 0.23;
            ((ridge * 12. - y * 1.2).cos() / (1. + 8. * ridge * ridge)) * y / (1. + 0.33 * y * y)
        } else {
            0.
        };
        self.amplitude * (bow + 0.54 * wake) * (1. - d.length_squared() / 27.)
    }
    pub fn froth(
        &self,
        b: &mut Builder<'_>,
        foam: &str,
        (width, min_foam): (f64, f64),
        frames: &[Section],
        surface: &[Vec<Vec3>],
        cols: usize,
    ) -> Result<()> {
        for wing in [-1., 1.] {
            if wing == self.edge {
                continue;
            }
            let radius = self.r * b.rng.between(0.94, 1.07);
            let thickness = width.min(0.081 * radius) * b.rng.between(0.73, 1.48);
            if thickness < 0.0001 {
                continue;
            }
            for j in 0..=10 {
                let t = (j as f64 + b.rng.between(0., 0.78)) / 11.;
                let a = -1.63 + t * 2.7;
                let range = radius * (1. + 0.83 * t.powi(4) + b.rng.between(-0.06, 0.12));
                let candidate = self.p
                    + range * (self.side * wing * a.cos() + self.forward * a.sin())
                    + self.forward * radius * t.powi(3) * 0.98;
                let Some(p) = on_surface(candidate, frames, surface, cols) else {
                    continue;
                };
                let r = (thickness * (0.29 + (PI * t).sin()) * b.rng.between(0.56, 1.46))
                    .max(0.00008)
                    .max(min_foam);
                let tangent = self.side * (-wing * a.sin()) + self.forward * (a.cos() + t * t);
                let rot = Z * tangent.y.atan2(tangent.x).to_degrees();
                let name = b.rng.pick(foam);
                let length = b.rng.between(1.7, 4.6);
                b.sphere(name, p + Z * r * 0.17, v(length, 1.2, 0.57) * r, rot, 6)?;
                if j % 3 == 1 {
                    let neighbor = p + self.side * wing * r * 2.66;
                    if let Some(q) = on_surface(neighbor, frames, surface, cols) {
                        b.sphere(name, q, v(0.76, 1.43, 0.42) * r, rot, 6)?;
                    }
                }
            }
        }
        Ok(())
    }
}
/// Use the actual, displaced ribbon, including contributions from nearby
/// rocks. A single obstacle's analytical wake can float above the channel.
fn on_surface(p: Vec3, frames: &[Section], rows: &[Vec<Vec3>], cols: usize) -> Option<Vec3> {
    let mut best = f64::INFINITY;
    let mut hit = None;
    for (i, pair) in frames.windows(2).enumerate() {
        let (a, x, wa, _) = pair[0];
        let (b, y, wb, _) = pair[1];
        let span = (b - a).truncate();
        let u = ((p - a).truncate().dot(span) / span.length_squared()).clamp(0., 1.);
        let mid = a.lerp(b, u);
        let d = (p - mid).truncate().length_squared();
        if d >= best {
            continue;
        }
        let v = (p - mid).dot(x.lerp(y, u).normalize_or_zero()) / (wa * (1. - u) + wb * u) + 0.5;
        if !(0.008..=0.992).contains(&v) {
            continue;
        }
        let px = v * cols as f64;
        let k = px as usize;
        let at = |row: &[Vec3]| row[k].lerp(row[k + 1], px.fract());
        let q = at(&rows[i]).lerp(at(&rows[i + 1]), u);
        if (p - q).truncate().length_squared() > 0.16 {
            continue;
        }
        best = d;
        hit = Some(q);
    }
    hit
}
pub(super) fn banks(
    b: &mut Builder<'_>,
    w: &mut Words<'_>,
    frames: &[Section],
    waves: f64,
) -> Result<Vec<Wake>> {
    let mut rocks = vec![];
    if let Some(spec) = w.pop("rocks") {
        if spec == "auto" {
            if b.body.rocks.is_empty() {
                return Err(error("rocks=auto needs earlier boulders in this model"));
            }
            if b.body.rocks.len() > 128 {
                return Err(error("at most 128 boulders per automatic contact group"));
            }
            for &rock in &b.body.rocks {
                rocks.push(local_rock(&b.ops, rock)?)
            }
        } else {
            for raw in spec.split('|') {
                if rocks.len() >= 64 {
                    return Err(error("up to 64 local rock guides"));
                }
                let [x, y, z, r] = w.unit.list(raw)?;
                rocks.push((v(x, y, z), positive(r)?, r));
            }
        }
    }
    if let Some(palette) = w.pop("bank") {
        let count = w.n("stones", 12, 96)?;
        let radius = w.size_len("radius", 0.31)?;
        let edge = w.pop("edge").unwrap_or("both");
        if !matches!(edge, "left" | "right" | "both") {
            return Err(error("edge must be left, right or both"));
        }
        for wing in [-1., 1.] {
            if wing < 0. && edge == "right" || wing > 0. && edge == "left" {
                continue;
            }
            for j in 0..count {
                let d = frames.last().unwrap().3 * (j as f64 + b.rng.between(0.16, 0.84))
                    / count as f64;
                let k = frames
                    .partition_point(|f| f.3 < d)
                    .clamp(1, frames.len() - 1);
                let (a, sa, wa, da) = frames[k - 1];
                let (c, sc, wc, dc) = frames[k];
                let t = (d - da) / (dc - da);
                let size = radius * b.rng.between(0.45, 1.59);
                let radii = v(
                    b.rng.between(0.75, 1.34),
                    b.rng.between(0.78, 1.42),
                    b.rng.between(0.4, 0.96),
                ) * size;
                let shore = sa.lerp(sc, t).normalize_or_zero() * wing;
                let p = a.lerp(c, t)
                    + shore * ((wa * (1. - t) + wc * t) * 0.5 + size * b.rng.between(-0.51, 0.32))
                    + Z * radii.z * b.rng.between(-0.46, 0.37);
                let layers = usize::from(j % 3 == 0);
                b.outcrop(palette, radii, p, 9, 0.33, layers)?;
                rocks.push((p, (radii.x * radii.y).sqrt(), radii.z));
            }
        }
    }
    let wakes = rocks
        .into_iter()
        .filter_map(|r| Wake::new(r, frames, waves))
        .collect::<Vec<_>>();
    if wakes.len() * frames.len() > 120000 {
        return Err(error("reduce contacts or shorten brook"));
    }
    Ok(wakes)
}
