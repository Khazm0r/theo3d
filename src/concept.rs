//! A concept beside the finished picture, with outlines, light and a few
//! measured differences. The numbers show where to look. They are no grade,
//! since a painted concept and a render never match pixel by pixel.
use crate::canvas::{Canvas, PAPER};
use crate::{Diagnostic, Result};
use serde_json::{Value, json};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use theo_render::{Picture, write_rgba};

const MAX_FILE: u64 = 64 * 1024 * 1024;
const CELL: [f64; 2] = [760., 760.];
const GAP: usize = 8;
const PLANNED: [u8; 3] = [255, 118, 20];
const BUILT: [u8; 3] = [60, 200, 235];
const TEXT: [u8; 3] = [225, 228, 232];
const PLACES: [&str; 9] = [
    "top left",
    "top",
    "top right",
    "left",
    "middle",
    "right",
    "bottom left",
    "bottom",
    "bottom right",
];

#[derive(Debug, clap::Args)]
pub(crate) struct Args {
    /// The picture to aim for, as PNG, JPEG or WebP.
    concept: PathBuf,
    /// Your current state, for example world.png or a screenshot of the game.
    picture: PathBuf,
    /// Write the comparison to this PNG file.
    #[arg(short, long)]
    out: PathBuf,
}

pub(crate) fn run(args: &Args) -> Result<(Value, u8)> {
    let [concept, picture] = [&args.concept, &args.picture].map(|p| open(p));
    let (concept, picture) = (concept?, picture?);
    for source in [&args.concept, &args.picture] {
        if let (Ok(a), Ok(b)) = (fs::canonicalize(source), fs::canonicalize(&args.out)) {
            if a == b {
                return Err(fail(&args.out, "the output would replace an input"));
            }
        }
    }
    let (sheet, mut result) = compare(&concept, &picture);
    let parent = args.out.parent().filter(|p| !p.as_os_str().is_empty());
    let mut tmp = tempfile::Builder::new()
        .prefix(".theo-")
        .tempfile_in(parent.unwrap_or(Path::new(".")))?;
    write_rgba(sheet.size, &sheet.pixels, &mut tmp)?;
    tmp.persist(&args.out).map_err(|e| e.error)?;
    result["v"] = json!(1);
    result["ok"] = json!(true);
    result["file"] = json!(args.out.to_string_lossy());
    Ok((result, 0))
}

fn fail(path: &Path, why: &str) -> Diagnostic {
    Diagnostic::new("concept", json!({"file":path.to_string_lossy()}), why)
}

pub(crate) fn open(path: &Path) -> Result<Picture> {
    let mut bytes = vec![];
    File::open(path)
        .and_then(|f| f.take(MAX_FILE + 1).read_to_end(&mut bytes))
        .map_err(|e| fail(path, &e.to_string()))?;
    if bytes.len() as u64 > MAX_FILE {
        return Err(fail(path, "expected at most 64 MiB"));
    }
    Picture::read(&bytes).map_err(|e| fail(path, &e.to_string()))
}

/// Colours from 0 to 100 on a grid of the wanted size.
struct Plane {
    size: [usize; 2],
    pixels: Vec<[f32; 3]>,
}

impl Plane {
    /// Crop `from..to` of the picture, then resize with a triangle filter.
    fn new(p: &Picture, from: [f64; 2], extent: [f64; 2], size: [usize; 2]) -> Self {
        let source = p.size.map(|n| n as usize);
        let weights = |k: usize| -> Vec<(usize, Vec<f32>)> {
            let step = extent[k] / size[k] as f64;
            let reach = step.max(1.);
            (0..size[k])
                .map(|i| {
                    let middle = from[k] + (i as f64 + 0.5) * step - 0.5;
                    let last = source[k] - 1;
                    let a = ((middle - reach).ceil().max(0.) as usize).min(last);
                    let b = ((middle + reach).floor().max(0.) as usize).min(last);
                    let w: Vec<_> = (a..=b)
                        .map(|j| (1. - (j as f64 - middle).abs() / reach).max(1e-6))
                        .collect();
                    let sum: f64 = w.iter().sum();
                    (a, w.into_iter().map(|w| (w / sum) as f32).collect())
                })
                .collect()
        };
        let across = weights(0);
        let down = weights(1);
        let mut rows = vec![[0f32; 3]; size[0] * source[1]];
        for (y, row) in rows.chunks_exact_mut(size[0]).enumerate() {
            for (out, (a, w)) in row.iter_mut().zip(&across) {
                let line = &p.rgb[3 * (y * source[0] + a)..];
                for (c, w) in line.chunks_exact(3).zip(w) {
                    for k in 0..3 {
                        out[k] += f32::from(c[k]) * w * (100. / 255.);
                    }
                }
            }
        }
        let mut pixels = vec![[0f32; 3]; size[0] * size[1]];
        for (row, (a, w)) in pixels.chunks_exact_mut(size[0]).zip(&down) {
            for (line, w) in rows[a * size[0]..].chunks_exact(size[0]).zip(w) {
                for (out, c) in row.iter_mut().zip(line) {
                    for k in 0..3 {
                        out[k] += c[k] * w;
                    }
                }
            }
        }
        Self { size, pixels }
    }

    fn light(&self) -> Vec<f32> {
        let light = |c: &[f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        self.pixels.iter().map(light).collect()
    }

    /// Strength of the outlines, after a small blur against render noise.
    fn edges(&self) -> Vec<f32> {
        let [w, h] = self.size;
        let light = self.light();
        let at = |v: &[f32], x: i64, y: i64| {
            v[y.clamp(0, h as i64 - 1) as usize * w + x.clamp(0, w as i64 - 1) as usize]
        };
        let each = |f: &dyn Fn(i64, i64) -> f32| -> Vec<f32> {
            (0..h as i64)
                .flat_map(|y| (0..w as i64).map(move |x| (x, y)))
                .map(|(x, y)| f(x, y))
                .collect()
        };
        let soft = |v: &[f32], dx: i64, dy: i64| {
            each(&|x, y| {
                [(-2, 1.), (-1, 4.), (0, 6.), (1, 4.), (2, 1.)]
                    .iter()
                    .map(|&(i, k)| at(v, x + i * dx, y + i * dy) * k / 16.)
                    .sum()
            })
        };
        let v = soft(&soft(&light, 1, 0), 0, 1);
        each(&|x, y| {
            let gx = at(&v, x + 1, y) - at(&v, x - 1, y);
            let gy = at(&v, x, y + 1) - at(&v, x, y - 1);
            gx.hypot(gy)
        })
    }
}

#[derive(Clone, Copy)]
struct Tone {
    light: f64,
    contrast: f64,
    warmth: f64,
    color: f64,
}

fn tone(p: &Plane) -> Tone {
    let count = p.pixels.len() as f64;
    let mean = |f: &dyn Fn(&[f32; 3]) -> f32| {
        p.pixels.iter().map(|c| f64::from(f(c))).sum::<f64>() / count
    };
    let mut light = p.light();
    light.sort_by(f32::total_cmp);
    let share = |n: usize| f64::from(light[(light.len() - 1) * n / 100]);
    Tone {
        light: light.iter().map(|&l| f64::from(l)).sum::<f64>() / count,
        contrast: share(95) - share(5),
        warmth: mean(&|c| c[0] - c[2]),
        color: mean(&|c| c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2])),
    }
}

/// Means over the nine thirds of the picture.
fn thirds(values: &[f32], [w, h]: [usize; 2]) -> [f64; 9] {
    let mut sum = [[0f64; 2]; 9];
    for (i, &v) in values.iter().enumerate() {
        let s = &mut sum[(i / w * 3 / h) * 3 + i % w * 3 / w];
        s[0] += f64::from(v);
        s[1] += 1.;
    }
    sum.map(|[v, n]| v / n.max(1.))
}

const EDGE: f32 = 5.;

pub(crate) fn compare(concept: &Picture, built: &Picture) -> (Canvas, Value) {
    let [a, b] = [concept, built].map(|p| p.size.map(f64::from));
    let scale = (CELL[0] / b[0]).min(CELL[1] / b[1]);
    // A very long strip still needs room for nine fields and its labels.
    let size = b.map(|n| ((n * scale).round() as usize).max(90));
    let whole = |p: &Picture, size| Plane::new(p, [0.; 2], p.size.map(f64::from), size);
    // Both sides need the same frame. Use the middle of a wider concept.
    let ratio = (a[0] / a[1]) / (b[0] / b[1]);
    let extent = [a[0] / ratio.max(1.), a[1] * ratio.min(1.)];
    let from = [0, 1].map(|k| 0.5 * (a[k] - extent[k]));
    let left = Plane::new(concept, from, extent, size);
    let right = whole(built, size);

    let mut issues = vec![];
    if !(0.95..=1.05).contains(&ratio) {
        issues.push("frame");
    }
    let [t, u] = [tone(&left), tone(&right)];
    if (u.light - t.light).abs() > 10. {
        issues.push(if u.light < t.light {
            "darker"
        } else {
            "brighter"
        });
    }
    if t.contrast.max(u.contrast) > 20. {
        if u.contrast < 0.72 * t.contrast {
            issues.push("flat");
        } else if t.contrast < 0.72 * u.contrast {
            issues.push("harsh");
        }
    }
    if (u.warmth - t.warmth).abs() > 6. {
        issues.push(if u.warmth < t.warmth {
            "cooler"
        } else {
            "warmer"
        });
    }
    if (u.color - t.color).abs() > 4. {
        if u.color < 0.65 * t.color {
            issues.push("pale");
        } else if t.color < 0.65 * u.color {
            issues.push("colorful");
        }
    }
    let lights = [&left, &right].map(|p| thirds(&p.light(), size));
    let edges = [left.edges(), right.edges()];
    let details = edges.each_ref().map(|e| {
        let drawn: Vec<_> = e.iter().map(|&v| f32::from(v > EDGE) * 100.).collect();
        thirds(&drawn, size)
    });
    let mut regions = vec![];
    for (i, place) in PLACES.iter().enumerate() {
        // The overall brightness is named once already.
        let light = lights[1][i] - lights[0][i];
        let local = light - (u.light - t.light);
        let mut region = json!({"at":place});
        if local.abs() > 12. && light.abs() > 8. {
            region["light"] = json!(light.round() as i64);
        }
        let [want, have] = details.map(|d| d[i]);
        if want > 6. && have < 0.35 * want {
            region["detail"] = json!("missing");
        } else if have > 10. && want < 0.35 * have {
            region["detail"] = json!("too_much");
        }
        if region.as_object().is_some_and(|r| r.len() > 1) {
            regions.push(region);
        }
    }
    if !regions.is_empty() {
        issues.push("regions");
    }
    let shown = |t: Tone| {
        json!({"light":t.light.round() as i64,"contrast":t.contrast.round() as i64,
            "warmth":t.warmth.round() as i64,"color":t.color.round() as i64})
    };
    let mut report = json!({"issues":issues,"concept":shown(t),"built":shown(u)});
    if !regions.is_empty() {
        report["regions"] = json!(regions);
    }
    if issues.contains(&"frame") {
        // Same width, the height of the concept. Ready for the studio line.
        let height = (b[0] * a[1] / a[0]).round().max(1.);
        report["frame"] =
            json!({"concept":concept.size,"built":built.size,"size":[built.size[0],height as u32]});
    }
    let differences: [f64; 9] = std::array::from_fn(|i| lights[1][i] - lights[0][i]);
    (draw(&left, &right, &edges, differences), report)
}

fn signed(d: f64) -> String {
    match d.round() as i64 {
        0 => "0".into(),
        n => format!("{n:+}"),
    }
}

fn draw(left: &Plane, right: &Plane, edges: &[Vec<f32>; 2], differences: [f64; 9]) -> Canvas {
    let [w, h] = left.size;
    let size = [2 * w + 3 * GAP, 2 * h + 3 * GAP];
    let mut canvas = Canvas {
        size: size.map(|n| n as u32),
        pixels: [PAPER[0], PAPER[1], PAPER[2], 255].repeat(size[0] * size[1]),
    };
    let corner = |column: usize, row: usize| [GAP + column * (w + GAP), GAP + row * (h + GAP)];
    let mut fill = |column, row, color: &dyn Fn(usize) -> [f32; 3]| {
        let [x, y] = corner(column, row);
        for v in 0..h {
            for u in 0..w {
                let i = 4 * ((y + v) * size[0] + x + u);
                for (out, c) in canvas.pixels[i..i + 3].iter_mut().zip(color(v * w + u)) {
                    *out = (c * 2.55).round().clamp(0., 255.) as u8;
                }
            }
        }
    };
    fill(0, 0, &|i| left.pixels[i]);
    fill(1, 0, &|i| right.pixels[i]);
    let paper = PAPER.map(|c| f32::from(c) / 2.55);
    // Orange only in the concept, blue only in the build, white in both.
    fill(0, 1, &|i| {
        let [a, b] =
            [&edges[0], &edges[1]].map(|e| ((e[i] - 0.5 * EDGE) / (2. * EDGE)).clamp(0., 1.));
        std::array::from_fn(|k| {
            let [p, q] = [PLANNED, BUILT].map(|c| f32::from(c[k]) / 2.55 - paper[k]);
            paper[k] + (a * p).max(0.) + (b * q).max(0.)
        })
    });
    // Fields of 1/24 of the width: brighter turns yellow, darker blue.
    let field = (w / 24).max(4);
    let columns = w.div_ceil(field);
    let mut sums = vec![[0f32; 2]; columns * h.div_ceil(field)];
    let [a, b] = [left.light(), right.light()];
    let slot = |i: usize| (i / w / field) * columns + i % w / field;
    for i in 0..a.len() {
        let s = &mut sums[slot(i)];
        s[0] += b[i] - a[i];
        s[1] += 1.;
    }
    fill(1, 1, &|i| {
        let [sum, n] = sums[slot(i)];
        let d = (sum / n / 40.).clamp(-1., 1.);
        let end = if d > 0. {
            [100., 84., 30.]
        } else {
            [18., 40., 95.]
        };
        std::array::from_fn(|k| 42. + (end[k] - 42.) * d.abs())
    });
    let [x, y] = corner(1, 1).map(|n| n as f64);
    for (i, d) in differences.into_iter().enumerate() {
        let at = [
            x + w as f64 * ((i % 3) as f64 + 0.5) / 3.,
            y + h as f64 * ((i / 3) as f64 + 0.5) / 3.,
        ];
        canvas.text(at, &signed(d), 3, TEXT);
    }
    for column in 0..2 {
        for row in 0..2 {
            let [x, y] = corner(column, row).map(|n| n as f64);
            let (w, h) = (w as f64, h as f64);
            for t in [1. / 3., 2. / 3.] {
                let c = [120, 126, 134];
                canvas.line([x + t * w, y], [x + t * w, y + h], 1., 5., c);
                canvas.line([x, y + t * h], [x + w, y + t * h], 1., 5., c);
            }
            let (text, color) = match (column, row) {
                (0, 0) => ("CONCEPT", PLANNED),
                (1, 0) => ("BUILT", BUILT),
                (0, _) => ("OUTLINES", TEXT),
                _ => ("LIGHT", TEXT),
            };
            let half = text.len() as f64 * 6.;
            canvas.text([x + half + 6., y + 13.], text, 3, color);
        }
    }
    canvas
}

pub(crate) fn probe() -> Result<()> {
    let plain = |c: u8| Picture {
        size: [96, 54],
        rgb: vec![c; 96 * 54 * 3],
    };
    let same = compare(&plain(120), &plain(120)).1;
    let dark = compare(&plain(200), &plain(40)).1;
    if same["issues"] != json!([]) || dark["issues"] != json!(["darker"]) {
        return Err(Diagnostic::new("concept", json!({}), "self-check failed"));
    }
    Ok(())
}
