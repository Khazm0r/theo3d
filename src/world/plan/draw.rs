//! Three pictures that show the size of a scene. `scale.png` repeats the
//! main view with people in it, `eye.png` stands inside the space and
//! `plan.png` looks down with a metre scale. The exports stay untouched.
use super::*;
use theo_render::{Camera, CameraSpec, Image, Library, Pass, write_rgba};

const FIGURE: [u8; 3] = [255, 118, 20];
const OUTLINE: [u8; 3] = [24, 20, 18];
const PLANNED: [u8; 3] = [255, 118, 20];
const BUILT: [u8; 3] = [60, 200, 235];
const CAMERA: [u8; 3] = [255, 222, 70];
const PAPER: [u8; 3] = [22, 26, 32];

/// Distance of a point to the outline of a standing person, in metres.
/// Negative inside. `x` runs sideways from the middle of the body.
fn body(x: f64, z: f64) -> f64 {
    let limb = |a: [f64; 2], b: [f64; 2], r: f64| {
        let d = [b[0] - a[0], b[1] - a[1]];
        let p = [x.abs() - a[0], z - a[1]];
        let t = ((p[0] * d[0] + p[1] * d[1]) / (d[0] * d[0] + d[1] * d[1])).clamp(0., 1.);
        (p[0] - t * d[0]).hypot(p[1] - t * d[1]) - r
    };
    [
        x.hypot(z - 1.68) - 0.12,
        limb([0., 1.4], [0., 1.56], 0.05),
        limb([0.07, 1.36], [0.06, 0.96], 0.12),
        limb([0.22, 1.38], [0.28, 0.86], 0.048),
        limb([0.09, 0.9], [0.1, 0.07], 0.07),
    ]
    .into_iter()
    .fold(f64::INFINITY, f64::min)
}

/// Capital letters, digits and a few signs on a grid of 3 by 5 dots.
fn glyph(c: char) -> [u8; 5] {
    match c {
        '0' => [7, 5, 5, 5, 7],
        '1' => [2, 6, 2, 2, 7],
        '2' => [7, 1, 7, 4, 7],
        '3' => [7, 1, 3, 1, 7],
        '4' => [5, 5, 7, 1, 1],
        '5' => [7, 4, 7, 1, 7],
        '6' => [7, 4, 7, 5, 7],
        '7' => [7, 1, 2, 2, 2],
        '8' => [7, 5, 7, 5, 7],
        '9' => [7, 5, 7, 1, 7],
        'A' => [2, 5, 7, 5, 5],
        'B' => [6, 5, 6, 5, 6],
        'C' => [3, 4, 4, 4, 3],
        'E' => [7, 4, 6, 4, 7],
        'I' => [7, 2, 2, 2, 7],
        'L' => [4, 4, 4, 4, 7],
        'M' => [5, 7, 7, 5, 5],
        'N' => [6, 5, 5, 5, 5],
        'P' => [6, 5, 6, 4, 4],
        'R' => [6, 5, 6, 5, 5],
        'T' => [7, 2, 2, 2, 2],
        'U' => [5, 5, 5, 5, 7],
        'X' => [5, 5, 2, 5, 5],
        '.' => [0, 0, 0, 0, 2],
        '?' => [7, 1, 2, 0, 2],
        _ => [0; 5],
    }
}

struct Canvas {
    size: [u32; 2],
    pixels: Vec<u8>,
}
impl Canvas {
    fn blend(&mut self, x: i64, y: i64, color: [u8; 3], amount: f64) {
        let [w, h] = self.size.map(i64::from);
        if !(0..w).contains(&x) || !(0..h).contains(&y) {
            return;
        }
        let i = 4 * (y * w + x) as usize;
        for (old, new) in self.pixels[i..i + 3].iter_mut().zip(color) {
            *old = (f64::from(*old) * (1. - amount) + f64::from(new) * amount).round() as u8;
        }
        let alpha = f64::from(self.pixels[i + 3]);
        self.pixels[i + 3] = (alpha + (255. - alpha) * amount).round() as u8;
    }
    fn line(&mut self, a: [f64; 2], b: [f64; 2], width: f64, dash: f64, color: [u8; 3]) {
        let d = [b[0] - a[0], b[1] - a[1]];
        let length = d[0].hypot(d[1]).max(1e-9);
        let [w, h] = self.size.map(f64::from);
        let lo = |k: usize| (a[k].min(b[k]) - width).floor().max(0.) as i64;
        let hi = |k: usize, max: f64| (a[k].max(b[k]) + width).ceil().min(max - 1.) as i64;
        for y in lo(1)..=hi(1, h) {
            for x in lo(0)..=hi(0, w) {
                let p = [x as f64 + 0.5 - a[0], y as f64 + 0.5 - a[1]];
                let t = ((p[0] * d[0] + p[1] * d[1]) / length).clamp(0., length);
                if dash > 0. && (t / dash) as i64 % 2 == 1 {
                    continue;
                }
                let far = (p[0] - t * d[0] / length).hypot(p[1] - t * d[1] / length);
                let cover = (0.5 * width + 0.5 - far).clamp(0., 1.);
                if cover > 0. {
                    self.blend(x, y, color, cover);
                }
            }
        }
    }
    fn dot(&mut self, [x, y]: [f64; 2], radius: f64, color: [u8; 3]) {
        self.line([x, y], [x, y], 2. * radius + 3., 0., OUTLINE);
        self.line([x, y], [x, y], 2. * radius, 0., color);
    }
    /// Text on a dark plate, centred at a position but kept in the picture.
    fn text(&mut self, [x, y]: [f64; 2], text: &str, dot: i64, color: [u8; 3]) {
        let [w, h] = self.size.map(i64::from);
        let wide = (text.chars().count() as i64 * 4 - 1) * dot;
        let tall = 5 * dot;
        let pad = dot + 1;
        let left = (x as i64 - wide / 2).min(w - wide - pad).max(pad);
        let top = (y as i64 - tall / 2).min(h - tall - pad).max(pad);
        for py in top - pad..top + tall + pad {
            for px in left - pad..left + wide + pad {
                self.blend(px, py, PAPER, 0.8);
            }
        }
        for (i, c) in text.chars().enumerate() {
            for (row, bits) in glyph(c).into_iter().enumerate() {
                for column in 0..3 {
                    if bits >> (2 - column) & 1 == 0 {
                        continue;
                    }
                    for k in 0..dot * dot {
                        let px = left + (i as i64 * 4 + column) * dot + k % dot;
                        self.blend(px, top + row as i64 * dot + k / dot, color, 1.);
                    }
                }
            }
        }
    }
    fn write(&self, dir: &Path, name: &str) -> Result<()> {
        write_rgba(self.size, &self.pixels, File::create(dir.join(name))?)?;
        Ok(())
    }
}

fn metres(x: f64) -> String {
    if x < 9.95 && (x - x.round()).abs() > 0.05 {
        format!("{x:.1} M")
    } else {
        format!("{x:.0} M")
    }
}

impl Survey<'_> {
    /// Flat figures that face the camera and hide behind the scene.
    fn figures(&self, canvas: &mut Canvas, camera: &Camera) {
        let [w, h] = canvas.size.map(f64::from);
        let eye = camera.position();
        let dot = (canvas.size[1] as i64 / 200).max(2);
        let mut people: Vec<_> = self.people.iter().collect();
        people.sort_by(|a, b| b.distance.total_cmp(&a.distance));
        for person in people {
            let facing = Vec3::new(eye.x - person.at.x, eye.y - person.at.y, 0.);
            let Some(facing) = facing.try_normalize() else {
                continue;
            };
            let side = Vec3::new(-facing.y, facing.x, 0.);
            let corners = [-0.45, 0.45].into_iter().flat_map(|x| {
                [-0.1, PERSON + 0.1].map(|z| camera.project(person.at + side * x + Vec3::Z * z))
            });
            let Some(corners) = corners.collect::<Option<Vec<_>>>() else {
                continue;
            };
            let span = |k: usize, n: f64| {
                let v = corners.iter().map(|(uv, _)| uv[k] * n);
                let lo = v.clone().fold(f64::INFINITY, f64::min);
                let hi = v.fold(f64::NEG_INFINITY, f64::max);
                lo.floor().max(0.) as i64..hi.ceil().min(n) as i64
            };
            // Two pixels of outline, whatever the distance.
            let scale = (corners[0].0[1] - corners[1].0[1]).abs() * h / (PERSON + 0.2);
            let rim = (2. / scale.max(1e-9)).min(0.1);
            let mut top: Option<[f64; 2]> = None;
            let mut parts = [0.; 2];
            for y in span(1, h) {
                for x in span(0, w) {
                    let mut cover = [0.; 2];
                    for (dx, dy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                        let (from, dir) = camera.sight((x as f64 + dx) / w, (y as f64 + dy) / h);
                        let t = (person.at - from).dot(facing) / dir.dot(facing);
                        let p = from + dir * t - person.at;
                        let d = body(p.dot(side), p.z);
                        if t <= 0. || t.is_nan() || d > rim {
                            continue;
                        }
                        parts[0] += 1.;
                        let hit = self.probe.cast(from, dir);
                        if hit.is_none_or(|h| h.distance > t - 0.03) {
                            parts[1] += 1.;
                            cover[usize::from(d > 0.)] += 0.25;
                        }
                    }
                    canvas.blend(x, y, OUTLINE, cover[1]);
                    canvas.blend(x, y, FIGURE, cover[0]);
                    if cover[0] > 0. && top.is_none() {
                        top = Some([x as f64, y as f64]);
                    }
                }
            }
            // A label without its person would only confuse.
            if let Some([x, y]) = top.filter(|_| parts[1] > 0.3 * parts[0]) {
                let away = eye.distance(person.at);
                canvas.text([x, y - 5. * dot as f64], &metres(away), dot, FIGURE);
            }
        }
    }

    /// A standing view along the depth of the plan, with the longest free
    /// sight of a few places near its front edge.
    fn inside(&self) -> Option<[Vec3; 2]> {
        let f = &self.frame;
        let mut best: Option<(f64, [Vec3; 2])> = None;
        // Stay within what exists. The plan may be much larger.
        let inside = [0, 1].map(|k| {
            let [a, b] = self.built[k].unwrap_or([-f.half[k], f.half[k]]);
            [a.max(-f.half[k]), b.min(f.half[k])]
        });
        let across = |k: usize, t: f64| inside[k][0] + t * (inside[k][1] - inside[k][0]);
        for along in [0.05, 0.12, 0.22, 0.35] {
            for aside in [0.5, 0.58, 0.42, 0.68, 0.32] {
                let [x, y] = [across(0, aside), across(1, along)];
                let Some(z) = self.floor(x, y) else {
                    continue;
                };
                let mut eye = f.point(x, y, 0.);
                eye.z = z + 1.65;
                if !self.free(eye, 0.5) {
                    continue;
                }
                let mut free: Vec<_> = (-3..=3)
                    .map(|i| {
                        let dir = f.ahead + f.right * (f64::from(i) * 0.1);
                        let hit = self.probe.cast(eye, dir);
                        hit.map_or(f64::INFINITY, |h| h.distance)
                            .min(2. * f.half[1])
                    })
                    .collect();
                free.sort_by(f64::total_cmp);
                if best.is_none_or(|b| free[3] > b.0 * 1.02) {
                    best = Some((free[3], [eye, eye + f.ahead * 10. + Vec3::Z * 0.6]));
                }
            }
        }
        best.map(|b| b.1)
    }

    pub fn draw(
        &self,
        dir: &Path,
        library: &Library,
        groups: &[LayoutGroup],
        look: &Look,
        main: &Image,
    ) -> Result<Value> {
        let mut files = vec!["plan.png"];
        self.map(dir, library, groups, look)?;
        if !self.people.is_empty() {
            let mut canvas = Canvas {
                size: main.size(),
                pixels: main.pixels().to_vec(),
            };
            self.figures(&mut canvas, &main.camera());
            canvas.write(dir, "scale.png")?;
            files.insert(0, "scale.png");
        }
        if let Some([eye, target]) = self.inside() {
            let view = Look {
                camera: CameraSpec {
                    eye: Some(eye.to_array()),
                    target: Some(target.to_array()),
                    fov: Some(60.),
                    ..Default::default()
                },
                ..look.clone()
            };
            let image = library.render(groups, self.bounds, &view)?;
            let mut canvas = Canvas {
                size: image.size(),
                pixels: image.pixels().to_vec(),
            };
            self.figures(&mut canvas, &image.camera());
            canvas.write(dir, "eye.png")?;
            files.push("eye.png");
        }
        let mut report = self.report.clone();
        report["files"] = json!(files);
        Ok(report)
    }

    /// The scene from above. A room is cut open below its ceiling.
    fn map(
        &self,
        dir: &Path,
        library: &Library,
        groups: &[LayoutGroup],
        look: &Look,
    ) -> Result<()> {
        let f = &self.frame;
        // Show what was built around the plan and the camera if it is close.
        let mut lo = f.half.map(|h| -h);
        let mut hi = f.half;
        let camera = f.local(self.eye);
        for k in 0..2 {
            let limit = 2. * f.half[k];
            let mut points = vec![camera[k]];
            points.extend(self.built[k].into_iter().flatten());
            for p in points.into_iter().filter(|p| p.abs() <= limit) {
                lo[k] = lo[k].min(p);
                hi[k] = hi[k].max(p);
            }
        }
        let margin = 0.12 * (hi[0] - lo[0]).max(hi[1] - lo[1]);
        let extent = [0, 1].map(|k| hi[k] - lo[k] + 2. * margin);
        let middle = [0, 1].map(|k| 0.5 * (lo[k] + hi[k]));
        let long = 900. / extent[0].max(extent[1]);
        let size = extent.map(|e| ((e * long).round() as u32).clamp(240, 900));
        let height = if self.plan.inside {
            0.6 * f.height
        } else {
            self.bounds.max.z - f.at.z + 1.
        };
        let eye = f.point(middle[0], middle[1], height);
        let tall = extent[1].max(extent[0] * f64::from(size[1]) / f64::from(size[0]));
        let view = Look {
            size,
            pass: Pass::Albedo,
            samples: 1,
            denoise: false,
            caustics: None,
            bloom: None,
            camera: CameraSpec {
                eye: Some(eye.to_array()),
                target: Some((eye - Vec3::Z).to_array()),
                up: Some(f.ahead.to_array()),
                height: Some(tall),
                ..Default::default()
            },
            ..look.clone()
        };
        let image = library.render(groups, self.bounds, &view)?;
        let from = image.camera();
        let mut canvas = Canvas {
            size,
            pixels: image.pixels().to_vec(),
        };
        let [w, h] = size.map(|n| n as usize);
        for (i, p) in canvas.pixels.chunks_exact_mut(4).enumerate() {
            let (u, v) = ((i % w) as f64 + 0.5, (i / w) as f64 + 0.5);
            let (at, down) = from.sight(u / w as f64, v / h as f64);
            let hit = self.probe.cast(at, down).filter(|_| p[3] > 0);
            // Walls are cut where the ray starts within a solid. Look
            // sideways, since a column shares its foot with the floor.
            let sideways = Vec3::new(0.93, 0.37, 0.);
            let solid = self.plan.inside
                && (self.probe.cast(at, sideways)).is_some_and(|h| h.normal.dot(sideways) > 0.);
            let light = hit.map(|h| {
                if solid {
                    0.
                } else {
                    let low = (at.z - h.distance - f.at.z) / height.max(1e-6);
                    (0.4 + 0.6 * h.normal.z) * (0.72 + 0.28 * low.clamp(0., 1.))
                }
            });
            for (c, paper) in p.iter_mut().zip(PAPER) {
                *c = match light {
                    Some(0.) => 235,
                    Some(l) => (f64::from(*c) * l * 0.85).round() as u8,
                    None => paper,
                };
            }
            p[3] = 255;
        }
        let place = |x: f64, y: f64| {
            let ([u, v], _) = from
                .project(f.point(x, y, height - 1.))
                .unwrap_or(([0.5; 2], 1.));
            [u * w as f64, v * h as f64]
        };
        let scale = h as f64 / tall;
        let [a, b] = f.half;
        let step = [
            0.5, 1., 2., 5., 10., 20., 50., 100., 200., 500., 1000., 2000.,
        ]
        .into_iter()
        .find(|s| s * scale >= 64.)
        .unwrap_or(5000.);
        let dot = 3;
        for (k, half) in f.half.into_iter().enumerate() {
            let mut n = 0.;
            while n * step <= 2. * half + 1e-6 {
                let t = n * step - half;
                let (ends, label) = if k == 0 {
                    let p = place(t, -b);
                    ([p, place(t, b)], [p[0], p[1] + 16.])
                } else {
                    let p = place(-a, t);
                    ([p, place(a, t)], [p[0] - 26., p[1]])
                };
                canvas.line(ends[0], ends[1], 1., 4., [150, 158, 168]);
                let text = format!("{}", n * step);
                canvas.text(label, &text, 2, [225, 228, 232]);
                n += 1.;
            }
        }
        let frame = |canvas: &mut Canvas, x: [f64; 2], y: [f64; 2], dash, color| {
            let c = [[x[0], y[0]], [x[1], y[0]], [x[1], y[1]], [x[0], y[1]]];
            for i in 0..4 {
                let [p, q] = [c[i], c[(i + 1) % 4]].map(|p| place(p[0], p[1]));
                canvas.line(p, q, 3., dash, color);
            }
        };
        frame(&mut canvas, [-a, a], [-b, b], 0., PLANNED);
        if let [Some(x), Some(y)] = self.built {
            frame(&mut canvas, x, y, 9., BUILT);
        }
        for person in &self.people {
            let [x, y] = f.local(person.at);
            canvas.dot(place(x, y), (0.25 * scale).max(4.), FIGURE);
        }
        let [x, y] = place(camera[0], camera[1]);
        let edge = 12.;
        let spot = [
            x.clamp(edge, w as f64 - edge),
            y.clamp(edge, h as f64 - edge),
        ];
        if let Some(sight) = self.sight {
            let turn = [sight.dot(f.right), -sight.dot(f.ahead)];
            let tip = [spot[0] + 34. * turn[0], spot[1] + 34. * turn[1]];
            canvas.line(spot, tip, 3., 0., CAMERA);
        }
        canvas.dot(spot, 6., CAMERA);
        let show = |x: Option<f64>| x.map_or("?".into(), |x| metres(x).replace(" M", ""));
        let planned = f.sides([2. * a, 2. * b]).map(|x| show(Some(x)));
        let built = f.sides(self.built.map(|b| b.map(|[a, b]| b - a))).map(show);
        let title = format!("PLAN {} X {} M", planned[0], planned[1]);
        canvas.text([0., 14.], &title, dot, PLANNED);
        let title = format!("BUILT {} X {} M", built[0], built[1]);
        canvas.text([w as f64, 14.], &title, dot, BUILT);
        canvas.write(dir, "plan.png")
    }
}
