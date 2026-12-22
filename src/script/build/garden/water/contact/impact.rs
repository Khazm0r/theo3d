//! Follow the receiving water surface at the foot of a fall. The footprint
//! stretches downstream and broadens at the first return wave.
use super::*;

pub(in super::super) struct Impact(Wake);

pub(in super::super) fn remember(b: &mut Builder<'_>, at: Vec3, span: f64) -> Result<()> {
    let (mut p, mut r) = (at, span * 0.5);
    for op in &b.ops {
        if let Some(q) = op.get("scale") {
            let k = vec_arg(q)?.x;
            p *= k;
            r *= k;
        }
        if let Some(q) = op.get("rotate") {
            let e = vec_arg(q)?;
            for (axis, deg) in [(X, e.x), (Y, e.y), (Z, e.z)] {
                let (s, c) = libm::sincos(deg.to_radians());
                p = p * c + axis.cross(p) * s + axis * axis.dot(p) * (1. - c);
            }
        }
        if let Some(q) = op.get("move") {
            p += vec_arg(q)?;
        }
    }
    b.body.falls.push((p, r, r * 0.32));
    Ok(())
}

pub(in super::super) fn parse(
    b: &Builder<'_>,
    spec: Option<&str>,
    unit: Unit,
    frames: &[Section],
    waves: f64,
) -> Result<Vec<Impact>> {
    let Some(s) = spec else {
        return Ok(Vec::new());
    };
    let mut list = Vec::new();
    if s == "auto" {
        if !(1..=12).contains(&b.body.falls.len()) {
            return Err(error("impact=auto needs 1..12 earlier falls in this model"));
        }
        for &f in &b.body.falls {
            list.push(local_rock(&b.ops, f)?);
        }
    } else {
        for entry in s.split('|') {
            if list.len() >= 12 {
                return Err(error("use at most 12 impact points"));
            }
            let [x, y, z, r] = unit.list(entry)?;
            list.push((v(x, y, z), positive(r)?, r * 0.32));
        }
    }
    Ok(list
        .into_iter()
        .filter_map(|(p, r, h)| {
            Wake::new((p, r, h.max(waves * 1.2).max(0.018)), frames, waves).map(Impact)
        })
        .collect())
}

impl Impact {
    pub(in super::super) fn height(&self, p: Vec3) -> f64 {
        let w = &self.0;
        let d = (p - w.p) / w.r;
        if d.length_squared() > 12. {
            return 0.;
        }
        let x = d.dot(w.side);
        let y = d.dot(w.forward);
        let distance = (x * x + (y - 0.16).powi(2) * 1.6).sqrt();
        let ring = (distance * 15. + x * 1.8 + (x * 7.).sin()).cos();
        let froth = (x * 31. + y * 18.).sin() * (x * 14. - y * 37.).cos();
        w.amplitude
            * (0.32 * ring + 0.57 * froth / (1. + 2. * y.abs()))
            * (1. - d.length_squared() / 12.)
            / (1. + distance * distance)
    }
    pub(in super::super) fn foam(
        &self,
        b: &mut Builder<'_>,
        mat: &str,
        width: f64,
        frames: &[Section],
        surface: &[Vec<Vec3>],
        cols: usize,
    ) -> Result<()> {
        let w = &self.0;
        let width = width.min(w.r * 0.081);
        if width < 0.0001 {
            return Ok(());
        }
        // Irregular, overlapping streaks in several partial crescents.
        // Query the displaced surface for each bead instead of placing
        // particles on a plane passing through the waterfall endpoint.
        for i in 0..21 {
            let ring = i / 7;
            let turn = (i % 7) as f64 + b.rng.between(-0.15, 0.15);
            let start = -1.59 + turn * 0.462;
            let radius = b.rng.between(0.41, 0.85) + ring as f64 * 0.32;
            let falloff = 1. / (1. + 0.73 * ring as f64);
            let span = b.rng.between(0.19, 0.68);
            let color = b.rng.pick(mat);
            let n = 6 + (b.rng.unit() * 5.) as usize;
            for k in 0..=n {
                let t = (k as f64 + b.rng.between(-0.13, 0.13)) / n as f64;
                let angle = start + t * span;
                let r = radius * (1. + 0.035 * (angle * 15.).cos() + b.rng.between(-0.025, 0.025));
                let candidate = w.p
                    + w.r
                        * (w.side * (angle.sin() * r)
                            + w.forward * (angle.cos() * r * 0.54 + 0.067 * ring as f64));
                let Some(p) = on_surface(candidate, frames, surface, cols) else {
                    continue;
                };
                let tangent = w.side * angle.cos() - w.forward * (angle.sin() * 0.54);
                let angle = tangent.y.atan2(tangent.x).to_degrees() + b.rng.between(-13., 13.);
                let h = width * falloff * b.rng.between(0.47, 1.66) * (0.38 + (t * PI).sin());
                let long = (w.r * span / n as f64 * 0.81 + h * 0.83).min(h * 4.1);
                b.sphere(color, p, v(long, h, h * 0.43), Z * angle, 7)?;
            }
        }
        Ok(())
    }
}
