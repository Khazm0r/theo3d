use super::*;

// Radius and height fractions at the turning points of a cast bell.
const SHELL: [[f64; 2]; 24] = [
    [0.991, 0.],
    [1., 0.008],
    [0.994, 0.025],
    [0.946, 0.056],
    [0.902, 0.079],
    [0.868, 0.103],
    [0.784, 0.172],
    [0.735, 0.227],
    [0.686, 0.30],
    [0.652, 0.36],
    [0.627, 0.422],
    [0.604, 0.49],
    [0.585, 0.563],
    [0.567, 0.65],
    [0.554, 0.727],
    [0.536, 0.798],
    [0.505, 0.84],
    [0.452, 0.88],
    [0.359, 0.912],
    [0.217, 0.94],
    [0.191, 0.952],
    [0.19, 0.985],
    [0.16, 1.],
    [0.04, 1.],
];
fn outer_radius(shell: &[[f64; 2]], t: f64) -> f64 {
    for pair in shell.windows(2) {
        let [[a, z0], [b, z1]] = [pair[0], pair[1]];
        if z0 <= t && t <= z1 {
            return a + (b - a) * ((t - z0) / (z1 - z0));
        }
    }
    SHELL[0][0]
}
impl Builder<'_> {
    pub(super) fn bell(&mut self, mat: &str, w: &mut Words<'_>) -> Result<()> {
        let r = w.dim()?;
        let h = w.dim()?;
        let n = w.n("sides", 80, 192)?.max(12);
        let trim = w.pop("trim").unwrap_or("Gold");
        let vein = w.pop("filigree");
        let petals = w.n("motifs", 8, 32)?;
        let gap = w.pop("crack").map(num).transpose()?.map(f64::to_radians);
        let thickness = w.limited("thickness", 0.054, 0.016, 0.143)?;
        let waist = w.limited("waist", 0., -0.18, 0.28)?;
        let shell = SHELL.map(|[a, t]| [a + waist * f64::sin(t * PI), t]);
        let outer = |t| outer_radius(&shell, t);
        let mut section = shell
            .iter()
            .map(|&[a, t]| [r * a, h * t])
            .collect::<Vec<_>>();
        for (i, &[a, t]) in shell.iter().enumerate().rev() {
            let v = if i == SHELL.len() - 1 {
                0.04
            } else {
                a - thickness * (0.8 + 0.37 * (1. - t))
            };
            section.push([r * v, h * (t - thickness * t.powi(3) * 0.82)]);
        }
        // Split the shell along a chipped seam. The two lips have matching
        // inside and outside samples so the new edges are actual cut faces.
        if let Some(angle) = gap {
            let headings = (0..SHELL.len())
                .map(|i| {
                    let t = SHELL[i][1];
                    let drift = (0.045 * (i as f64 * 1.2).sin() + self.rng.between(-0.027, 0.027))
                        * (1. - t);
                    let width = 0.0015 + 0.028 * (1. - t).powi(5) * self.rng.between(0.35, 1.07);
                    (angle + drift, width)
                })
                .collect::<Vec<_>>();
            let rows = (0..=n)
                .map(|j| {
                    let u = j as f64 / n as f64;
                    section
                        .iter()
                        .enumerate()
                        .map(|(i, &[a, z])| {
                            let (phi, d) = headings[i.min(section.len() - 1 - i)];
                            circle(phi + d + u * (TAU - 2. * d), z, a)
                        })
                        .collect()
                })
                .collect::<Vec<_>>();
            self.loft(mat, &rows, "strip")?;
        } else {
            self.lathe(mat, O, &section, n)?;
        }
        for (t, s) in [
            (0.017, 0.008),
            (0.081, 0.009),
            (0.111, 0.005),
            (0.324, 0.009),
            (0.339, 0.004),
            (0.663, 0.004),
            (0.684, 0.009),
            (0.802, 0.009),
            (0.942, 0.012),
        ] {
            if let Some(ang) = gap.filter(|_| t < 0.7) {
                let line = (0..=n)
                    .map(|j| {
                        let a = ang + 0.075 + (TAU - 0.15) * j as f64 / n as f64;
                        (circle(a, h * t, r * outer(t)), s * r)
                    })
                    .collect::<Vec<_>>();
                self.tube(trim, &line, 7, 1, 0., 0.)?;
            } else {
                self.hoop(trim, Z * h * t, r * outer(t), s * r, n)?;
            }
        }
        let skin = |a, t, relief| circle(a, t * h, (outer(t) + relief) * r);
        for j in 0..petals {
            let mid = j as f64 * TAU / petals as f64;
            let unit = (TAU / petals as f64).min(1.1);
            let stem = (0..=12)
                .map(|i| {
                    let f = i as f64 / 12.;
                    let theta = mid + unit * (PI * f * 1.7).sin() * 0.094;
                    (
                        skin(theta, 0.325 + f * 0.326, 0.003),
                        r * unit * (0.013 - 0.008 * f),
                    )
                })
                .collect::<Vec<_>>();
            self.tube(trim, &stem, 7, 2, 0., 0.)?;
            for sign in [-1., 1.] {
                for (i, d) in [(1, 0.345), (5, 0.279), (8, 0.194)] {
                    let t = 0.325 + i as f64 / 12. * 0.326;
                    let a = mid + unit * (PI * i as f64 / 12. * 1.7).sin() * 0.094;
                    let q = skin(a + sign * unit * d, t + 0.094, 0.013);
                    let p = skin(a + sign * unit * d * 0.25, t + 0.029, 0.019);
                    self.tube(
                        trim,
                        &[(stem[i].0, r * 0.008), (p, r * 0.006), (q, r * 0.002)],
                        6,
                        3,
                        0.,
                        0.,
                    )?;
                    if let Some(edge) = vein {
                        let width = r * unit * 0.153;
                        let theta = |u: f64| {
                            a + sign * unit * d * (0.14 + 0.97 * u + 0.105 * (u * PI).sin())
                        };
                        let pos = |u: f64| skin(theta(u), t + 0.013 + 0.098 * u, 0.008);
                        let mut rings = vec![];
                        let mut left = vec![];
                        let mut right = vec![];
                        let mut spine = vec![];
                        for k in 0..=10 {
                            let u = k as f64 / 10.;
                            let h = 0.05 + 0.92 * (u * PI).sin() * (1.19 - 0.44 * u);
                            let center = pos(u);
                            let normal = radial(theta(u));
                            let tangent = pos((u + 0.045).min(1.)) - pos((u - 0.045).max(0.));
                            let side = tangent.cross(normal).normalize() * h * width * 0.5;
                            let ridge = center + normal * width * h * 0.151;
                            let floor = center - normal * width * h * 0.079;
                            rings.push(vec![center - side, ridge, center + side, floor]);
                            let w = width * (0.012 + 0.019 * h);
                            left.push((center - side, w));
                            right.push((center + side, w));
                            spine.push((ridge, w));
                        }
                        self.loft(trim, &rings, "fan")?;
                        for line in [&left, &right, &spine] {
                            self.tube(edge, line, 6, 1, 0., 0.)?;
                        }
                        for k in [2, 4, 6] {
                            for line in [&left, &right] {
                                let start = spine[k].0;
                                let end = line[k + 2].0;
                                self.rod(edge, start, end, width * 0.018, 5)?;
                            }
                        }
                    } else {
                        self.leaflet(trim, p, q, r * unit * 0.086, radial(a))?;
                    }
                }
                let vine = (0..=7)
                    .map(|i| {
                        let f = i as f64 / 7.;
                        let a = mid + unit * sign * (f * 0.42);
                        (
                            skin(a, 0.132 + 0.172 * (0.5 * PI * f).sin(), 0.002),
                            r * unit * (0.012 - 0.007 * f),
                        )
                    })
                    .collect::<Vec<_>>();
                self.tube(trim, &vine, 7, 2, 0., 0.)?;
                self.leaflet(
                    trim,
                    vine[2].0,
                    vine[5].0 + Z * h * 0.023 + radial(mid) * r * 0.014,
                    r * 0.047 * unit,
                    radial(mid),
                )?;
            }
            self.leaflet(
                trim,
                skin(mid, 0.699, 0.004),
                skin(mid, 0.786, 0.012),
                r * 0.099 * unit,
                radial(mid),
            )?;
        }
        if let Some(m) = w.pop("clapper") {
            self.rod(m, Z * (0.928 * h), Z * (0.08 * h), r * 0.053, 16)?;
            self.sphere(m, Z * (0.059 * h), v(0.17, 0.17, 0.212) * r, O, 28)?;
            self.hoop(trim, Z * (0.058 * h), r * 0.168, r * 0.009, 28)?;
        }
        Ok(())
    }
}
