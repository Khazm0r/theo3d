use super::*;
mod contact;

// Hermite interpolation with monotone per-axis slopes. Multi-stream
// waterfalls bend over the lip without overshooting a terrace.
fn cascade(path: &[(Vec3, f64)], k: usize, t: f64) -> Vec3 {
    let slope = |i: usize| {
        if i == 0 {
            return path[1].0 - path[0].0;
        }
        if i + 1 == path.len() {
            return path[i].0 - path[i - 1].0;
        }
        let a = path[i].0 - path[i - 1].0;
        let b = path[i + 1].0 - path[i].0;
        Vec3::from_array(std::array::from_fn(|j| {
            if a[j] * b[j] <= 0. {
                0.
            } else {
                2. * a[j] * b[j] / (a[j] + b[j])
            }
        }))
    };
    path[k].0.lerp(path[k + 1].0, t * t * (3. - 2. * t)) + slope(k) * t * (1. - t).powi(2)
        - slope(k + 1) * t * t * (1. - t)
}

/// Guides carry full width here. A ribbon has both banks and an underside.
/// The fluid and its thin foam filaments use the same local cross sections.
impl Builder<'_> {
    pub(in super::super) fn river(
        &mut self,
        mat: &str,
        w: &mut Words<'_>,
        drop: bool,
    ) -> Result<()> {
        let path = forms::path(w)?;
        let along = w.n("steps", 4, 24)?;
        let cols = w.n("across", 8, 64)?;
        let thick = w.size_len("depth", if drop { 0.036 } else { 0.16 })?;
        let height = w.limited_len("waves", 0.021, 0., 0.4)?;
        let foam = w.pop("foam").unwrap_or("Foam");
        let spray = w.n("foamlines", if drop { 7 } else { 0 }, 56)?;
        let flecks = w.n("flecks", 0, 1600)?;
        let width = w.size_len("foamwidth", 0.012)?;
        // Submillimetre wake droplets far along a local ribbon can lose
        // volume in GLB float32. Leave existing scripts unchanged by default.
        let min_foam = if drop {
            0.
        } else {
            w.limited_len("minfoam", 0., 0., width)?
        };
        let broken = w.flag("broken")?;
        let streams = if drop { w.n("streams", 1, 16)? } else { 1 };
        let splash = if drop { w.n("splash", 0, 640)? } else { 0 };
        let nr = (path.len() - 1) * along;
        if nr > 2400 || (nr + 1) * (cols + 1 + if streams == 1 { 0 } else { streams * 3 }) > 85_000
        {
            return Err(error("reduce the number of water samples"));
        }
        let mut frames = vec![];
        let mut length = 0.;
        let mut last = path[0].0;
        for i in 0..=nr {
            let j = (i / along).min(path.len() - 2);
            let t = i as f64 / along as f64 - j as f64;
            let (a, wa) = path[j];
            let (b, wb) = path[j + 1];
            let p = if streams > 1 {
                cascade(&path, j, t)
            } else {
                a.lerp(b, t)
            };
            length += p.distance(last);
            last = p;
            let side = if drop {
                X
            } else {
                let lateral = |n: usize| -> Result<Vec3> {
                    let diff = path[n + 1].0 - path[n].0;
                    diff.cross(Z).try_normalize().ok_or_else(|| {
                        error("brook needs horizontal motion. For a vertical sheet use fall")
                    })
                };
                let tangent = |n: usize| -> Result<Vec3> {
                    let left = lateral(n.saturating_sub(1))?;
                    let right = lateral(n.min(path.len() - 2))?;
                    (left + right)
                        .try_normalize()
                        .ok_or_else(|| error("reversing water path"))
                };
                tangent(j)?
                    .lerp(tangent(j + 1)?, t)
                    .try_normalize()
                    .ok_or_else(|| error("reversing river guide"))?
            };
            frames.push((p, side, wa + (wb - wa) * t, length));
        }
        let normal = if drop { -Y } else { Z };
        let wakes = if drop {
            vec![]
        } else {
            contact::banks(self, w, &frames, height)?
        };
        let impacts = if drop {
            let (at, span) = path.last().copied().unwrap();
            contact::impact::remember(self, at, span)?;
            Vec::new()
        } else {
            contact::impact::parse(self, w.pop("impact"), w.unit, &frames, height)?
        };
        if (wakes.len() + impacts.len()) * (nr + 1) * (cols + 1) > 3_000_000 {
            return Err(error("reduce contacts or water samples"));
        }
        // Separate closed streams share the same lip, then taper with the
        // fall. Offsets and widths are tied to the local path measure.
        let mut cuts = vec![-0.5];
        for i in 1..streams {
            cuts.push((i as f64 + self.rng.between(-0.25, 0.25)) / streams as f64 - 0.5);
        }
        cuts.push(0.5);
        // Fine strands accelerate at different rates. Preserve a connected
        // lip and keep lateral variation inside the assigned channel.
        let shapes = if streams > 1 {
            (0..streams)
                .map(|_| (self.rng.between(0., TAU), self.rng.between(0.65, 1.44)))
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        let lane = |j: usize, s: usize, u: f64| {
            if streams == 1 {
                return u - 0.5;
            }
            let t = frames[j].3 / length;
            let (phase, speed) = shapes[s];
            let drift = (7.1 * t * speed + phase).sin() * 0.092 * t;
            let gap = 0.006 + t * (0.099 + 0.16 * (phase + 4.2 * t * speed).cos().abs());
            cuts[s] + (cuts[s + 1] - cuts[s]) * (gap + u * (1. - 2. * gap) + drift)
        };
        let surface_at = |j: usize, x: f64| {
            let (p, side, span, d) = frames[j];
            let u = x * span;
            let ripple = height
                * ((u * 7.9 + d * 1.6).cos() * 0.43
                    + (u * 4.1 - d * 2.7).sin() * 0.42
                    + (d * 11.7 + u * 1.38).cos() * 0.15);
            let ripple = if streams > 1 {
                ripple
                    + height
                        * (0.39 * (u * 39.4 + d * 3.1).cos() + 0.21 * (d * 17.6 - u * 18.49).sin())
            } else {
                ripple
            };
            let pos = p + side * u;
            let deflection = wakes.iter().map(|w| w.height(pos)).sum::<f64>()
                + impacts.iter().map(|w| w.height(pos)).sum::<f64>();
            pos + normal * (ripple + deflection.clamp(-0.11, 0.15))
        };
        let ribbon = |j: usize, s: usize, u: f64| {
            let p = surface_at(j, lane(j, s, u));
            if streams == 1 {
                return p;
            }
            let t = frames[j].3 / length;
            let (phase, speed) = shapes[s];
            let separation = (thick * 1.6 + height).min(0.093);
            p + normal
                * t
                * separation
                * (0.78 * (phase + speed * t * 1.96).sin()
                    + 0.21 * (phase + t * 10.4).cos()
                    + 0.26 * (1. - (u * 2. - 1.).powi(2)))
        };
        let sample = |j: usize, x: f64| {
            if streams == 1 {
                return surface_at(j, x);
            }
            let t = (x + 0.5).clamp(0., 1.) * streams as f64;
            let slot = (t as usize).min(streams - 1);
            ribbon(j, slot, t - slot as f64)
        };
        for s in 0..streams {
            let n = if streams == 1 {
                cols
            } else {
                cols.div_ceil(streams).max(3)
            };
            let mut surface = Vec::with_capacity(nr + 1);
            for i in 0..=nr {
                let mut row = (0..=n)
                    .map(|k| ribbon(i, s, k as f64 / n as f64))
                    .collect::<Vec<_>>();
                row.extend(
                    (0..=n)
                        .rev()
                        .map(|k| row[k] - normal * thick)
                        .collect::<Vec<_>>(),
                );
                surface.push(row);
            }
            self.loft(mat.split('/').next().unwrap(), &surface, "strip")?;
            for impact in &impacts {
                impact.foam(self, foam, width, &frames, &surface, cols)?;
            }
            for wake in &wakes {
                wake.froth(self, foam, (width, min_foam), &frames, &surface, cols)?;
            }
        }
        // Along each impact line alternate clusters of aerated water with
        // smaller ballistic droplets. No sprites or renderer-only particles.
        for j in 0..splash {
            let s = j % streams;
            let p = ribbon(nr, s, self.rng.between(0.06, 0.94));
            let size = width * self.rng.between(0.64, 2.4);
            let f = self.rng.unit();
            let t = if j % 5 == 0 { f } else { f * f * 0.22 };
            let delta = v(self.rng.between(-0.43, 0.43), -t, 1.66 * t * (1. - t)) * size * 10.;
            let mat = self.rng.pick(foam);
            let radius = if j % 5 == 0 {
                v(0.38, 0.37, 0.56)
            } else {
                v(1.5, 1.18, 0.39)
            };
            self.sphere(mat, p + delta, radius * size, O, 6)?;
        }
        // Anchor small, broken patches to the rippled surface, with a bias
        // toward banks in the stream and toward impact on a falling sheet.
        for i in 0..flecks {
            let s = self.rng.unit();
            let t = if drop { 1. - s * s * s } else { s };
            let k = (t * nr as f64).round() as usize;
            let side = if i % 2 == 0 { 1. } else { -1. };
            let u = side * 0.49 * (1. - self.rng.unit().powi(2));
            let r = width * self.rng.between(0.35, 1.64);
            let p = sample(k, u) + normal * r * self.rng.between(-0.2, 0.64);
            let m = self.rng.pick(foam);
            let a = frames[k].1;
            let rot = if drop {
                O
            } else {
                Z * a.y.atan2(a.x).to_degrees()
            };
            let size = if drop {
                v(0.62, 0.76, 1.8)
            } else {
                v(1., 2.55, 0.45)
            };
            self.sphere(m, p, size * r, rot, 6)?;
        }
        let broken = broken || streams > 1 || !wakes.is_empty() || !impacts.is_empty();
        for j in 0..spray {
            let offset = if drop {
                (j as f64 + self.rng.between(0.18, 0.82)) / spray as f64 - 0.5
            } else {
                self.rng.between(0.24, 0.47) * (if j % 2 == 0 { 1. } else { -1. })
            };
            let (start, end) = if broken {
                let fraction = if drop {
                    self.rng.between(0.21, 0.84)
                } else {
                    self.rng.between(0.016, 0.078)
                };
                let len = ((nr as f64 * fraction) as usize).clamp(1, nr);
                let start = (self.rng.unit() * (nr - len + 1) as f64) as usize;
                (start, start + len)
            } else if drop {
                (0, nr)
            } else {
                let start = (self.rng.unit() * nr as f64) as usize;
                (
                    start,
                    (start + 1 + (self.rng.unit() * nr as f64 * 0.26) as usize).min(nr),
                )
            };
            let t = self.rng.between(0.3, 1.3) * width * if broken { 0.52 } else { 1. };
            let chord = (start..=end)
                .map(|i| {
                    let u = (i - start) as f64 / (end - start) as f64;
                    let mut x = offset + 0.009 * (i as f64 * 1.1 + j as f64).sin();
                    if broken && !drop {
                        let shift = ((u * PI * 1.35 + j as f64).cos() * 0.03
                            + 0.009 * (u * 23.).sin())
                            * (PI * u).sin();
                        x = (x + shift).clamp(-0.49, 0.49);
                    }
                    if streams > 1 {
                        let edge = ((offset + 0.5) * streams as f64).floor() / streams as f64 - 0.5;
                        x = x.clamp(edge + 0.001, edge + 1. / streams as f64 - 0.001);
                    }
                    (
                        sample(i, x) + normal * t * if broken { 0.13 } else { 0.74 },
                        (t * (0.23 + 0.67 * (PI * u).sin())
                            * if broken {
                                0.72 + 0.3 * (i as f64 * 1.653 + j as f64).cos()
                            } else {
                                1.
                            })
                        .max(if broken { 0.00002 } else { 0. }),
                    )
                })
                .collect::<Vec<_>>();
            let m = self.rng.pick(foam);
            if broken && !drop {
                // Islands of froth break up into small flattened bubbles.
                // Keep the density bounded for long spline paths.
                let stride = chord.len().div_ceil(6);
                for (idx, &(p, r)) in chord.iter().enumerate().step_by(stride) {
                    let stream = frames[start + idx].1;
                    let rot = Z * stream.y.atan2(stream.x).to_degrees();
                    let t = r.max(0.00005).max(min_foam);
                    let radii = v(1.7, self.rng.between(2.6, 6.), 0.65) * t;
                    self.sphere(m, p, radii, rot, 6)?;
                }
            } else {
                self.tube(m, &chord, 5, 1, 0., 0.)?;
            }
        }
        Ok(())
    }
}
