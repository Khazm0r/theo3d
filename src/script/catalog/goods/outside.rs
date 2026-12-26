//! Jug, candle, tent and fence.
mod yard;
use super::seats::HAIR;
use super::*;
use std::f64::consts::TAU;
pub(super) use yard::{YARD, variants};

type Flat = [f64; 2];
type Point = [f64; 3];
const X: Point = [1., 0., 0.];
const Y: Point = [0., 1., 0.];
const Z: Point = [0., 0., 1.];
const LOOP: &str = " caps=closed";
/// Caps for a section whose points lie opposite each other in pairs.
const PAIRS: &str = " caps=strip";

/// `p` moved by `k` times `d`.
fn go(p: Point, k: f64, d: Point) -> Point {
    std::array::from_fn(|i| p[i] + k * d[i])
}
fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: Point, b: Point) -> Point {
    std::array::from_fn(|i| {
        let (j, k) = ((i + 1) % 3, (i + 2) % 3);
        a[j] * b[k] - a[k] * b[j]
    })
}
fn unit(a: Point) -> Point {
    let l = dot(a, a).sqrt().max(1e-12);
    a.map(|x| x / l)
}
fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
/// Soft step from 0 to 1 between two values.
fn ease(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
/// Sine of a number of turns.
fn wave(t: f64) -> f64 {
    libm::sin(TAU * t)
}
/// A point at `r` from the axis, `t` turns from +X.
fn polar(t: f64, r: f64, z: f64) -> Point {
    let (s, c) = libm::sincos(TAU * t);
    [r * c, r * s, z]
}
/// Rounded corners through every point of a coarse line.
fn smooth<const N: usize>(line: &[[f64; N]], n: usize) -> Vec<[f64; N]> {
    let last = line.len() - 1;
    let mut out = vec![];
    for i in 0..last {
        let [a, b, c, d] = [i.max(1) - 1, i, i + 1, (i + 2).min(last)].map(|k| line[k]);
        for j in 0..n {
            let t = j as f64 / n as f64;
            out.push(std::array::from_fn(|k| {
                let (p, q, r) = (c[k] - a[k], d[k] - b[k], c[k] - b[k]);
                b[k] + t * (0.5 * p + t * (3. * r - p - 0.5 * q + t * (0.5 * (p + q) - 2. * r)))
            }));
        }
    }
    out.push(line[last]);
    out
}
/// Radius of an outline at a height.
fn width(line: &[Flat], z: f64) -> f64 {
    let i = line
        .iter()
        .position(|p| p[1] >= z)
        .unwrap_or(line.len() - 1);
    let ([a, u], [b, v]) = (line[i.max(1) - 1], line[i.max(1)]);
    mix(a, b, ((z - u) / (v - u).max(1e-9)).clamp(0., 1.))
}
/// The part of an outline between two heights, with new ends there.
fn part(line: &[Flat], a: f64, b: f64) -> Vec<Flat> {
    let inner = line.iter().filter(|p| p[1] > a + 0.001 && p[1] < b - 0.001);
    let mut out = vec![[width(line, a), a]];
    out.extend(inner);
    out.push([width(line, b), b]);
    out
}

/// Rings of points as one closed body.
fn skin(mat: &str, rings: &[Vec<Point>], caps: &str) -> String {
    let line: Vec<_> = rings
        .iter()
        .map(|r| r.iter().map(|p| show(*p)).collect::<Vec<_>>().join("|"))
        .collect();
    format!("  loft {mat} {}{caps}\n", line.join(" "))
}
/// Corners on a circle of radius 1.
fn round(n: usize) -> Vec<Flat> {
    (0..n)
        .map(|i| {
            let [x, y, _] = polar((i as f64 + 0.5) / n as f64, 1., 0.);
            [x, y]
        })
        .collect()
}
/// A rectangle of the given half sizes with cut corners.
fn rect([a, b]: Flat, cut: f64) -> Vec<Flat> {
    if cut <= 0. {
        return vec![[-a, -b], [a, -b], [a, b], [-a, b]];
    }
    let (c, d) = (a - cut, b - cut);
    vec![
        [-c, -b],
        [c, -b],
        [a, -d],
        [a, d],
        [c, b],
        [-c, b],
        [-a, d],
        [-a, -d],
    ]
}
/// A solid on an upright axis. Rows hold the scale of the outline and a height.
fn stack(mat: &str, at: Point, outline: &[Flat], rows: &[Flat]) -> String {
    let rows: Vec<_> = rows.iter().map(|[r, z]| [*r, *z, 0.]).collect();
    coil(mat, at, outline, &rows)
}
/// The same with a third number per row, the turn of the outline.
fn coil(mat: &str, at: Point, outline: &[Flat], rows: &[Point]) -> String {
    let rings: Vec<_> = rows
        .iter()
        .map(|[r, z, turn]| {
            let (s, c) = libm::sincos(TAU * turn);
            outline
                .iter()
                .map(|[x, y]| {
                    let (x, y) = (r * x, r * y);
                    [at[0] + x * c - y * s, at[1] + x * s + y * c, at[2] + z]
                })
                .collect()
        })
        .collect();
    skin(mat, &rings, "")
}
/// An outline led along a line. Its second axis keeps close to `up`. Rows hold
/// a point and the scale of both axes.
fn sweep(mat: &str, outline: &[Flat], line: &[(Point, Flat)], up: Point, caps: &str) -> String {
    let n = line.len();
    let closed = caps == LOOP;
    let rings: Vec<_> = (0..n)
        .map(|i| {
            let (a, b) = if closed {
                (line[(i + n - 1) % n].0, line[(i + 1) % n].0)
            } else {
                (line[i.max(1) - 1].0, line[(i + 1).min(n - 1)].0)
            };
            let t = unit(go(b, -1., a));
            let v = unit(go(up, -dot(up, t), t));
            let u = cross(v, t);
            let (p, [ku, kv]) = line[i];
            outline
                .iter()
                .map(|[x, y]| go(go(p, x * ku, u), y * kv, v))
                .collect()
        })
        .collect();
    skin(mat, &rings, caps)
}
/// A round rod through points with their radius.
fn rod(mat: &str, line: &[(Point, f64)], sides: usize) -> String {
    let line: Vec<_> = line
        .iter()
        .map(|(p, r)| format!("{},{}", show(*p), neat(*r)))
        .collect();
    format!("  tube {mat} {} steps=1 sides={sides}\n", line.join(" "))
}
/// A post or board between two points. `half` is half its width across `up`
/// and along it, `cut` the chamfer of its edges.
fn timber(q: Quality, mat: &str, [a, b]: [Point; 2], up: Point, half: Flat, cut: f64) -> String {
    let cut = cut.min(0.45 * half[0].min(half[1]));
    let outline = rect(half, q.pick(0., cut, cut));
    let one = [1., 1.];
    let line = if q == Quality::Hero && cut > 0. {
        let d = unit(go(b, -1., a));
        let end = half.map(|h| 1. - 0.9 * cut / h);
        vec![
            (a, end),
            (go(a, cut, d), one),
            (go(b, -cut, d), one),
            (b, end),
        ]
    } else {
        vec![(a, one), (b, one)]
    };
    sweep(mat, &outline, &line, up, "")
}
/// A block between two corners with cut edges.
fn hewn(q: Quality, mat: &str, a: Point, b: Point, cut: f64) -> String {
    let size: Point = std::array::from_fn(|i| b[i] - a[i]);
    let mid: Point = std::array::from_fn(|i| 0.5 * (a[i] + b[i]));
    let axis = if size[2] > size[0].max(size[1]) {
        2
    } else {
        usize::from(size[1] > size[0])
    };
    let (mut p, mut r) = (mid, mid);
    (p[axis], r[axis]) = (a[axis], b[axis]);
    let up = if axis == 2 { Y } else { Z };
    let half = match axis {
        0 => [size[1], size[2]],
        1 => [size[0], size[2]],
        _ => [size[0], size[1]],
    };
    timber(q, mat, [p, r], up, half.map(|h| 0.5 * h), cut)
}
/// The flat head of a nail or rivet on a surface that looks along `out`.
fn stud(mat: &str, at: Point, out: Point, r: f64, sides: usize) -> String {
    let up = if out[2].abs() > 0.8 { Y } else { Z };
    let at = |k: f64, s: f64| (go(at, k * r, out), [s * r, s * r]);
    let line = [at(-0.4, 1.), at(0.25, 1.), at(0.65, 0.5)];
    sweep(mat, &round(sides), &line, up, "")
}

/// Walls of a vessel around an upright axis at `x`.
struct Pot<'a> {
    x: f64,
    sides: usize,
    wall: f64,
    /// Moves a point of the round shape: turns from +X, radius and height.
    bend: &'a dyn Fn(f64, f64, f64) -> Point,
}
impl Pot<'_> {
    fn ring(&self, r: f64, z: f64) -> Vec<Point> {
        (0..self.sides)
            .map(|i| {
                let p = (self.bend)(i as f64 / self.sides as f64, r, z);
                [p[0] + self.x, p[1], p[2]]
            })
            .collect()
    }
    /// The whole vessel, from its foot over the lip down to the floor inside.
    fn body(&self, mat: &str, line: &[Flat], floor: f64) -> String {
        let mut rings: Vec<_> = line.iter().map(|[r, z]| self.ring(*r, *z)).collect();
        rings.extend(self.inside(&part(line, floor, line[line.len() - 1][1])));
        skin(mat, &rings, "")
    }
    /// A ring of the wall between two heights.
    fn zone(&self, mat: &str, line: &[Flat]) -> String {
        let mut rings: Vec<_> = line.iter().map(|[r, z]| self.ring(*r, *z)).collect();
        rings.extend(self.inside(line));
        skin(mat, &rings, LOOP)
    }
    /// Rows down the inner side, without those that hardly bend the wall.
    fn inside(&self, line: &[Flat]) -> Vec<Vec<Point>> {
        let mut all: Vec<_> = line
            .iter()
            .rev()
            .map(|[r, z]| self.ring((r - self.wall).max(0.004), *z))
            .collect();
        let mut i = 1;
        while i + 1 < all.len() {
            let bent = (0..self.sides).any(|k| {
                let [a, p, b] = [i - 1, i, i + 1].map(|i| all[i][k]);
                let (d, e) = (go(b, -1., a), go(p, -1., a));
                let off = go(e, -dot(d, e) / dot(d, d).max(1e-12), d);
                dot(off, off).sqrt() > 0.12 * self.wall
            });
            if bent {
                i += 1;
            } else {
                all.remove(i);
            }
        }
        all
    }
}
/// Pulls the lip out into a spout towards -X.
fn spout(t: f64, r: f64, z: f64, from: Flat, out: Flat, wide: f64) -> Flat {
    let k = ease(from[0], from[1], z);
    let d = (t - 0.5) / wide;
    let w = k * libm::exp(-d * d);
    [r + out[0] * w * k, z + out[1] * w]
}
/// A handle in the plane of X and Z, `half` its thickness and width.
fn grip(q: Quality, mat: &str, line: &[Flat], half: Flat, ends: f64) -> String {
    let line = smooth(line, q.pick(1, 2, 5));
    let last = (line.len() - 1) as f64;
    let rows: Vec<_> = line
        .iter()
        .enumerate()
        .map(|(i, [x, z])| {
            // It widens where it meets the body.
            let k = (2. * i as f64 / last - 1.).abs();
            let k = 1. + ends * k * k * k;
            ([*x, 0., *z], [k, k])
        })
        .collect();
    let outline = match q {
        Quality::Blockout => rect(half, 0.),
        Quality::Standard => rect(half, 0.6 * half[0].min(half[1])),
        Quality::Hero => round(12)
            .iter()
            .map(|[x, y]| {
                // Between a circle and a rectangle.
                let k = 1.24 / (x * x * x * x + y * y * y * y).sqrt().sqrt().max(1e-9) - 0.24;
                [x * k * half[0], y * k * half[1]]
            })
            .collect(),
    };
    sweep(mat, &outline, &rows, Y, "")
}

pub(super) fn jug(g: &mut Good) {
    let s = match g.style {
        "castle" => jug_castle(g),
        "temple" => jug_temple(g),
        "industrial" => jug_industrial(g),
        "timber" => jug_timber(g),
        "elven" => jug_elven(g),
        "dwarven" => jug_dwarven(g),
        "desert" => jug_desert(g),
        "station" => jug_station(g),
        "nordic" => jug_nordic(g),
        "underworld" => jug_underworld(g),
        _ => jug_stone(g),
    };
    g.add(&s);
}
/// Round stoneware, dipped into a glaze that ran down.
fn jug_stone(g: &mut Good) -> String {
    let q = g.q;
    let clay = g.own(
        "JugClay",
        "8f5f40 detail=plaster frequency=9 rough=.86 smooth=40",
    );
    let glaze = g.own("JugGlaze", "cfc2a0 detail=plain rough=.24 smooth=50");
    let line = smooth(
        &[
            [0.05, 0.],
            [0.055, 0.004],
            [0.068, 0.034],
            [0.081, 0.075],
            [0.084, 0.112],
            [0.078, 0.152],
            [0.061, 0.192],
            [0.049, 0.222],
            [0.047, 0.244],
            [0.053, 0.27],
            [0.0545, 0.276],
        ],
        q.pick(1, 1, 3),
    );
    let edge = 0.118;
    let bend = |t: f64, r: f64, z: f64| {
        // Both sides of the edge of the glaze move along the wall together.
        let run = 0.5 + 0.3 * wave(5. * t) + 0.24 * wave(3. * t + 0.3) + 0.16 * wave(8. * t + 0.1);
        let near = 1. - ease(0., 0.07, (z - edge).abs());
        let low = z - 0.03 * run * near;
        let r = r - width(&line, z) + width(&line, low);
        let [r, z] = spout(t, r, low, [0.215, 0.276], [0.02, 0.004], 0.085);
        polar(t, r, z)
    };
    let pot = Pot {
        x: -0.016,
        sides: q.pick(10, 16, 40),
        wall: 0.006,
        bend: &bend,
    };
    let handle = [
        [0.03, 0.247],
        [0.056, 0.254],
        [0.084, 0.242],
        [0.096, 0.21],
        [0.093, 0.17],
        [0.074, 0.135],
        [0.056, 0.122],
    ];
    let s = grip(q, &glaze, &handle, [0.0052, 0.012], 0.35);
    if q == Quality::Blockout {
        return s + &pot.body(&glaze, &line, 0.01);
    }
    let foot = part(&line, 0., edge);
    let mut top = part(&line, edge, 0.276);
    // The glaze is a little thicker than the clay.
    top.iter_mut().skip(1).for_each(|p| p[0] += 0.0012);
    s + &pot.body(&clay, &foot, 0.01) + &pot.zone(&glaze, &top)
}
/// A slender baluster with a pinched foot and strips of pale slip.
fn jug_castle(g: &mut Good) -> String {
    let q = g.q;
    let glaze = g.own(
        "JugGlaze",
        "6f6a2c detail=plain contrast=.4 rough=.26 smooth=50",
    );
    let slip = g.own("JugSlip", "c9a35c detail=plain rough=.34 smooth=50");
    let line = smooth(
        &[
            [0.058, 0.],
            [0.06, 0.009],
            [0.045, 0.024],
            [0.053, 0.044],
            [0.074, 0.084],
            [0.083, 0.118],
            [0.079, 0.15],
            [0.06, 0.183],
            [0.044, 0.208],
            [0.041, 0.232],
            [0.045, 0.258],
            [0.051, 0.276],
        ],
        q.pick(1, 1, 2),
    );
    let bend = |t: f64, r: f64, z: f64| {
        // Thumb prints around the foot, turning rings around the neck.
        let foot = ease(0., 0.005, z) * (1. - ease(0.007, 0.026, z));
        let ribs = ease(0.196, 0.206, z) * (1. - ease(0.24, 0.25, z));
        let r = r * (1. + 0.075 * foot * wave(12. * t)) + 0.0011 * ribs * wave(z / 0.0085);
        let [r, z] = spout(t, r, z, [0.225, 0.276], [0.021, 0.006], 0.07);
        polar(t, r, z)
    };
    let pot = Pot {
        x: -0.017,
        sides: q.pick(10, 18, 44),
        wall: 0.006,
        bend: &bend,
    };
    let handle = [
        [0.026, 0.25],
        [0.05, 0.266],
        [0.08, 0.256],
        [0.096, 0.222],
        [0.094, 0.18],
        [0.078, 0.146],
        [0.058, 0.13],
    ];
    let mut s = pot.body(&glaze, &line, 0.03);
    s += &grip(q, &glaze, &handle, [0.0058, 0.0125], 0.4);
    if q == Quality::Blockout {
        return s;
    }
    // Strips from the shoulder to the belly with pellets between them.
    let n = 10;
    for i in 0..n {
        let t = (i as f64 + 0.5) / n as f64;
        let on = |t: f64, z: f64, k: f64| {
            let p = polar(t, width(&line, z) + k, z);
            [p[0] + pot.x, p[1], p[2]]
        };
        let steps = q.pick(3, 4, 7);
        let rows: Vec<_> = (0..=steps)
            .map(|k| {
                let f = k as f64 / steps as f64;
                let z = mix(0.062, 0.186, f);
                let w = 0.0022 + 0.0022 * libm::sin(0.5 * TAU * f);
                (on(t, z, 0.0004), [w, 0.0022])
            })
            .collect();
        s += &sweep(&slip, &round(q.pick(4, 4, 6)), &rows, polar(t, 1., 0.), "");
        let sides = q.pick(4, 5, 8);
        let out = polar(t + 0.05, 1., 0.);
        for z in q.pick(&[0.118][..], &[0.105, 0.131], &[0.094, 0.118, 0.142]) {
            // The handle covers the one behind it.
            if (0.05..0.95).contains(&(t + 0.05)) {
                s += &stud(&slip, on(t + 0.05, *z, 0.), out, 0.0058, sides);
            }
        }
    }
    s
}
/// A wine jug of red clay with black bands and a mouth like a clover leaf.
fn jug_temple(g: &mut Good) -> String {
    let q = g.q;
    let clay = g.own(
        "JugClay",
        "c2622f detail=stone frequency=14 contrast=.16 bump=.01 rough=.5 smooth=50",
    );
    let black = g.own(
        "JugBlack",
        "1b1817 detail=stone frequency=14 contrast=.2 bump=.006 rough=.24 smooth=50",
    );
    let line = smooth(
        &[
            [0.046, 0.],
            [0.047, 0.007],
            [0.031, 0.015],
            [0.034, 0.024],
            [0.056, 0.058],
            [0.076, 0.104],
            [0.0825, 0.14],
            [0.075, 0.17],
            [0.048, 0.194],
            [0.029, 0.208],
            [0.0265, 0.224],
            [0.032, 0.242],
            [0.041, 0.258],
        ],
        q.pick(1, 1, 2),
    );
    let bend = |t: f64, r: f64, z: f64| {
        let k = ease(0.222, 0.258, z);
        let lobe = -libm::cos(TAU * 3. * t);
        let front = libm::exp(-(t - 0.5) * (t - 0.5) / 0.012);
        polar(
            t,
            r * (1. + k * (0.3 * lobe + 0.22 * front)),
            z + 0.012 * k * front,
        )
    };
    let pot = Pot {
        x: -0.0175,
        sides: q.pick(12, 14, 42),
        wall: 0.0045,
        bend: &bend,
    };
    let handle = [
        [0.018, 0.246],
        [0.026, 0.27],
        [0.05, 0.286],
        [0.078, 0.276],
        [0.094, 0.244],
        [0.093, 0.206],
        [0.074, 0.17],
        [0.052, 0.155],
    ];
    let few = [0, 2, 3, 5, 7].map(|i| handle[i]);
    let handle = q.pick(&handle[..], &few, &handle);
    let mut s = grip(q, &black, handle, [0.0042, 0.0075], 0.5);
    if q == Quality::Blockout {
        return s + &pot.body(&clay, &line, 0.03);
    }
    s += &pot.body(&black, &part(&line, 0., 0.03), 0.02);
    let fine = [
        (&clay, 0.03, 0.07),
        (&black, 0.07, 0.088),
        (&clay, 0.088, 0.093),
        (&black, 0.093, 0.099),
        (&clay, 0.099, 0.146),
        (&black, 0.146, 0.152),
        (&clay, 0.152, 0.158),
        (&black, 0.158, 0.258),
    ];
    let plain = [
        (&clay, 0.03, 0.07),
        (&black, 0.07, 0.092),
        (&clay, 0.092, 0.152),
        (&black, 0.152, 0.258),
    ];
    for (mat, a, b) in q.pick(&plain[..], &plain, &fine) {
        s += &pot.zone(mat, &part(&line, *a, *b));
    }
    let on = |t: f64, z: f64, k: f64| {
        let p = polar(t, width(&line, z) + k, z);
        [p[0] + pot.x, p[1], p[2]]
    };
    // A patch between two turns and two heights.
    let patch = |t: Flat, u: Flat, z: Flat| {
        let ring = |z: f64, [a, b]: Flat| {
            [(a, -0.001), (b, -0.001), (b, 0.0009), (a, 0.0009)]
                .map(|(t, k)| on(t, z, k))
                .to_vec()
        };
        let steps = q.pick(1, 1, 2);
        let rings: Vec<_> = (0..=steps)
            .map(|i| {
                let f = i as f64 / steps as f64;
                ring(mix(z[0], z[1], f), [0, 1].map(|k| mix(t[k], u[k], f)))
            })
            .collect();
        skin(&black, &rings, "")
    };
    // Rays above the foot.
    let n = q.pick(8, 8, 16);
    for i in 0..n {
        let t = i as f64 / n as f64;
        let w = 0.34 / n as f64;
        s += &patch([t - w, t + w], [t - 0.06 * w, t + 0.06 * w], [0.03, 0.057]);
    }
    // A running key pattern.
    let n = q.pick(8, 7, 13);
    let (step, w) = (1. / n as f64, 0.0042);
    let turn = w / (TAU * 0.082);
    for i in 0..n {
        let t = i as f64 * step;
        let (a, b) = (0.106, 0.139);
        let up = |t: f64, a: f64, b: f64| patch([t, t + turn], [t, t + turn], [a, b]);
        let flat = |t: f64, u: f64, z: f64| {
            let steps = q.pick(1, 1, 2);
            let cut = |k: usize| mix(t, u, k as f64 / steps as f64);
            let ring = |t: f64| {
                [(z, -0.001), (z + w, -0.001), (z + w, 0.0007), (z, 0.0007)]
                    .map(|(z, k)| on(t, z, k))
                    .to_vec()
            };
            let rings: Vec<_> = (0..=steps).map(|k| ring(cut(k))).collect();
            skin(&black, &rings, "")
        };
        s += &up(t, a, b);
        s += &flat(t + turn, t + 0.72 * step, b - w);
        s += &up(t + 0.72 * step - turn, a + 0.011, b - w);
        s += &flat(t + 0.34 * step, t + 0.72 * step - turn, a + 0.011);
        s += &flat(t + turn, t + step, a);
    }
    s
}
/// An enamelled can with a dark rim, chipped where it was set down.
fn jug_industrial(g: &mut Good) -> String {
    let q = g.q;
    let white = g.own(
        "JugEnamel",
        "e6e2d4 detail=oxide frequency=9 contrast=.12 bump=.008 rough=.2 smooth=40",
    );
    let blue = g.own(
        "JugRim",
        "1f3350 detail=oxide frequency=9 contrast=.2 bump=.01 rough=.24 smooth=40",
    );
    let chip = g.own(
        "JugChip",
        "35241c detail=oxide frequency=30 contrast=.6 bump=.1 rough=.85 metal=.3",
    );
    let line = [
        [0.078, 0.],
        [0.0815, 0.003],
        [0.0815, 0.013],
        [0.079, 0.02],
        [0.066, 0.12],
        [0.056, 0.196],
        [0.053, 0.222],
        [0.055, 0.24],
        [0.061, 0.262],
    ];
    let line = if q == Quality::Hero {
        [&line[..3], &smooth(&line[3..], 3)].concat()
    } else {
        line.to_vec()
    };
    let bend = |t: f64, r: f64, z: f64| {
        let [r, z] = spout(t, r, z, [0.17, 0.262], [0.026, 0.016], 0.062);
        polar(t, r, z)
    };
    let pot = Pot {
        x: -0.0175,
        sides: q.pick(12, 18, 44),
        wall: q.pick(0.006, 0.0028, 0.0028),
        bend: &bend,
    };
    let mut s = String::new();
    let handle = [
        [0.03, 0.226],
        [0.056, 0.233],
        [0.086, 0.228],
        [0.096, 0.205],
        [0.09, 0.15],
        [0.074, 0.105],
        [0.056, 0.082],
        [0.045, 0.078],
    ];
    s += &grip(q, &blue, &handle, [0.0028, 0.0115], 0.);
    if q == Quality::Blockout {
        return s + &pot.body(&white, &line, 0.004);
    }
    s += &pot.body(&white, &part(&line, 0., 0.252), 0.004);
    // The wire in the rolled edge follows the spout.
    let n = pot.sides;
    let rim = |r: f64, z: f64, k: f64| -> Vec<(Point, Flat)> {
        (0..n)
            .map(|i| {
                let p = bend(i as f64 / n as f64, r, z);
                ([p[0] + pot.x, p[1], p[2]], [k, k])
            })
            .collect()
    };
    s += &pot.zone(&blue, &part(&line, 0.252, 0.262));
    s += &sweep(
        &blue,
        &round(q.pick(4, 6, 8)),
        &rim(0.061, 0.262, 0.0034),
        Z,
        LOOP,
    );
    s += &sweep(
        &blue,
        &round(q.pick(4, 6, 8)),
        &rim(0.0805, 0.008, 0.0034),
        Z,
        LOOP,
    );
    // Rivets on the lower end of the handle, and lugs behind it.
    for y in [-0.0062, 0.0062] {
        s += &stud(
            &blue,
            [0.0588, y, 0.0868],
            unit([1., 0., 0.45]),
            0.0032,
            q.pick(4, 6, 8),
        );
    }
    for (t, z, r) in [
        (0.84, 0.032, 0.011),
        (0.81, 0.044, 0.005),
        (0.67, 0.13, 0.0065),
    ] {
        let p = polar(t, width(&line, z), z);
        let out = unit([p[0], p[1], 0.012]);
        let k = q.pick(5, 7, 12);
        let ring = |r: f64, d: f64| -> Vec<Point> {
            let (side, up) = (unit(cross(Z, out)), unit(cross(out, cross(Z, out))));
            (0..k)
                .map(|i| {
                    let a = polar(
                        i as f64 / k as f64,
                        r * (1. + 0.12 * wave(3. * i as f64 / k as f64 + z * 90.)),
                        0.,
                    );
                    let on = go(go([p[0] + pot.x, p[1], p[2]], a[0], side), 0.8 * a[1], up);
                    // Lay it onto the round wall.
                    go(on, d - 0.4 * a[0] * a[0] / width(&line, z), out)
                })
                .collect()
        };
        s += &skin(&chip, &[ring(r, -0.0012), ring(0.94 * r, 0.0011)], "");
    }
    s
}
/// A pitcher of staves below two hoops. The longest stave is the handle.
fn jug_timber(g: &mut Good) -> String {
    let q = g.q;
    let (wood, dark, iron) = (g.mat("Wood"), g.mat("Frame"), g.mat("Metal"));
    let n = q.pick(12, 12, 14);
    let line = [[0.082, 0.], [0.0765, 0.075], [0.0705, 0.16], [0.064, 0.25]];
    let x = -0.018;
    let mut s = String::new();
    if q == Quality::Blockout {
        let bend = |t: f64, r: f64, z: f64| polar(t, r, z);
        let pot = Pot {
            x,
            sides: n,
            wall: 0.009,
            bend: &bend,
        };
        s += &pot.body(&wood, &line, 0.02);
    } else {
        // Every stave is a board of its own with slightly uneven ends.
        for i in 0..n {
            let mid = (i as f64 + 0.5) / n as f64;
            let half = 0.488 / n as f64;
            let near = (mid - 0.5).abs() < 0.6 / n as f64;
            let top = 0.25
                + if near {
                    0.017
                } else {
                    g.rng.between(-0.002, 0.002)
                };
            let ring = |z: f64, more: f64| {
                let r = width(&line, z.min(0.25)) + more;
                let beak = if near {
                    0.021 * ease(0.19, 0.262, z)
                } else {
                    0.
                };
                let c = q.pick(0., 0.0016, 0.0016);
                [
                    (mid - half, r - 0.009),
                    (mid - half, r - c),
                    (mid - 0.86 * half, r),
                    (mid + 0.86 * half, r),
                    (mid + half, r - c),
                    (mid + half, r - 0.009),
                ]
                .map(|(t, r)| {
                    // The two staves of the spout lean out where they meet.
                    let out = beak * (1. - (t - 0.5).abs() * n as f64).max(0.);
                    let p = polar(t, r + out, z);
                    [p[0] + x, p[1], p[2]]
                })
                .to_vec()
            };
            let mut rings = vec![ring(0., 0.), ring(0.16, 0.), ring(top, 0.)];
            if near {
                rings.insert(2, ring(0.21, 0.));
                rings.insert(3, ring(0.24, 0.));
            }
            s += &skin(&wood, &rings, "");
        }
        s += &stack(
            &dark,
            [x, 0., 0.],
            &round(n),
            &[[0.073, 0.012], [0.073, 0.022]],
        );
        let sides = q.pick(12, 24, 42);
        for z in [0.034, 0.196] {
            let bend = |t: f64, r: f64, z: f64| polar(t, r, z);
            let pot = Pot {
                x,
                sides,
                wall: 0.0035,
                bend: &bend,
            };
            let (a, b) = (width(&line, z), width(&line, z + 0.015));
            s += &pot.zone(&iron, &[[a + 0.0022, z], [b + 0.0022, z + 0.015]]);
            // The lap of the hoop with its rivets.
            for t in [0.79, 0.82] {
                let p = polar(t, a + 0.002, z + 0.0075);
                s += &stud(
                    &iron,
                    [p[0] + x, p[1], p[2]],
                    polar(t, 1., 0.),
                    0.0036,
                    q.pick(4, 6, 8),
                );
            }
        }
    }
    // The handle is sawn from one piece and wedged to its stave.
    let out = [
        [0.04, 0.268],
        [0.062, 0.277],
        [0.086, 0.268],
        [0.0965, 0.236],
        [0.0955, 0.15],
        [0.084, 0.118],
        [0.052, 0.104],
    ];
    s + &grip(q, &dark, &out, [0.0085, 0.0105], 0.12)
}
/// A bud in its leaves, with a lip like a petal and a golden stem as handle.
fn jug_elven(g: &mut Good) -> String {
    let q = g.q;
    let glaze = g.own("JugGlaze", "b4c4b4 detail=plain rough=.18 smooth=50");
    let gold = g.mat("Metal");
    let line = smooth(
        &[
            [0.036, 0.],
            [0.034, 0.006],
            [0.022, 0.018],
            [0.024, 0.03],
            [0.05, 0.056],
            [0.072, 0.09],
            [0.0765, 0.118],
            [0.066, 0.15],
            [0.044, 0.18],
            [0.028, 0.206],
            [0.025, 0.226],
            [0.031, 0.246],
            [0.04, 0.26],
        ],
        q.pick(1, 1, 2),
    );
    let bend = |t: f64, r: f64, z: f64| {
        let foot = ease(0., 0.005, z) * (1. - ease(0.006, 0.02, z));
        let r = r * (1. + 0.14 * foot * libm::cos(TAU * 5. * t));
        let [r, z] = spout(t, r, z, [0.215, 0.26], [0.032, 0.03], 0.075);
        // The lip sinks at the sides.
        let dip = ease(0.225, 0.26, z) * wave(2. * t + 0.25);
        polar(t, r, z + 0.006 * dip)
    };
    let pot = Pot {
        x: -0.0165,
        sides: q.pick(12, 18, 44),
        wall: 0.0046,
        bend: &bend,
    };
    let mut s = pot.body(&glaze, &line, 0.034);
    let stem = smooth(
        &[
            [0.05, 0.105],
            [0.07, 0.116],
            [0.092, 0.145],
            [0.0965, 0.185],
            [0.083, 0.225],
            [0.06, 0.25],
            [0.034, 0.257],
            [0.0145, 0.243],
        ],
        q.pick(1, 2, 5),
    );
    let last = (stem.len() - 1) as f64;
    let rows: Vec<_> = stem
        .iter()
        .enumerate()
        .map(|(i, [x, z])| ([*x, 0., *z], mix(0.0052, 0.0034, i as f64 / last)))
        .collect();
    s += &rod(&gold, &rows, q.pick(5, 7, 10));
    if q == Quality::Blockout {
        return s;
    }
    // Leaves around the bud, a second row between those of the first.
    let green = g.own(
        "JugLeaf",
        "7d9469 detail=foliage frequency=12 contrast=.26 bump=.03 rough=.5 smooth=60",
    );
    let n = q.pick(4, 5, 5);
    for (row, high) in [(0., 0.158), (0.5, 0.126)] {
        for i in 0..n {
            let t = (i as f64 + 0.5 + row) / n as f64;
            let steps = q.pick(3, 6, 12);
            let path: Vec<_> = (0..=steps)
                .map(|k| {
                    let f = k as f64 / steps as f64;
                    let z = mix(0.027, high, f);
                    // The tips stand off a little.
                    [
                        width(&line, z) + 0.0015 + 0.0012 * row + 0.008 * f * f * f * f,
                        z,
                    ]
                })
                .collect();
            s += &petal(&green, [pot.x, 0., 0.], t, &path, 0.0185, 0.0016);
        }
    }
    s += &leaf(
        q,
        &gold,
        [0.079, 0., 0.227],
        [unit([0.12, 0., 1.]), X],
        [0.046, 0.026, 0.25],
    );
    s
}
/// A folded leaf from `a` along `d`, whose back looks along `out`. It holds
/// length, width and how far the tip bends back.
fn leaf(q: Quality, mat: &str, a: Point, [d, out]: [Point; 2], [l, w, curl]: Point) -> String {
    let side = unit(cross(d, out));
    let n = q.pick(3, 4, 8);
    let rings: Vec<_> = (0..=n)
        .map(|i| {
            let t = i as f64 / n as f64;
            let half =
                0.5 * w * (0.12 + 3.6 * t * (1. - t) * (1.25 - 0.6 * t)) * (1. - 0.86 * t * t * t);
            let mid = go(go(a, l * t, d), curl * l * t * t, out);
            [[0., -0.14], [-1., -0.24], [0., 0.12], [1., -0.24]]
                .map(|[u, v]| go(go(mid, u * half, side), v * half, out))
                .to_vec()
        })
        .collect();
    skin(mat, &rings, "")
}
/// Eight sides, bronze bands with rivets and a handle with square corners.
fn jug_dwarven(g: &mut Good) -> String {
    let q = g.q;
    let (stone, bronze) = (g.mat("Frame"), g.mat("Metal"));
    let glow = g.own(
        "JugInlay",
        "a8431f detail=oxide frequency=20 contrast=.4 bump=.03 rough=.4 smooth=20",
    );
    let x = -0.018;
    // An octagon with long sides, its flat faces along X and Y.
    let outline = rect([1., 1.], 0.52);
    let rows = [
        [0.082, 0.],
        [0.082, 0.016],
        [0.076, 0.022],
        [0.076, 0.034],
        [0.081, 0.06],
        [0.081, 0.15],
        [0.066, 0.182],
        [0.058, 0.194],
        [0.058, 0.236],
        [0.066, 0.246],
        [0.066, 0.266],
    ];
    let ring = |r: f64, z: f64| -> Vec<Point> {
        outline
            .iter()
            .map(|[u, v]| {
                let mut p = [x + r * u, r * v, z];
                // The spout is one corner of the lip, drawn out and up.
                if *u < -0.99 {
                    let k = ease(0.2, 0.266, z);
                    p = [
                        p[0] - 0.012 * k,
                        0.32 * p[1] * k + p[1] * (1. - k),
                        z + 0.006 * k,
                    ];
                }
                p
            })
            .collect()
    };
    let mut rings: Vec<_> = rows.iter().map(|[r, z]| ring(*r, *z)).collect();
    for [r, z] in [
        [0.056, 0.266],
        [0.049, 0.24],
        [0.049, 0.19],
        [0.066, 0.15],
        [0.066, 0.03],
    ] {
        rings.push(ring(r, z));
    }
    let mut s = skin(&stone, &rings, "");
    let handle = [
        ([0.036, 0., 0.226], [1., 1.]),
        ([0.082, 0., 0.226], [1., 1.]),
        ([0.093, 0., 0.215], [1., 1.]),
        ([0.093, 0., 0.112], [1., 1.]),
        ([0.082, 0., 0.101], [1., 1.]),
        ([0.055, 0., 0.101], [1., 1.]),
    ];
    let half = [0.0075, 0.011];
    let cut = q.pick(0., 0.0025, 0.0025);
    s += &sweep(&bronze, &rect(half, cut), &handle, Y, "");
    if q == Quality::Blockout {
        return s;
    }
    let band = |mat: &str, r: f64, z: Flat, bevel: f64| {
        let ring = |r: f64, z: f64| ring(r, z);
        let rings = [
            ring(r - bevel, z[0]),
            ring(r, z[0] + bevel),
            ring(r, z[1] - bevel),
            ring(r - bevel, z[1]),
            ring(r - 0.012, z[1]),
            ring(r - 0.012, z[0]),
        ];
        skin(mat, &rings, LOOP)
    };
    s += &band(&bronze, 0.0845, [0.052, 0.07], 0.0018);
    s += &band(&bronze, 0.0845, [0.137, 0.154], 0.0018);
    s += &band(&bronze, 0.0625, [0.206, 0.218], 0.0015);
    let sides = q.pick(4, 4, 10);
    let face = |i: usize| {
        // Middle and direction of a side of the octagon.
        let (a, b) = (outline[i], outline[(i + 1) % 8]);
        let m = [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1]), 0.];
        (m, unit(m))
    };
    for i in 0..8 {
        let (m, out) = face(i);
        let along = cross(Z, out);
        for z in [0.061, 0.1455] {
            for k in if i % 2 == 0 && q == Quality::Hero {
                vec![-0.026, 0., 0.026]
            } else {
                vec![0.]
            } {
                let p = go(go([x, 0., z], 0.0845, m), k, along);
                s += &stud(&bronze, p, out, 0.0042, sides);
            }
        }
        // Nested diamonds between the bands.
        let p = go([x, 0., 0.1035], 0.081, m);
        let a = if i % 2 == 0 {
            [0.026, 0.03]
        } else {
            [0.02, 0.03]
        };
        let gem = |mat: &str, k: f64, d: Flat, bevel: f64| {
            let ring = |k: f64, d: f64| {
                [[0., -1.], [1., 0.], [0., 1.], [-1., 0.]]
                    .map(|[u, v]| go(go(go(p, u * k * a[0], along), v * k * a[1], Z), d, out))
                    .to_vec()
            };
            skin(
                mat,
                &[ring(k, d[0]), ring(k, d[1] - bevel), ring(k - 0.08, d[1])],
                "",
            )
        };
        s += &gem(&bronze, 1., [-0.002, 0.0028], 0.0012);
        s += &gem(&glow, 0.6, [0., 0.0044], 0.0012);
    }
    s
}
/// A brass ewer with a swan-necked spout and a belt of blue enamel.
fn jug_desert(g: &mut Good) -> String {
    let q = g.q;
    let brass = g.mat("Metal");
    let blue = g.own(
        "JugEnamel",
        "1f7f9c detail=stone frequency=22 contrast=.2 bump=.01 rough=.2 smooth=40",
    );
    let clay = g.own(
        "JugRed",
        "9c3a24 detail=stone frequency=22 contrast=.2 bump=.01 rough=.25 smooth=40",
    );
    let line = smooth(
        &[
            [0.05, 0.],
            [0.052, 0.006],
            [0.034, 0.018],
            [0.03, 0.026],
            [0.052, 0.044],
            [0.073, 0.076],
            [0.077, 0.102],
            [0.068, 0.134],
            [0.04, 0.164],
            [0.021, 0.186],
            [0.0175, 0.214],
            [0.02, 0.244],
            [0.034, 0.266],
            [0.039, 0.27],
        ],
        q.pick(1, 1, 2),
    );
    let bend = |t: f64, r: f64, z: f64| {
        // Gadroons above and below the belt.
        let k = ease(0.036, 0.06, z) * (1. - ease(0.072, 0.08, z))
            + ease(0.124, 0.132, z) * (1. - ease(0.15, 0.178, z));
        let k = q.pick(0., 0., k);
        polar(t, r * (1. + 0.028 * k * libm::cos(TAU * 12. * t)), z)
    };
    let pot = Pot {
        x: 0.,
        sides: q.pick(12, 14, 40),
        wall: 0.0032,
        bend: &bend,
    };
    let mut s = pot.body(&brass, &line, 0.03);
    // The spout leaves the belly and bends forward at its end.
    let path = smooth(
        &[
            [-0.062, 0.078, 0.0115],
            [-0.081, 0.094, 0.0105],
            [-0.087, 0.128, 0.0085],
            [-0.081, 0.168, 0.007],
            [-0.083, 0.204, 0.006],
            [-0.0965, 0.228, 0.0066],
            [-0.104, 0.232, 0.0072],
        ],
        q.pick(1, 1, 4),
    );
    let rows: Vec<_> = path.iter().map(|[x, z, r]| ([*x, 0., *z], *r)).collect();
    s += &rod(&brass, &rows, q.pick(5, 6, 12));
    let handle = [
        [0.012, 0.236],
        [0.036, 0.252],
        [0.066, 0.247],
        [0.089, 0.218],
        [0.096, 0.178],
        [0.088, 0.142],
        [0.07, 0.122],
        [0.056, 0.124],
    ];
    let few = [0, 2, 3, 5, 7].map(|i| handle[i]);
    let handle = q.pick(&handle[..], &few, &handle);
    s += &grip(q, &brass, handle, [0.0042, 0.0062], 0.3);
    if q == Quality::Blockout {
        return s;
    }
    let sides = pot.sides;
    let hoop = |r: f64, z: f64, k: f64| {
        let rows: Vec<_> = (0..sides)
            .map(|i| (polar(i as f64 / sides as f64, r, z), [k, k]))
            .collect();
        sweep(&brass, &round(q.pick(3, 3, 6)), &rows, Z, LOOP)
    };
    s += &hoop(0.0305, 0.026, 0.0036);
    if q == Quality::Hero {
        s += &hoop(0.0195, 0.19, 0.0034);
        s += &hoop(0.019, 0.226, 0.0026);
        s += &hoop(0.0385, 0.269, 0.0026);
    }
    // The belt: enamel between two beads, with diamonds of two sizes.
    let smooth_wall = |t: f64, r: f64, z: f64| polar(t, r, z);
    let belt = Pot {
        bend: &smooth_wall,
        wall: 0.004,
        ..pot
    };
    let wall: Vec<_> = part(&line, 0.082, 0.122)
        .iter()
        .map(|[r, z]| [r + 0.0012, *z])
        .collect();
    s += &belt.zone(&blue, &wall);
    s += &hoop(width(&line, 0.081) + 0.001, 0.081, 0.0024);
    s += &hoop(width(&line, 0.123) + 0.001, 0.123, 0.0024);
    let n = q.pick(12, 10, 12);
    for i in 0..n {
        let t = i as f64 / n as f64;
        let (mat, w, h) = if i % 2 == 0 {
            (&brass, 0.03, 0.017)
        } else {
            (&clay, 0.02, 0.011)
        };
        let ring = |k: f64, d: f64| -> Vec<Point> {
            // Eight corners bend with the wall.
            let star = [
                [0.36, 0.42],
                [1., 0.],
                [0.36, -0.42],
                [0., -1.],
                [-0.36, -0.42],
                [-1., 0.],
                [-0.36, 0.42],
                [0., 1.],
            ];
            star.map(|[u, v]| {
                let z = 0.102 + v * k * h;
                polar(t + u * k * w, width(&line, z) + d, z)
            })
            .to_vec()
        };
        s += &skin(
            mat,
            &if q == Quality::Hero {
                vec![ring(1., -0.001), ring(1., 0.002), ring(0.8, 0.0028)]
            } else {
                vec![ring(1., -0.001), ring(0.94, 0.0026)]
            },
            "",
        );
    }
    s
}
/// A flask of white shells around a dark core, with a scale of light.
fn jug_station(g: &mut Good) -> String {
    let q = g.q;
    let (white, grey, dark, steel, glow) = (
        g.mat("Wood"),
        g.mat("Board"),
        g.mat("Frame"),
        g.mat("Metal"),
        g.mat("Glow"),
    );
    let accent = g.own(
        "JugMark",
        "c4501c detail=plain edges=.3 dirt=.15 rough=.5 smooth=24",
    );
    let x = -0.024;
    let outline = rect([1., 1.], 0.34);
    let shell = |mat: &str, rows: &[Flat]| stack(mat, [x, 0., 0.], &outline, rows);
    let mut s = String::new();
    // The core is hollow and carries everything else.
    let bore = rect([1., 1.], 0.586);
    let ring = |line: &[Flat], r: f64, z: f64| -> Vec<Point> {
        line.iter().map(|[u, v]| [x + r * u, r * v, z]).collect()
    };
    let core = [
        ring(&outline, 0.069, 0.004),
        ring(&outline, 0.069, 0.226),
        ring(&bore, 0.047, 0.236),
        ring(&bore, 0.047, 0.262),
        ring(&bore, 0.0395, 0.262),
        ring(&bore, 0.0375, 0.2),
        ring(&bore, 0.0375, 0.05),
    ];
    s += &skin(&dark, &core, "");
    if q == Quality::Blockout {
        s += &shell(&white, &[[0.076, 0.], [0.076, 0.2]]);
    } else {
        let c = 0.005;
        s += &shell(&grey, &[[0.068, 0.], [0.074, 0.006], [0.074, 0.026]]);
        for z in [[0.031, 0.112], [0.117, 0.198]] {
            s += &shell(
                &white,
                &[
                    [0.076 - c, z[0]],
                    [0.076, z[0] + c],
                    [0.076, z[1] - c],
                    [0.076 - c, z[1]],
                ],
            );
        }
        s += &shell(&grey, &[[0.072, 0.203], [0.072, 0.218], [0.06, 0.232]]);
        // A steel collar with a thread for the lid.
        let n = q.pick(12, 24, 40);
        let bend = |t: f64, r: f64, z: f64| polar(t, r, z);
        let pot = Pot {
            x,
            sides: n,
            wall: 0.009,
            bend: &bend,
        };
        s += &pot.zone(
            &steel,
            &[
                [0.053, 0.238],
                [0.053, 0.2445],
                [0.0555, 0.2455],
                [0.0555, 0.2485],
                [0.053, 0.2495],
                [0.053, 0.256],
                [0.0555, 0.257],
                [0.0555, 0.26],
                [0.053, 0.261],
                [0.053, 0.276],
                [0.0515, 0.278],
            ],
        );
        // Scale and mark on the front.
        let y = -0.0765;
        s += &hewn(
            q,
            &dark,
            [x - 0.018, y, 0.046],
            [x + 0.018, -0.07, 0.184],
            0.004,
        );
        s += &hewn(
            q,
            &glow,
            [x - 0.0045, y - 0.0014, 0.054],
            [x + 0.0045, -0.074, 0.15],
            0.001,
        );
        for i in 0..q.pick(3, 5, 9) {
            let z = 0.054 + 0.096 * i as f64 / q.pick(2, 4, 8) as f64;
            let l = if i % 2 == 0 { 0.013 } else { 0.0095 };
            s += &block(
                &grey,
                [x + 0.0065, y - 0.001, z - 0.0009],
                [x + l, -0.074, z + 0.0009],
            );
        }
        s += &hewn(
            q,
            &accent,
            [x - 0.011, y - 0.0014, 0.16],
            [x + 0.011, -0.074, 0.174],
            0.002,
        );
    }
    let c = q.pick(0., 0.003, 0.003);
    let one = [1., 1.];
    let handle = [
        ([0.045, 0., 0.205], one),
        ([0.082, 0., 0.205], one),
        ([0.0925, 0., 0.193], one),
        ([0.0925, 0., 0.064], one),
        ([0.082, 0., 0.052], one),
        ([0.045, 0., 0.052], one),
    ];
    s += &sweep(&dark, &rect([0.0065, 0.0125], c), &handle, Y, "");
    if q != Quality::Blockout {
        s += &hewn(
            q,
            &white,
            [0.0895, -0.009, 0.082],
            [0.102, 0.009, 0.176],
            0.003,
        );
    }
    s
}
/// Dark clay with a carved braid, a beast as spout and its tail as handle.
fn jug_nordic(g: &mut Good) -> String {
    let q = g.q;
    let clay = g.own("JugClay", "4a3a30 detail=plain rough=.6 smooth=50");
    let pale = g.own("JugCarve", "b48d5c detail=plain rough=.6 smooth=44");
    let line = smooth(
        &[
            [0.05, 0.],
            [0.054, 0.005],
            [0.066, 0.03],
            [0.078, 0.07],
            [0.08, 0.1],
            [0.076, 0.136],
            [0.062, 0.168],
            [0.05, 0.19],
            [0.047, 0.212],
            [0.052, 0.23],
        ],
        q.pick(1, 1, 2),
    );
    let x = 0.;
    let bend = |t: f64, r: f64, z: f64| polar(t, r, z);
    let pot = Pot {
        x,
        sides: q.pick(12, 16, 40),
        wall: 0.006,
        bend: &bend,
    };
    let mut s = pot.body(&clay, &line, 0.01);
    // Neck and head of the beast rise from the shoulder above the lip.
    let neck = smooth(
        &[
            [-0.056, 0.146, 0.014, 0.016],
            [-0.069, 0.172, 0.0135, 0.0145],
            [-0.071, 0.202, 0.0125, 0.013],
            [-0.064, 0.232, 0.0125, 0.013],
            [-0.0615, 0.254, 0.0135, 0.0135],
        ],
        q.pick(1, 2, 4),
    );
    let rows: Vec<_> = neck
        .iter()
        .map(|[x, z, a, b]| ([*x, 0., *z], [*a, *b]))
        .collect();
    s += &sweep(&clay, &round(q.pick(5, 8, 12)), &rows, Y, "");
    s += &beast(q, &clay, &pale, [-0.0585, 0., 0.262], [-1., 0., 0.], 0.043);
    let tail = [
        [0.062, 0.12],
        [0.082, 0.116],
        [0.0965, 0.14],
        [0.097, 0.178],
        [0.083, 0.21],
        [0.063, 0.222],
        [0.046, 0.216],
    ];
    s += &grip(q, &clay, &tail, [0.0062, 0.0088], 0.35);
    if q == Quality::Blockout {
        return s;
    }
    // The end of the tail curls up above the lip.
    let curl = smooth(
        &[
            [0.07, 0.217, 0.0062],
            [0.074, 0.238, 0.0055],
            [0.088, 0.249, 0.0046],
            [0.099, 0.24, 0.0038],
            [0.096, 0.229, 0.003],
            [0.0885, 0.2315, 0.0022],
        ],
        q.pick(1, 2, 4),
    );
    let rows: Vec<_> = curl.iter().map(|[x, z, r]| ([*x, 0., *z], *r)).collect();
    s += &rod(&pale, &rows, q.pick(4, 6, 8));
    let ring = |z: f64, h: f64| {
        let wall: Vec<_> = part(&line, z, z + h)
            .iter()
            .map(|[r, z]| [r + 0.0016, *z])
            .collect();
        Pot { wall: 0.003, ..pot }.zone(&pale, &wall)
    };
    s += &(ring(0.06, 0.005) + &ring(0.116, 0.005) + &ring(0.2, 0.005));
    let braid = Braid {
        strands: q.pick(3, 2, 3),
        waves: 7,
        half: 0.0185,
        width: 0.0085,
        relief: 0.0018,
        fine: q.pick(4, 5, 10),
    };
    s += &braid.draw(&pale, 1., &|u, v, d| {
        let z = 0.0905 + v;
        let p = polar(u, width(&line, z) + 0.0006 + d, z);
        [p[0] + x, p[1], p[2]]
    });
    s
}
/// Carved ribbons around something, which pass over and under each other.
struct Braid {
    strands: usize,
    waves: usize,
    /// Half the height of the band, then width and relief of one ribbon.
    half: f64,
    width: f64,
    relief: f64,
    /// Steps per wave.
    fine: usize,
}
impl Braid {
    /// `place` takes the way along the band as a share of `length`, across it
    /// and out of the surface. The band ends where it began.
    fn draw(&self, mat: &str, length: f64, place: &dyn Fn(f64, f64, f64) -> Point) -> String {
        let n = self.waves * self.fine;
        let mut s = String::new();
        for k in 0..self.strands {
            let rings: Vec<_> = (0..n)
                .map(|i| {
                    let t = i as f64 / n as f64;
                    let turn = self.waves as f64 * t + k as f64 / self.strands as f64;
                    let (sin, cos) = libm::sincos(TAU * turn);
                    let over = if self.strands == 2 {
                        cos
                    } else {
                        2. * sin * cos
                    };
                    let top = self.relief * (1. + 0.5 * over);
                    [
                        (-0.5, -self.relief),
                        (-0.32, top),
                        (0.32, top),
                        (0.5, -self.relief),
                    ]
                    .map(|(w, d)| place(t * length, self.half * sin + w * self.width, d))
                    .to_vec()
                })
                .collect();
            s += &skin(mat, &rings, LOOP);
        }
        s
    }
}
/// The head of a beast that looks along `dir`, `l` long. `at` is its neck.
fn beast(q: Quality, mat: &str, pale: &str, at: Point, dir: Point, l: f64) -> String {
    let side = cross(Z, dir);
    let p = |x: f64, y: f64, z: f64| go(go(go(at, x * l, dir), y * l, side), z * l, Z);
    let outline = match q {
        Quality::Blockout => rect([1., 1.], 0.),
        Quality::Standard => rect([1., 1.], 0.5),
        Quality::Hero => round(12),
    };
    let sweep = |rows: &[[f64; 4]], n: usize| {
        let rows: Vec<_> = smooth(rows, n)
            .iter()
            .map(|[x, z, h, w]| (p(*x, 0., *z), [h * l, w * l]))
            .collect();
        sweep(mat, &outline, &rows, side, "")
    };
    let n = q.pick(1, 1, 3);
    // Skull and upper jaw with a raised nose, then the lower jaw.
    let mut s = sweep(
        &[
            [-0.36, 0.08, 0.2, 0.2],
            [-0.12, 0.16, 0.3, 0.29],
            [0.16, 0.18, 0.27, 0.27],
            [0.46, 0.12, 0.17, 0.19],
            [0.74, 0.14, 0.14, 0.17],
            [0.92, 0.22, 0.12, 0.13],
            [1., 0.3, 0.05, 0.06],
        ],
        n,
    );
    s += &sweep(
        &[
            [-0.1, -0.02, 0.16, 0.2],
            [0.24, -0.14, 0.09, 0.16],
            [0.56, -0.2, 0.06, 0.13],
            [0.76, -0.15, 0.03, 0.08],
        ],
        n,
    );
    if q == Quality::Blockout {
        return s;
    }
    for y in [-1., 1.] {
        // Ears that lie back, round eyes and fangs.
        let ear = [
            (p(-0.06, 0.18 * y, 0.34), 0.085 * l),
            (p(-0.3, 0.26 * y, 0.5), 0.06 * l),
            (p(-0.52, 0.25 * y, 0.56), 0.012 * l),
        ];
        s += &rod(pale, &ear, q.pick(4, 5, 7));
        s += &stud(
            pale,
            p(0.2, 0.235 * y, 0.26),
            unit(go(go(go([0.; 3], 0.2, dir), y, side), 0.3, Z)),
            0.085 * l,
            q.pick(4, 6, 10),
        );
        let fang = [
            (p(0.6, 0.12 * y, 0.08), 0.035 * l),
            (p(0.63, 0.13 * y, -0.1), 0.006 * l),
        ];
        s += &rod(pale, &fang, q.pick(3, 4, 6));
    }
    s
}
/// A vessel of black glass with a broken rim, held by claws of bone.
fn jug_underworld(g: &mut Good) -> String {
    let q = g.q;
    let glass = g.own(
        "JugShard",
        "26222e detail=stone frequency=9 contrast=.5 bump=.05 rough=.16 smooth=12",
    );
    let (bone, thorn, glow) = (g.mat("Frame"), g.mat("Wood"), g.mat("Glow"));
    let x = -0.018;
    let n = 9;
    let line = [
        [0.036, 0.012],
        [0.062, 0.05],
        [0.0815, 0.106],
        [0.07, 0.156],
        [0.045, 0.2],
        [0.043, 0.228],
        [0.056, 0.268],
    ];
    let bend = |t: f64, r: f64, z: f64| {
        // Facets that turn from row to row, and a rim of splinters.
        let i = (t * n as f64).round();
        let shift = 0.5 / n as f64 * ((z / 0.045).rem_euclid(2.) - 1.).abs();
        let k = ease(0.225, 0.262, z);
        let tip = [0.4, -0.7, 0.9, -0.5, 1.2, 0.8, -0.8, 0.5, -0.6][i as usize % 9];
        let r = r * (1. + 0.03 * wave(i * 0.37 + z * 9.));
        polar(t + shift, r + 0.004 * k * tip, z + 0.013 * k * tip)
    };
    let pot = Pot {
        x,
        sides: n,
        wall: 0.01,
        bend: &bend,
    };
    let mut s = pot.body(&glass, &line, 0.03);
    // Cold brew inside.
    let level: Vec<_> = pot.ring(width(&line, 0.224) - 0.006, 0.224);
    let below: Vec<_> = pot.ring(width(&line, 0.224) - 0.006, 0.215);
    s += &skin(&glow, &[below, level], "");
    let sides = q.pick(4, 5, 8);
    let fine = q.pick(1, 2, 4);
    // Toes on the floor, talons up the wall.
    let claws = q.pick(3, 4, 5);
    for i in 0..claws {
        let t = (i as f64 + 0.5) / claws as f64;
        let at = |[r, z, w]: Point| {
            let p = polar(t, r, z);
            ([p[0] + x, p[1], p[2]], w)
        };
        let rows: Vec<_> = smooth(
            &[
                [0.077, 0.003, 0.0012],
                [0.064, 0.0065, 0.0055],
                [0.054, 0.0135, 0.0078],
                [0.0525, 0.0255, 0.009],
                [0.059, 0.042, 0.0095],
                [0.073, 0.062, 0.0085],
                [0.084, 0.1, 0.0066],
                [0.079, 0.132, 0.004],
                [0.068, 0.158, 0.001],
            ],
            fine,
        )
        .into_iter()
        .map(at)
        .collect();
        s += &rod(&bone, &rows, sides);
    }
    s += &stack(
        &bone,
        [x, 0., 0.],
        &round(q.pick(6, 10, 16)),
        &[[0.048, 0.], [0.052, 0.006], [0.04, 0.018]],
    );
    // The handle is one great thorn with barbs.
    let path = smooth(
        &[
            [0.05, 0.086, 0.0085],
            [0.076, 0.094, 0.0085],
            [0.0945, 0.13, 0.0078],
            [0.09, 0.18, 0.007],
            [0.066, 0.222, 0.0062],
            [0.034, 0.234, 0.0056],
        ],
        q.pick(1, 2, 4),
    );
    let rows: Vec<_> = path.iter().map(|[x, z, r]| ([*x, 0., *z], *r)).collect();
    s += &rod(&thorn, &rows, sides);
    if q != Quality::Blockout {
        for (k, l) in [(0.36, 0.02), (0.56, 0.026), (0.78, 0.022)] {
            let i = (k * (path.len() - 1) as f64) as usize;
            let [px, pz, r] = path[i];
            let [qx, qz, _] = path[i + 1];
            let d = unit([qx - px, 0., qz - pz]);
            let out = [d[2], 0., -d[0]];
            let tip = go(go([px, 0., pz], 0.42 * l, out), 0.9 * l, d);
            s += &rod(
                &thorn,
                &[([px, 0., pz], 0.7 * r), (tip, 0.0008)],
                q.pick(3, 4, 6),
            );
        }
    }
    s
}

/// A candle on a holder: foot and radius, then the height of the whole thing.
/// The wax glows a little below the flame.
fn wax(g: &mut Good, mat: &str, at: Point, r: f64, top: f64) -> String {
    let q = g.q;
    let warm = g.own("CandleWarm", "f2d6a0 glow=.2,.095,.03 rough=.5 smooth=60");
    let sides = q.pick(6, 12, 20);
    let outline = round(sides);
    // Flame and wick take the last part of the height.
    let flame = 0.05;
    let rim = top - flame - 0.006;
    let h = rim - at[2];
    if q == Quality::Blockout {
        return stack(mat, at, &outline, &[[r, 0.], [r, h]])
            + &fire(g, [at[0], at[1], rim - 0.002], top - rim + 0.002);
    }
    // The rim melts down to one side.
    let ring = |r: f64, z: f64, sink: f64| -> Vec<Point> {
        outline
            .iter()
            .map(|[x, y]| {
                let low = sink * (0.5 + 0.35 * x - 0.35 * y);
                [at[0] + r * x, at[1] + r * y, at[2] + z - low]
            })
            .collect()
    };
    let glow = (0.3 * h).min(0.022);
    let mut s = skin(
        mat,
        &[
            ring(1.03 * r, 0., 0.),
            ring(r, 0.12 * h, 0.),
            ring(r, h - glow, 0.004),
        ],
        "",
    );
    s += &skin(
        &warm,
        &[
            ring(r, h - glow, 0.004),
            ring(0.99 * r, h - 0.003, 0.004),
            ring(0.9 * r, h, 0.004),
            ring(0.72 * r, h - 0.001, 0.004),
            ring(0.4 * r, h - 0.005, 0.),
        ],
        "",
    );
    // Wax that ran down and set.
    for i in 0..q.pick(0, 3, 6) {
        let t = i as f64 / q.pick(1, 3, 6) as f64 + g.rng.between(-0.06, 0.06);
        let l = h * g.rng.between(0.25, 0.8);
        let k = 0.17 * r * g.rng.between(0.8, 1.25);
        let on = |f: f64, w: f64| {
            let p = polar(t, 0.98 * r, h - 0.004 - f * l);
            ([at[0] + p[0], at[1] + p[1], at[2] + p[2]], w * k)
        };
        let line = [
            on(0., 0.9),
            on(0.45, 0.75),
            on(0.85, 0.9),
            on(0.95, 1.35),
            on(1.05, 0.4),
        ];
        s += &rod(mat, &line, q.pick(4, 5, 7));
    }
    s + &fire(g, [at[0], at[1], rim - 0.006], top - rim + 0.006)
}
/// A slender flame above its wick, `h` from the foot of the wick to the tip.
fn fire(g: &mut Good, at: Point, h: f64) -> String {
    let q = g.q;
    let wick = g.own("CandleWick", "1c1613 rough=.95");
    let foot = q.pick(0., 0.16, 0.16) * h;
    let r = (0.15 * h).min(0.0225);
    let lean = |f: f64| [at[0] + 0.05 * h * f * f, at[1] - 0.03 * h * f * f];
    let mut s = String::new();
    if q != Quality::Blockout {
        let [x, y] = lean(0.45);
        s += &rod(
            &wick,
            &[(at, 0.026 * h), ([x, y, at[2] + 0.34 * h], 0.02 * h)],
            q.pick(3, 4, 6),
        );
    }
    let rows: &[Flat] = q.pick(
        &[[0.4, 0.], [1., 0.3], [0.08, 1.]],
        &[
            [0.3, 0.],
            [0.86, 0.13],
            [1., 0.29],
            [0.72, 0.54],
            [0.33, 0.8],
            [0.05, 1.],
        ],
        &[
            [0.25, 0.],
            [0.7, 0.06],
            [0.95, 0.17],
            [1., 0.3],
            [0.88, 0.44],
            [0.64, 0.6],
            [0.38, 0.76],
            [0.17, 0.9],
            [0.04, 1.],
        ],
    );
    let outline = round(q.pick(5, 7, 12));
    let rings: Vec<_> = rows
        .iter()
        .map(|[w, f]| {
            let [x, y] = lean(*f);
            let z = at[2] + foot + (h - foot) * f;
            outline
                .iter()
                .map(|[u, v]| [x + r * w * u, y + 0.86 * r * w * v, z])
                .collect()
        })
        .collect();
    s += &skin(&g.mat("Glow"), &rings, "");
    s
}
/// Beeswax or tallow of this style.
fn tallow(g: &mut Good, color: &str) -> String {
    g.own(
        "CandleWax",
        &format!("{color} detail=stone frequency=14 contrast=.12 bump=.01 rough=.42 smooth=60"),
    )
}

pub(super) fn candle(g: &mut Good) {
    let s = match g.style {
        "castle" => candle_castle(g),
        "temple" => candle_temple(g),
        "industrial" => candle_industrial(g),
        "timber" => candle_timber(g),
        "elven" => candle_elven(g),
        "dwarven" => candle_dwarven(g),
        "desert" => candle_desert(g),
        "station" => candle_station(g),
        "nordic" => candle_nordic(g),
        "underworld" => candle_underworld(g),
        _ => candle_stone(g),
    };
    g.add(&s);
    // The flame lights its surroundings. Tubes and crystals do not flicker.
    let (color, flicker) = match g.style {
        "station" | "industrial" => ("dbe8ff", ""),
        "underworld" => ("6dffb8", " flicker=.1"),
        "elven" => ("ffe9a8", ""),
        _ => ("ffc070", " flicker=.2"),
    };
    g.add(&format!(
        "  glow 0,0,.25 power=.4 range=3 color={color}{flicker}"
    ));
}
/// A turned stick on a broad foot with a saucer for the wax.
fn candle_stone(g: &mut Good) -> String {
    let q = g.q;
    let (wood, dark) = (g.mat("Wood"), g.mat("Frame"));
    let tallow = tallow(g, "e2d3ae");
    let line = [
        [0.068, 0.],
        [0.07, 0.006],
        [0.066, 0.014],
        [0.042, 0.021],
        [0.02, 0.031],
        [0.0145, 0.042],
        [0.022, 0.05],
        [0.024, 0.056],
        [0.017, 0.064],
        [0.0125, 0.078],
        [0.0155, 0.1],
        [0.021, 0.112],
        [0.0155, 0.12],
        [0.02, 0.127],
    ];
    let plain = [[0.068, 0.], [0.066, 0.014], [0.018, 0.034], [0.018, 0.127]];
    let sides = q.pick(8, 16, 28);
    let mut s = stack(
        &wood,
        [0.; 3],
        &round(sides),
        q.pick(&plain[..], &line, &line),
    );
    let bend = |t: f64, r: f64, z: f64| polar(t, r, z);
    let dish = Pot {
        x: 0.,
        sides,
        wall: 0.0045,
        bend: &bend,
    };
    let rim = [[0.018, 0.122], [0.036, 0.126], [0.044, 0.138]];
    s += &dish.body(&dark, &rim, 0.129);
    if q != Quality::Blockout {
        // A collar holds the candle.
        s += &stack(
            &dark,
            [0., 0., 0.127],
            &round(sides),
            &[[0.021, 0.], [0.019, 0.012], [0.017, 0.013]],
        );
    }
    s + &wax(g, &tallow, [0., 0., 0.1285], 0.0145, 0.3)
}
/// Wrought iron: three feet, a twisted stem and a pan with a toothed rim.
fn candle_castle(g: &mut Good) -> String {
    let q = g.q;
    let iron = g.mat("Metal");
    let tallow = tallow(g, "dcc898");
    let mut s = String::new();
    let feet = smooth(
        &[
            [0.004, 0.062],
            [0.022, 0.056],
            [0.042, 0.03],
            [0.054, 0.0075],
            [0.066, 0.0042],
            [0.0705, 0.012],
        ],
        q.pick(1, 2, 4),
    );
    for i in 0..4 {
        let t = i as f64 / 4.;
        let n = (feet.len() - 1) as f64;
        let rows: Vec<_> = feet
            .iter()
            .enumerate()
            .map(|(i, [r, z])| {
                let k = 1. - 0.45 * i as f64 / n;
                (polar(t, *r, *z), [0.0045 * k, 0.0065 * k + 0.001])
            })
            .collect();
        let up = polar(t + 0.25, 1., 0.);
        s += &sweep(&iron, &rect([1., 1.], q.pick(0., 0.4, 0.4)), &rows, up, "");
    }
    // A square bar, twisted while it was hot.
    let steps = q.pick(1, 8, 20);
    let turns = if q == Quality::Blockout { 0. } else { 1. };
    let rows: Vec<_> = (0..=steps)
        .map(|i| {
            let f = i as f64 / steps as f64;
            [0.0075, mix(0.05, 0.142, f), turns * f]
        })
        .collect();
    s += &coil(
        &iron,
        [0.; 3],
        &rect([1., 1.], q.pick(0., 0.25, 0.25)),
        &rows,
    );
    let sides = q.pick(8, 16, 32);
    let bend = |t: f64, r: f64, z: f64| {
        // Every second pair of corners stands up as a tooth.
        let tooth = ease(
            0.15,
            0.4,
            wave(8. * t - 0.0625).abs() * wave(8. * t - 0.0625).signum(),
        );
        polar(
            t,
            r,
            z + if q == Quality::Blockout {
                0.
            } else {
                0.007 * tooth * ease(0.15, 0.156, z)
            },
        )
    };
    let pan = Pot {
        x: 0.,
        sides,
        wall: 0.003,
        bend: &bend,
    };
    s += &pan.body(
        &iron,
        &[
            [0.012, 0.136],
            [0.045, 0.14],
            [0.052, 0.148],
            [0.0535, 0.158],
        ],
        0.1435,
    );
    if q != Quality::Blockout {
        for (z, r) in [(0.054, 0.0125), (0.13, 0.0115)] {
            let k = 0.0045;
            s += &stack(
                &iron,
                [0., 0., z],
                &round(q.pick(6, 10, 16)),
                &[[r - k, -k], [r, 0.], [r - k, k]],
            );
        }
        s += &stack(
            &iron,
            [0., 0., 0.142],
            &round(q.pick(6, 12, 20)),
            &[[0.0215, 0.], [0.0215, 0.014], [0.0195, 0.0155]],
        );
    }
    s + &wax(g, &tallow, [0., 0., 0.1435], 0.0185, 0.3)
}
/// A small fluted column between bronze mouldings, with a bronze dish.
fn candle_temple(g: &mut Good) -> String {
    let q = g.q;
    let (marble, bronze) = (g.mat("Frame"), g.mat("Metal"));
    let tallow = tallow(g, "f1e6cc");
    let plate = rect([1., 1.], q.pick(0., 0.06, 0.06));
    let mut s = stack(
        &marble,
        [0.; 3],
        &plate,
        &[[0.069, 0.], [0.069, 0.014], [0.066, 0.017]],
    );
    let sides = q.pick(8, 16, 28);
    let ring = |mat: &str, rows: &[Flat]| stack(mat, [0.; 3], &round(sides), rows);
    if q == Quality::Blockout {
        s += &ring(
            &marble,
            &[[0.05, 0.016], [0.034, 0.04], [0.03, 0.165], [0.052, 0.186]],
        );
        return s + &wax(g, &tallow, [0., 0., 0.18], 0.018, 0.3);
    }
    s += &ring(
        &bronze,
        &[
            [0.056, 0.016],
            [0.058, 0.0205],
            [0.056, 0.025],
            [0.046, 0.0275],
            [0.045, 0.031],
            [0.049, 0.0345],
            [0.047, 0.0385],
            [0.036, 0.04],
        ],
    );
    // Flutes with sharp ridges between them.
    let n = q.pick(8, 12, 16);
    let fine = q.pick(2, 2, 4);
    let shaft: Vec<_> = [
        [0.034, 0.036, 0.],
        [0.0365, 0.039, 1.],
        [0.0345, 0.075, 1.],
        [0.0305, 0.151, 1.],
        [0.027, 0.154, 0.],
    ]
    .iter()
    .map(|[r, z, k]| {
        (0..n * fine)
            .map(|i| {
                let f = i as f64 / fine as f64;
                let cut = 0.13 * k * libm::sin(0.5 * TAU * f.fract()).max(0.).sqrt();
                polar(f / n as f64, r * (1. - cut), *z)
            })
            .collect()
    })
    .collect();
    s += &skin(&marble, &shaft, "");
    s += &ring(
        &bronze,
        &[[0.028, 0.15], [0.034, 0.153], [0.034, 0.157], [0.03, 0.16]],
    );
    let bend = |t: f64, r: f64, z: f64| {
        let k = ease(0.17, 0.186, z);
        polar(t, r * (1. + 0.035 * k * libm::cos(TAU * 8. * t)), z)
    };
    let dish = Pot {
        x: 0.,
        sides: q.pick(8, 24, 40),
        wall: 0.004,
        bend: &bend,
    };
    s += &dish.body(
        &bronze,
        &[
            [0.026, 0.158],
            [0.044, 0.166],
            [0.055, 0.177],
            [0.0585, 0.187],
        ],
        0.172,
    );
    s += &stack(
        &bronze,
        [0., 0., 0.17],
        &round(sides),
        &[[0.024, 0.], [0.0225, 0.016], [0.02, 0.018]],
    );
    s + &wax(g, &tallow, [0., 0., 0.174], 0.018, 0.3)
}
/// A bulb behind bars on a cast foot with a switch.
fn candle_industrial(g: &mut Good) -> String {
    let q = g.q;
    let (paint, steel, glow) = (g.mat("Frame"), g.mat("Metal"), g.mat("Glow"));
    let black = g.own(
        "CandleSocket",
        "1d1f21 detail=oxide frequency=9 contrast=.2 bump=.02 rough=.6",
    );
    let sides = q.pick(8, 18, 32);
    let ring = |mat: &str, n: usize, rows: &[Flat]| stack(mat, [0.; 3], &round(n), rows);
    let mut s = ring(
        &paint,
        sides,
        &[
            [0.07, 0.],
            [0.07, 0.012],
            [0.066, 0.018],
            [0.05, 0.024],
            [0.046, 0.05],
            [0.042, 0.055],
        ],
    );
    s += &ring(
        &black,
        sides,
        &[
            [0.036, 0.05],
            [0.036, 0.07],
            [0.03, 0.074],
            [0.021, 0.078],
            [0.019, 0.1],
            [0.015, 0.103],
        ],
    );
    // The glowing bulb is long and slender.
    let bulb = [
        [0.0125, 0.1],
        [0.0145, 0.112],
        [0.0205, 0.132],
        [0.0235, 0.156],
        [0.0225, 0.18],
        [0.016, 0.2],
        [0.006, 0.21],
        [0.0015, 0.215],
    ];
    let rows = if q == Quality::Blockout {
        bulb.iter().step_by(3).copied().collect()
    } else {
        bulb.to_vec()
    };
    s += &ring(&glow, q.pick(6, 10, 18), &rows);
    // Bars of the cage, then the rings around them and the hood.
    let n = q.pick(4, 6, 8);
    let path = [
        [0.0405, 0.05],
        [0.046, 0.08],
        [0.0465, 0.15],
        [0.0455, 0.21],
        [0.041, 0.236],
    ];
    let path = smooth(&path, q.pick(1, 1, 3));
    for i in 0..n {
        let t = i as f64 / n as f64;
        let rows: Vec<_> = path
            .iter()
            .map(|[r, z]| (polar(t, *r, *z), 0.0024))
            .collect();
        s += &rod(&steel, &rows, q.pick(3, 5, 7));
    }
    let hoop = |r: f64, z: f64, k: f64| {
        let n = sides;
        let rows: Vec<_> = (0..n)
            .map(|i| (polar(i as f64 / n as f64, r, z), [k, k]))
            .collect();
        sweep(&steel, &round(q.pick(3, 5, 7)), &rows, Z, LOOP)
    };
    if q != Quality::Blockout {
        s += &(hoop(0.0465, 0.112, 0.0025) + &hoop(0.0463, 0.17, 0.0025));
        s += &hoop(0.0475, 0.053, 0.0032);
    }
    s += &ring(
        &paint,
        sides,
        &[
            [0.05, 0.226],
            [0.052, 0.229],
            [0.05, 0.238],
            [0.036, 0.253],
            [0.016, 0.262],
            [0.012, 0.268],
            [0.006, 0.27],
        ],
    );
    let hook = smooth(
        &[
            [0., 0.262],
            [0.001, 0.276],
            [0.012, 0.283],
            [0.013, 0.294],
            [0., 0.2985],
            [-0.013, 0.294],
            [-0.013, 0.284],
        ],
        q.pick(1, 2, 3),
    );
    let rows: Vec<_> = hook.iter().map(|[x, z]| ([*x, 0., *z], 0.0028)).collect();
    s += &rod(&steel, &rows, q.pick(3, 5, 7));
    if q != Quality::Blockout {
        // Rotary switch in front, a gland for the cable at the back.
        let y = |y: f64, r: f64| ([0., y, 0.036], [r, r]);
        s += &sweep(
            &black,
            &round(q.pick(6, 8, 14)),
            &[y(-0.04, 0.0095), y(-0.054, 0.0095), y(-0.056, 0.008)],
            Z,
            "",
        );
        s += &hewn(
            q,
            &steel,
            [-0.0022, -0.0605, 0.0285],
            [0.0022, -0.054, 0.0435],
            0.0008,
        );
        s += &sweep(
            &black,
            &round(q.pick(6, 6, 10)),
            &[y(0.04, 0.008), y(0.058, 0.008), y(0.062, 0.005)],
            Z,
            "",
        );
        for i in 0..4 {
            let p = polar((i as f64 + 0.5) / 4., 0.058, 0.0205);
            s += &stud(
                &steel,
                p,
                unit([0.3 * p[0] / 0.058, 0.3 * p[1] / 0.058, 1.]),
                0.0042,
                6,
            );
        }
    }
    s
}
/// A little frame with posts, pegged rails and a shingled roof.
fn candle_timber(g: &mut Good) -> String {
    let q = g.q;
    let (wood, board, dark, iron) = (
        g.mat("Wood"),
        g.mat("Board"),
        g.mat("Frame"),
        g.mat("Metal"),
    );
    let tallow = tallow(g, "e6d5a8");
    let c = q.pick(0., 0.0015, 0.0018);
    let mut s = hewn(
        q,
        &board,
        [-0.066, -0.066, 0.006],
        [0.066, 0.066, 0.02],
        0.003,
    );
    let a = 0.05;
    for (x, y) in [(-a, -a), (a, -a), (a, a), (-a, a)] {
        s += &hewn(
            q,
            &dark,
            [x - 0.0075, y - 0.0075, 0.],
            [x + 0.0075, y + 0.0075, 0.214],
            c,
        );
    }
    // Rails lie in notches and stand out a little at the ends.
    let over = 0.0685;
    for side in [-a, a] {
        let y = [side - 0.0058, side + 0.0058];
        s += &hewn(q, &wood, [-over, y[0], 0.19], [over, y[1], 0.204], c);
        s += &hewn(q, &wood, [y[0], -over, 0.183], [y[1], over, 0.197], c);
        if q != Quality::Blockout {
            s += &hewn(
                q,
                &wood,
                [-a, y[0] + 0.002, 0.02],
                [a, y[1] - 0.002, 0.034],
                c,
            );
            s += &hewn(
                q,
                &wood,
                [y[0] + 0.002, -a, 0.02],
                [y[1] - 0.002, a, 0.034],
                c,
            );
            for x in [-a, a] {
                for d in [-1., 1.] {
                    let p = [x, side + d * 0.0072 * side.signum() * side.signum(), 0.176];
                    if d * side > 0. {
                        s += &stud(&wood, p, [0., d, 0.], 0.0034, q.pick(4, 4, 6));
                    }
                }
            }
        }
    }
    // Two slopes of shingles, each course over the one below.
    let rows = q.pick(1, 3, 4);
    let (ridge, eave, half) = (0.262, 0.2, 0.07);
    for side in [-1., 1.] {
        for i in 0..rows {
            let at = |f: f64| [half * f, mix(ridge, eave, f)];
            let [p, r] = [
                at(i as f64 / rows as f64),
                at((i as f64 + 1.12) / rows as f64),
            ];
            let [u, v] = [0.0035, 0.0072].map(|k| k * if rows > 1 { 1. } else { 1.4 });
            let line = [
                [p[0], p[1]],
                [r[0], r[1] + 0.002],
                [r[0], r[1] + v],
                [p[0], p[1] + u],
            ];
            let ring = |y: f64| line.map(|[x, z]| [side * x, y, z]).to_vec();
            let out = 0.069 - 0.0006 * i as f64;
            s += &skin(&board, &[ring(-out), ring(out)], "");
        }
    }
    for y in [-a, a] {
        let line = [[-0.055, 0.2], [0.055, 0.2], [0., 0.252]];
        let ring = |y: f64| line.map(|[x, z]| [x, y, z]).to_vec();
        s += &skin(&dark, &[ring(y - 0.004), ring(y + 0.004)], "");
    }
    s += &hewn(
        q,
        &dark,
        [-0.0065, -0.0705, 0.257],
        [0.0065, 0.0705, 0.27],
        c,
    );
    let n = q.pick(6, 10, 18);
    let rows: Vec<_> = (0..n)
        .map(|i| {
            let [x, z, _] = polar(i as f64 / n as f64, 0.0145, 0.);
            ([x, 0., 0.2805 + z], [0.0022, 0.0022])
        })
        .collect();
    s += &sweep(&iron, &round(q.pick(3, 5, 7)), &rows, Y, LOOP);
    if q != Quality::Blockout {
        s += &stack(
            &iron,
            [0., 0., 0.019],
            &round(q.pick(6, 12, 20)),
            &[[0.03, 0.], [0.032, 0.0045], [0.02, 0.0035]],
        );
    }
    s + &wax(g, &tallow, [0., 0., 0.02], 0.0165, 0.168)
}
/// A stem that grows out of leaves and bends over a glowing seed.
fn candle_elven(g: &mut Good) -> String {
    let q = g.q;
    let (pale, gold, glow) = (g.mat("Frame"), g.mat("Metal"), g.mat("Glow"));
    let green = g.own(
        "CandleLeaf",
        "7d9469 detail=foliage frequency=12 contrast=.26 bump=.03 rough=.6 smooth=60",
    );
    let sides = q.pick(5, 7, 11);
    // The foot spreads like roots.
    let bend = |t: f64, k: f64| 1. + k * libm::cos(TAU * 5. * t);
    let n = q.pick(10, 20, 40);
    let foot = |r: f64, z: f64, k: f64| -> Vec<Point> {
        (0..n)
            .map(|i| {
                let t = i as f64 / n as f64;
                polar(t, r * bend(t, k), z)
            })
            .map(|p| [p[0] + 0.004, p[1], p[2]])
            .collect()
    };
    let mut s = skin(
        &pale,
        &[
            foot(0.05, 0., 0.),
            foot(0.052, 0.003, q.pick(0.24, 0.2, 0.2)),
            foot(0.038, 0.01, 0.2),
            foot(0.02, 0.022, 0.12),
            foot(0.011, 0.042, 0.),
            foot(0.008, 0.06, 0.),
        ],
        "",
    );
    let stem = smooth(
        &[
            [0.004, 0.05, 0.0085],
            [0.018, 0.09, 0.0068],
            [0.044, 0.142, 0.0058],
            [0.053, 0.2, 0.0052],
            [0.04, 0.256, 0.0047],
            [0.008, 0.286, 0.0041],
            [-0.022, 0.274, 0.0036],
            [-0.0285, 0.247, 0.0032],
        ],
        q.pick(1, 2, 4),
    );
    let rows: Vec<_> = stem.iter().map(|[x, z, r]| ([*x, 0., *z], *r)).collect();
    s += &rod(&pale, &rows, sides);
    // The seed hangs in its open husk.
    let seed = [-0.0285, 0., 0.];
    let rows = [
        [0.002, 0.249],
        [0.0045, 0.239],
        [0.0125, 0.228],
        [0.0195, 0.2],
        [0.0205, 0.18],
        [0.0155, 0.152],
        [0.0065, 0.128],
        [0.001, 0.116],
    ];
    let rows: Vec<_> = if q == Quality::Blockout {
        rows.iter().step_by(3).copied().collect()
    } else {
        smooth(&rows, q.pick(1, 1, 2))
    };
    s += &stack(&glow, seed, &round(q.pick(6, 10, 18)), &rows);
    let petals = q.pick(3, 4, 5);
    for i in 0..petals {
        let t = i as f64 / petals as f64 + 0.1;
        let line = [
            [0.003, 0.25],
            [0.014, 0.236],
            [0.0235, 0.205],
            [0.0255, 0.175],
            [0.03, 0.15],
            [0.037, 0.137],
        ];
        let line = smooth(&line, q.pick(1, 1, 2));
        s += &petal(&gold, seed, t, &line, 0.011, 0.0016);
    }
    if q == Quality::Blockout {
        return s;
    }
    // A tendril that rests on the stem, and leaves at its foot.
    let curl = smooth(
        &[
            [0.05, 0.178, 0.0032],
            [0.0345, 0.196, 0.0028],
            [0.013, 0.19, 0.0024],
            [0.007, 0.171, 0.002],
            [0.018, 0.159, 0.0017],
            [0.0265, 0.168, 0.0014],
            [0.021, 0.1765, 0.001],
        ],
        q.pick(1, 2, 4),
    );
    let rows: Vec<_> = curl.iter().map(|[x, z, r]| ([*x, 0.002, *z], *r)).collect();
    s += &rod(&gold, &rows, q.pick(3, 5, 7));
    for (t, l, up) in [
        (0.22, 0.064, 0.8),
        (0.46, 0.062, 0.8),
        (0.72, 0.064, 0.75),
        (0.94, 0.05, 0.9),
    ] {
        let out = polar(t, 1., 0.);
        let d = unit([out[0], out[1], up]);
        let back = unit([out[0], out[1], -1. / up]);
        let a = go([0.004, 0., 0.018], 0.012, out);
        s += &leaf(q, &green, a, [d, back], [l, 0.024, 0.32]);
    }
    s += &leaf(
        q,
        &green,
        [0.052, 0., 0.206],
        [unit([0.42, -0.2, 1.]), unit([1., 0., -0.42])],
        [0.046, 0.019, 0.1],
    );
    s + &leaf(
        q,
        &green,
        [0.026, 0., 0.108],
        [unit([-0.7, 0.3, 1.]), unit([-1., 0., -0.6])],
        [0.04, 0.018, 0.25],
    )
}
/// A leaf that follows a line of radius and height at one turn around `at`,
/// `w` wide in the middle.
fn petal(mat: &str, at: Point, t: f64, line: &[Flat], w: f64, thick: f64) -> String {
    let n = line.len() - 1;
    let side = polar(t + 0.25, 1., 0.);
    let rings: Vec<_> = line
        .iter()
        .enumerate()
        .map(|(i, [r, z])| {
            let f = i as f64 / n as f64;
            let half = w * (0.24 + 3. * f * (1. - f)) * (1. - 0.88 * f * f * f * f);
            let (a, b) = (line[i.max(1) - 1], line[(i + 1).min(n)]);
            let [dr, dz] = [b[0] - a[0], b[1] - a[1]];
            let l = (dr * dr + dz * dz).sqrt();
            let turn = if at[2] + b[1] > a[1] { 1. } else { -1. };
            let out = polar(t, turn * dz / l, -turn * dr / l);
            let p = polar(t, *r, *z);
            let mid = [at[0] + p[0], at[1] + p[1], at[2] + p[2]];
            // The sides lie back around the round body.
            let sag = half * half / (2. * r.max(0.012));
            [(0., -1.), (-1., -0.5), (0., 1.), (1., -0.5)]
                .map(|(u, v)| {
                    let back = if u == 0. { 0. } else { -sag };
                    go(
                        go(mid, u * half, side),
                        v * thick * (1. - 0.6 * f) + back,
                        out,
                    )
                })
                .to_vec()
        })
        .collect();
    skin(mat, &rings, "")
}
/// A stepped block with bronze corners and a candle as thick as an arm.
fn candle_dwarven(g: &mut Good) -> String {
    let q = g.q;
    let (stone, bronze) = (g.mat("Frame"), g.mat("Metal"));
    let tallow = tallow(g, "d9b878");
    let inlay = g.own(
        "CandleInlay",
        "a8431f detail=oxide frequency=20 contrast=.4 bump=.03 rough=.4 smooth=20",
    );
    let outline = rect([1., 1.], 0.3);
    let c = q.pick(0.0005, 0.003, 0.003);
    let tier = |mat: &str, r: f64, z: Flat| {
        stack(
            mat,
            [0.; 3],
            &outline,
            &[[r - c, z[0]], [r, z[0] + c], [r, z[1] - c], [r - c, z[1]]],
        )
    };
    let mut s = tier(&stone, 0.07, [0., 0.022]);
    s += &tier(&stone, 0.058, [0.02, 0.036]);
    s += &tier(&stone, 0.044, [0.034, 0.1]);
    s += &tier(&stone, 0.054, [0.098, 0.112]);
    s += &tier(&stone, 0.064, [0.11, 0.128]);
    s += &tier(&bronze, 0.0475, [0.04, 0.05]);
    s += &tier(&bronze, 0.0475, [0.084, 0.094]);
    if q != Quality::Blockout {
        s += &tier(&bronze, 0.036, [0.126, 0.136]);
        for i in 0..4 {
            let out = [[0., -1., 0.], [1., 0., 0.], [0., 1., 0.], [-1., 0., 0.]][i];
            let along = cross(Z, out);
            let gem = |mat: &str, a: f64, h: f64, d: f64| {
                let ring = |k: f64, d: f64| {
                    [[0., -h], [a, 0.], [0., h], [-a, 0.]]
                        .map(|[u, v]| go(go(go([0., 0., 0.067], u * k, along), v * k, Z), d, out))
                        .to_vec()
                };
                skin(
                    mat,
                    &[ring(1., 0.042), ring(1., d - 0.001), ring(0.86, d)],
                    "",
                )
            };
            s += &(gem(&bronze, 0.022, 0.0155, 0.0465) + &gem(&inlay, 0.013, 0.009, 0.0478));
            for k in [-0.024, 0.024] {
                for z in [0.045, 0.089] {
                    s += &stud(
                        &bronze,
                        go(go([0., 0., z], 0.0475, out), k, along),
                        out,
                        0.0028,
                        q.pick(4, 4, 8),
                    );
                }
            }
            // Clasps over the corners of the top.
            let t = (i as f64 + 0.5) / 4.;
            let side = polar(t + 0.25, 1., 0.);
            let hook = [
                [0.07, 0.106],
                [0.0825, 0.112],
                [0.0825, 0.13],
                [0.067, 0.1335],
                [0.05, 0.1335],
            ];
            let rows: Vec<_> = hook
                .iter()
                .map(|[r, z]| (polar(t, r - 0.0045, *z), [1., 1.]))
                .collect();
            s += &sweep(
                &bronze,
                &rect([0.0022, 0.0095], q.pick(0., 0., 0.0008)),
                &rows,
                side,
                "",
            );
        }
    }
    s + &wax(g, &tallow, [0., 0., 0.128], 0.026, 0.3)
}
/// A pierced lantern of brass with eight arches below an onion dome.
fn candle_desert(g: &mut Good) -> String {
    let q = g.q;
    let brass = g.mat("Metal");
    let blue = g.own(
        "CandleEnamel",
        "1f7f9c detail=stone frequency=22 contrast=.2 bump=.01 rough=.22 smooth=40",
    );
    let tallow = tallow(g, "ead9b4");
    let ring = |mat: &str, rows: &[Flat]| stack(mat, [0.; 3], &round(8), rows);
    let mut s = ring(
        &brass,
        &[
            [0.066, 0.],
            [0.073, 0.004],
            [0.073, 0.012],
            [0.062, 0.018],
            [0.058, 0.03],
            [0.065, 0.036],
            [0.065, 0.042],
        ],
    );
    s += &ring(
        &brass,
        &[
            [0.0655, 0.152],
            [0.072, 0.158],
            [0.072, 0.166],
            [0.062, 0.172],
        ],
    );
    let r = 0.0655;
    let posts = 8;
    for i in 0..posts {
        let p = polar((i as f64 + 0.5) / posts as f64, r, 0.);
        let line = [0.04, 0.154].map(|z| ([p[0], p[1], z], q.pick(0.007, 0.0042, 0.0042)));
        s += &rod(&brass, &line, q.pick(4, 5, 8));
    }
    if q != Quality::Blockout {
        s += &ring(&blue, &[[0.0605, 0.0205], [0.0605, 0.0275]]);
        // Every side is a plate with an arch, so that the light shows through.
        let (c, h) = libm::sincos(TAU / 16.);
        for i in 0..8 {
            let t = i as f64 / 8.;
            let side = polar(t + 0.25, 1., 0.);
            let place = |[u, z]: Flat, d: f64| {
                let p = polar(t, r * h + d, z);
                go(p, u, side)
            };
            s += &gate(&brass, r * c, [0.041, 0.153], q.pick(4, 6, 12), &place);
        }
    }
    let dome = smooth(
        &[
            [0.056, 0.17],
            [0.061, 0.181],
            [0.06, 0.196],
            [0.047, 0.216],
            [0.026, 0.234],
            [0.013, 0.25],
            [0.0095, 0.262],
        ],
        q.pick(1, 1, 2),
    );
    // Eight lobes with grooves between them.
    let sides = q.pick(8, 16, 48);
    let lobes: Vec<_> = (0..sides)
        .map(|i| {
            let t = i as f64 / sides as f64;
            let [x, y, _] = polar(t, 0.93 + 0.09 * wave(4. * t).abs(), 0.);
            [x, y]
        })
        .collect();
    s += &stack(&brass, [0.; 3], &lobes, &dome);
    s += &ring(
        &brass,
        &[
            [0.0085, 0.258],
            [0.0135, 0.264],
            [0.0085, 0.27],
            [0.004, 0.274],
        ],
    );
    s += &eye(q, &brass, 0.2855, 0.0125);
    s + &wax(g, &tallow, [0., 0., 0.041], 0.019, 0.132)
}
/// A ring to carry something by, in the plane of X and Z.
fn eye(q: Quality, mat: &str, z: f64, r: f64) -> String {
    let n = q.pick(6, 10, 18);
    let rows: Vec<_> = (0..n)
        .map(|i| {
            let [x, y, _] = polar(i as f64 / n as f64, r, 0.);
            ([x, 0., z + y], [0.0022, 0.0022])
        })
        .collect();
    sweep(mat, &round(q.pick(3, 5, 7)), &rows, Y, LOOP)
}
/// A plate `half` wide to both sides around a horseshoe arch. `place` takes a
/// point of the plate and its depth.
fn gate(
    mat: &str,
    half: f64,
    [low, high]: Flat,
    n: usize,
    place: &dyn Fn(Flat, f64) -> Point,
) -> String {
    // The circle is a little wider than the opening below it.
    let r = 0.84 * half;
    let mid = high - 0.16 * half - r;
    let start = -0.09;
    let mut line = vec![];
    for i in 0..=2 * n {
        let t = start + (0.5 - 2. * start) * i as f64 / (2 * n) as f64;
        let [x, y, _] = polar(t, 1., 0.);
        let out = if y <= 0. {
            [half * x.signum(), mid + r * y]
        } else {
            let k = (half / x.abs().max(1e-9)).min((high - mid) / y);
            [k * x, mid + k * y]
        };
        line.push(([r * x, mid + r * y], out));
    }
    let foot = |s: f64| ([s * r * 0.845, low], [s * half, low]);
    line.insert(0, foot(1.));
    line.push(foot(-1.));
    let rings: Vec<_> = line
        .iter()
        .map(|(a, b)| {
            vec![
                place(*a, -0.002),
                place(*b, -0.002),
                place(*b, 0.0015),
                place(*a, 0.0015),
            ]
        })
        .collect();
    skin(mat, &rings, "")
}
/// A rod of light between two clamps, held by three struts.
fn candle_station(g: &mut Good) -> String {
    let q = g.q;
    let (white, grey, dark, steel, glow) = (
        g.mat("Wood"),
        g.mat("Board"),
        g.mat("Frame"),
        g.mat("Metal"),
        g.mat("Glow"),
    );
    let mark = g.own(
        "CandleMark",
        "c4501c detail=plain edges=.3 dirt=.15 rough=.5 smooth=24",
    );
    let outline = rect([1., 1.], 0.4);
    let c = q.pick(0.001, 0.004, 0.004);
    let tier = |mat: &str, r: f64, z: Flat, c: f64| {
        stack(
            mat,
            [0.; 3],
            &outline,
            &[[r - c, z[0]], [r, z[0] + c], [r, z[1] - c], [r - c, z[1]]],
        )
    };
    let mut s = tier(&grey, 0.066, [0., 0.01], 0.002);
    s += &tier(&dark, 0.062, [0.008, 0.016], 0.001);
    s += &tier(&white, 0.07, [0.014, 0.046], 1.4 * c);
    s += &tier(&dark, 0.036, [0.044, 0.052], 0.001);
    s += &tier(&grey, 0.03, [0.05, 0.062], 0.5 * c);
    s += &tier(&grey, 0.03, [0.254, 0.264], 0.5 * c);
    s += &tier(&dark, 0.034, [0.262, 0.27], 0.001);
    s += &tier(&white, 0.042, [0.268, 0.296], 1.6 * c);
    let r = 0.0125;
    let sides = q.pick(6, 14, 24);
    s += &stack(&glow, [0.; 3], &round(sides), &[[r, 0.06], [r, 0.256]]);
    let n = 3;
    for i in 0..n {
        let t = i as f64 / n as f64 + 1. / 12.;
        let at = |r: f64, z: f64| polar(t, r, z);
        let half = [0.0032, 0.0055];
        let k = [1., 1.];
        let bow = [
            (at(0.045, 0.04), k),
            (at(0.033, 0.075), k),
            (at(0.033, 0.241), k),
            (at(0.038, 0.275), k),
        ];
        s += &sweep(
            &white,
            &rect(half, q.pick(0., 0.0014, 0.0014)),
            &bow,
            polar(t + 0.25, 1., 0.),
            "",
        );
        if q != Quality::Blockout {
            for z in [0.092, 0.224] {
                // Clips from the struts to the rod.
                let clip = [at(0.0105, z), at(0.031, z)];
                s += &timber(q, &dark, clip, Z, [0.0035, 0.0045], 0.001);
            }
        }
    }
    if q != Quality::Blockout {
        for z in [0.062, 0.092, 0.224, 0.254] {
            let h = 0.0045;
            s += &stack(
                &steel,
                [0., 0., z],
                &round(sides),
                &[
                    [r + 0.0012, -h],
                    [r + 0.0024, 0.4 - h - 0.4],
                    [r + 0.0024, h],
                    [r + 0.0012, h + 0.0004],
                ],
            );
        }
        let y = -0.0692;
        s += &hewn(
            q,
            &dark,
            [-0.026, y - 0.0025, 0.022],
            [0.026, y + 0.004, 0.038],
            0.0018,
        );
        s += &hewn(
            q,
            &mark,
            [-0.022, y - 0.004, 0.026],
            [-0.01, y, 0.034],
            0.001,
        );
        for i in 0..4 {
            let x = -0.004 + 0.0072 * i as f64;
            s += &block(&glow, [x, y - 0.0036, 0.0265], [x + 0.0045, y, 0.0335]);
        }
        for (x, y) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] {
            let d = unit([x, y, 0.]);
            s += &stud(&steel, go([0., 0., 0.03], 0.0792, d), d, 0.005, 6);
        }
    }
    s
}
/// Four beasts look out from below the pan, above them a carved stem.
fn candle_nordic(g: &mut Good) -> String {
    let q = g.q;
    let (dark, iron) = (g.mat("Frame"), g.mat("Metal"));
    let pale = g.own(
        "CandleCarve",
        "b28a58 detail=wood contrast=.4 edges=.2 rough=.6 smooth=44",
    );
    let tallow = tallow(g, "ddcba0");
    let sides = q.pick(8, 14, 28);
    let ring = |mat: &str, rows: &[Flat]| stack(mat, [0.; 3], &round(sides), rows);
    let mut s = ring(
        &dark,
        &[
            [0.046, 0.],
            [0.049, 0.005],
            [0.046, 0.013],
            [0.028, 0.021],
            [0.0165, 0.034],
            [0.0165, 0.13],
            [0.022, 0.138],
        ],
    );
    let neck = smooth(
        &[
            [0.012, 0.03, 0.011, 0.0095],
            [0.03, 0.026, 0.0105, 0.009],
            [0.0455, 0.036, 0.0092, 0.008],
            [0.0495, 0.056, 0.0082, 0.0074],
            [0.0445, 0.076, 0.0078, 0.0072],
            [0.0435, 0.088, 0.008, 0.0074],
        ],
        q.pick(1, 1, 3),
    );
    for i in 0..4 {
        let t = i as f64 / 4.;
        let rows: Vec<_> = neck
            .iter()
            .map(|[r, z, a, b]| (polar(t, *r, *z), [*a, *b]))
            .collect();
        let outline = q.pick(rect([1., 1.], 0.), rect([1., 1.], 0.), round(10));
        s += &sweep(&dark, &outline, &rows, polar(t + 0.25, 1., 0.), "");
        s += &beast(
            q.pick(q, q, Quality::Standard),
            &dark,
            &pale,
            polar(t, 0.0455, 0.093),
            polar(t, 1., 0.),
            0.0255,
        );
    }
    if q != Quality::Blockout {
        for z in [0.079, 0.121] {
            s += &ring(
                &pale,
                &[
                    [0.0165, z],
                    [0.0188, z + 0.0015],
                    [0.0188, z + 0.0035],
                    [0.0165, z + 0.005],
                ],
            );
        }
        let braid = Braid {
            strands: 2,
            waves: 3,
            half: 0.0125,
            width: 0.0072,
            relief: 0.0016,
            fine: q.pick(6, 6, 14),
        };
        s += &braid.draw(&pale, 1., &|u, v, d| polar(u, 0.0168 + d, 0.1025 + v));
    }
    let bend = |t: f64, r: f64, z: f64| polar(t, r, z);
    let pan = Pot {
        x: 0.,
        sides,
        wall: 0.003,
        bend: &bend,
    };
    s += &pan.body(
        &iron,
        &[[0.02, 0.134], [0.043, 0.138], [0.05, 0.146], [0.051, 0.154]],
        0.141,
    );
    if q != Quality::Blockout {
        s += &ring(&iron, &[[0.022, 0.14], [0.022, 0.152], [0.0195, 0.1535]]);
        // A carved edge below the rim.
        let n = q.pick(8, 9, 16);
        for i in 0..n {
            let t = i as f64 / n as f64;
            let line = [[0.041, 0.1365], [0.0465, 0.1405], [0.052, 0.147]];
            s += &petal(&pale, [0.; 3], t, &line, 0.0085, 0.0018);
        }
    }
    s + &wax(g, &tallow, [0., 0., 0.141], 0.019, 0.3)
}
/// A claw of thorns around a cold flame, on a heap of shards.
fn candle_underworld(g: &mut Good) -> String {
    let q = g.q;
    let (dark, stone, bone, glow) = (g.mat("Wood"), g.mat("Board"), g.mat("Frame"), g.mat("Glow"));
    let mut s = String::new();
    // Shards lean outwards around the foot of the claw.
    let shard = |mat: &str, t: f64, r: f64, lean: f64, w: f64, h: f64| {
        let out = polar(t, 1., 0.);
        let side = polar(t + 0.25, 1., 0.);
        let rings: Vec<_> = [(1., 0.), (0.9, 0.5), (0.52, 0.86), (0.08, 1.)]
            .iter()
            .map(|(k, f)| {
                let mid = go(polar(t, r, 0.), lean * f, out);
                [
                    [-1., -0.4],
                    [0.2, -0.85],
                    [1., -0.1],
                    [0.5, 0.8],
                    [-0.7, 0.6],
                ]
                .map(|[u, v]| {
                    let p = go(go(mid, u * k * w, side), v * k * w, out);
                    [p[0], p[1], h * f]
                })
                .to_vec()
            })
            .collect();
        skin(mat, &rings, "")
    };
    // An even number keeps the foot around its middle.
    let n = q.pick(4, 6, 10);
    for i in 0..n {
        let t = i as f64 / n as f64 + g.rng.between(-0.015, 0.015);
        let h = g.rng.between(0.032, 0.056);
        let mat = if i % 3 == 0 { &dark } else { &stone };
        s += &shard(mat, t, 0.036, 0.016, 0.0195, h);
    }
    s += &stack(
        &stone,
        [0.; 3],
        &round(7),
        &[
            [0.046, 0.],
            [0.043, 0.012],
            [0.026, 0.05],
            [0.0165, 0.08],
            [0.0125, 0.086],
        ],
    );
    // Five talons, each with a pale keel and a thorn on its knuckle.
    let claws = q.pick(4, 4, 6);
    let line = smooth(
        &[
            [0.02, 0.03, 0.009],
            [0.04, 0.052, 0.0092],
            [0.0585, 0.088, 0.0082],
            [0.0665, 0.132, 0.007],
            [0.0615, 0.178, 0.0056],
            [0.046, 0.218, 0.0038],
            [0.025, 0.247, 0.0008],
        ],
        q.pick(1, 1, 4),
    );
    let last = line.len() - 1;
    for i in 0..claws {
        let t = (i as f64 + 0.25) / claws as f64;
        let up = polar(t + 0.25, 1., 0.);
        let rows: Vec<_> = line
            .iter()
            .map(|[r, z, k]| (polar(t, *r, *z), [*k, 0.82 * k]))
            .collect();
        s += &sweep(&dark, &rect([1., 1.], q.pick(0., 0.5, 0.5)), &rows, up, "");
        if q == Quality::Blockout {
            continue;
        }
        // The keel lies on the back, away from the flame.
        let keel: Vec<_> = (1..=last)
            .map(|k| {
                let ([a, u, _], [b, v, w]) = (line[k - 1], line[k]);
                let l = ((b - a) * (b - a) + (v - u) * (v - u)).sqrt();
                let (nr, nz) = ((v - u) / l, (a - b) / l);
                (
                    polar(t, b + 0.86 * w * nr, v + 0.86 * w * nz),
                    [0.32 * w, 0.42 * w],
                )
            })
            .collect();
        s += &sweep(&bone, &rect([1., 1.], 0.4), &keel, up, "");
        let k = last * 3 / 6;
        for (k, l) in [(k, 0.022), (k + (last / 4).max(1), 0.015)] {
            let [r, z, w] = line[k];
            let spike = [
                (polar(t, r, z), 0.8 * w),
                (polar(t, r + 0.45 * l, z + 0.35 * l), 0.4 * w),
                (polar(t, r + 0.62 * l, z + l), 0.0005),
            ];
            s += &rod(&dark, &spike, q.pick(3, 4, 6));
        }
    }
    if q != Quality::Blockout {
        // Light from the cracks between the stones.
        for i in 0..4 {
            let t = i as f64 / 4. + 0.09;
            let (a, b) = (polar(t, 0.04, 0.016), polar(t + 0.02, 0.0225, 0.062));
            s += &rod(&glow, &[(a, 0.0026), (b, 0.0018)], q.pick(3, 4, 5));
        }
    }
    s + &fire(g, [0., 0., 0.08], 0.205)
}
/// A sheet of cloth with real thickness. `f` gives its middle for both
/// directions from 0 to 1, `u` and `v` are the part of it to make.
fn cloth(
    mat: &str,
    n: [usize; 2],
    u: Flat,
    v: Flat,
    thick: f64,
    f: &dyn Fn(f64, f64) -> Point,
) -> String {
    let near = |x: f64| ((x - 0.002).max(0.), (x + 0.002).min(1.));
    let out = |u: f64, v: f64| {
        let ((a, b), (c, d)) = (near(u), near(v));
        unit(cross(go(f(b, v), -1., f(a, v)), go(f(u, d), -1., f(u, c)))).map(|x| x * thick)
    };
    sheet(mat, n, u, v, f, &out)
}
/// The same with its own way through the cloth, for deep folds.
fn sheet(
    mat: &str,
    n: [usize; 2],
    u: Flat,
    v: Flat,
    f: &dyn Fn(f64, f64) -> Point,
    out: &dyn Fn(f64, f64) -> Point,
) -> String {
    let at = |i: usize, j: usize| {
        let k = [
            mix(u[0], u[1], i as f64 / n[0] as f64),
            mix(v[0], v[1], j as f64 / n[1] as f64),
        ];
        (f(k[0], k[1]), out(k[0], k[1]))
    };
    let grid: Vec<Vec<_>> = (0..=n[0])
        .map(|i| (0..=n[1]).map(|j| at(i, j)).collect())
        .collect();
    // Both faces of a twisted square bend along different diagonals. It has to
    // be thicker than the way between them.
    let twist = |i: usize, j: usize, d: Point| {
        let near = |i: usize, n: usize| i.max(1) - 1..=i.min(n - 1);
        let mut most: f64 = 0.;
        for a in near(i, n[0]) {
            for b in near(j, n[1]) {
                let p = go(
                    go(grid[a][b].0, 1., grid[a + 1][b + 1].0),
                    -1.,
                    grid[a + 1][b].0,
                );
                most = most.max(dot(go(p, -1., grid[a][b + 1].0), d).abs());
            }
        }
        most
    };
    let rings: Vec<_> = (0..=n[0])
        .map(|i| {
            let row = |side: f64| {
                let (grid, twist) = (&grid, &twist);
                (0..=n[1]).map(move |j| {
                    let (p, d) = grid[i][j];
                    let l = dot(d, d).sqrt();
                    let d = d.map(|x| x / l);
                    go(p, 0.5 * side * l.max(0.6 * twist(i, j, d) + 0.3 * l), d)
                })
            };
            row(1.).chain(row(-1.).rev()).collect()
        })
        .collect();
    skin(mat, &rings, PAIRS)
}
/// Woven cloth that keeps soft folds.
fn canvas(g: &mut Good, role: &str, color: &str) -> String {
    g.own(
        role,
        &format!("{color} detail=fabric frequency=80 contrast=.2 bump=.04 rough=.93 smooth=60"),
    )
}
/// Wood with its grain along Y.
fn grain(g: &mut Good, role: &str, color: &str, [scale, contrast]: Flat) -> String {
    let detail = format!(
        "\"pattern\":\"bark\",\"scale\":{scale},\"contrast\":{contrast},\"bump\":0.1,\"axis\":[0,1,0]"
    );
    let all = format!(
        "{{\"color\":\"{color}\",\"roughness\":0.74,\"smooth\":30,\"detail\":{{{detail}}}}}"
    );
    g.own(role, &all)
}
fn cord(g: &mut Good) -> String {
    g.own(
        "TentCord",
        "a8956c detail=fabric frequency=22 contrast=.4 bump=.12 rough=.95 smooth=60",
    )
}
/// A guy rope from `a` to a peg that leans away at `b` on the ground.
fn guy(q: Quality, [rope, peg]: [&str; 2], a: Point, b: Flat) -> String {
    let foot = [b[0], b[1], 0.];
    let out = unit([b[0] - a[0], b[1] - a[1], 0.]);
    let head = |z: f64| go([b[0], b[1], z], 0.22 * z, out);
    let end = head(0.125);
    let r = q.pick(0.008, 0.0065, 0.006);
    let mid = |f: f64, d: f64| {
        let p: Point = std::array::from_fn(|i| mix(a[i], end[i], f));
        [p[0], p[1], p[2] - d]
    };
    // Its end lies on the ground behind the peg.
    let last = (go(go(foot, 0.065, out), r, Z), r);
    let line = q.pick(
        vec![(a, r), (end, r), last],
        vec![(a, r), (mid(0.5, 0.012), r), (end, r), last],
        vec![
            (a, r),
            (mid(0.25, 0.01), r),
            (mid(0.5, 0.014), r),
            (mid(0.75, 0.01), r),
            (end, r),
            last,
        ],
    );
    let sides = q.pick(3, 4, 6);
    let mut s = rod(rope, &line, sides);
    s += &rod(
        peg,
        &[(foot, 0.011), (head(0.1), 0.017), (head(0.165), 0.018)],
        q.pick(4, 5, 8),
    );
    if q != Quality::Blockout {
        // The rope goes twice around the peg and through a slide of wood.
        s += &rod(
            rope,
            &[(head(0.108), 0.0225), (head(0.134), 0.0225)],
            q.pick(4, 6, 9),
        );
        let t = 0.62;
        let d = unit(go(end, -1., a));
        let p = mid(t, 0.012);
        s += &rod(
            peg,
            &[(go(p, -0.035, d), 0.012), (go(p, 0.035, d), 0.012)],
            q.pick(4, 4, 7),
        );
    }
    s
}
/// A thin plate on the floor.
fn slab(mat: &str, at: Flat, half: Flat, z: Flat, cut: f64) -> String {
    let small = 1. - 0.004 / half[0].min(half[1]);
    let rows = [[1., z[0]], [1., z[1] - 0.002], [small, z[1]]];
    stack(mat, [at[0], at[1], 0.], &rect(half, cut), &rows)
}
/// Teeth along an edge, for the fringe of a carpet or a cut hem. `line` runs
/// along the edge, `d` points to the tips.
fn teeth(mat: &str, a: Point, b: Point, d: Point, thick: Point, n: usize) -> String {
    let ring = |k: f64| {
        let row = |tip: bool| {
            (0..=2 * n).map(move |i| {
                let p: Point = std::array::from_fn(|j| mix(a[j], b[j], i as f64 / (2 * n) as f64));
                let p = go(p, k, thick);
                if tip {
                    go(p, if i % 2 == 1 { 1. } else { 0.3 }, d)
                } else {
                    p
                }
            })
        };
        row(false).chain(row(true).rev()).collect::<Vec<_>>()
    };
    skin(mat, &[ring(0.), ring(1.)], PAIRS)
}
/// A carpet with a border, diamonds and fringes at its ends in Y.
fn carpet(q: Quality, [field, edge, mark]: [&str; 3], at: Flat, half: Flat, n: usize) -> String {
    let [w, d] = half;
    let mut s = slab(edge, at, half, [0., 0.009], 0.);
    if q == Quality::Blockout {
        return s;
    }
    s += &slab(mark, at, [w - 0.045, d - 0.045], [0.004, 0.0115], 0.);
    s += &slab(field, at, [w - 0.06, d - 0.06], [0.004, 0.0135], 0.);
    let step = 2. * (d - 0.09) / n as f64;
    for i in 0..n {
        let y = at[1] - d + 0.09 + (i as f64 + 0.5) * step;
        let a = (0.46 * step).min(w - 0.09);
        for (mat, k, z) in [
            (edge, 1., 0.0155),
            (mark, 0.66, 0.017),
            (field, 0.36, 0.0185),
        ] {
            let line = [[0., -a * k], [a * k, 0.], [0., a * k], [-a * k, 0.]];
            s += &stack(
                mat,
                [at[0], y, 0.],
                &line,
                &[[1., 0.006], [1., z - 0.001], [0.97, z]],
            );
        }
    }
    for y in [-1., 1.] {
        let a = [at[0] - w, at[1] + y * (d - 0.004), 0.];
        let b = [at[0] + w, a[1], 0.];
        s += &teeth(
            mark,
            a,
            b,
            [0., 0.06 * y, 0.],
            [0., 0., 0.005],
            q.pick(4, 11, 34),
        );
    }
    s
}
/// The pelt of an animal, flat on the ground. `size` is half its width at the
/// legs and its length, `turn` its direction.
fn pelt(g: &mut Good, mat: &str, at: Flat, turn: f64, size: Flat, z: Flat) -> String {
    let q = g.q;
    let half = [
        [0.12, 0.],
        [0.2, 0.05],
        [0.28, 0.12],
        [0.92, 0.17],
        [0.98, 0.23],
        [0.62, 0.29],
        [0.56, 0.45],
        [0.64, 0.64],
        [0.72, 0.72],
        [1., 0.84],
        [0.9, 0.9],
        [0.34, 0.91],
        [0.12, 0.945],
        [0.09, 1.],
    ];
    let half = smooth(&half, q.pick(1, 1, 3));
    let (s, c) = libm::sincos(TAU * turn);
    let rough: Vec<Flat> = half
        .iter()
        .map(|_| [g.rng.between(-0.035, 0.035), g.rng.between(-0.035, 0.035)])
        .collect();
    let ring = |k: f64, z: f64| {
        let side = |sign: f64| {
            half.iter().zip(&rough).map(move |([w, l], e)| {
                let w = sign * (w * (1. + e[usize::from(sign > 0.)]) - k).max(0.03) * size[0];
                let l = mix(*l, 0.5, 0.5 * k) * size[1];
                [at[0] + w * c - l * s, at[1] + w * s + l * c, z]
            })
        };
        side(1.).chain(side(-1.).rev()).collect::<Vec<_>>()
    };
    let rows = q.pick(
        vec![ring(0., z[0]), ring(0., z[1])],
        vec![
            ring(0., z[0]),
            ring(0.01, mix(z[0], z[1], 0.6)),
            ring(0.06, z[1]),
        ],
        vec![
            ring(0., z[0]),
            ring(0.01, mix(z[0], z[1], 0.6)),
            ring(0.06, z[1]),
        ],
    );
    skin(mat, &rows, PAIRS)
}
/// A curtain drawn to one side and tied. It hangs from `top` to the ground
/// between a fixed point and its free edge at the top.
fn drape(q: Quality, [mat, band]: [&str; 2], [a, b]: [Flat; 2], top: f64, tie: f64) -> String {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let w = (dx * dx + dy * dy).sqrt();
    let (dx, dy) = (dx / w, dy / w);
    let place = |x: f64, d: f64, z: f64| [a[0] + x * dx - d * dy, a[1] + x * dy + d * dx, z];
    let f = |u: f64, v: f64| {
        let z = mix(top, 0.012, v);
        let near = libm::exp(-((z - tie) / 0.3) * ((z - tie) / 0.3));
        let k = mix(1., 0.42, near) * mix(1., 0.8, v);
        let deep = 0.027 * (1. - 0.4 * near);
        place(w * k * u, deep * wave(2.5 * u + 0.1), z)
    };
    let n = q.pick([5, 3], [10, 6], [24, 16]);
    let out = |_: f64, _: f64| [-0.018 * dy, 0.018 * dx, 0.];
    let mut s = sheet(mat, n, [0., 1.], [0., 1.], &f, &out);
    if q != Quality::Blockout {
        let k = 0.5 * 0.42 * mix(1., 0.8, (top - tie) / top) * w;
        let ring = |k2: f64, z: f64| {
            round(q.pick(6, 10, 18))
                .iter()
                .map(|[a, b]| place(k + a * k2 * (k + 0.005), b * k2 * 0.03, tie + z))
                .collect::<Vec<_>>()
        };
        let rows = [
            ring(1., -0.022),
            ring(1.06, -0.012),
            ring(1.06, 0.012),
            ring(1., 0.022),
        ];
        s += &skin(band, &rows, "");
    }
    s
}

pub(super) fn tent(g: &mut Good) {
    let s = match g.style {
        "castle" => tent_castle(g),
        "temple" => tent_temple(g),
        "industrial" => tent_industrial(g),
        "timber" => tent_timber(g),
        "elven" => tent_elven(g),
        "dwarven" => tent_dwarven(g),
        "desert" => tent_desert(g),
        "station" => tent_station(g),
        "nordic" => tent_nordic(g),
        "underworld" => tent_underworld(g),
        _ => tent_stone(g),
    };
    g.add(&s);
}
/// A round shield. `place` puts a point of its plane and its height above it.
fn shield(
    q: Quality,
    [rim, a, b, iron]: [&str; 4],
    r: f64,
    place: &dyn Fn(Flat, f64) -> Point,
) -> String {
    let m = q.pick(8, 16, 28);
    let disc = |mat: &str, rows: &[Flat], n: usize| {
        let rings: Vec<_> = rows
            .iter()
            .map(|[k, d]| {
                round(n)
                    .iter()
                    .map(|[x, y]| place([k * x, k * y], *d))
                    .collect()
            })
            .collect();
        skin(mat, &rings, "")
    };
    let mut s = disc(
        rim,
        &[[0.96 * r, 0.], [r, 0.009], [r, 0.027], [0.98 * r, 0.031]],
        m,
    );
    for i in 0..4 {
        let paint = if i % 2 == 0 { a } else { b };
        let n = q.pick(2, 4, 7);
        let ring = |k: f64, d: f64| {
            let mut line = vec![[0.012, 0.012]];
            line.extend((0..=n).map(|j| {
                let [x, y, _] = polar(0.25 * mix(0.02, 0.98, j as f64 / n as f64), 0.9 * r, 0.);
                [x, y]
            }));
            let (s, c) = libm::sincos(0.25 * TAU * i as f64);
            let turned = |[a, b]: &Flat| place([a * c - b * s, a * s + b * c], d);
            shrink(&line, k).iter().map(turned).collect::<Vec<_>>()
        };
        s += &skin(
            paint,
            &[ring(0., 0.029), ring(0., 0.0335), ring(0.003, 0.035)],
            "",
        );
    }
    let boss = [
        [0.25 * r, 0.03],
        [0.245 * r, 0.038],
        [0.18 * r, 0.045],
        [0.07 * r, 0.0485],
    ];
    s += &disc(iron, &boss, q.pick(6, 10, 18));
    if q != Quality::Blockout {
        for i in 0..8 {
            let [p, v, _] = polar((i as f64 + 0.5) / 8., 0.95 * r, 0.);
            let ring = |k: f64, d: f64| {
                let ring = round(q.pick(4, 4, 7));
                ring.iter()
                    .map(|[x, y]| place([p + k * x, v + k * y], d))
                    .collect::<Vec<_>>()
            };
            s += &skin(
                iron,
                &[ring(0.009, 0.026), ring(0.009, 0.0325), ring(0.005, 0.036)],
                "",
            );
        }
    }
    s
}
/// A padded panel between two points of a section, with a face on both sides.
fn pad(q: Quality, mat: &str, [a, b]: [Flat; 2], y: Flat, [thick, joint, round]: Point) -> String {
    let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
    let l = (dx * dx + dz * dz).sqrt();
    let mid = [
        0.5 * (a[0] + b[0]),
        0.5 * (y[0] + y[1]),
        0.5 * (a[1] + b[1]),
    ];
    let out = [dz / l, 0., -dx / l];
    // Its long sides nearly meet the next panel, the others lie below a rib.
    let half = [0.5 * l - joint, 0.5 * (y[1] - y[0]) - 0.03];
    let cut = q.pick(0., round, round);
    let small = |k: f64| 1. - (k / half[0].min(half[1])).min(0.5);
    let t = 0.5 * thick;
    let row = |k: f64, d: f64| (go(mid, d, out), [small(k), small(k)]);
    let rows = q.pick(
        vec![row(0., -t), row(0., t)],
        vec![
            row(0.05, -t),
            row(0., -0.3 * t),
            row(0., 0.3 * t),
            row(0.05, t),
        ],
        vec![
            row(0.2, -1.3 * t),
            row(0.05, -t),
            row(0.014, -0.65 * t),
            row(0., -0.2 * t),
            row(0., 0.2 * t),
            row(0.014, 0.65 * t),
            row(0.05, t),
            row(0.2, 1.3 * t),
        ],
    );
    sweep(mat, &rect(half, cut), &rows, Y, "")
}
/// Cuts every corner of a convex outline.
fn chop(line: &[Flat], d: f64) -> Vec<Flat> {
    let n = line.len();
    (0..2 * n)
        .map(|i| {
            let (p, o) = (
                line[i / 2],
                line[(i / 2 + if i % 2 == 0 { n - 1 } else { 1 }) % n],
            );
            let (x, y) = (o[0] - p[0], o[1] - p[1]);
            let k = d / (x * x + y * y).sqrt();
            [p[0] + k * x, p[1] + k * y]
        })
        .collect()
}
/// Linen over a ridge pole and two side poles, which rest in forked posts.
fn tent_stone(g: &mut Good) -> String {
    let q = g.q;
    let linen = canvas(g, "TentLinen", "b9a981");
    let patch = canvas(g, "TentPatch", "8d6f4c");
    let straw = g.own(
        "TentStraw",
        "a98f55 detail=fabric frequency=12 contrast=.45 bump=.16 rough=.96 smooth=30",
    );
    let fur = g.own(
        "TentFur",
        "6d5138 detail=foliage frequency=9 contrast=.55 bump=.2 rough=.97 smooth=50",
    );
    let (wood, rope) = (g.mat("Wood"), cord(g));
    let sides = q.pick(4, 6, 10);
    let (bend, wide) = (0.84, 1.4);
    let profile = [[0., 2.46], [bend, 1.99], [wide, 1.52]];
    let roof = |x: f64| {
        let (a, b) = if x.abs() < bend {
            (profile[0], profile[1])
        } else {
            (profile[1], profile[2])
        };
        mix(a[1], b[1], (x.abs() - a[0]) / (b[0] - a[0]))
    };
    // The front comes forward in the middle.
    let front = |x: f64| -1.36 + 0.36 * x.abs() / wide;
    let mut s = String::new();
    for side in [-1., 1.] {
        let f = |u: f64, v: f64| {
            let x = bend * v;
            let y = mix(front(x) - 0.07, 1.29, u);
            [side * x, y, roof(x) - 0.03 * wave(0.5 * u) * wave(0.5 * v)]
        };
        s += &cloth(
            &linen,
            q.pick([2, 1], [8, 3], [16, 7]),
            [0., 1.],
            [0., 1.],
            0.012,
            &f,
        );
        // The lower part of the roof and the wall are one length of cloth.
        let split = 1. / 3.;
        let f = |u: f64, v: f64| {
            let a = (v / split).min(1.);
            let b = ((v - split) / (1. - split)).max(0.);
            let x = mix(bend, wide, a) - 0.05 * ease(0., 0.12, b) + 0.05 * b;
            let y = mix(
                front(x) - 0.07 * (1. - b),
                1.29 - 0.07 * ease(0., 0.2, b),
                u,
            );
            // The corners stay flat.
            let fold = 0.03 * b * wave(4.5 * u) * (6. * u * (1. - u)).min(1.);
            let edge = 0.035 * wave(u) * wave(u) * ease(0.5, 1., a) * (1. - ease(0., 0.4, b));
            let z = mix(mix(1.99, 1.52, a), 0.012, b);
            [
                side * x + fold,
                y,
                z - 0.022 * wave(0.5 * u) * wave(0.5 * a) - edge,
            ]
        };
        s += &cloth(
            &linen,
            q.pick([4, 3], [20, 6], [40, 13]),
            [0., 1.],
            [0., 1.],
            q.pick(0.02, 0.012, 0.012),
            &f,
        );
        // Walls slant from the corners to the door.
        let f = |u: f64, v: f64| {
            let x = mix(0.62, 1.355 + 0.045 * v, u);
            let fold = 0.018 * (0.3 + v) * wave(2. * u);
            [side * x, front(x) + fold, mix(roof(x) - 0.004, 0.012, v)]
        };
        s += &cloth(
            &linen,
            q.pick([2, 1], [8, 3], [16, 6]),
            [0., 1.],
            [0., 1.],
            0.012,
            &f,
        );
        let y = front(0.6) - 0.03;
        s += &drape(
            q,
            [&linen, &rope],
            [[side * 0.68, y + 0.03], [side * 0.48, y - 0.05]],
            1.97,
            0.98,
        );
        for y in [front(0.6) + 0.055, 1.15] {
            let x = 0.63 * side;
            s += &rod(&wood, &[([x, y, 0.], 0.034), ([x, y, 1.93], 0.027)], sides);
            // The fork at its top carries the cross pole.
            for d in [-1., 1.] {
                let tip = [x + 0.062 * d, y, 2.02];
                s += &rod(&wood, &[([x, y, 1.9], 0.022), (tip, 0.015)], sides);
            }
        }
        let pole = [
            ([bend * side, front(bend) - 0.13, 1.958], 0.025),
            ([bend * side, 1.36, 1.958], 0.02),
        ];
        s += &rod(&wood, &pole, sides);
        for y in [-0.98, 0., 1.22] {
            let to = if y == 0. { 0.3 } else { 1.2 * y };
            s += &guy(
                q,
                [&rope, &wood],
                [1.368 * side, y, 1.522],
                [1.565 * side, to],
            );
        }
        s += &guy(
            q,
            [&rope, &wood],
            [bend * side, front(bend) - 0.11, 1.958],
            [1.1 * side, -1.54],
        );
        s += &guy(
            q,
            [&rope, &wood],
            [bend * side, 1.33, 1.958],
            [1.12 * side, 1.545],
        );
    }
    // The back and the small gable above the door.
    let f = |u: f64, v: f64| {
        let x = mix(-1.355 - 0.045 * v, 1.355 + 0.045 * v, u);
        [
            x,
            1.21 + 0.02 * (0.2 + v) * wave(5. * u),
            mix(roof(x) - 0.004, 0.012, v),
        ]
    };
    s += &cloth(
        &linen,
        q.pick([4, 1], [20, 3], [40, 6]),
        [0., 1.],
        [0., 1.],
        0.012,
        &f,
    );
    let f = |u: f64, v: f64| {
        let x = mix(-0.66, 0.66, u);
        [
            x,
            front(x) - 0.012 + 0.008 * wave(3. * u),
            mix(roof(x) - 0.004, 1.94, v),
        ]
    };
    s += &cloth(
        &linen,
        q.pick([2, 1], [8, 2], [16, 4]),
        [0., 1.],
        [0., 1.],
        0.012,
        &f,
    );
    for (y, w) in [(front(0.6) + 0.06, 0.87), (1.145, 0.87)] {
        s += &rod(
            &wood,
            &[([-w, y, 1.96], 0.02), ([w, y, 1.96], 0.022)],
            sides,
        );
        s += &rod(
            &wood,
            &[([0., y, 1.96], 0.022), ([0., y, 2.42], 0.02)],
            sides,
        );
    }
    s += &rod(
        &wood,
        &[([0., -1.53, 2.434], 0.028), ([0., 1.4, 2.434], 0.026)],
        sides,
    );
    // Straw mats and pelts on the ground.
    s += &slab(&straw, [0., 0.12], [1.2, 1.05], [0., 0.007], 0.03);
    s += &pelt(g, &fur, [-0.5, -0.66], -0.03, [0.42, 1.3], [0.003, 0.018]);
    if q != Quality::Blockout {
        s += &pelt(g, &patch, [0.62, -0.38], 0.02, [0.3, 1.02], [0.003, 0.016]);
        // A patch on the roof with coarse stitches.
        let out = unit([0.65, 0., 0.76]);
        let f = |u: f64, v: f64| {
            let (y, x) = (mix(-0.92, -0.5, u), mix(0.98, 1.27, v));
            let a = (y + 1.2) / 2.5;
            go([x, y, roof(x) - 0.02 * wave(0.5 * a)], 0.012, out)
        };
        s += &cloth(
            &patch,
            q.pick([1, 1], [2, 2], [5, 5]),
            [0., 1.],
            [0., 1.],
            0.01,
            &f,
        );
        for i in 0..4 {
            let t = 0.125 + 0.25 * i as f64;
            for (u, v) in [(t, 0.), (t, 1.), (0., t), (1., t)] {
                let d = if v == 0. || v == 1. { cross(out, Y) } else { Y };
                let p = go(f(u, v), 0.004, out);
                let line = [(go(p, -0.022, d), 0.0045), (go(p, 0.022, d), 0.0045)];
                s += &rod(&rope, &line, q.pick(3, 3, 5));
            }
        }
    }
    s
}
/// A convex outline moved inwards by `d`.
fn shrink(line: &[Flat], d: f64) -> Vec<Flat> {
    let n = line.len();
    let turn: f64 = (0..n)
        .map(|i| {
            let (a, b) = (line[i], line[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    let normal = |i: usize| {
        let (a, b) = (line[i % n], line[(i + 1) % n]);
        let (x, y) = (b[0] - a[0], b[1] - a[1]);
        let l = (x * x + y * y).sqrt() * turn.signum();
        [-y / l, x / l]
    };
    (0..n)
        .map(|i| {
            let (a, b) = (normal(i + n - 1), normal(i));
            let k = d / (1. + a[0] * b[0] + a[1] * b[1]).max(0.2);
            [0, 1].map(|j| line[i][j] + k * (a[j] + b[j]))
        })
        .collect()
}
/// An upright board with a convex outline in X and Z between two depths. Both
/// faces have cut edges.
fn board(q: Quality, mat: &str, line: &[Flat], y: Flat, cut: f64) -> String {
    let ring = |line: &[Flat], y: f64| line.iter().map(|[x, z]| [*x, y, *z]).collect::<Vec<_>>();
    if q == Quality::Blockout || cut <= 0. {
        return skin(mat, &[ring(line, y[0]), ring(line, y[1])], "");
    }
    let small = shrink(line, cut);
    let c = cut.min(0.3 * (y[1] - y[0]));
    let rings = [
        ring(&small, y[0]),
        ring(line, y[0] + c),
        ring(line, y[1] - c),
        ring(&small, y[1]),
    ];
    skin(mat, &rings, "")
}

/// The left end of a section, where its post begins, and the right end, which
/// is the post of the next one.
const LEFT: f64 = -1.;
const RIGHT: f64 = 1.;

pub(super) fn fence(g: &mut Good) {
    let s = match g.style {
        "castle" => fence_castle(g),
        "temple" => fence_temple(g),
        "industrial" => fence_industrial(g),
        "timber" => fence_timber(g),
        "elven" => fence_elven(g),
        "dwarven" => fence_dwarven(g),
        "desert" => fence_desert(g),
        "station" => fence_station(g),
        "nordic" => fence_nordic(g),
        "underworld" => fence_underworld(g),
        _ => fence_stone(g),
    };
    g.add(&s);
}
/// Pales of uneven height, nailed to two split rails.
fn fence_stone(g: &mut Good) -> String {
    let q = g.q;
    let (wood, along, dark, iron) = (
        g.mat("Wood"),
        g.mat("Board"),
        g.mat("Frame"),
        g.mat("Metal"),
    );
    let x = LEFT + 0.065;
    let post = rect([0.065, 0.065], q.pick(0., 0.014, 0.014));
    let mut s = stack(
        &dark,
        [x, 0., 0.],
        &post,
        &[[1., 0.], [1., 1.02], [0.35, 1.1]],
    );
    let rails = [0.3, 0.78];
    for z in rails {
        let y = 0.021;
        let at = |x: f64, d: f64, k: f64| ([x, y, z + d], [0.021 * k, 0.045 * k]);
        // Split wood is never quite straight.
        let line = [
            at(x, 0., 1.),
            at(-0.4, 0.008, 1.06),
            at(0.35, -0.006, 0.94),
            at(RIGHT + 0.03, 0., 1.),
        ];
        s += &sweep(&along, &rect([1., 1.], q.pick(0., 0.3, 0.3)), &line, Z, "");
    }
    let n = q.pick(5, 9, 9);
    let step = (2. - 0.13) / n as f64;
    for i in 0..n {
        let mid = LEFT + 0.13 + (i as f64 + 0.5) * step + g.rng.between(-0.006, 0.006);
        let half = 0.5 * step - g.rng.between(0.016, 0.026);
        let top = g.rng.between(0.94, 1.04);
        let lean = g.rng.between(-0.008, 0.008);
        let line = [
            [mid - half, 0.055],
            [mid + half, 0.055],
            [mid + half + lean, top - 0.085],
            [mid + lean + g.rng.between(-0.014, 0.014), top],
            [mid - half + lean, top - 0.085],
        ];
        let y = -0.025 + g.rng.between(-0.003, 0.003);
        s += &board(q, &wood, &line, [y - 0.024, 0.002], 0.006);
        if q == Quality::Blockout {
            continue;
        }
        for z in rails {
            for x in [mid - 0.5 * half, mid + 0.5 * half] {
                let z = z + g.rng.between(-0.012, 0.012);
                s += &stud(
                    &iron,
                    [x, y - 0.024, z],
                    [0., -1., 0.],
                    0.008,
                    q.pick(4, 5, 8),
                );
            }
        }
    }
    s
}
/// Sharpened stakes between iron straps.
fn fence_castle(g: &mut Good) -> String {
    let q = g.q;
    let (wood, dark, iron) = (g.mat("Wood"), g.mat("Frame"), g.mat("Metal"));
    let x = LEFT + 0.07;
    let c = q.pick(0., 0.016, 0.016);
    let mut s = stack(
        &dark,
        [x, 0., 0.],
        &rect([0.07, 0.07], c),
        &[[1., 0.], [1., 0.99], [0.8, 1.015]],
    );
    // A forged cap with a point.
    s += &stack(
        &iron,
        [x, 0., 0.],
        &rect([0.07, 0.07], c),
        &[
            [0.98, 0.985],
            [1., 1.],
            [0.96, 1.02],
            [0.3, 1.07],
            [0.04, 1.1],
        ],
    );
    let n = q.pick(7, 15, 15);
    let step = 1.86 / n as f64;
    let sides = q.pick(5, 7, 9);
    for i in 0..n {
        let mid = LEFT + 0.14 + (i as f64 + 0.5) * step;
        let r = 0.5 * step - g.rng.between(0.002, 0.006);
        let top = g.rng.between(0.97, 1.06);
        let lean = g.rng.between(-0.006, 0.006);
        let turn = g.rng.unit();
        let wide = r.min(0.052);
        let rows: Vec<_> = [
            [0.96, 0.],
            [1., 0.3],
            [0.95, top - 0.17],
            [0.86, top - 0.13],
            [0.07, top],
        ]
        .iter()
        .map(|[k, z]| {
            (0..sides)
                .map(|j| {
                    let [u, v, _] = polar((j as f64 + turn) / sides as f64, 1., 0.);
                    [mid + lean * z + r * k * u, wide * k * v, *z]
                })
                .collect()
        })
        .collect();
        s += &skin(&wood, &rows, "");
    }
    for z in [0.27, 0.74] {
        for side in [-1_f64, 1.] {
            let y = [side * 0.062, side * 0.049];
            let (a, b) = (y[0].min(y[1]), y[0].max(y[1]));
            s += &hewn(
                q,
                &iron,
                [LEFT + 0.1, a, z - 0.028],
                [RIGHT + 0.03, b, z + 0.028],
                0.004,
            );
            if q == Quality::Blockout {
                continue;
            }
            for i in (0..n).step_by(2) {
                let mid = LEFT + 0.14 + (i as f64 + 0.5) * step;
                s += &stud(
                    &iron,
                    [mid, side * 0.062, z],
                    [0., side, 0.],
                    0.013,
                    q.pick(4, 6, 9),
                );
            }
        }
        if q != Quality::Blockout {
            s += &stack(
                &iron,
                [x, 0., z],
                &rect([0.07, 0.07], c),
                &[[1., -0.036], [1.045, -0.033], [1.045, 0.033], [1., 0.036]],
            );
        }
    }
    s
}
/// A marble balustrade with bronze buds on its posts.
fn fence_temple(g: &mut Good) -> String {
    let q = g.q;
    let (marble, bronze) = (g.mat("Frame"), g.mat("Metal"));
    let x = LEFT + 0.07;
    let outline = rect([0.07, 0.07], q.pick(0., 0.005, 0.005));
    let tiers: &[Flat] = q.pick(
        &[[1., 0.], [1., 1.0]],
        &[
            [1., 0.],
            [1., 0.12],
            [0.88, 0.145],
            [0.88, 0.86],
            [0.94, 0.875],
            [1., 0.9],
            [1., 0.945],
            [0.9, 0.97],
            [0.7, 0.985],
        ],
        &[
            [1., 0.],
            [1., 0.11],
            [0.96, 0.118],
            [0.93, 0.135],
            [0.88, 0.145],
            [0.88, 0.855],
            [0.92, 0.862],
            [0.92, 0.875],
            [0.96, 0.882],
            [1., 0.9],
            [1., 0.945],
            [0.95, 0.955],
            [0.9, 0.97],
            [0.7, 0.985],
        ],
    );
    let mut s = stack(&marble, [x, 0., 0.], &outline, tiers);
    let sides = q.pick(7, 12, 20);
    let bud = [
        [0.024, 0.98],
        [0.036, 0.995],
        [0.024, 1.008],
        [0.03, 1.02],
        [0.04, 1.045],
        [0.033, 1.07],
        [0.012, 1.092],
        [0.002, 1.1],
    ];
    let bud = smooth(&bud, q.pick(1, 1, 2));
    s += &stack(&bronze, [x, 0., 0.], &round(sides), &bud);
    // Plinth and rail are one moulding each.
    let run = |mat: &str, line: &[Flat]| {
        let mut ring: Vec<_> = line.to_vec();
        ring.extend(line.iter().rev().map(|[y, z]| [-y, *z]));
        let at = |x: f64| ring.iter().map(|[y, z]| [x, *y, *z]).collect::<Vec<_>>();
        skin(mat, &[at(x), at(RIGHT + 0.01)], PAIRS)
    };
    let (low, high): (&[Flat], &[Flat]) = q.pick(
        (&[[0.062, 0.], [0.062, 0.12]], &[[0.05, 0.8], [0.062, 0.9]]),
        (
            &[[0.064, 0.], [0.064, 0.075], [0.052, 0.09], [0.052, 0.115]],
            &[
                [0.042, 0.79],
                [0.048, 0.815],
                [0.064, 0.84],
                [0.064, 0.875],
                [0.05, 0.895],
            ],
        ),
        (
            &[
                [0.064, 0.],
                [0.064, 0.07],
                [0.06, 0.078],
                [0.055, 0.08],
                [0.052, 0.092],
                [0.052, 0.115],
            ],
            &[
                [0.042, 0.79],
                [0.044, 0.806],
                [0.051, 0.812],
                [0.056, 0.83],
                [0.064, 0.838],
                [0.064, 0.875],
                [0.06, 0.884],
                [0.048, 0.895],
            ],
        ),
    );
    s += &(run(&marble, low) + &run(&marble, high));
    let line = [
        [0.044, 0.11],
        [0.044, 0.142],
        [0.031, 0.15],
        [0.028, 0.168],
        [0.036, 0.182],
        [0.028, 0.196],
        [0.036, 0.25],
        [0.05, 0.315],
        [0.049, 0.37],
        [0.036, 0.47],
        [0.026, 0.58],
        [0.023, 0.66],
        [0.033, 0.676],
        [0.024, 0.694],
        [0.027, 0.735],
        [0.042, 0.752],
        [0.042, 0.8],
    ];
    let plain = [
        [0.044, 0.11],
        [0.028, 0.17],
        [0.05, 0.34],
        [0.023, 0.66],
        [0.042, 0.8],
    ];
    let few = [0, 1, 3, 4, 7, 9, 11, 12, 13, 16].map(|i| line[i]);
    let line = q.pick(&plain[..], &few, &line);
    let n = q.pick(5, 7, 7);
    let step = 1.86 / n as f64;
    for i in 0..n {
        let at = [LEFT + 0.14 + (i as f64 + 0.5) * step, 0., 0.];
        s += &stack(&marble, at, &round(q.pick(6, 8, 18)), line);
        if q == Quality::Hero {
            s += &stack(
                &bronze,
                at,
                &round(18),
                &[
                    [0.028, 0.176],
                    [0.0385, 0.179],
                    [0.0385, 0.186],
                    [0.028, 0.189],
                ],
            );
        }
    }
    s
}
/// Galvanized tubes and wire mesh on concrete feet.
fn fence_industrial(g: &mut Good) -> String {
    let q = g.q;
    let (paint, steel) = (g.mat("Frame"), g.mat("Metal"));
    let concrete = g.own("FenceConcrete", "8b8a84 detail=concrete age=.4 smooth=24");
    let x = LEFT + 0.07;
    let c = q.pick(0., 0.014, 0.014);
    let mut s = stack(
        &concrete,
        [x, 0., 0.],
        &rect([0.07, 0.07], c),
        &[[1., 0.], [1., 0.09], [0.86, 0.105]],
    );
    let sides = q.pick(6, 10, 16);
    s += &stack(
        &paint,
        [x, 0., 0.],
        &round(sides),
        &[[0.03, 0.09], [0.03, 1.075]],
    );
    let tube = |mat: &str, a: Point, b: Point, r: f64, n: usize| rod(mat, &[(a, r), (b, r)], n);
    let (low, high) = (0.17, 1.02);
    for z in [low, high] {
        s += &tube(&paint, [x, 0., z], [RIGHT + 0.045, 0., z], 0.021, sides);
    }
    if q == Quality::Blockout {
        for i in 1..5 {
            let x = x + 0.4 * i as f64;
            s += &tube(&steel, [x, 0., low], [x, 0., high], 0.012, 4);
        }
        return s;
    }
    s += &stack(
        &steel,
        [x, 0., 0.],
        &round(sides),
        &[[0.034, 1.066], [0.034, 1.084], [0.022, 1.097], [0.008, 1.1]],
    );
    s += &stack(
        &steel,
        [x, 0., 0.],
        &rect([0.052, 0.052], 0.01),
        &[[1., 0.103], [1., 0.113]],
    );
    for (u, v) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] {
        let at = [x + 0.036 * u, 0.036 * v, 0.113];
        s += &stack(
            &steel,
            at,
            &round(6),
            &[[0.009, 0.], [0.009, 0.007], [0.005, 0.011]],
        );
    }
    // Couplings where the tubes meet the post, with their bolts.
    for z in [low, high] {
        s += &stack(
            &steel,
            [x, 0., z],
            &round(sides),
            &[
                [0.035, -0.032],
                [0.039, -0.028],
                [0.039, 0.028],
                [0.035, 0.032],
            ],
        );
        s += &tube(&steel, [x + 0.03, 0., z], [x + 0.078, 0., z], 0.027, sides);
        for y in [-1., 1.] {
            s += &stud(&paint, [x + 0.06, 0.026 * y, z], [0., y, 0.], 0.009, 6);
        }
    }
    // Every wire bends to and fro between its two neighbours.
    let n = q.pick(8, 15, 19);
    let first = x + 0.045;
    let cell = (RIGHT + 0.025 - first) / n as f64;
    let rows = ((high - low) / cell).round() as usize;
    let rise = (high - low) / rows as f64;
    let r = q.pick(0.004, 0.0046, 0.0042);
    for i in 0..n {
        let mid = first + (i as f64 + 0.5) * cell;
        let line: Vec<_> = (0..=rows)
            .map(|k| {
                // The ends of both rows hook into each other.
                let side = if (k + i) % 2 == 0 { -1. } else { 1. };
                (
                    [
                        mid + side * (0.5 * cell + 0.4 * r),
                        side * 0.9 * r,
                        low + k as f64 * rise,
                    ],
                    r,
                )
            })
            .collect();
        s += &rod(&steel, &line, q.pick(3, 3, 5));
    }
    s
}
/// Squared posts, rails with wedged tenons and a halved cross between them.
fn fence_timber(g: &mut Good) -> String {
    let q = g.q;
    let (along, dark) = (g.mat("Board"), g.mat("Frame"));
    let brace = g.own(
        "FenceBrace",
        "8a6643 detail=wood contrast=.4 edges=.2 rough=.76 smooth=30",
    );
    let x = LEFT + 0.065;
    let c = q.pick(0., 0.012, 0.012);
    let post = rect([0.065, 0.065], c);
    let mut s = stack(&dark, [x, 0., 0.], &post, &[[1., 0.], [1., 0.985]]);
    let cap = rect([0.07, 0.07], q.pick(0., 0.004, 0.004));
    s += &stack(
        &dark,
        [x, 0., 0.],
        &cap,
        &[[0.9, 0.98], [1., 0.995], [1., 1.03], [0.06, 1.1]],
    );
    let [low, high] = [0.24, 0.84];
    for (z, h, w) in [(low, 0.055, 0.032), (high, 0.055, 0.032)] {
        s += &timber(q, &along, [[x, 0., z], [RIGHT + 0.03, 0., z]], Z, [w, h], c);
    }
    // A handrail with a sloping top lies on the upper rail.
    let top = [
        [-0.048, 0.89],
        [0.048, 0.89],
        [0.048, 0.915],
        [0., 0.935],
        [-0.048, 0.915],
    ];
    let ring = |x: f64| top.map(|[y, z]| [x, y, z]).to_vec();
    s += &skin(&along, &[ring(x), ring(RIGHT + 0.03)], "");
    // Two crosses between short studs.
    let from = LEFT + 0.13;
    let mid = 0.5 * (from + RIGHT);
    s += &timber(
        q,
        &dark,
        [[mid, 0., low], [mid, 0., high]],
        Y,
        [0.04, 0.028],
        c,
    );
    let (a, b) = (low + 0.045, high - 0.045);
    for [u, v] in [[from - 0.01, mid - 0.03], [mid + 0.03, RIGHT + 0.01]] {
        let d = 0.03;
        s += &timber(
            q,
            &brace,
            [[u, -0.0015, a + d], [v, -0.0015, b - d]],
            Y,
            [0.034, 0.021],
            0.6 * c,
        );
        s += &timber(
            q,
            &brace,
            [[u, 0.0015, b - d], [v, 0.0015, a + d]],
            Y,
            [0.034, 0.021],
            0.6 * c,
        );
        if q != Quality::Blockout {
            for y in [-1., 1.] {
                let p = [0.5 * (u + v), 0.0215 * y, 0.5 * (a + b)];
                s += &stud(&dark, p, [0., y, 0.], 0.014, q.pick(4, 6, 10));
            }
        }
    }
    if q != Quality::Blockout {
        for z in [low, high] {
            for y in [-1., 1.] {
                // Pegs through the post, wedges beside the tenon.
                for d in [-0.024, 0.024] {
                    s += &stud(
                        &along,
                        [x + 0.012, 0.0645 * y, z + d],
                        [0., y, 0.],
                        0.0095,
                        q.pick(4, 6, 10),
                    );
                }
                s += &stud(
                    &along,
                    [mid, 0.0315 * y, z],
                    [0., y, 0.],
                    0.0095,
                    q.pick(4, 6, 10),
                );
            }
        }
    }
    s
}
/// Stems that cross in pointed arches below a winding rail.
fn fence_elven(g: &mut Good) -> String {
    let q = g.q;
    let (pale, wood, gold) = (g.mat("Frame"), g.mat("Wood"), g.mat("Metal"));
    let green = g.own(
        "FenceLeaf",
        "7d9469 detail=foliage frequency=8 contrast=.28 bump=.04 rough=.6 smooth=60",
    );
    let x = LEFT + 0.065;
    let sides = q.pick(5, 7, 10);
    let mut s = String::new();
    // Three stems wind around each other and hold a bud.
    let steps = q.pick(4, 9, 26);
    for i in 0..3 {
        let line: Vec<_> = (0..=steps)
            .map(|k| {
                let f = k as f64 / steps as f64;
                let spread = 0.02
                    + 0.024 * (1. - f) * (1. - f) * (1. - f) * (1. - f)
                    + 0.012 * ease(0.86, 1., f);
                let p = polar(i as f64 / 3. + 0.9 * f, spread, 0.95 * f);
                ([p[0] + x, p[1], p[2]], mix(0.0255, 0.0155, f))
            })
            .collect();
        s += &rod(&pale, &line, sides);
    }
    let bud = smooth(
        &[
            [0.012, 0.92],
            [0.024, 0.95],
            [0.029, 0.985],
            [0.021, 1.04],
            [0.007, 1.085],
            [0.0015, 1.1],
        ],
        q.pick(1, 1, 2),
    );
    s += &stack(&gold, [x, 0., 0.], &round(q.pick(6, 9, 16)), &bud);
    let petals = q.pick(3, 4, 5);
    for i in 0..petals {
        let path = smooth(
            &[
                [0.022, 0.915],
                [0.033, 0.95],
                [0.036, 0.99],
                [0.042, 1.03],
                [0.056, 1.055],
            ],
            q.pick(1, 1, 2),
        );
        s += &petal(
            &green,
            [x, 0., 0.],
            (i as f64 + 0.5) / petals as f64,
            &path,
            0.019,
            0.003,
        );
    }
    // The rail swings once per section, so that every end meets the next post.
    let rail = |x: f64| 0.84 + 0.035 * libm::cos(0.5 * TAU * (x - LEFT) * 2.);
    let line: Vec<_> = (0..=q.pick(8, 14, 40))
        .map(|k| {
            let u = mix(x, RIGHT + 0.05, k as f64 / q.pick(8, 14, 40) as f64);
            ([u, 0.012 * wave(u), rail(u)], 0.021)
        })
        .collect();
    s += &rod(&pale, &line, sides);
    // Two stems leave each root and lean over to its neighbours, so that they
    // cross in pointed arches.
    let n = q.pick(4, 6, 6);
    let first = LEFT + 0.13;
    let step = (RIGHT - first) / n as f64;
    let fine = q.pick(3, 4, 12);
    for i in 0..=n {
        let foot = first + i as f64 * step;
        for side in [-1., 1.] {
            if i == 0 && side < 0. || i == n && side > 0. {
                continue;
            }
            let line: Vec<_> = (0..=fine)
                .map(|k| {
                    let f = k as f64 / fine as f64;
                    let u = foot + side * step * (ease(0.12, 1.02, f) + 0.012 * wave(f));
                    let z = mix(0.004, rail(u), f);
                    (
                        [u, side * 0.0135, z],
                        mix(0.02, 0.0105, f) + 0.007 * (1. - ease(0., 0.12, f)),
                    )
                })
                .collect();
            s += &rod(&wood, &line, q.pick(4, 5, 8));
        }
        if q == Quality::Blockout || i == n {
            continue;
        }
        // A golden bud where two of them part again, a drop below the rail.
        let m = foot + 0.5 * step;
        let top = rail(m);
        s += &stack(
            &gold,
            [m, 0., 0.51 * top - 0.03],
            &round(q.pick(5, 5, 12)),
            &[
                [0.002, 0.],
                [0.019, 0.022],
                [0.024, 0.04],
                [0.012, 0.068],
                [0.002, 0.095],
            ],
        );
        s += &rod(
            &gold,
            &[([m, 0., top], 0.0045), ([m, 0., top - 0.075], 0.004)],
            4,
        );
        s += &stack(
            &gold,
            [m, 0., top - 0.16],
            &round(q.pick(5, 5, 12)),
            &[
                [0.001, 0.],
                [0.014, 0.022],
                [0.018, 0.04],
                [0.01, 0.068],
                [0.004, 0.09],
            ],
        );
        for y in [-1., 1.] {
            // A leaf at the foot of every arch.
            let d = unit([0.35 * y, 0.35 * y, 1.]);
            let out = unit(go([0., y, 0.], -d[1] * y, d));
            s += &leaf(
                q,
                &green,
                [m + 0.006 * y, 0.012 * y, 0.51 * top - 0.012],
                [d, out],
                [0.13, 0.05, 0.1],
            );
        }
    }
    if q != Quality::Blockout {
        // Leaves on both sides of the rail.
        let n = q.pick(8, 9, 22);
        for i in 0..n {
            let u = mix(LEFT + 0.17, RIGHT - 0.03, i as f64 / (n - 1) as f64);
            let y = if i % 2 == 0 { -1. } else { 1. };
            let up = if i % 4 < 2 { 1. } else { -0.8 };
            let d = unit([0.8, 0.28 * y, 0.7 * up]);
            let out = unit(go([0., y, 0.], -0.28, d));
            let l = g.rng.between(0.08, 0.115);
            s += &leaf(
                q,
                &green,
                [u, 0.012 * wave(u) + 0.01 * y, rail(u)],
                [d, out],
                [l, 0.42 * l, -0.12],
            );
        }
    }
    s
}
/// Stone posts with bronze bands and a parapet of nested diamonds.
fn fence_dwarven(g: &mut Good) -> String {
    let q = g.q;
    let (stone, bronze) = (g.mat("Frame"), g.mat("Metal"));
    let pale = g.own(
        "FenceTrim",
        "8f9495 detail=hewn bump=.3 edges=.3 dirt=.35 streaks=.25 smooth=20",
    );
    let inlay = g.own(
        "FenceInlay",
        "a8431f detail=oxide frequency=9 contrast=.4 bump=.03 rough=.4 smooth=20",
    );
    let x = LEFT + 0.1;
    let c = q.pick(0., 0.014, 0.014);
    let outline = |a: f64, b: f64| rect([a, b], c);
    let tier = |mat: &str, a: f64, b: f64, z: Flat| {
        let k = 1. - c / a;
        let c = c.max(0.002);
        stack(
            mat,
            [x, 0., 0.],
            &outline(a, b),
            &[[k, z[0]], [1., z[0] + c], [1., z[1] - c], [k, z[1]]],
        )
    };
    let mut s = tier(&stone, 0.1, 0.07, [0., 0.16]);
    s += &tier(&stone, 0.084, 0.058, [0.14, 0.88]);
    s += &tier(&pale, 0.094, 0.065, [0.86, 0.94]);
    s += &tier(&pale, 0.1, 0.07, [0.925, 1.02]);
    s += &stack(
        &stone,
        [x, 0., 0.],
        &outline(0.084, 0.058),
        &[[1., 1.01], [1., 1.03], [0.4, 1.085]],
    );
    s += &stack(
        &bronze,
        [x, 0., 0.],
        &outline(0.04, 0.034),
        &[[1., 1.07], [1., 1.082], [0.5, 1.1]],
    );
    let z = [0.225, 0.3, 0.79, 0.86];
    let c = q.pick(0., 0.012, 0.012);
    s += &hewn(q, &stone, [x, -0.056, 0.], [RIGHT + 0.03, 0.056, 0.2], c);
    s += &hewn(
        q,
        &pale,
        [x, -0.045, 0.19],
        [RIGHT + 0.03, 0.045, z[0]],
        0.6 * c,
    );
    s += &hewn(q, &pale, [x, -0.06, z[2]], [RIGHT + 0.03, 0.06, 0.9], c);
    let bar = |mat: &str, a: Flat, b: Flat, w: f64, d: f64| {
        timber(
            q,
            mat,
            [[a[0], 0., a[1]], [b[0], 0., b[1]]],
            Y,
            [w, d],
            0.3 * c,
        )
    };
    // Diamonds side by side between the parapet and the rail.
    let n = q.pick(3, 4, 4);
    let from = LEFT + 0.19;
    let half = 0.5 * (RIGHT + 0.012 - from) / n as f64;
    let (low, high) = (z[0] - 0.008, z[2] + 0.008);
    let mid = 0.5 * (low + high);
    let tall = mid - low;
    for i in 0..n {
        let m = from + (2 * i + 1) as f64 * half;
        let ring = |k: f64| {
            [
                [m, mid - k * tall],
                [m + k * half, mid],
                [m, mid + k * tall],
                [m - k * half, mid],
            ]
        };
        let frame = |mat: &str, k: f64, w: f64, d: f64| {
            // The four bars are one loop with mitred corners.
            let (a, b) = (ring(k), ring(k - w));
            let line: Vec<_> = (0..4)
                .map(|j| {
                    let ([x, z], [u, v]) = (a[j], b[j]);
                    let e = (0.25 * w).min(0.04);
                    let near = |t: f64| [mix(x, u, t), mix(z, v, t)];
                    let ([p, r], [e, f]) = (near(e / w), near(1. - e / w));
                    vec![
                        [x, -0.7 * d, z],
                        [p, -d, r],
                        [e, -d, f],
                        [u, -0.7 * d, v],
                        [u, 0.7 * d, v],
                        [e, d, f],
                        [p, d, r],
                        [x, 0.7 * d, z],
                    ]
                })
                .collect();
            skin(mat, &line, LOOP)
        };
        s += &frame(&stone, 1., 0.23, 0.036);
        if q == Quality::Blockout {
            continue;
        }
        s += &frame(&bronze, 0.62, 0.11, 0.022);
        let gem: Vec<Flat> = ring(0.36).to_vec();
        s += &board(q, &stone, &gem, [-0.026, 0.026], q.pick(0., 0., 0.012));
        s += &board(q, &inlay, &ring(0.19), [-0.031, 0.031], 0.006);
        // Spokes hold the inner shapes.
        for [u, v] in [[0., 1.], [1., 0.]] {
            let a = |k: f64| [m + k * u * half, mid + k * v * tall];
            s += &bar(&bronze, a(-0.8), a(0.8), 0.009, 0.013);
        }
        // Stones fill the corners above and below.
        for side in [-1., 1.] {
            let edge = if side > 0. { high } else { low };
            let k = 0.6;
            let tip = [m + half, edge - side * k * tall];
            let line = [
                [m + half - k * half, edge],
                tip,
                [m + half + k * half, edge],
            ];
            if i + 1 < n {
                s += &board(q, &stone, &line, [-0.03, 0.03], 0.012);
                let small = shrink(&line, 0.05);
                s += &board(q, &bronze, &small, [-0.034, 0.034], q.pick(0., 0., 0.004));
            }
        }
    }
    if q != Quality::Blockout {
        for z in [0.22, 0.79] {
            let k = 0.02;
            let line = outline(0.089, 0.063);
            s += &stack(
                &bronze,
                [x, 0., z],
                &line,
                &[[0.97, -k - 0.004], [1., -k], [1., k], [0.97, k + 0.004]],
            );
            for y in [-1., 1.] {
                for u in [-0.05, 0., 0.05] {
                    s += &stud(
                        &bronze,
                        [x + u, 0.063 * y, z],
                        [0., y, 0.],
                        0.0085,
                        q.pick(4, 4, 9),
                    );
                }
            }
        }
        for y in [-1., 1.] {
            // A bronze lozenge on the post.
            for (mat, a, h, d) in [
                (&bronze, 0.044, 0.15, 0.064),
                (&stone, 0.031, 0.108, 0.0675),
                (&inlay, 0.018, 0.062, 0.071),
            ] {
                let line = [
                    [x, 0.505 - h],
                    [x + a, 0.505],
                    [x, 0.505 + h],
                    [x - a, 0.505],
                ];
                let depth = if y > 0. { [0.05, d] } else { [-d, -0.05] };
                s += &board(q, mat, &line, depth, q.pick(0., 0., 0.003));
            }
            let n = q.pick(4, 7, 9);
            for i in 0..n {
                let u = LEFT + 0.3 + 1.6 * i as f64 / (n - 1) as f64;
                s += &stud(
                    &bronze,
                    [u, 0.06 * y, 0.845],
                    [0., y, 0.],
                    0.011,
                    q.pick(4, 5, 9),
                );
            }
        }
    }
    s
}
/// A row of small arches on a tiled foot between domed posts.
fn fence_desert(g: &mut Good) -> String {
    let q = g.q;
    let (plaster, brass, wood) = (g.mat("Frame"), g.mat("Metal"), g.mat("Wood"));
    let clay = g.own(
        "FenceClay",
        "d4a47c detail=stone frequency=3 contrast=.14 bump=.05 rough=.92 smooth=40",
    );
    let tile = g.own(
        "FenceTile",
        "2387b2 detail=stone frequency=7 contrast=.24 bump=.012 rough=.27 smooth=20",
    );
    let x = LEFT + 0.07;
    let c = q.pick(0., 0.008, 0.008);
    let outline = rect([0.07, 0.07], c);
    let mut s = stack(
        &clay,
        [x, 0., 0.],
        &outline,
        &[
            [1., 0.],
            [1., 0.12],
            [0.86, 0.135],
            [0.86, 0.86],
            [0.96, 0.89],
            [1., 0.9],
            [1., 0.945],
            [0.8, 0.955],
        ],
    );
    let dome = [
        [0.05, 0.945],
        [0.056, 0.968],
        [0.054, 0.995],
        [0.038, 1.03],
        [0.014, 1.055],
        [0.006, 1.068],
    ];
    s += &stack(
        &plaster,
        [x, 0., 0.],
        &round(q.pick(8, 12, 22)),
        &smooth(&dome, q.pick(1, 1, 2)),
    );
    s += &stack(
        &brass,
        [x, 0., 0.],
        &round(q.pick(5, 8, 12)),
        &[[0.007, 1.06], [0.013, 1.072], [0.007, 1.084], [0.001, 1.1]],
    );
    let to = RIGHT + 0.015;
    s += &hewn(q, &clay, [x, -0.05, 0.], [to, 0.05, 0.075], c);
    s += &hewn(q, &clay, [x, -0.036, 0.07], [to, 0.036, 0.255], c);
    s += &hewn(q, &plaster, [x, -0.047, 0.25], [to, 0.047, 0.29], c);
    s += &hewn(q, &plaster, [x, -0.047, 0.83], [to, 0.047, 0.875], c);
    let n = q.pick(4, 5, 6);
    let from = LEFT + 0.13;
    let step = (RIGHT + 0.008 - from) / n as f64;
    if q == Quality::Blockout {
        for i in 0..=n {
            let u = from + i as f64 * step;
            s += &block(&plaster, [u - 0.03, -0.02, 0.28], [u + 0.03, 0.02, 0.84]);
        }
        return s;
    }
    for i in 0..n {
        let m = from + (i as f64 + 0.5) * step;
        let half = 0.5 * step + 0.0005;
        // One arch is a ring of the wall, `gate` gives both of its faces.
        let place = |[u, z]: Flat, d: f64| [m + u, if d > 0. { 0.02 } else { -0.02 }, z];
        s += &gate(&plaster, half, [0.285, 0.835], q.pick(4, 6, 12), &place);
        // Turned spindles in the opening.
        let r = 0.84 * half * 0.845;
        for k in [-0.36, 0.36] {
            let line = [
                [0.009, 0.285],
                [0.009, 0.35],
                [0.014, 0.362],
                [0.008, 0.376],
                [0.013, 0.46],
                [0.008, 0.545],
                [0.014, 0.558],
                [0.009, 0.57],
                [0.009, 0.815],
            ];
            let plain = [line[0], line[3], line[4], line[5], line[8]];
            let line = q.pick(&plain[..], &plain, &line);
            s += &stack(
                &wood,
                [m + 2. * k * r, 0., 0.],
                &round(q.pick(4, 4, 9)),
                line,
            );
        }
        for z in [0.36, 0.562] {
            s += &rod(
                &wood,
                &[
                    ([m - r - 0.01, 0., z], 0.007),
                    ([m + r + 0.01, 0., z], 0.007),
                ],
                q.pick(4, 4, 7),
            );
        }
        for y in [-1., 1.] {
            // Tiles in turns of a star and a diamond.
            let tilt = if y > 0. {
                [0.03, 0.0405]
            } else {
                [-0.0405, -0.03]
            };
            let bed = if y > 0. {
                [0.03, 0.038]
            } else {
                [-0.038, -0.03]
            };
            let w = 0.5 * step - 0.006;
            s += &board(
                q,
                &tile,
                &[[m - w, 0.09], [m + w, 0.09], [m + w, 0.235], [m - w, 0.235]],
                bed,
                q.pick(0., 0., 0.002),
            );
            let (a, b) = (0.066, 0.066);
            let star = [
                [0.38, 0.38],
                [1., 0.],
                [0.38, -0.38],
                [0., -1.],
                [-0.38, -0.38],
                [-1., 0.],
                [-0.38, 0.38],
                [0., 1.],
            ];
            let ring = |k: f64, d: f64| {
                star.map(|[u, v]| [m + u * k * a, d, 0.1625 + v * k * b])
                    .to_vec()
            };
            let [back, front] = if y > 0. { tilt } else { [tilt[1], tilt[0]] };
            s += &skin(
                &plaster,
                &if q == Quality::Hero {
                    vec![
                        ring(1., back),
                        ring(1., front - 0.001 * y),
                        ring(0.9, front),
                    ]
                } else {
                    vec![ring(1., back), ring(0.96, front)]
                },
                "",
            );
            for u in [-1., 1.].into_iter().take(q.pick(0, 0, 2)) {
                let at = |v: f64| m + u * (w - 0.006 - v);
                let line = [[at(0.), 0.12], [at(0.034), 0.1625], [at(0.), 0.205]];
                s += &board(q, &brass, &line, tilt, q.pick(0., 0., 0.002));
            }
        }
    }
    // A crest of steps along the top.
    let n = 2 * n;
    let step = 0.5 * step;
    for i in 0..n {
        let m = from + (i as f64 + 0.5) * step;
        for (w, z) in [
            (0.4, [0.87, 0.9]),
            (0.26, [0.895, 0.925]),
            (0.12, [0.92, 0.95]),
        ]
        .into_iter()
        .take(q.pick(2, 2, 3))
        {
            s += &hewn(
                q.pick(q, Quality::Blockout, q),
                &plaster,
                [m - w * step, -0.024 - 0.01 * w, z[0]],
                [m + w * step, 0.024 + 0.01 * w, z[1]],
                0.003,
            );
        }
    }
    s
}
/// White posts with lights and panels between two dark rails.
fn fence_station(g: &mut Good) -> String {
    let q = g.q;
    let (white, grey, dark, steel, glow) = (
        g.mat("Wood"),
        g.mat("Board"),
        g.mat("Frame"),
        g.mat("Metal"),
        g.mat("Glow"),
    );
    let accent = g.own(
        "FenceMark",
        "c4501c detail=plain edges=.3 dirt=.15 rough=.5 smooth=24",
    );
    let x = LEFT + 0.08;
    let c = q.pick(0.001, 0.016, 0.016);
    let tier = |mat: &str, [a, b]: Flat, z: Flat, c: f64| {
        let k = |d: f64| 1. - d / b;
        stack(
            mat,
            [x, 0., 0.],
            &rect([a, b], q.pick(0., c + 0.004, c + 0.004)),
            &[[k(c), z[0]], [1., z[0] + c], [1., z[1] - c], [k(c), z[1]]],
        )
    };
    let mut s = tier(&dark, [0.08, 0.07], [0., 0.05], 0.3 * c);
    s += &tier(&white, [0.074, 0.066], [0.05, 0.5], c);
    s += &tier(&dark, [0.06, 0.054], [0.04, 1.05], 0.2 * c);
    s += &tier(&white, [0.074, 0.066], [0.512, 1.02], c);
    s += &tier(&grey, [0.07, 0.062], [1.032, 1.1], c);
    let to = RIGHT + 0.03;
    s += &hewn(q, &dark, [x, -0.034, 0.09], [to, 0.034, 0.17], 0.6 * c);
    s += &hewn(q, &dark, [x, -0.03, 0.86], [to, 0.03, 0.92], 0.5 * c);
    s += &hewn(q, &white, [x, -0.047, 0.915], [to, 0.047, 0.975], c);
    let from = LEFT + 0.16;
    let n = q.pick(2, 3, 3);
    let step = (RIGHT - from) / n as f64;
    for i in 0..n {
        let (a, b) = (
            from + i as f64 * step + 0.02,
            from + (i + 1) as f64 * step - 0.02,
        );
        let (l, h) = (0.2, 0.83);
        // Panels stand on short feet between the rails.
        let k = 0.06;
        let frame = [
            [a + k, l],
            [b - k, l],
            [b, l + k],
            [b, h - k],
            [b - k, h],
            [a + k, h],
            [a, h - k],
            [a, l + k],
        ];
        s += &board(q, &white, &frame, [-0.022, 0.022], 0.008);
        if q == Quality::Blockout {
            s += &block(&dark, [a + 0.1, -0.012, 0.15], [b - 0.1, 0.012, 0.88]);
            continue;
        }
        let inner = shrink(&frame, 0.05);
        s += &board(q, &dark, &inner, [-0.0245, 0.0245], 0.003);
        for u in [a + 0.13, b - 0.13] {
            for z in [[0.16, 0.21], [0.82, 0.87]] {
                s += &hewn(
                    q,
                    &steel,
                    [u - 0.02, -0.013, z[0]],
                    [u + 0.02, 0.013, z[1]],
                    0.003,
                );
            }
        }
        if i == 1 {
            // Louvres in the middle, plates with a mark beside it.
            for j in 0..7 {
                let z = 0.315 + 0.067 * j as f64;
                let ring = |x: f64| {
                    [
                        [0., -0.022],
                        [0.031, -0.004],
                        [0.031, 0.006],
                        [-0.031, 0.006],
                        [-0.031, -0.004],
                    ]
                    .map(|[y, d]| [x, y, z + d])
                    .to_vec()
                };
                s += &skin(&grey, &[ring(a + 0.075), ring(b - 0.075)], "");
            }
        } else {
            let plate = shrink(&frame, 0.075);
            s += &board(q, &grey, &plate, [-0.029, 0.029], 0.004);
            for y in [-1., 1.] {
                let y = if y > 0. {
                    [0.02, 0.0315]
                } else {
                    [-0.0315, -0.02]
                };
                let m = 0.5 * (a + b);
                let bar = |u: f64| {
                    [
                        [m + u - 0.03, 0.44],
                        [m + u - 0.005, 0.44],
                        [m + u + 0.03, 0.57],
                        [m + u + 0.005, 0.57],
                    ]
                };
                s += &(board(q, &accent, &bar(-0.045), y, 0.002)
                    + &board(q, &accent, &bar(0.), y, 0.002)
                    + &board(q, &accent, &bar(0.045), y, 0.002));
            }
        }
    }
    for y in [-1., 1.] {
        let slab = |mat: &str, x: Flat, y0: Flat, z: Flat, c: f64| {
            let (a, b) = (y * y0[0], y * y0[1]);
            hewn(q, mat, [x[0], a.min(b), z[0]], [x[1], a.max(b), z[1]], c)
        };
        // Light below the handrail and in the posts.
        s += &slab(
            &glow,
            [LEFT + 0.15, RIGHT + 0.012],
            [0.026, 0.0345],
            [0.882, 0.899],
            0.002,
        );
        s += &slab(
            &dark,
            [x - 0.03, x + 0.03],
            [0.05, 0.0675],
            [0.57, 0.96],
            0.006,
        );
        s += &slab(
            &glow,
            [x - 0.0095, x + 0.0095],
            [0.05, 0.0695],
            [0.6, 0.93],
            0.002,
        );
        if q != Quality::Blockout {
            for z in [0.1, 0.45] {
                for u in [-0.038, 0.038] {
                    s += &stud(&steel, [x + u, 0.066 * y, z], [0., y, 0.], 0.009, 6);
                }
            }
            s += &slab(
                &grey,
                [x - 0.03, x + 0.03],
                [0.05, 0.0685],
                [0.17, 0.38],
                0.006,
            );
        }
    }
    s
}
/// Leaning poles tied to pairs of stakes, a carved post and painted shields.
fn fence_nordic(g: &mut Good) -> String {
    let q = g.q;
    let (dark, wood, iron) = (g.mat("Frame"), g.mat("Wood"), g.mat("Metal"));
    let pale = g.own(
        "FenceCarve",
        "b28a58 detail=wood contrast=.4 edges=.2 rough=.6 smooth=44",
    );
    let red = g.own(
        "FenceRed",
        "77342a detail=wood contrast=.3 age=.3 rough=.86 smooth=40",
    );
    let blue = g.own(
        "FenceBlue",
        "3b5262 detail=wood contrast=.3 age=.3 rough=.86 smooth=40",
    );
    let cord = g.own(
        "FenceCord",
        "a08a62 detail=fabric frequency=16 contrast=.4 bump=.14 rough=.95 smooth=50",
    );
    let x = LEFT + 0.066;
    let sides = q.pick(6, 10, 18);
    let ring = |mat: &str, rows: &[Flat]| stack(mat, [x, 0., 0.], &round(sides), rows);
    let mut s = ring(
        &dark,
        &[
            [0.066, 0.],
            [0.064, 0.2],
            [0.06, 0.7],
            [0.058, 0.86],
            [0.045, 0.885],
        ],
    );
    // The beast looks along the fence.
    let neck = smooth(
        &[
            [x, 0.86, 0.042, 0.036],
            [x - 0.004, 0.92, 0.036, 0.031],
            [x - 0.008, 0.965, 0.034, 0.03],
            [x, 1.0, 0.036, 0.031],
        ],
        q.pick(1, 1, 3),
    );
    let rows: Vec<_> = neck
        .iter()
        .map(|[x, z, a, b]| ([*x, 0., *z], [*a, *b]))
        .collect();
    let outline = q.pick(rect([1., 1.], 0.), rect([1., 1.], 0.5), round(12));
    s += &sweep(&dark, &outline, &rows, Y, "");
    s += &beast(q, &dark, &pale, [x, 0., 1.004], [1., 0., 0.], 0.15);
    if q != Quality::Blockout {
        for z in [0.56, 0.8] {
            s += &ring(
                &pale,
                &[
                    [0.058, z],
                    [0.0665, z + 0.004],
                    [0.0665, z + 0.018],
                    [0.058, z + 0.022],
                ],
            );
        }
        let braid = Braid {
            strands: 3,
            waves: 4,
            half: 0.074,
            width: 0.026,
            relief: 0.0045,
            fine: q.pick(4, 6, 12),
        };
        s += &braid.draw(&pale, 1., &|u, v, d| {
            let p = polar(u, 0.0605 + d, 0.691 + v);
            [p[0] + x, p[1], p[2]]
        });
    }
    // Two pairs of stakes hold the leaning poles between them.
    let stakes = [LEFT + 0.6, LEFT + 1.28];
    let n = q.pick(4, 6, 7);
    let k = q.pick(4, 6, 9);
    for (i, u) in stakes.iter().enumerate() {
        for y in [-1., 1.] {
            let top = 0.96 + 0.03 * wave(0.3 * i as f64 + 0.2 * y);
            let line = [
                ([*u, 0.043 * y, 0.], 0.02),
                ([u + 0.004, 0.041 * y, top - 0.05], 0.018),
                ([u + 0.004, 0.041 * y, top], 0.004),
            ];
            s += &rod(&dark, &line, k);
        }
    }
    // The poles rise to the right. The lowest ones begin on the ground.
    let rise = 0.34;
    let n = n + 2;
    for i in 0..n {
        let z = mix(-0.24, 0.62, i as f64 / (n - 1) as f64);
        let r = g.rng.between(0.021, 0.027);
        let at = |u: f64, d: f64| {
            (
                [u, d, z + rise * (0.5 * (u - LEFT))],
                r * (1.06 - 0.06 * (u - LEFT)),
            )
        };
        let a = (LEFT + 0.05).max(LEFT + 2. * (r - z) / rise);
        let b = RIGHT + 0.03;
        let bend = g.rng.between(-0.007, 0.007);
        s += &rod(&wood, &[at(a, 0.), at(mix(a, b, 0.45), bend), at(b, 0.)], k);
    }
    if q == Quality::Blockout {
        return s;
    }
    for u in stakes {
        for z in q.pick(&[0.5][..], &[0.3, 0.68], &[0.26, 0.5, 0.75]) {
            // Withies around both stakes.
            for d in [0., 0.018] {
                let m = q.pick(6, 8, 14);
                let rows: Vec<_> = (0..m)
                    .map(|i| {
                        let [a, b, _] = polar(i as f64 / m as f64, 1., 0.);
                        (
                            [
                                u + 0.026 * a,
                                0.066 * b * (1. - 0.16 * a * a),
                                z + d + 0.012 * a,
                            ],
                            [0.0082, 0.0082],
                        )
                    })
                    .collect();
                s += &sweep(&cord, &round(q.pick(4, 4, 7)), &rows, Z, LOOP);
            }
        }
    }
    // A shield on each side, painted in quarters.
    for (u, y, paint) in [(LEFT + 0.94, -1., &red), (LEFT + 1.64, 1., &blue)] {
        let place = |[a, b]: Flat, d: f64| [u - y * a, y * (0.019 + d), 0.53 + b];
        s += &shield(q, [&dark, paint, &pale, &iron], 0.205, &place);
    }
    s
}
/// Black thorns and bone ribs behind a winding bramble.
fn fence_underworld(g: &mut Good) -> String {
    let q = g.q;
    let (dark, stone, bone, glow) = (g.mat("Wood"), g.mat("Board"), g.mat("Frame"), g.mat("Glow"));
    let x = LEFT + 0.08;
    let mut s = String::new();
    // Shards lean against each other around a cold light.
    let shard = |mat: &str, at: Flat, lean: Flat, w: Flat, h: f64| {
        let rows = [(1., 0.), (1.05, 0.12), (0.8, 0.62), (0.5, 0.86), (0.05, 1.)];
        // Low splinters need no waist.
        let low = h < 0.3 && q != Quality::Hero;
        let rings: Vec<_> = rows
            .iter()
            .filter(|r| !low || ![0.12, 0.86].contains(&r.1))
            .map(|(k, f)| {
                [
                    [-1., -0.5],
                    [-0.1, -1.],
                    [1., -0.35],
                    [0.75, 0.7],
                    [-0.6, 0.9],
                ]
                .map(|[u, v]| {
                    [
                        at[0] + lean[0] * f + u * k * w[0],
                        at[1] + lean[1] * f + v * k * w[1],
                        h * f,
                    ]
                })
                .to_vec()
            })
            .collect();
        skin(mat, &rings, "")
    };
    s += &shard(&stone, [x - 0.012, 0.], [0.012, 0.], [0.05, 0.052], 1.1);
    s += &shard(
        &dark,
        [x + 0.034, -0.03],
        [0.012, 0.01],
        [0.036, 0.034],
        0.74,
    );
    s += &shard(
        &dark,
        [x - 0.04, 0.03],
        [0.004, -0.01],
        [0.034, 0.036],
        0.56,
    );
    if q != Quality::Blockout {
        s += &shard(&stone, [x + 0.04, 0.034], [0.018, 0.], [0.03, 0.026], 0.4);
        s += &shard(
            &stone,
            [x - 0.034, -0.034],
            [-0.006, 0.],
            [0.032, 0.026],
            0.32,
        );
        for y in [-1., 1.] {
            // A crack in the tallest one.
            let line = [
                [0.012, 0.44],
                [-0.012, 0.52],
                [0.008, 0.62],
                [-0.01, 0.71],
                [0.004, 0.8],
            ];
            let rows: Vec<_> = line
                .iter()
                .enumerate()
                .map(|(i, [u, z])| {
                    let k = [0.0025, 0.0075, 0.008, 0.006, 0.0015][i];
                    let w = 0.052 * (1.07 - 0.42 * ease(0.1, 0.9, z / 1.1));
                    ([x + u, y * 0.78 * w, *z], [k, 0.011])
                })
                .collect();
            s += &sweep(&glow, &rect([1., 1.], 0.), &rows, Y, "");
        }
    }
    let n = q.pick(6, 11, 11);
    let from = LEFT + 0.15;
    let step = (RIGHT - from) / n as f64;
    let sides = q.pick(4, 4, 7);
    let fine = q.pick(1, 2, 3);
    for i in 0..n {
        let u = from + (i as f64 + 0.5) * step;
        let side = if i % 2 == 0 { 1. } else { -1. };
        if i % 3 == 1 {
            // A rib of bone curves over to its neighbour.
            let line = smooth(
                &[
                    [0.02, 0., 0.033],
                    [0.05, 0.3, 0.027],
                    [0.035, 0.62, 0.022],
                    [-0.03, 0.88, 0.0155],
                    [-0.11, 1.04, 0.0012],
                ],
                fine,
            );
            let rows: Vec<_> = line
                .iter()
                .map(|[d, z, r]| ([u + d, 0., *z], [*r, 1.3 * r]))
                .collect();
            s += &sweep(&bone, &round(q.pick(5, 6, 8)), &rows, Y, "");
        } else {
            // Blades of black glass, each one leaning its own way.
            let top = g.rng.between(0.74, 1.);
            let lean = g.rng.between(-0.045, 0.045);
            let mat = if i % 3 == 0 { &dark } else { &stone };
            let w = [g.rng.between(0.042, 0.056), 0.03];
            s += &shard(mat, [u - 0.5 * lean, 0.012 * side], [lean, 0.], w, top);
        }
        if q != Quality::Blockout {
            // Splinters at the foot.
            for (d, y) in [(0.5, 1.), (0.12, -1.)] {
                let h = g.rng.between(0.09, 0.24);
                let w = g.rng.between(0.026, 0.04);
                s += &shard(
                    &stone,
                    [u + d * step, 0.034 * y * side],
                    [g.rng.between(-0.03, 0.03), 0.],
                    [w, 0.026],
                    h,
                );
            }
        }
    }
    // Brambles hold the row together.
    for (z, turn, r) in [(0.3, 0., 0.0145), (0.72, 0.37, 0.013)] {
        let m = q.pick(6, 15, 36);
        let at = |f: f64| {
            let u = mix(x, RIGHT + 0.03, f);
            // It winds from one side of the thorns to the other.
            let w = (u - from) / step;
            [
                u,
                0.03 * libm::cos(0.5 * TAU * w),
                z + 0.03 * wave(0.5 * (u + 1.) + turn) + 0.012 * wave(1.5 * (u + 1.)),
            ]
        };
        let line: Vec<_> = (0..=m).map(|i| (at(i as f64 / m as f64), r)).collect();
        s += &rod(&dark, &line, sides);
        if q == Quality::Blockout {
            continue;
        }
        let k = q.pick(6, 13, 21);
        for i in 0..k {
            let f = (i as f64 + 0.5) / k as f64;
            let p = at((f * m as f64).round() / m as f64);
            let t = 0.31 * i as f64 + turn;
            let [a, b, _] = polar(t, 1., 0.);
            let l = 0.045;
            let tip = [
                p[0] + 0.35 * l,
                (p[1] + 0.8 * l * a).clamp(-0.068, 0.068),
                p[2] + l * b,
            ];
            s += &rod(&dark, &[(p, 0.62 * r), (tip, 0.0008)], 3);
        }
    }
    s
}

/// A round pavilion in two colours with a cut hem and a pennant.
fn tent_castle(g: &mut Good) -> String {
    let q = g.q;
    let red = canvas(g, "TentRed", "8a2326");
    let cream = canvas(g, "TentCream", "cdbd98");
    let gold = g.own(
        "TentGold",
        "c79a3e detail=fabric frequency=60 contrast=.3 bump=.06 rough=.6 smooth=60",
    );
    let (wood, metal, rope) = (g.mat("Wood"), g.mat("Metal"), cord(g));
    let n = 16;
    let sides = q.pick(4, 6, 10);
    // Turns from +X, the front lies at 0.75.
    let at = |i: f64| 0.75 + i / n as f64;
    let hub = 2.68;
    let roof = |v: f64| hub - 0.64 * libm::pow(v, 0.78);
    let mut s = String::new();
    for i in 0..n {
        let (a, b) = if i % 2 == 0 {
            (&red, &cream)
        } else {
            (&cream, &red)
        };
        // Each length of the roof hangs between two rafters.
        let chord =
            |u: f64| libm::cos(0.5 * TAU / n as f64) / libm::cos(TAU * (u - 0.5) / n as f64);
        let f = |u: f64, v: f64| {
            let [x, y, _] = polar(at(i as f64 + u), mix(0.05, 1.42, v) * chord(u), 0.);
            [x, y, roof(v) - 0.028 * wave(0.5 * u) * wave(0.5 * v)]
        };
        s += &cloth(
            a,
            q.pick([1, 2], [2, 4], [6, 9]),
            [0., 1.],
            [0., 1.],
            0.012,
            &f,
        );
        // Its end is a tongue of the other colour with a golden seam.
        let f = |u: f64, v: f64| {
            let [x, y, _] = polar(at(i as f64 + u), 1.432 * chord(u), 0.);
            [x, y, 2.046 - v * (0.075 + 0.105 * wave(0.5 * u))]
        };
        s += &cloth(
            b,
            q.pick([2, 1], [4, 1], [10, 2]),
            [0., 1.],
            [0., 1.],
            0.012,
            &f,
        );
        if q != Quality::Blockout {
            let line: Vec<_> = (0..=q.pick(2, 4, 10))
                .map(|k| {
                    let u = k as f64 / q.pick(2, 4, 10) as f64;
                    let p = f(u, 1.);
                    ([p[0], p[1], p[2]], 0.0095)
                })
                .collect();
            s += &rod(&gold, &line, q.pick(3, 4, 6));
        }
        // The wall leaves a quarter open.
        if (2..n - 2).contains(&i) {
            let f = |u: f64, v: f64| {
                let edge = (6. * u * (1. - u)).min(1.);
                let fold = 0.03 * (0.25 + v) * wave(2. * u) * edge;
                let r = (1.33 + 0.05 * v) * chord(u) + fold;
                let [x, y, _] = polar(at(i as f64 + u), r, 0.);
                [x, y, mix(2.06, 0.012, v)]
            };
            s += &cloth(
                a,
                q.pick([2, 1], [6, 3], [14, 6]),
                [0., 1.],
                [0., 1.],
                0.012,
                &f,
            );
        }
        let t = at(i as f64);
        if i % 2 == 0 {
            // A curved rafter runs from the hub to every other seam.
            let k = q.pick(2, 4, 8);
            let line: Vec<_> = (0..=k)
                .map(|j| {
                    let v = mix(0.02, 0.95, j as f64 / k as f64);
                    (polar(t, mix(0.05, 1.42, v), roof(v) - 0.028), 0.021)
                })
                .collect();
            s += &rod(&wood, &line, sides);
            if i != 0 {
                let foot = polar(t, 1.302, 0.);
                s += &rod(
                    &wood,
                    &[(foot, 0.03), (polar(t, 1.302, 2.05), 0.026)],
                    sides,
                );
                let [x, y, _] = polar(t + 0.016, 1.625, 0.);
                s += &guy(q, [&rope, &wood], polar(t, 1.41, 2.03), [x, y]);
            }
        }
    }
    for side in [-1., 1.] {
        let p = |t: f64, r: f64| {
            let [x, y, _] = polar(0.75 + side * t, r, 0.);
            [x, y]
        };
        s += &drape(
            q,
            [&red, &gold],
            [p(0.128, 1.355), p(0.09, 1.37)],
            2.03,
            1.05,
        );
        s += &drape(
            q,
            [&cream, &gold],
            [p(0.13, 1.275), p(0.097, 1.28)],
            2.03,
            1.12,
        );
    }
    // The hub, a ball and a pennant.
    let line = [
        [0.075, 2.56],
        [0.085, 2.59],
        [0.085, 2.655],
        [0.05, 2.685],
        [0.02, 2.695],
        [0.014, 2.72],
    ];
    s += &stack(&wood, [0.; 3], &round(q.pick(6, 10, 18)), &line);
    let ball = [
        [0.012, 2.69],
        [0.026, 2.7],
        [0.03, 2.715],
        [0.022, 2.733],
        [0.009, 2.742],
        [0.006, 2.785],
        [0.001, 2.792],
    ];
    s += &stack(&metal, [0.; 3], &round(q.pick(6, 9, 16)), &ball);
    let f = |u: f64, v: f64| {
        [
            0.004 + 0.3 * u,
            0.02 * wave(1.1 * u) * u,
            2.76 - 0.02 * u + (0.5 - v) * 0.05 * (1.06 - u),
        ]
    };
    s += &cloth(
        &red,
        q.pick([2, 1], [6, 1], [14, 2]),
        [0., 1.],
        [0., 1.],
        0.006,
        &f,
    );
    s + &carpet(q, [&red, &gold, &cream], [0., -0.1], [0.52, 1.385], 5)
}

/// Purple cloth over a frame of marble columns and beams.
fn tent_temple(g: &mut Good) -> String {
    let q = g.q;
    let purple = canvas(g, "TentPurple", "6d2f4e");
    let white = canvas(g, "TentWhite", "e2d9c6");
    let gold = g.own(
        "TentGold",
        "cfa04a detail=fabric frequency=60 contrast=.3 bump=.06 rough=.55 smooth=60",
    );
    let (marble, bronze, rope) = (g.mat("Frame"), g.mat("Metal"), cord(g));
    let (cx, cy) = (1.24, 1.2);
    let sides = q.pick(6, 8, 24);
    let shaft = |[x, y]: Flat| {
        // Flutes that end below the capital and above the base.
        let rows = [
            [0.074, 0.125, 0.],
            [0.074, 0.15, 1.],
            [0.073, 0.7, 1.],
            [0.0635, 1.745, 1.],
            [0.063, 1.78, 0.],
        ];
        let rings: Vec<_> = q
            .pick(&[rows[0], rows[4]][..], &rows, &rows)
            .iter()
            .map(|[r, z, deep]| {
                let ring = round(sides);
                let ring = ring.iter().enumerate().map(|(i, [u, v])| {
                    let r = r * (1. - 0.08 * deep * (i % 2) as f64);
                    [x + r * u, y + r * v, *z]
                });
                ring.collect()
            })
            .collect();
        skin(&marble, &rings, "")
    };
    // Small leaves need no more.
    let fine = if q == Quality::Hero {
        Quality::Standard
    } else {
        q
    };
    let mut s = String::new();
    for (x, y) in [(-cx, -cy), (cx, -cy), (cx, cy), (-cx, cy)] {
        let c = [x, y, 0.];
        let cut = q.pick(0., 0.004, 0.004);
        s += &stack(
            &marble,
            c,
            &rect([0.105, 0.105], cut),
            &[[1., 0.], [1., 0.05], [0.96, 0.055]],
        );
        let base = [
            [0.098, 0.05],
            [0.104, 0.068],
            [0.098, 0.086],
            [0.082, 0.096],
            [0.09, 0.112],
            [0.074, 0.125],
        ];
        s += &stack(
            &marble,
            c,
            &round(sides),
            q.pick(&[base[0], base[5]][..], &base, &base),
        );
        s += &shaft([x, y]);
        let cap = [
            [0.066, 1.775],
            [0.069, 1.785],
            [0.066, 1.795],
            [0.068, 1.82],
            [0.09, 1.865],
            [0.096, 1.88],
        ];
        s += &stack(
            &bronze,
            c,
            &round(sides),
            q.pick(&[cap[0], cap[5]][..], &cap, &cap),
        );
        s += &stack(
            &marble,
            c,
            &rect([0.105, 0.105], cut),
            &[[0.97, 1.878], [1., 1.884], [1., 1.93]],
        );
        if q != Quality::Blockout {
            s += &stack(
                &bronze,
                c,
                &round(sides),
                &[[0.072, 0.128], [0.08, 0.133], [0.08, 0.15], [0.072, 0.155]],
            );
        }
        let [u, v] = [x.signum(), y.signum()];
        s += &guy(
            q,
            [&rope, &bronze],
            [x + 0.1 * u, y + 0.1 * v, 1.99],
            [1.52 * u, 1.5 * v],
        );
    }
    // Beams lie on the columns. The gable carries bronze.
    let (low, high) = (1.925, 2.06);
    let edge = 0.012;
    for y in [-cy, cy] {
        s += &hewn(
            q,
            &marble,
            [-1.35, y - 0.085, low],
            [1.35, y + 0.085, high],
            edge,
        );
        s += &hewn(
            q,
            &marble,
            [-1.42, y - 0.125, high - 0.005],
            [1.42, y + 0.125, high + 0.045],
            edge,
        );
    }
    for x in [-cx, cx] {
        s += &hewn(
            q,
            &marble,
            [x - 0.07, -cy + 0.05, low + 0.01],
            [x + 0.07, cy - 0.05, high - 0.01],
            edge,
        );
    }
    let (eave, ridge) = (high + 0.04, 2.56);
    let roof = |x: f64| mix(ridge, eave, x.abs() / 1.42);
    for y in [-cy, cy] {
        let gable = [[-1.36, eave], [1.36, eave], [0., ridge - 0.03]];
        s += &board(q, &marble, &gable, [y - 0.05, y + 0.05], 0.006);
        for side in [-1., 1.] {
            let line = [
                [1.42 * side, y, eave + 0.012],
                [-0.012 * side, y, ridge + 0.012],
            ];
            s += &timber(q, &marble, line, Y, [0.032, 0.115], 0.01);
        }
        if q == Quality::Blockout {
            continue;
        }
        let y = y + 0.05 * y.signum();
        let d = [0., y.signum(), 0.];
        let disc = |mat: &str, r: f64, a: f64, b: f64, n: usize| {
            let p = |k: f64| [0., y + k * d[1], 2.25];
            sweep(
                mat,
                &round(n),
                &[
                    (p(-0.01), [r, r]),
                    (p(a), [r, r]),
                    (p(b), [0.7 * r, 0.7 * r]),
                ],
                Z,
                "",
            )
        };
        if q == Quality::Standard && y > 0. {
            continue;
        }
        s += &disc(&bronze, 0.115, 0.008, 0.02, q.pick(6, 16, 30));
        s += &disc(&bronze, 0.05, 0.02, 0.036, q.pick(6, 10, 18));
        for i in 0..q.pick(0, 8, 12) {
            // Rays around the disc, laurel beside it.
            let t = i as f64 / q.pick(1, 8, 12) as f64;
            let [a, b, _] = polar(t, 1., 0.);
            let p = |k: f64| [k * a, y + 0.006 * d[1], 2.25 + k * b * 0.8];
            s += &rod(&bronze, &[(p(0.1), 0.012), (p(0.165), 0.002)], 4);
        }
        for side in [-1., 1.] {
            for i in 0..q.pick(0, 3, 5) {
                let x = 0.28 + 0.12 * i as f64;
                for up in [-1., 1.] {
                    let a = [side * x, y, 2.165];
                    let dir = unit([side, 0.12 * d[1], 0.55 * up]);
                    if up < 0. || roof(x + 0.1) > 2.23 {
                        s += &leaf(fine, &bronze, a, [dir, d], [0.1, 0.034, 0.05]);
                    }
                }
            }
        }
    }
    for y in [-cy - 0.02, cy + 0.02] {
        // Palmettes on the three corners of the gable.
        for (x, z, k) in [
            (0., ridge + 0.03, 1.),
            (-1.36, eave + 0.03, 0.62),
            (1.36, eave + 0.03, 0.62),
        ] {
            let n = q.pick(1, if y < 0. { 3 } else { 1 }, 7);
            for i in 0..n {
                let t = 0.25 + q.pick(0., 0.13, 0.075) * (i as f64 - 0.5 * (n - 1) as f64);
                let [a, b, _] = polar(t, 1., 0.);
                let l = 0.2 * k * (0.72 + 0.28 * b);
                let base = [x + 0.012 * a, y, z - 0.012];
                s += &leaf(
                    fine,
                    &bronze,
                    base,
                    [[a, 0., b], [0., y.signum(), 0.]],
                    [l, 0.055 * k, 0.16],
                );
            }
        }
    }
    // The roof hangs between the gables.
    for side in [-1., 1.] {
        let f = |u: f64, v: f64| {
            let x = 1.45 * v;
            let bays = 3. * u;
            let sag = 0.03 * wave(0.5 * bays) * wave(0.5 * bays) * wave(0.5 * v.min(1.));
            [
                side * x,
                mix(-cy + 0.08, cy - 0.08, u),
                roof(x) + 0.012 - sag,
            ]
        };
        s += &cloth(
            &purple,
            q.pick([2, 1], [12, 3], [30, 7]),
            [0., 1.],
            [0., 1.],
            0.014,
            &f,
        );
        let f = |u: f64, v: f64| {
            // A hem with points along the eaves.
            let z =
                roof(1.42) + 0.02 - v * (0.05 + 0.085 * (1. - (2. * (8. * u).fract() - 1.).abs()));
            [side * 1.442, mix(-cy + 0.09, cy - 0.09, u), z]
        };
        s += &cloth(&white, [q.pick(4, 16, 16), 1], [0., 1.], [0., 1.], 0.01, &f);
        // Curtains fall in deep folds.
        let f = |u: f64, v: f64| {
            let edge = (8. * u * (1. - u)).min(1.);
            let fold = 0.036 * edge * (0.6 + 0.4 * v) * wave(7. * u);
            [
                side * (cx - 0.012) + fold,
                mix(-0.62, cy - 0.06, u),
                mix(1.97, 0.012, v),
            ]
        };
        let out = |_: f64, _: f64| [0.014, 0., 0.];
        s += &sheet(
            &purple,
            q.pick([7, 1], [21, 1], [56, 4]),
            [0., 1.],
            [0., 1.],
            &f,
            &out,
        );
        s += &drape(
            q,
            [&white, &gold],
            [[side * (cx - 0.05), -cy + 0.075], [side * 0.95, -cy + 0.17]],
            1.96,
            1.05,
        );
    }
    let f = |u: f64, v: f64| {
        let edge = (8. * u * (1. - u)).min(1.);
        let fold = 0.036 * edge * (0.6 + 0.4 * v) * wave(9. * u);
        [
            mix(-cx + 0.05, cx - 0.05, u),
            cy - 0.01 + fold,
            mix(1.97, 0.012, v),
        ]
    };
    let out = |_: f64, _: f64| [0., 0.014, 0.];
    s += &sheet(
        &purple,
        q.pick([9, 1], [27, 1], [72, 4]),
        [0., 1.],
        [0., 1.],
        &f,
        &out,
    );
    // Garlands of cloth below the front beam.
    for i in 0..3 {
        let (a, b) = (-1.14 + 0.76 * i as f64, -0.38 + 0.76 * i as f64);
        let f = |u: f64, v: f64| {
            let k = 4. * u * (1. - u);
            let ply = 0.009 * wave(1.5 * v) * k;
            let z = 2.045 - k * (0.05 + 0.095 * v) - 0.02 * v;
            [
                mix(a, b, u),
                -cy - 0.095 - 0.045 * k * wave(0.5 * v) - ply,
                z,
            ]
        };
        s += &cloth(
            &white,
            q.pick([4, 1], [8, 3], [22, 9]),
            [0., 1.],
            [0., 1.],
            0.01,
            &f,
        );
    }
    for i in 0..4 {
        let x = -1.14 + 0.76 * i as f64;
        s += &stud(
            &bronze,
            [x, -cy - 0.095, 2.02],
            [0., -1., 0.],
            0.03,
            q.pick(5, 8, 14),
        );
    }
    s + &carpet(q, [&purple, &gold, &white], [0., -0.05], [0.8, 1.24], 4)
}

/// A tarpaulin over scaffold tubes, weighed down with concrete.
fn tent_industrial(g: &mut Good) -> String {
    let q = g.q;
    let tarp = g.own(
        "TentTarp",
        "57624a detail=oxide frequency=3 contrast=.3 bump=.03 rough=.62 smooth=60",
    );
    let strap = g.own("TentStrap", "c8611c detail=weave smooth=60");
    let concrete = g.own("TentConcrete", "8b8a84 detail=concrete age=.4 smooth=24");
    let rubber = g.own(
        "TentRubber",
        "2b2d2e detail=stone frequency=14 contrast=.2 bump=.05 rough=.85 smooth=24",
    );
    let (paint, steel) = (g.mat("Frame"), g.mat("Metal"));
    let sides = q.pick(5, 8, 14);
    let r = 0.024;
    let tube = |mat: &str, a: Point, b: Point| rod(mat, &[(a, r), (b, r)], sides);
    let clamp = |p: Point, d: Point| {
        if q == Quality::Blockout {
            return String::new();
        }
        let line = [(go(p, -0.04, d), 0.036), (go(p, 0.04, d), 0.036)];
        let side = if d[2] > 0.9 { Y } else { Z };
        rod(&steel, &line, q.pick(5, 7, 12)) + &stud(&steel, go(p, 0.034, side), side, 0.014, 6)
    };
    let x = 1.36;
    let (front, back) = (-1.28, 1.3);
    let height = |y: f64| mix(2.42, 1.99, (y - front) / (back - front));
    let mut s = String::new();
    for side in [-1., 1.] {
        let x = x * side;
        for y in [front, 0., back] {
            let top = height(y);
            s += &tube(&paint, [x, y, 0.15], [x, y, top + 0.02]);
            let c = q.pick(0., 0.015, 0.015);
            let foot = [[0.94, 0.], [1., 0.015], [1., 0.18], [0.9, 0.2]];
            s += &stack(&concrete, [x, y, 0.], &rect([0.075, 0.075], c), &foot);
            s += &clamp([x, y, top - 0.03], Z);
            if y != 0. {
                s += &clamp([x, y, 1.02], Z);
            }
        }
        let over = |y: f64, z: f64| [x - 0.045 * side, y, z];
        s += &tube(
            &paint,
            over(front - 0.1, height(front - 0.1) - 0.03),
            over(back + 0.1, height(back + 0.1) - 0.03),
        );
        s += &tube(&paint, over(front - 0.08, 1.02), over(back + 0.08, 1.02));
        // One brace crosses the rear bay.
        s += &tube(
            &paint,
            [x + 0.045 * side, 0.02, 0.3],
            [x + 0.045 * side, back - 0.03, 1.85],
        );
        for (y, z) in [(0.02, 0.3), (back - 0.03, 1.85)] {
            s += &clamp([x + 0.01 * side, y, z], Z);
        }
    }
    let beams = [front, -0.42, 0.44, back];
    for y in beams {
        let z = height(y) + 0.018;
        s += &tube(&paint, [-x - 0.1, y, z], [x + 0.1, y, z]);
    }
    // The roof sinks a little between the tubes.
    let (a, b) = (front - 0.2, back + 0.13);
    let top = |y: f64| {
        let i = beams.iter().filter(|b| **b < y).count();
        let sag = if i == 0 || i == 4 {
            0.
        } else {
            wave(0.5 * (y - beams[i - 1]) / (beams[i] - beams[i - 1]))
        };
        height(y) + 0.05 - 0.05 * sag
    };
    let f = |u: f64, v: f64| {
        let y = mix(a, b, v);
        let x = mix(-1.44, 1.44, u);
        let edge = libm::pow((2. * u - 1.).abs(), 6.);
        [
            x,
            y,
            top(y) + 0.02 * edge * (1. - (top(y) - height(y)) / 0.05),
        ]
    };
    s += &cloth(
        &tarp,
        q.pick([2, 6], [6, 16], [14, 36]),
        [0., 1.],
        [0., 1.],
        q.pick(0.03, 0.012, 0.012),
        &f,
    );
    // An edge hangs down at the front, straps hold it.
    let f = |u: f64, v: f64| {
        let z = top(a) + 0.004 - v * (0.13 + 0.012 * wave(4. * u));
        [mix(-1.44, 1.44, u), a - 0.004 + 0.012 * v * wave(3. * u), z]
    };
    s += &cloth(
        &strap,
        q.pick([3, 1], [16, 1], [34, 3]),
        [0., 1.],
        [0., 1.],
        0.01,
        &f,
    );
    // The left wall is down, the right one is rolled up halfway.
    let wall = |side: f64, low: f64, y: Flat| {
        move |u: f64, v: f64| {
            let y = mix(y[0], y[1], u);
            let fold = 0.018 * (0.3 + v) * wave(3. * u) * (8. * u * (1. - u)).min(1.);
            [side * (x + 0.034) + fold, y, mix(height(y) + 0.05, low, v)]
        }
    };
    let n = q.pick([3, 1], [14, 3], [30, 6]);
    s += &cloth(
        &tarp,
        n,
        [0., 1.],
        [0., 1.],
        0.012,
        &wall(-1., 0.02, [front + 0.03, back]),
    );
    s += &cloth(
        &tarp,
        n,
        [0., 1.],
        [0., 1.],
        0.012,
        &wall(1., 1.32, [front + 0.03, back]),
    );
    let line: Vec<_> = (0..=q.pick(1, 6, 12))
        .map(|i| {
            let u = i as f64 / q.pick(1, 6, 12) as f64;
            (
                [
                    x + 0.034,
                    mix(front + 0.02, back + 0.01, u),
                    1.3 - 0.012 * wave(1.5 * u),
                ],
                0.062 + 0.004 * wave(4. * u),
            )
        })
        .collect();
    s += &rod(&tarp, &line, q.pick(6, 10, 16));
    let f = |u: f64, v: f64| {
        let fold = 0.018 * (0.3 + v) * wave(4. * u) * (8. * u * (1. - u)).min(1.);
        [
            mix(-x - 0.03, x + 0.03, u),
            back + 0.036 + fold,
            mix(height(back) + 0.03, 0.02, v),
        ]
    };
    s += &cloth(&tarp, n, [0., 1.], [0., 1.], 0.012, &f);
    if q != Quality::Blockout {
        for i in 0..4 {
            // Bands around the roll.
            let y = mix(front + 0.2, back - 0.2, i as f64 / 3.);
            s += &rod(
                &strap,
                &[
                    ([x + 0.034, y - 0.02, 1.3], 0.07),
                    ([x + 0.034, y + 0.02, 1.3], 0.07),
                ],
                q.pick(6, 10, 16),
            );
            s += &hewn(
                q,
                &strap,
                [x + 0.045, y - 0.018, 1.3],
                [x + 0.055, y + 0.018, height(y)],
                0.,
            );
        }
        // Eyelets with elastic loops around the tubes.
        for i in 0..7 {
            let y = mix(front + 0.12, back - 0.1, i as f64 / 6.);
            let p = [-x - 0.041, y, height(y) - 0.06];
            s += &stud(&steel, p, [-1., 0., 0.], 0.017, q.pick(4, 6, 12));
            let p = [-x - 0.041, y, 1.02];
            s += &stud(&steel, p, [-1., 0., 0.], 0.017, q.pick(4, 6, 12));
            let q0 = [
                mix(-1.3, 1.3, i as f64 / 6.),
                back + 0.043,
                height(back) - 0.05,
            ];
            s += &stud(&steel, q0, [0., 1., 0.], 0.017, q.pick(4, 6, 12));
            let q0 = [mix(-1.38, 1.38, i as f64 / 6.), a - 0.012, top(a) - 0.035];
            s += &stud(&steel, q0, [0., -1., 0.], 0.015, q.pick(4, 6, 12));
        }
        // Chevrons on the back wall.
        for i in 0..5 {
            let u = -0.62 + 0.31 * i as f64;
            let y = back + 0.036;
            let line = [
                [u - 0.07, 1.35],
                [u + 0.03, 1.35],
                [u + 0.13, 1.55],
                [u + 0.03, 1.55],
            ];
            s += &board(q, &strap, &line, [y - 0.025, y + 0.022], 0.002);
        }
    }
    for side in [-1., 1.] {
        for (y, d) in [(front - 0.09, -1.), (back + 0.09, 1.)] {
            // Flat straps with a ratchet run down to steel pegs.
            let (p, e) = (
                [1.32 * side, y, height(y) - 0.03],
                [1.53 * side, y + 0.17 * d, 0.02],
            );
            s += &timber(q, &strap, [p, e], X, [0.004, 0.022], 0.);
            s += &rod(
                &steel,
                &[
                    ([1.545 * side, y + 0.18 * d, 0.], 0.013),
                    ([1.52 * side, y + 0.155 * d, 0.13], 0.013),
                ],
                sides,
            );
            if q != Quality::Blockout {
                let m = |k: f64| -> Point { std::array::from_fn(|i| mix(p[i], e[i], k)) };
                s += &timber(q, &steel, [m(0.5), m(0.56)], X, [0.018, 0.03], 0.006);
            }
        }
    }
    // Rubber mats with a studded pattern on a sheet of steel.
    s += &slab(&steel, [0., 0.03], [1.32, 1.312], [0., 0.007], 0.03);
    for (i, y) in [-0.86, 0., 0.86].into_iter().enumerate() {
        for side in [-0.5, 0.5] {
            s += &slab(
                &rubber,
                [1.27 * side, y + 0.03],
                [0.628, 0.424],
                [0., 0.012],
                0.03,
            );
            if q == Quality::Hero {
                for k in 0..18 {
                    let (a, b) = ((k % 6) as f64 - 2.5, (k / 6) as f64 - 1.);
                    let turn = if (k + i) % 2 == 0 { 0.125 } else { -0.125 };
                    let at = [1.27 * side + 0.19 * a, y + 0.03 + 0.26 * b, 0.];
                    s += &coil(
                        &rubber,
                        at,
                        &rect([0.06, 0.014], 0.006),
                        &[[1., 0.008, turn], [1., 0.014, turn], [0.8, 0.017, turn]],
                    );
                }
            }
        }
    }
    s
}

/// A carpenter's frame with a roof of canvas and low walls of boards.
fn tent_timber(g: &mut Good) -> String {
    let q = g.q;
    let sail = canvas(g, "TentSail", "a8553a");
    let pale = canvas(g, "TentPale", "cdb98c");
    let fur = g.own("TentFur", &format!("b7a585 {HAIR}"));
    let (up, along, dark, rope) = (g.mat("Wood"), g.mat("Board"), g.mat("Frame"), cord(g));
    // The grain of everything that runs from front to back.
    let deep = grain(g, "TentBeam", "9a7450", [9., 0.22]);
    let c = q.pick(0., 0.012, 0.012);
    let (px, py) = (1.24, 1.2);
    let (wall, beam) = (1.9, 2.);
    let ridge = 2.56;
    let mut s = String::new();
    let beamed =
        |mat: &str, a: Point, b: Point, up: Point, half: Flat| timber(q, mat, [a, b], up, half, c);
    let pin = |p: Point, d: Point| {
        if q == Quality::Blockout {
            String::new()
        } else {
            stud(&dark, p, d, 0.014, q.pick(4, 6, 10))
        }
    };
    let roof = |x: f64| ridge - 0.44 * x.abs() / px;
    for y in [-py, 0., py] {
        let d = if y < 0. { -1. } else { 1. };
        for side in [-1., 1.] {
            let x = px * side;
            s += &beamed(&up, [x, y, 0.], [x, y, wall + 0.01], Y, [0.055, 0.055]);
            // The principal rafter stands on the tie beam.
            let foot = [1.44 * side, y, roof(1.44)];
            s += &beamed(&up, foot, [0., y, ridge], Y, [0.045, 0.05]);
            if y == 0. {
                continue;
            }
            let (low, high) = (
                [x - 0.02 * side, y, 1.56],
                [x - 0.37 * side, y, beam + 0.01],
            );
            s += &beamed(&dark, low, high, Y, [0.035, 0.046]);
            for z in [wall - 0.05, 1.61] {
                s += &pin([x, y + 0.054 * d, z], [0., d, 0.]);
            }
            s += &pin([x - 0.33 * side, y + 0.049 * d, beam + 0.05], [0., d, 0.]);
        }
        s += &beamed(
            &along,
            [-1.42, y, beam + 0.05],
            [1.42, y, beam + 0.05],
            Z,
            [0.05, 0.06],
        );
        if y != 0. {
            s += &beamed(
                &dark,
                [0., y, beam + 0.09],
                [0., y, ridge - 0.02],
                Y,
                [0.05, 0.04],
            );
            for side in [-1., 1.] {
                s += &beamed(
                    &dark,
                    [0.03 * side, y, beam + 0.16],
                    [0.42 * side, y, roof(0.42) - 0.02],
                    Y,
                    [0.03, 0.032],
                );
            }
            s += &pin([0., y + 0.05 * d, beam + 0.05], [0., d, 0.]);
            s += &pin([0., y + 0.05 * d, ridge - 0.05], [0., d, 0.]);
        }
    }
    for side in [-1., 1.] {
        let x = px * side;
        s += &beamed(
            &deep,
            [x, -1.38, wall + 0.045],
            [x, 1.38, wall + 0.045],
            Z,
            [0.055, 0.055],
        );
        s += &beamed(
            &deep,
            [1.43 * side, -1.4, roof(1.43) + 0.055],
            [1.43 * side, 1.4, roof(1.43) + 0.055],
            Z,
            [0.024, 0.024],
        );
        // The canvas lies on five rafters.
        let f = |u: f64, v: f64| {
            let b = 4. * u;
            let sag = 0.03 * wave(0.5 * b).abs() * wave(0.5 * (v / 0.92).min(1.));
            // It turns down over the pole at the eaves.
            let x = mix(0., 1.47, (v / 0.92).min(1.));
            let z = roof(x) + 0.068 - sag - 0.16 * ((v - 0.92) / 0.08).max(0.);
            [
                side * (x + 0.012 * wave(4. * u + 0.25) * ((v - 0.92) / 0.08).max(0.)),
                mix(-1.36, 1.36, u),
                z,
            ]
        };
        let n = q.pick([4, 1], [16, 3], [40, 8]);
        s += &cloth(
            &sail,
            [n[0], n[1] + 1],
            [0., 1.],
            [0., 1.],
            0.014,
            &|u, v| {
                // The last row is the hem.
                let k = v * (n[1] + 1) as f64 / n[1] as f64;
                f(
                    u,
                    if k <= 1. {
                        0.92 * k
                    } else {
                        0.92 + 0.08 * (k - 1.) * n[1] as f64
                    },
                )
            },
        );
        for y in [-0.6, 0.6] {
            s += &beamed(
                &up,
                [1.44 * side, y, roof(1.44)],
                [0., y, ridge],
                Y,
                [0.03, 0.045],
            );
        }
        // A cord is sewn into the hem.
        if q != Quality::Blockout {
            let line: Vec<_> = (0..=q.pick(1, 16, 40))
                .map(|i| (f(i as f64 / q.pick(1, 16, 40) as f64, 1.), 0.012))
                .collect();
            s += &rod(&pale, &line, q.pick(3, 4, 6));
        }
        // Boards up to the hip, a rolled curtain above. Each one covers the
        // edge of the next, so that no light gets through.
        for i in 0..q.pick(1, 4, 4) {
            let h = q.pick(0.72, 0.196, 0.196);
            let z = 0.004 + 0.186 * i as f64;
            let d = 0.004 * (i % 2) as f64;
            s += &hewn(
                q,
                &deep,
                [x - 0.018 - d, -py + 0.02, z],
                [x + 0.018 + d, py - 0.02, z + h],
                0.006,
            );
        }
        s += &beamed(
            &deep,
            [x, -py + 0.02, 0.77],
            [x, py - 0.02, 0.77],
            Z,
            [0.05, 0.022],
        );
        let line: Vec<_> = (0..=q.pick(1, 6, 14))
            .map(|i| {
                let u = i as f64 / q.pick(1, 6, 14) as f64;
                (
                    [
                        x + 0.028 * side,
                        mix(-1.12, 1.12, u),
                        1.79 - 0.012 * wave(1.5 * u).abs(),
                    ],
                    0.06 + 0.005 * wave(3. * u),
                )
            })
            .collect();
        s += &rod(&pale, &line, q.pick(6, 9, 16));
        for y in [-0.85, -0.3, 0.3, 0.85] {
            if q != Quality::Blockout {
                let p = |d: f64| [x + 0.028 * side, y + d, 1.785];
                s += &rod(
                    &rope,
                    &[(p(-0.014), 0.07), (p(0.014), 0.07)],
                    q.pick(6, 9, 16),
                );
            }
        }
        for y in [-1.3, 1.3] {
            s += &guy(
                q,
                [&rope, &dark],
                [1.28 * side, 0.965 * y, wall - 0.03],
                [1.5 * side, 1.17 * y],
            );
        }
        s += &drape(
            q,
            [&pale, &rope],
            [[side * 1.17, py - 0.09], [side * 0.86, py - 0.09]],
            wall + 0.05,
            1.05,
        );
    }
    for i in 0..q.pick(1, 4, 4) {
        let h = q.pick(0.72, 0.196, 0.196);
        let z = 0.004 + 0.186 * i as f64;
        let d = 0.004 * (i % 2) as f64;
        s += &hewn(
            q,
            &along,
            [-px + 0.02, py - 0.018 - d, z],
            [px - 0.02, py + 0.018 + d, z + h],
            0.006,
        );
    }
    s += &beamed(
        &along,
        [-px + 0.02, py, 0.77],
        [px - 0.02, py, 0.77],
        Z,
        [0.05, 0.022],
    );
    let f = |u: f64, v: f64| {
        [
            mix(-1.19, 1.19, u),
            py + 0.02 * (0.3 + v) * wave(6. * u),
            mix(beam + 0.02, 0.785, v),
        ]
    };
    s += &cloth(
        &pale,
        q.pick([3, 1], [24, 2], [50, 5]),
        [0., 1.],
        [0., 1.],
        0.012,
        &f,
    );
    s += &beamed(
        &deep,
        [0., -1.44, ridge + 0.02],
        [0., 1.44, ridge + 0.02],
        Z,
        [0.03, 0.035],
    );
    // A cut hem below the front beam.
    let f = |u: f64, v: f64| {
        let saw = 1. - (2. * (9. * u).fract() - 1.).abs();
        [
            mix(-0.82, 0.82, u),
            -py - 0.053,
            beam + 0.06 - v * (0.025 + 0.085 * saw),
        ]
    };
    s += &cloth(&sail, [q.pick(6, 18, 18), 1], [0., 1.], [0., 1.], 0.01, &f);
    // A floor of planks on a dark ground.
    s += &slab(&dark, [0., -0.03], [1.21, 1.22], [0., 0.007], 0.);
    let n = q.pick(2, 8, 8);
    for i in 0..n {
        let step = 2.36 / n as f64;
        let x = -1.18 + i as f64 * step;
        s += &hewn(
            q,
            &deep,
            [x + 0.003, -1.24, 0.],
            [x + step - 0.003, py - 0.01, 0.012],
            0.003,
        );
    }
    s + &pelt(g, &fur, [0.05, -0.62], 0.02, [0.5, 1.4], [0.008, 0.02])
}

/// One great leaf bends over the place and rests on curved stems.
fn tent_elven(g: &mut Good) -> String {
    let q = g.q;
    let leafy = g.own("TentLeaf", "8fae92 detail=weave rough=.7 smooth=70");
    let side_leaf = g.own("TentPetal", "a9bfa0 detail=weave rough=.7 smooth=70");
    let moss = g.own(
        "TentMoss",
        "6f7f58 detail=foliage frequency=9 contrast=.3 bump=.12 rough=.95 smooth=40",
    );
    let (pale, gold) = (g.mat("Frame"), g.mat("Metal"));
    let rope = g.own(
        "TentVine",
        "8a9a72 detail=fabric frequency=30 contrast=.3 bump=.08 rough=.85 smooth=60",
    );
    let sides = q.pick(4, 7, 12);
    // Rows along the middle: y, z, half its width, how far the edges hang down
    // and how far they come forward.
    let rows = smooth(
        &[
            [1.52, 0.005, 0.3, 0., 0.06],
            [1.5, 0.75, 0.76, 0., 0.16],
            [1.36, 1.5, 1.06, 0., 0.2],
            [0.94, 2.13, 1.32, 0.13, 0.16],
            [0.3, 2.4, 1.52, 0.36, 0.08],
            [-0.4, 2.48, 1.43, 0.44, 0.],
            [-0.95, 2.42, 0.88, 0.26, 0.],
            [-1.3, 2.38, 0.33, 0.06, 0.],
            [-1.52, 2.44, 0.09, 0., 0.],
        ],
        8,
    );
    let row = |u: f64| -> [f64; 5] {
        let p = u.clamp(0., 1.) * (rows.len() - 1) as f64;
        let i = (p as usize).min(rows.len() - 2);
        std::array::from_fn(|k| mix(rows[i][k], rows[i + 1][k], p - i as f64))
    };
    // `v` runs from the left edge over the middle at 0.5 to the right one.
    let blade = |u: f64, v: f64| {
        let [y, z, w, hang, wrap] = row(u);
        let t = 2. * v - 1.;
        let bow = t * t * mix(1., t.abs(), 0.4);
        // The cloth rises a little between the veins.
        let puff = 0.02 * wave(8. * u - 0.9 * t.abs()) * (1. - t.abs()) * (4. * t.abs()).min(1.);
        [
            w * t * (1. - 0.08 * t * t),
            y - wrap * bow,
            z - hang * bow + puff * ease(0.2, 0.4, u),
        ]
    };
    let mut s = String::new();
    let (cut, low) = (0.5 * 0.42, 0.36);
    let n = q.pick([2, 2], [6, 5], [12, 10]);
    let m = q.pick([6, 2], [12, 3], [26, 7]);
    let thick = q.pick(0.016, 0.014, 0.013);
    s += &cloth(&leafy, [n[0], 2 * n[1]], [0., low], [0., 1.], thick, &blade);
    s += &cloth(
        &leafy,
        [m[0], 2 * m[1]],
        [low, 0.985],
        [cut, 1. - cut],
        thick,
        &blade,
    );
    s += &cloth(&leafy, m, [low, 0.97], [0., cut], thick, &blade);
    s += &cloth(&leafy, m, [low, 0.97], [1. - cut, 1.], thick, &blade);
    // The veins lie on top, the middle one carries everything.
    let under = |u: f64, v: f64, d: f64| {
        let p = blade(u, v);
        let e = 0.004;
        let (a, b) = (
            go(blade(u + e, v), -1., blade(u - e, v)),
            go(blade(u, v + e), -1., blade(u, v - e)),
        );
        go(p, -d, unit(cross(b, a)))
    };
    // `lift` is the part of its radius by which it lies above the cloth.
    let rib = |mat: &str, a: Flat, b: Flat, r: Flat, n: usize, lift: f64| {
        let line: Vec<_> = (0..=n)
            .map(|i| {
                let k = i as f64 / n as f64;
                let r = mix(r[0], r[1], k);
                (under(mix(a[0], b[0], k), mix(a[1], b[1], k), lift * r), r)
            })
            .collect();
        rod(mat, &line, sides)
    };
    let vein = |mat: &str, a: Flat, b: Flat, r: Flat, n: usize| rib(mat, a, b, r, n, 0.7);
    let k = q.pick(3, 7, 16);
    // It shows on both sides, like the ones where the back turns into the roof.
    s += &rib(&pale, [0.012, 0.5], [low, 0.5], [0.05, 0.04], k, 0.2);
    s += &rib(&pale, [low, 0.5], [0.98, 0.5], [0.04, 0.012], 2 * k, 0.2);
    for v in [0.006, 0.994] {
        s += &rib(&pale, [low, 0.5], [low, v], [0.026, 0.016], k, 0.);
    }
    for i in 0..q.pick(3, 5, 6) {
        let u = q.pick(0.38, 0.37, 0.365) + 0.088 * i as f64 * q.pick(1.7, 1.15, 1.);
        for side in [-1., 1.] {
            let at = |t: f64| [u + 0.075 * t, 0.5 + 0.5 * side * t];
            let k = q.pick(1, 3, 6);
            s += &vein(&pale, at(0.), at(0.58), [0.019, 0.015], k);
            s += &vein(&pale, at(0.58), at(0.985), [0.015, 0.008], k);
        }
    }
    for side in [-1., 1.] {
        // The rim is a thin golden cord.
        let v = 0.5 + 0.496 * side;
        s += &vein(&gold, [0.02, v], [low, v], [0.012, 0.012], k);
        s += &vein(&gold, [low, v], [0.95, v], [0.012, 0.01], 2 * k);
        // Stems grow from the ground and curl below the edge.
        for (u, y, x) in [(0.78, -1.1, 1.42), (0.56, -0.42, 1.5)] {
            let [a, b, c] = under(u, 0.5 + 0.47 * side, 0.02);
            let foot = [x * side, y, 0.];
            let line = smooth(
                &[
                    [foot[0], foot[1], 0., 0.05],
                    [foot[0] * 0.995, foot[1], 0.34, 0.032],
                    [
                        mix(foot[0], a, 0.2) + 0.05 * side,
                        mix(foot[1], b, 0.4),
                        0.52 * c,
                        0.027,
                    ],
                    [
                        mix(foot[0], a, 0.75) + 0.03 * side,
                        mix(foot[1], b, 0.85),
                        0.86 * c,
                        0.022,
                    ],
                    [a, b, c, 0.016],
                ],
                q.pick(1, 2, 5),
            );
            let line: Vec<_> = line.iter().map(|[x, y, z, r]| ([*x, *y, *z], *r)).collect();
            s += &rod(&pale, &line, sides);
            if q != Quality::Blockout {
                // The leaves of both sides sprout at different heights.
                let i = line.len() / 2 - usize::from(side > 0. && q == Quality::Standard)
                    + 2 * usize::from(side < 0. && q == Quality::Hero);
                for up in [-1., 1.] {
                    let d = unit([0.25 * side, 0.8 * up, 0.75]);
                    s += &leaf(
                        q,
                        &leafy,
                        line[i].0,
                        [d, [side, 0., 0.]],
                        [0.17, 0.06, 0.15],
                    );
                }
            }
        }
        // Upright leaves close the sides like the petals of a bud.
        for (j, t) in [-0.035, 0.052, 0.132].into_iter().enumerate() {
            let [cx, cy, _] = polar(t, 1., 0.);
            let base = [1.3 * cx, 0.06 + 1.27 * cy];
            let tall = [1.72, 1.85, 1.8][j];
            let l = (cx * cx * 1.27 * 1.27 + cy * cy * 1.3 * 1.3).sqrt();
            let out = [cx * 1.27 / l, cy * 1.3 / l];
            let f = |u: f64, v: f64| {
                let k = 2. * u - 1.;
                let body = wave(0.5 * mix(0.09, 1., libm::pow(v, 0.72))).max(0.);
                let w = 0.44 * libm::pow(body, 0.85) + 0.008;
                // A belly, a neck and a tip that bends outwards.
                let d = 0.1 * wave(0.62 * v)
                    + 0.1 * v * v * v * v * (1. - 0.42 * j as f64)
                    + 0.012 * j as f64;
                let d = d - 0.32 * w * k * k;
                let x = base[0] + d * out[0] - w * k * out[1];
                [
                    side * x,
                    base[1] + d * out[1] + w * k * out[0],
                    0.016 + tall * v,
                ]
            };
            s += &cloth(
                &side_leaf,
                q.pick([4, 4], [5, 6], [12, 16]),
                [0., 1.],
                [0., 1.],
                0.012,
                &f,
            );
            let n = q.pick(3, 7, 16);
            let line: Vec<_> = (0..=n)
                .map(|i| {
                    let v = 0.985 * i as f64 / n as f64;
                    let p = f(0.5, v);
                    let p = [
                        p[0] + side * 0.012 * out[0],
                        p[1] + 0.012 * out[1],
                        p[2].max(0.012),
                    ];
                    (p, mix(0.02, 0.006, v))
                })
                .collect();
            s += &rod(&pale, &line, q.pick(4, 5, 9));
        }
        let a = under(0.74, 0.5 + 0.49 * side, 0.);
        s += &guy(q, [&rope, &gold], a, [1.555 * side, -1.22]);
        let a = under(0.44, 0.5 + 0.49 * side, 0.);
        s += &guy(q, [&rope, &gold], a, [1.56 * side, 0.92]);
    }
    // A golden bud ends the middle vein.
    let tip = under(0.985, 0.5, 0.);
    let line = [
        (-0.04, 0.025),
        (0., 0.05),
        (0.035, 0.055),
        (0.08, 0.03),
        (0.13, 0.004),
    ];
    let d = unit([0., -0.6, 0.8]);
    let line: Vec<_> = line.iter().map(|(k, r)| (go(tip, *k, d), *r)).collect();
    s += &rod(&gold, &line, sides);
    // A carpet of moss in the shape of a leaf.
    let half = [
        [0.02, -1.48],
        [0.4, -1.12],
        [0.72, -0.6],
        [0.86, 0.],
        [0.78, 0.6],
        [0.56, 1.1],
        [0.36, 1.42],
        [0.2, 1.5],
    ];
    let half = smooth(&half, q.pick(1, 2, 4));
    let flat = |mat: &str, k: f64, z: Flat| {
        let ring = |k: f64, z: f64| {
            let right = half.iter().map(|[x, y]| [k * x, k * y, z]);
            right
                .chain(half.iter().rev().map(|[x, y]| [-k * x, k * y, z]))
                .collect::<Vec<_>>()
        };
        skin(
            mat,
            &[ring(k, z[0]), ring(k, z[1] - 0.003), ring(k - 0.01, z[1])],
            PAIRS,
        )
    };
    s += &flat(&moss, 1., [0., 0.01]);
    if q != Quality::Blockout {
        s += &flat(&gold, 0.93, [0.004, 0.0125]);
        s += &flat(&moss, 0.905, [0.004, 0.0145]);
        s += &flat(&leafy, 0.84, [0.004, 0.0165]);
        let bar = |a: Flat, b: Flat| {
            timber(
                q,
                &gold,
                [[a[0], a[1], 0.0125], [b[0], b[1], 0.0125]],
                Z,
                [0.008, 0.007],
                0.002,
            )
        };
        s += &bar([0., -1.1], [0., 1.1]);
        for i in 0..5 {
            let y = 0.75 - 0.36 * i as f64;
            let w = 0.8 * width(&half, y - 0.3) - 0.05;
            for side in [-1., 1.] {
                s += &bar([0., y], [w * side, y - 0.32]);
            }
        }
    }
    s
}

/// Heavy hides in two tiers over squared posts, bound with bronze.
fn tent_dwarven(g: &mut Good) -> String {
    let q = g.q;
    let hide = g.own(
        "TentHide",
        "7a5638 detail=stone frequency=5 contrast=.34 bump=.12 rough=.86 smooth=60",
    );
    let dark = g.own(
        "TentDark",
        "4e3829 detail=stone frequency=5 contrast=.34 bump=.12 rough=.86 smooth=60",
    );
    let fur = g.own(
        "TentFur",
        "3f342e detail=moss frequency=40 contrast=.5 bump=.45 rough=.97 smooth=50",
    );
    let trim = g.own(
        "TentTrim",
        "8f9495 detail=hewn bump=.3 edges=.3 dirt=.35 streaks=.25 smooth=20",
    );
    let inlay = g.own(
        "TentInlay",
        "a8431f detail=oxide frequency=9 contrast=.4 bump=.03 rough=.4 smooth=20",
    );
    let (stone, bronze, thong) = (g.mat("Frame"), g.mat("Metal"), cord(g));
    let dark_wood = g.mat("Wood");
    let mut s = String::new();
    let c = q.pick(0., 0.022, 0.022);
    let post = |[x, y]: Flat, w: f64, h: f64| {
        // Hides cover the posts of the corners.
        let seen = q == Quality::Hero || w > 0.072;
        let at = [x, y, 0.];
        let line = rect([w, w], c);
        let tier = |mat: &str, k: f64, z: Flat| {
            let rows = [
                [k * 0.95, z[0]],
                [k, z[0] + 0.01],
                [k, z[1] - 0.01],
                [k * 0.95, z[1]],
            ];
            let plain = [[k, z[0]], [k, z[1] - 0.012], [k * 0.94, z[1]]];
            stack(mat, at, &line, q.pick(&plain, &plain, &rows))
        };
        let mut s = tier(&trim, 1.34, [0., 0.13]) + &tier(&trim, 1.16, [0.12, 0.19]);
        s += &stack(&stone, at, &line, &[[1., 0.17], [1., h - 0.12]]);
        if !seen {
            return s + &tier(&trim, 1.3, [h - 0.15, h]);
        }
        s += &(tier(&trim, 1.14, [h - 0.15, h - 0.07]) + &tier(&trim, 1.3, [h - 0.08, h]));
        if q != Quality::Blockout {
            for z in [0.23, h - 0.2] {
                s += &stack(
                    &bronze,
                    at,
                    &line,
                    &[
                        [1.02, z - 0.026],
                        [1.07, z - 0.021],
                        [1.07, z + 0.021],
                        [1.02, z + 0.026],
                    ],
                );
            }
        }
        s
    };
    let h = 1.93;
    for x in [-1., 1.] {
        s += &post([0.76 * x, -1.46], 0.075, h);
        s += &post([1.23 * x, -1.06], 0.07, 2.022);
        s += &post([1.23 * x, 1.15], 0.07, 2.022);
    }
    // The lintel is stepped, its bronze plate shows nested diamonds.
    let edge = q.pick(0., 0.018, 0.018);
    s += &hewn(
        q,
        &stone,
        [-1.02, -1.56, h - 0.005],
        [1.02, -1.36, h + 0.15],
        edge,
    );
    s += &hewn(
        q,
        &trim,
        [-0.74, -1.58, h + 0.14],
        [0.74, -1.34, h + 0.26],
        edge,
    );
    s += &hewn(
        q,
        &stone,
        [-0.42, -1.56, h + 0.25],
        [0.42, -1.36, h + 0.37],
        edge,
    );
    if q != Quality::Blockout {
        let mid = h + 0.19;
        for (mat, k, d) in [
            (&bronze, 1., 0.045),
            (&stone, 0.74, 0.054),
            (&inlay, 0.48, 0.062),
            (&bronze, 0.22, 0.07),
        ] {
            let line = [
                [0., mid - 0.135 * k],
                [0.17 * k, mid],
                [0., mid + 0.135 * k],
                [-0.17 * k, mid],
            ];
            s += &board(
                q,
                mat,
                &line,
                [-1.56 - d + 0.01, -1.54],
                q.pick(0., 0., 0.005),
            );
        }
        for x in [-1., 1.] {
            let bar = |a: f64, b: f64, z: Flat, d: f64| {
                let (a, b) = (a * x, b * x);
                hewn(
                    q,
                    &bronze,
                    [a.min(b), -1.56 - d, z[0]],
                    [a.max(b), -1.55, z[1]],
                    0.005,
                )
            };
            s += &bar(0.24, 0.92, [h + 0.055, h + 0.085], 0.012);
            for i in 0..4 {
                s += &stud(
                    &bronze,
                    [x * (0.33 + 0.17 * i as f64), -1.571, h + 0.07],
                    [0., -1., 0.],
                    0.02,
                    q.pick(4, 6, 10),
                );
            }
        }
    }
    // Both tiers are frustums of square plan. Three hides cover each side.
    let turned = |side: usize, p: Point| {
        let (s, c) = [(0., 1.), (1., 0.), (0., -1.), (-1., 0.)][side];
        [p[0] * c - p[1] * s, p[0] * s + p[1] * c, p[2]]
    };
    let shift = 0.02;
    for (low, high, z, sag) in [
        (1.44, 0.8, [1.98, 2.2], 0.02),
        (1.02, 0.3, [2.33, 2.63], 0.03),
    ] {
        for side in 0..4 {
            let f = |u: f64, v: f64| {
                let w = mix(high, low, v);
                let t = 2. * u - 1.;
                let slack = sag * wave(0.5 * v) * (1. - t * t);
                let p = turned(side, [w * t, -w, mix(z[1], z[0], v) - slack]);
                [p[0], p[1] + shift, p[2]]
            };
            for i in 0..3 {
                let mat = if (i + side) % 2 == 0 { &hide } else { &dark };
                let u = [i as f64 / 3., (i + 1) as f64 / 3.];
                s += &cloth(mat, q.pick([1, 1], [2, 2], [10, 6]), u, [0., 1.], 0.022, &f);
            }
            // A ragged edge of fur hangs over the eaves.
            let n = q.pick(6, 8, 44);
            let rough: Vec<f64> = (0..=n).map(|_| g.rng.between(0.6, 1.)).collect();
            let f = |u: f64, v: f64| {
                let p = turned(side, [(low + 0.012) * (2. * u - 1.), -low - 0.012, 0.]);
                let deep = rough[((u * n as f64).round() as usize).min(n)] * 0.115;
                [p[0], p[1] + shift, z[0] + 0.022 - v * deep]
            };
            let out = |_: f64, _: f64| turned(side, [0., -0.024, 0.]);
            s += &sheet(&fur, [n, 1], [0., 1.], [0., 1.], &f, &out);
            // Bronze covers the seams at the corners.
            let a = turned(side, [high, -high, z[1] + 0.012]);
            let b = turned(side, [low + 0.02, -low - 0.02, z[0] + 0.012]);
            let (a, b) = ([a[0], a[1] + shift, a[2]], [b[0], b[1] + shift, b[2]]);
            s += &timber(q, &bronze, [a, b], Z, [0.035, 0.013], 0.006);
            if q != Quality::Blockout {
                for k in q.pick(vec![], vec![0.15, 0.85], vec![0.12, 0.5, 0.88]) {
                    let p: Point = std::array::from_fn(|i| mix(a[i], b[i], k));
                    s += &stud(&bronze, go(p, 0.012, Z), Z, 0.018, q.pick(4, 4, 9));
                }
            }
        }
    }
    // The upper tier stands on a low wall. Two hip rafters carry it all.
    let w = 0.83;
    for side in 0..4 {
        let line = [[-w, -w, 2.27], [w, -w, 2.27]].map(|p| {
            let p = turned(side, p);
            [p[0], p[1] + shift, p[2]]
        });
        s += &timber(q, &dark_wood, line, Z, [0.03, 0.1], c);
    }
    for x in [-1., 1.] {
        let path = [
            [-1.36, 1.945],
            [-0.86, 2.14],
            [0., 2.55],
            [0.86, 2.14],
            [1.36, 1.945],
        ];
        let line = path.map(|[a, z]| ([a * x, a + shift, z], [1., 1.]));
        s += &sweep(
            &dark_wood,
            &rect([0.045, 0.04], q.pick(0., 0.01, 0.01)),
            &line,
            Z,
            "",
        );
    }
    let cap = rect([0.33, 0.33], q.pick(0., 0.05, 0.05));
    let at = [0., shift, 0.];
    s += &stack(
        &stone,
        at,
        &cap,
        &[[1.02, 2.565], [1.05, 2.59], [1.05, 2.655], [0.98, 2.67]],
    );
    s += &stack(
        &bronze,
        at,
        &cap,
        &[[0.7, 2.665], [0.7, 2.7], [0.25, 2.76], [0.2, 2.775]],
    );
    // Hides hang between the posts, laced where they meet.
    let lace = |f: &dyn Fn(f64, f64) -> Point, u: f64, out: Point| {
        if q == Quality::Blockout {
            return String::new();
        }
        let n = q.pick(2, 9, 14);
        let line: Vec<_> = (0..=n)
            .map(|i| {
                let v = mix(0.08, 0.9, i as f64 / n as f64);
                let p = f(
                    (u + if i % 2 == 0 { -0.016 } else { 0.016 }).clamp(0., 1.),
                    v,
                );
                (go(p, 0.014, out), 0.0075)
            })
            .collect();
        rod(&thong, &line, q.pick(3, 3, 6))
    };
    let n = q.pick([2, 1], [5, 2], [14, 7]);
    for side in [-1., 1.] {
        let f = |u: f64, v: f64| {
            let fold = 0.02 * (0.3 + v) * wave(3. * u) * (8. * u * (1. - u)).min(1.);
            [
                side * (1.36 + 0.03 * v) + fold,
                mix(-1.18, 1.27, u),
                mix(2.006, 0.014, v),
            ]
        };
        for i in 0..3 {
            let mat = if i % 2 == 1 { &hide } else { &dark };
            s += &cloth(
                mat,
                n,
                [i as f64 / 3., (i + 1) as f64 / 3.],
                [0., 1.],
                0.022,
                &f,
            );
        }
        s += &(lace(&f, 1. / 3., [side, 0., 0.]) + &lace(&f, 2. / 3., [side, 0., 0.]));
        // Beside the door the hides lean on the inner posts.
        let f = |u: f64, v: f64| {
            let fold = 0.012 * (0.3 + v) * wave(1.5 * u);
            [
                side * mix(0.8, 1.37, u),
                mix(-1.45, -1.19, u) + fold,
                mix(2.01 - 0.01 * u, 0.014, v),
            ]
        };
        s += &cloth(&hide, n, [0., 1.], [0., 1.], 0.022, &f);
        for (y, to) in [(-1.12, -1.4), (0.15, -0.15), (1.2, 1.5)] {
            s += &guy(
                q,
                [&thong, &bronze],
                [1.36 * side, y, 1.99],
                [1.54 * side, to],
            );
        }
    }
    let f = |u: f64, v: f64| {
        let fold = 0.02 * (0.3 + v) * wave(3. * u);
        [mix(-1.38, 1.38, u), 1.29 + fold, mix(2.026, 0.014, v)]
    };
    for i in 0..3 {
        let mat = if i % 2 == 0 { &hide } else { &dark };
        s += &cloth(
            mat,
            n,
            [i as f64 / 3., (i + 1) as f64 / 3.],
            [0., 1.],
            0.022,
            &f,
        );
    }
    s += &(lace(&f, 1. / 3., Y) + &lace(&f, 2. / 3., Y));
    s += &slab(&stone, [0., -0.02], [1.24, 1.33], [0., 0.008], 0.06);
    s += &pelt(g, &fur, [-0.35, -0.75], -0.02, [0.5, 1.5], [0.004, 0.019]);
    s + &pelt(g, &hide, [0.62, -0.5], 0.035, [0.38, 1.2], [0.004, 0.016])
}

/// Striped wool over two tall poles, low and wide, with bands and tassels.
fn tent_desert(g: &mut Good) -> String {
    let q = g.q;
    let black = canvas(g, "TentBlack", "3a2d28");
    let sand = canvas(g, "TentSand", "d9c39a");
    let red = canvas(g, "TentRed", "9c3128");
    let blue = canvas(g, "TentBlue", "1f6f86");
    let gold = g.own(
        "TentGold",
        "d09a3c detail=fabric frequency=60 contrast=.3 bump=.06 rough=.6 smooth=60",
    );
    let (wood, brass, rope) = (g.mat("Wood"), g.mat("Metal"), cord(g));
    let sides = q.pick(4, 7, 12);
    let px = 0.84;
    let (front, back) = (-1.38, 1.24);
    // Sections across the tent: the front, the middle and the back.
    let near = [
        [0., 2.03],
        [0.42, 2.12],
        [px, 2.52],
        [1.03, 2.14],
        [1.2, 1.95],
        [1.5, 1.74],
    ];
    let mid = [
        [0., 2.],
        [0.42, 2.01],
        [px, 2.07],
        [1.03, 2.01],
        [1.2, 1.93],
        [1.5, 1.72],
    ];
    let far = [
        [0., 2.02],
        [0.42, 2.1],
        [px, 2.44],
        [1.03, 2.12],
        [1.2, 1.94],
        [1.5, 1.72],
    ];
    let height = |line: &[Flat], x: f64| {
        let i = line
            .iter()
            .rposition(|p| p[0] <= x)
            .unwrap_or(0)
            .min(line.len() - 2);
        let t = (x - line[i][0]) / (line[i + 1][0] - line[i][0]);
        mix(line[i][1], line[i + 1][1], t)
    };
    let fine: Vec<Vec<Flat>> = [near, mid, far].iter().map(|l| smooth(l, 6)).collect();
    let roof = |x: f64, y: f64| {
        let t = (y - front) / (back - front);
        // Cloth hangs steeply from the poles and runs out flat.
        let (end, t) = if t < 0.5 {
            (0, 2. * t)
        } else {
            (2, 2. - 2. * t)
        };
        let k = libm::exp(-2.6 * t) * (1. - t * t);
        mix(height(&fine[1], x.abs()), height(&fine[end], x.abs()), k)
    };
    let n = q.pick(6, 12, 12);
    let edge = 1.2;
    let mut s = String::new();
    let rows = q.pick(6, 9, 22);
    for i in 0..n {
        let step = 2. * edge / n as f64;
        let f = |u: f64, v: f64| {
            let x = -edge + (i as f64 + v) * step;
            let y = mix(front, back, u);
            [x, y, roof(x, y)]
        };
        let mat = if i % 2 == 0 { &black } else { &sand };
        let out = |_: f64, _: f64| [0., 0., q.pick(0.03, 0.018, 0.016)];
        s += &sheet(mat, [rows, q.pick(1, 2, 4)], [0., 1.], [0., 1.], &f, &out);
    }
    for side in [-1., 1.] {
        // The outer length turns down at the eaves and is the wall as well.
        let split = 0.2;
        let f = |u: f64, v: f64| {
            let a = (v / split).min(1.);
            let b = ((v - split) / (1. - split)).max(0.);
            let y = mix(front, back, u);
            let x = mix(edge, 1.46, a);
            let fold = 0.034 * b * wave(6. * u) * (8. * u * (1. - u)).min(1.);
            [side * (x + 0.03 * b) + fold, y, mix(roof(x, y), 0.014, b)]
        };
        let n = q.pick([4, 4], [14, 5], [44, 14]);
        s += &cloth(&red, n, [0., 1.], [0., 1.], q.pick(0.03, 0.016, 0.014), &f);
        // Woven bands run along the wall.
        for (mat, v) in [
            (&gold, [0.36, 0.385]),
            (&blue, [0.385, 0.47]),
            (&gold, [0.47, 0.495]),
        ] {
            let g = |u: f64, v: f64| go(f(u, v), 0.01 * side, X);
            let n = [n[0], 1];
            s += &cloth(mat, n, [0.004, 0.996], v, q.pick(0.03, 0.016, 0.014), &g);
        }
        // Tall poles with knobs of brass.
        let x = px * side;
        for (y, to) in [(front + 0.11, [1.26, -1.56]), (back - 0.075, [1.18, 1.44])] {
            let d = if y < 0. { -1. } else { 1. };
            let top = roof(x, y);
            s += &rod(
                &wood,
                &[([x, y, 0.], 0.034), ([x, y, top + 0.01], 0.026)],
                sides,
            );
            let knob = [
                [0.06, -0.045],
                [0.045, 0.],
                [0.02, 0.025],
                [0.034, 0.05],
                [0.03, 0.075],
                [0.012, 0.1],
                [0.002, 0.13],
            ];
            let knob = q.pick(&knob[..4], &knob, &knob);
            s += &stack(&brass, [x, y, top + 0.02], &round(q.pick(5, 8, 16)), knob);
            s += &guy(
                q,
                [&rope, &wood],
                [x, y + 0.03 * d, top - 0.03],
                [to[0] * side, to[1]],
            );
        }
        let y = front + 0.03;
        let x = 1.44 * side;
        s += &rod(
            &wood,
            &[([x, y, 0.], 0.024), ([x, y, roof(1.44, y) - 0.004], 0.02)],
            sides,
        );
        for y in [-0.6, 0.72] {
            s += &guy(
                q,
                [&rope, &wood],
                [1.462 * side, y, roof(1.46, y) - 0.03],
                [1.585 * side, y - 0.32],
            );
        }
    }
    // The back is a hanging with a frieze of diamonds.
    let f = |u: f64, v: f64| {
        let x = mix(-1.45, 1.45, u);
        let fold = 0.012 * wave(7. * u);
        [x, back - 0.03 + fold, mix(roof(x, back) - 0.006, 0.014, v)]
    };
    let k = q.pick([4, 1], [21, 1], [56, 3]);
    for (mat, v) in [
        (&red, [0., 0.25]),
        (&blue, [0.25, 0.62]),
        (&red, [0.62, 1.]),
    ] {
        s += &cloth(mat, k, [0., 1.], v, 0.016, &f);
    }
    if q != Quality::Blockout {
        for z in [1.5, 0.74] {
            let g = |u: f64, v: f64| {
                [
                    mix(-1.42, 1.42, u),
                    back - 0.03 + 0.012 * wave(7. * mix(0.01, 0.99, u)),
                    z - 0.045 * v,
                ]
            };
            s += &cloth(&gold, [k[0], 1], [0., 1.], [0., 1.], 0.03, &g);
        }
        for i in 0..5 {
            let x = -1.12 + 0.56 * i as f64;
            for (mat, k, d) in [(&gold, 1., 0.028), (&red, 0.72, 0.033), (&sand, 0.4, 0.038)] {
                let line = [
                    [x, 1.1 - 0.27 * k],
                    [x + 0.22 * k, 1.1],
                    [x, 1.1 + 0.27 * k],
                    [x - 0.22 * k, 1.1],
                ];
                s += &board(
                    q,
                    mat,
                    &line,
                    [back - 0.03 - d, back - 0.03 + d - 0.005],
                    0.003,
                );
            }
        }
    }
    // A band with tassels along the front.
    let f = |u: f64, v: f64| {
        let x = mix(-edge, edge, u);
        [x, front - 0.006, roof(x, front) + 0.012 - 0.06 * v]
    };
    s += &cloth(&red, [q.pick(6, 16, 48), 1], [0., 1.], [0., 1.], 0.018, &f);
    if q != Quality::Blockout {
        for i in 0..=n {
            let [x, y, z] = f(mix(0.02, 0.98, i as f64 / n as f64), 1.);
            let mat = if i % 2 == 0 { &gold } else { &blue };
            let line = [
                [0.004, 0.012],
                [0.013, 0.],
                [0.009, -0.012],
                [0.017, -0.026],
                [0.02, -0.075],
            ];
            let line: Vec<_> = line.iter().rev().copied().collect();
            s += &stack(mat, [x, y, z], &round(q.pick(4, 4, 9)), &line);
        }
    }
    // Carpets cover the ground, one over the other.
    s += &slab(&sand, [0., -0.08], [1.38, 1.25], [0., 0.005], 0.);
    s += &carpet(q, [&red, &blue, &gold], [-0.12, -0.35], [0.78, 1.], 3);
    s
}

/// Padded shells between dark ribs, with thin lights along the frame.
fn tent_station(g: &mut Good) -> String {
    let q = g.q;
    let (white, grey, dark, steel, glow) = (
        g.mat("Wood"),
        g.mat("Board"),
        g.mat("Frame"),
        g.mat("Metal"),
        g.mat("Glow"),
    );
    let accent = g.own(
        "TentMark",
        "c4501c detail=plain edges=.3 dirt=.15 rough=.5 smooth=24",
    );
    let strap = g.own("TentStrap", "3a4248 detail=weave smooth=40");
    let shell = g.own("TentShell", "dcd9d0 detail=plain rough=.62 smooth=70");
    // Half of the section, from the foot to the middle.
    let half = [
        [1.42, 0.05],
        [1.42, 1.3],
        [0.98, 2.16],
        [0.6, 2.4],
        [0., 2.4],
    ];
    let mut line: Vec<Flat> = half.to_vec();
    line.extend(half.iter().rev().skip(1).map(|[x, z]| [-x, *z]));
    line.reverse();
    let ys = [-1.36, -0.46, 0.44, 1.34];
    let mut s = String::new();
    // A rib is made of straight pieces with mitred ends.
    let grown = |d: f64| -> Vec<Flat> {
        let mut out = vec![[line[0][0] - d, line[0][1]]];
        for i in 1..line.len() - 1 {
            let n = |a: Flat, b: Flat| {
                let (x, z) = (b[0] - a[0], b[1] - a[1]);
                let l = (x * x + z * z).sqrt();
                [-z / l, x / l]
            };
            let (a, b) = (n(line[i - 1], line[i]), n(line[i], line[i + 1]));
            let k = d / (1. + a[0] * b[0] + a[1] * b[1]);
            out.push([
                line[i][0] + k * (a[0] + b[0]),
                line[i][1] + k * (a[1] + b[1]),
            ]);
        }
        out.push([line[line.len() - 1][0] + d, line[line.len() - 1][1]]);
        out
    };
    let rib = |mat: &str, y: Flat, d: Flat, cut: f64| {
        let (low, high) = (grown(d[0]), grown(d[1]));
        let mut s = String::new();
        for i in 0..line.len() - 1 {
            let ring = |j: usize| {
                let (a, b) = (low[j], high[j]);
                let p = |t: f64, y: f64| [mix(a[0], b[0], t), y, mix(a[1], b[1], t)];
                let c = cut / (d[1] - d[0]);
                if cut <= 0. || q == Quality::Blockout {
                    vec![p(0., y[0]), p(1., y[0]), p(1., y[1]), p(0., y[1])]
                } else {
                    vec![
                        p(0., y[0] + cut),
                        p(c, y[0]),
                        p(1. - c, y[0]),
                        p(1., y[0] + cut),
                        p(1., y[1] - cut),
                        p(1. - c, y[1]),
                        p(c, y[1]),
                        p(0., y[1] - cut),
                    ]
                }
            };
            s += &skin(mat, &[ring(i), ring(i + 1)], "");
        }
        s
    };
    for (i, y) in ys.into_iter().enumerate() {
        let end = i == 0 || i == 3;
        let w = if end { 0.07 } else { 0.04 };
        let d = if end { [-0.055, 0.06] } else { [-0.056, 0.058] };
        s += &rib(&dark, [y - w, y + w], d, 0.012);
        if i == 0 {
            // The entrance has a white collar and a line of light.
            s += &rib(&white, [y - 0.13, y - 0.02], [0.02, 0.1], 0.018);
            s += &rib(&glow, [y - 0.085, y - 0.05], [-0.012, 0.004], 0.);
        } else if !end {
            s += &rib(&glow, [y - 0.012, y + 0.012], [-0.062, -0.045], 0.);
        }
        for side in [-1., 1.] {
            // Feet with a bolt on each side.
            let x = 1.42 * side;
            let w = w + 0.045;
            let c = q.pick(0., 0.02, 0.02);
            s += &stack(
                &grey,
                [x, y, 0.],
                &rect([0.11, w], c),
                &[[1., 0.], [1., 0.035], [0.75, 0.09]],
            );
            if q != Quality::Blockout {
                for d in [-1., 1.] {
                    s += &stud(&steel, [x + 0.088 * d, y, 0.036], Z, 0.014, 6);
                }
            }
        }
    }
    for i in 0..3 {
        let y = [ys[i], ys[i + 1]];
        for j in 0..line.len() - 1 {
            if j == 3 || j == 4 {
                // The flat top is one panel over both halves.
                if j == 3 {
                    s += &pad(q, &shell, [line[3], line[5]], y, [0.1, 0.012, 0.07]);
                }
                continue;
            }
            s += &pad(q, &shell, [line[j], line[j + 1]], y, [0.1, 0.012, 0.07]);
        }
    }
    for side in [-1., 1.] {
        // A lining behind the joints, one length up to the roof.
        let path = [
            [1.475, 0.05],
            [1.42, 0.16],
            [1.42, 1.3],
            [0.98, 2.16],
            [0.924, 2.196],
        ];
        let f = |u: f64, v: f64| {
            let i = ((4. * v) as usize).min(3);
            let [x, z] = [0, 1].map(|k| mix(path[i][k], path[i + 1][k], 4. * v - i as f64));
            [side * x, mix(ys[0], ys[3], u), z]
        };
        s += &cloth(&strap, [1, 4], [0., 1.], [0., 1.], 0.03, &f);
        // Windows with a dark pane in the middle of both walls.
        let x = 1.42 * side;
        let hex = |r: f64, z: f64, y: f64| -> Vec<Flat> {
            let k = [
                [-1., -0.55],
                [-0.6, -1.],
                [0.6, -1.],
                [1., -0.55],
                [1., 0.55],
                [0.6, 1.],
                [-0.6, 1.],
                [-1., 0.55],
            ];
            k.iter().map(|[a, b]| [y + r * a, z + r * b]).collect()
        };
        let plate = |mat: &str, line: &[Flat], d: f64, cut: f64| {
            let ring =
                |l: &[Flat], d: f64| l.iter().map(|[y, z]| [x + d, *y, *z]).collect::<Vec<_>>();
            let small = shrink(line, cut);
            skin(
                mat,
                &[
                    ring(&small, -d),
                    ring(line, cut - d),
                    ring(line, d - cut),
                    ring(&small, d),
                ],
                "",
            )
        };
        s += &plate(&grey, &hex(0.27, 0.86, -0.01), 0.066, 0.012);
        s += &plate(&dark, &hex(0.215, 0.86, -0.01), 0.074, 0.005);
        if q != Quality::Blockout {
            for d in [-1., 1.] {
                // Marks beside the entrance and a grip rail inside.
                for k in 0..3 {
                    let y = -0.98 + 0.07 * k as f64;
                    let line = [
                        [y - 0.035, 0.46],
                        [y - 0.01, 0.46],
                        [y + 0.04, 0.62],
                        [y + 0.015, 0.62],
                    ];
                    if d > 0. {
                        s += &plate(&accent, &line, 0.062, 0.003);
                    }
                }
            }
            if side > 0. {
                let p = |y: f64, d: f64| [1.42 - d, y, 1.18];
                let line = [
                    (p(0.62, 0.03), 0.014),
                    (p(0.62, 0.1), 0.014),
                    (p(1.14, 0.1), 0.014),
                    (p(1.14, 0.03), 0.014),
                ];
                s += &rod(&steel, &line, q.pick(4, 6, 10));
            }
        }
        for y in [-1.18, 1.16] {
            // Tensioned straps run to steel anchors.
            let a = [1.36 * side, y, 1.52];
            let b = [1.55 * side, 1.18 * y, 0.05];
            s += &timber(q, &strap, [a, b], Y, [0.004, 0.02], 0.);
            let m = |k: f64| -> Point { std::array::from_fn(|i| mix(a[i], b[i], k)) };
            s += &timber(q, &steel, [m(0.55), m(0.63)], Y, [0.014, 0.028], 0.005);
            let base = [b[0] - 0.005 * side, b[1], 0.];
            s += &stack(
                &grey,
                base,
                &round(q.pick(6, 8, 12)),
                &[[0.055, 0.], [0.055, 0.014], [0.026, 0.03], [0.022, 0.075]],
            );
        }
    }
    // The back wall: a frame, two shells and a round hatch between them.
    let y = 1.34;
    let wall = |k: f64, y: Flat, mat: &str, cut: f64| {
        let line: Vec<Flat> = grown(-k);
        let mut line: Vec<Flat> = line.iter().map(|[x, z]| [*x, z.max(0.06)]).collect();
        line.reverse();
        board(q, mat, &line, y, cut)
    };
    s += &wall(0.02, [y - 0.03, y + 0.03], &dark, 0.);
    for (a, b) in [(-1.34, -0.05), (0.05, 1.34)] {
        let (low, high) = (0.11, 1.28);
        let line = [[a, low], [b, low], [b, high], [a, high]];
        let line: Vec<Flat> = line.to_vec();
        let c = 0.09;
        let line = q.pick(line.clone(), chop(&line, c), chop(&line, c));
        s += &board(q, &shell, &line, [y - 0.06, y + 0.06], 0.03);
    }
    let top = [
        [-1.3, 1.36],
        [1.3, 1.36],
        [0.93, 2.1],
        [0.58, 2.32],
        [-0.58, 2.32],
        [-0.93, 2.1],
    ];
    s += &board(q, &shell, &top, [y - 0.06, y + 0.06], 0.03);
    let ring = |mat: &str, r: f64, d: f64, n: usize| {
        let at = |k: f64, y: f64| {
            let p = round(n);
            p.iter()
                .map(|[a, b]| [k * a, y, 1.3 + k * b])
                .collect::<Vec<_>>()
        };
        skin(
            mat,
            &[
                at(r - 0.012, y - d),
                at(r, y - d + 0.012),
                at(r, y + d - 0.012),
                at(r - 0.012, y + d),
            ],
            "",
        )
    };
    let n = q.pick(8, 16, 32);
    s += &ring(&grey, 0.4, 0.08, n);
    s += &ring(&dark, 0.33, 0.09, n);
    s += &ring(&glow, 0.27, 0.094, n);
    s += &ring(&dark, 0.25, 0.1, n);
    if q != Quality::Blockout {
        for i in 0..8 {
            let [a, b, _] = polar((i as f64 + 0.5) / 8., 0.365, 0.);
            for d in [-1., 1.] {
                s += &stud(&steel, [a, y + 0.079 * d, 1.3 + b], [0., d, 0.], 0.014, 6);
            }
        }
    }
    // Floor plates with lights along the walls.
    s += &slab(&dark, [0., -0.01], [1.33, 1.42], [0., 0.008], 0.02);
    for i in 0..3 {
        let m = 0.5 * (ys[i] + ys[i + 1]);
        for x in [-0.58, 0.58] {
            s += &slab(&grey, [x, m], [0.565, 0.43], [0.004, 0.017], 0.05);
        }
    }
    for x in [-1.21, 1.21] {
        s += &slab(&glow, [x, 0.], [0.014, 1.2], [0.004, 0.015], 0.);
    }
    s
}

/// Striped wool below crossing gable boards with carved heads.
fn tent_nordic(g: &mut Good) -> String {
    let q = g.q;
    let blue = canvas(g, "TentBlue", "35506a");
    let cream = canvas(g, "TentCream", "c9b48a");
    let red = canvas(g, "TentRed", "7a3026");
    let pale = g.own(
        "TentCarve",
        "b28a58 detail=wood contrast=.4 edges=.2 rough=.6 smooth=44",
    );
    let paint = [
        g.own(
            "TentShieldRed",
            "77342a detail=wood contrast=.3 age=.3 rough=.86 smooth=40",
        ),
        g.own(
            "TentShieldBlue",
            "3b5262 detail=wood contrast=.3 age=.3 rough=.86 smooth=40",
        ),
    ];
    let fur = g.own("TentFur", &format!("8b7c6a {HAIR}"));
    let brown = g.own("TentPelt", &format!("4d382a {HAIR}"));
    let (dark, wood, iron, rope) = (g.mat("Frame"), g.mat("Wood"), g.mat("Metal"), cord(g));
    let sides = q.pick(4, 7, 12);
    let c = q.pick(0., 0.01, 0.01);
    let (ridge, bend, wide, eave) = (2.52, 0.64, 1.4, 1.2);
    let roof = |x: f64| ridge - (ridge - eave) * x.abs() / wide;
    let back = 1.24;
    let mut s = String::new();
    let n = 8;
    let split = 0.44;
    for side in [-1., 1.] {
        for i in 0..n {
            let mat = [&blue, &cream][i % 2];
            // The roof reaches the gable boards, the wall below stands back.
            let at = |u: f64, b: f64| {
                let b = ease(0., 0.3, b);
                mix(
                    mix(-1.4, -1.19, b),
                    mix(1.31, back, b),
                    (i as f64 + u) / n as f64,
                )
            };
            let sag = |u: f64, x: f64| {
                0.022 * {
                    let k = if x < bend {
                        x / bend
                    } else {
                        (x - bend) / (wide - bend)
                    };
                    wave(0.5 * (i as f64 + u) / n as f64) * wave(0.5 * k)
                }
            };
            let f = |u: f64, v: f64| {
                let x = bend * v;
                [side * x, at(u, 0.), roof(x) - sag(u, x)]
            };
            s += &cloth(
                mat,
                q.pick([1, 1], [2, 2], [4, 5]),
                [0., 1.],
                [0., 1.],
                0.013,
                &f,
            );
            // Below the bend one length is roof and wall.
            let f = |u: f64, v: f64| {
                let a = (v / split).min(1.);
                let b = ((v - split) / (1. - split)).max(0.);
                let x = mix(bend, wide, a);
                let t = (i as f64 + u) / n as f64;
                let fold = 0.026 * b * wave(6. * t) * (8. * t * (1. - t)).min(1.);
                [
                    side * (x + 0.03 * b) + fold,
                    at(u, b),
                    mix(roof(x) - sag(u, x), 0.012, b),
                ]
            };
            s += &cloth(
                mat,
                q.pick([1, 3], [2, 5], [5, 9]),
                [0., 1.],
                [0., 1.],
                0.013,
                &f,
            );
        }
        // The front slants from the corners to the door.
        let slope = |x: f64| roof(x) - 0.004;
        let near = |x: f64| -1.43 + 0.26 * ((x.abs() - 0.6) / 0.8).max(0.);
        let f = |u: f64, v: f64| {
            let x = mix(0.6, 1.375 + 0.03 * v, u);
            let fold = 0.012 * (0.3 + v) * wave(2. * u);
            [side * x, near(x) + 0.05 + fold, mix(slope(x), 0.012, v)]
        };
        for (mat, v) in [(&cream, [0., 0.62]), (&red, [0.62, 1.])] {
            s += &cloth(mat, q.pick([2, 1], [8, 2], [16, 5]), [0., 1.], v, 0.013, &f);
        }
        // Carved posts beside the door and at the corners.
        for (x, y, h) in [
            (0.62, -1.36, 1.9),
            (1.36, -1.14, 1.19),
            (1.36, 1.2, 1.19),
            (0.62, 1.2, 1.9),
        ] {
            let at = [x * side, y, 0.];
            s += &stack(
                &dark,
                at,
                &rect([0.045, 0.045], c),
                &[
                    [1.1, 0.],
                    [1.1, 0.1],
                    [0.95, 0.13],
                    [0.95, h - 0.03],
                    [0.7, h],
                ],
            );
            if q != Quality::Blockout && y < -1.3 {
                // A band winds up the post.
                let k = q.pick(4, 20, 52);
                let line: Vec<_> = (0..=k)
                    .map(|i| {
                        let f = i as f64 / k as f64;
                        let [a, b, _] = polar(4. * f, 0.052, 0.);
                        ([at[0] + a, at[1] + b, mix(0.3, 1.8, f)], 0.0105)
                    })
                    .collect();
                s += &rod(&pale, &line, q.pick(3, 4, 6));
            }
        }
        // Gable boards cross at the ridge and end in heads.
        for (y, d) in [(-1.398, -1.), (1.33, 1.)] {
            let z = 0.045;
            // One board passes in front of the other.
            let at = |x: f64| {
                [
                    side * x,
                    y + 0.021 * side,
                    roof(1.) + (roof(0.) - roof(1.)) * (1. - x) + z,
                ]
            };
            let up = unit([(ridge - eave) * side, 0., wide]);
            // The beams in front carry the roof, the ones behind are boards.
            let thick = if d < 0. { 0.045 } else { 0.018 };
            let half = [thick, 0.062];
            s += &timber(q, &wood, [at(-0.17), at(bend)], up, half, c);
            s += &timber(q, &wood, [at(bend - 0.01), at(1.42)], up, half, c);
            let tip = at(-0.15);
            if d < 0. || q == Quality::Hero {
                let dir = unit([-side * wide, 0., ridge - eave]);
                let look = unit(go(dir, -0.75, up));
                s += &beast(q, &wood, &pale, go(tip, -0.02, dir), look, 0.13);
            }
            if q == Quality::Blockout || q == Quality::Standard && d > 0. {
                continue;
            }
            // Two ribbons twist along the front of each board.
            for k in [0., 0.5] {
                for (a, b) in [(0.09, bend - 0.03), (bend + 0.03, 1.38)] {
                    let turns = ((b - a) / 0.2).round();
                    let m = (turns * q.pick(2., 4., 9.)) as usize;
                    let line: Vec<_> = (0..=m)
                        .map(|i| {
                            let f = i as f64 / m as f64;
                            let w = turns * f + k;
                            let p = go(at(mix(a, b, f)), 0.034 * wave(w), up);
                            (
                                [
                                    p[0],
                                    p[1] + d * (thick + 0.001 + 0.004 * wave(2. * w + 0.25)),
                                    p[2],
                                ],
                                0.0085,
                            )
                        })
                        .collect();
                    s += &rod(&pale, &line, q.pick(3, 3, 5));
                }
            }
        }
        // One painted shield hangs beside the door, the other leans there.
        let x = 0.98 * side;
        let [a, b] = &paint;
        let mats = [dark.as_str(), if side < 0. { a } else { b }, &pale, &iron];
        let (z, lean) = if side < 0. {
            (0.88, 0.02)
        } else {
            (0.262, 0.14)
        };
        let wall = near(0.98) + 0.05 - if side < 0. { 0.022 } else { 0.05 };
        let place = |[u, v]: Flat, d: f64| {
            [
                x + u,
                wall + 0.12 * side * u - d + lean * v,
                z + v + lean * d,
            ]
        };
        s += &shield(q, mats, 0.255, &place);
        for y in [-1.05, 1.1] {
            s += &guy(
                q,
                [&rope, &wood],
                [1.37 * side, y, 1.2],
                [1.56 * side, 1.28 * y],
            );
        }
        let pole = [
            ([bend * side, -1.38, roof(bend) - 0.033], 0.02),
            ([bend * side, 1.32, roof(bend) - 0.033], 0.02),
        ];
        s += &rod(&dark, &pole, sides);
    }
    let pole = [
        ([0., -1.5, ridge - 0.035], 0.032),
        ([0., 1.42, ridge - 0.035], 0.028),
    ];
    s += &rod(&dark, &pole, sides);
    // The cross beam of the door and a woven hanging in the gable.
    for y in [-1.36, 1.2] {
        s += &timber(
            q,
            &dark,
            [[-0.6, y, 1.9], [0.6, y, 1.9]],
            Z,
            [0.03, 0.03],
            c,
        );
    }
    let f = |u: f64, v: f64| {
        let x = mix(-0.57, 0.57, u);
        [
            x,
            -1.35 + 0.006 * wave(3. * u),
            mix(roof(x) - 0.004, 1.92, v),
        ]
    };
    s += &cloth(
        &red,
        q.pick([2, 1], [8, 2], [16, 4]),
        [0., 1.],
        [0., 1.],
        0.012,
        &f,
    );
    if q != Quality::Blockout {
        for (x, k) in [(0., 1_f64), (-0.24, 0.6), (0.24, 0.6)] {
            for (mat, k, d) in [(&cream, k, 0.012), (&blue, 0.55 * k, 0.017)] {
                let z = 2.0 + 0.14 * k.min(1.);
                let line = [
                    [x, z - 0.1 * k],
                    [x + 0.08 * k, z],
                    [x, z + 0.1 * k],
                    [x - 0.08 * k, z],
                ];
                s += &board(q, mat, &line, [-1.35 - d, -1.34], 0.002);
            }
        }
    }
    let f = |u: f64, v: f64| {
        let x = mix(-1.375 - 0.03 * v, 1.375 + 0.03 * v, u);
        [
            x,
            back - 0.02 + 0.014 * (0.3 + v) * wave(5. * u),
            mix(roof(x) - 0.004, 0.012, v),
        ]
    };
    for (mat, v) in [(&cream, [0., 0.62]), (&red, [0.62, 1.])] {
        s += &cloth(
            mat,
            q.pick([4, 1], [20, 2], [40, 5]),
            [0., 1.],
            v,
            0.013,
            &f,
        );
    }
    // Loose boards lie on the ground.
    let floor = grain(g, "TentFloor", "5b4330", [8., 0.26]);
    let n = q.pick(1, 8, 8);
    for i in 0..n {
        let w = 2.65 / n as f64;
        let x = -1.325 + w * i as f64;
        let far = [0., 0.02, -0.01][i % 3];
        s += &hewn(
            q,
            &floor,
            [x + 0.003, -1.28 + far, 0.],
            [x + w - 0.003, 1.2, 0.006 + 0.1 * far.abs()],
            q.pick(0., 0., 0.002),
        );
    }
    s += &pelt(g, &fur, [-0.42, -0.8], -0.02, [0.5, 1.6], [0.003, 0.019]);
    s + &pelt(g, &brown, [0.6, -0.55], 0.03, [0.38, 1.25], [0.003, 0.016])
}

/// Bone ribs like closing claws with torn skins between them.
fn tent_underworld(g: &mut Good) -> String {
    let q = g.q;
    let skins = g.own(
        "TentSkin",
        "5e1a2a detail=stone frequency=4 contrast=.5 bump=.1 rough=.7 smooth=70",
    );
    let ash = g.own("TentAsh", "332c38 detail=weave smooth=60");
    let (black, stone, bone, glow) = (g.mat("Wood"), g.mat("Board"), g.mat("Frame"), g.mat("Glow"));
    let sinew = g.own(
        "TentSinew",
        "6b4a44 detail=fabric frequency=30 contrast=.4 bump=.1 rough=.8 smooth=60",
    );
    let sides = q.pick(5, 5, 10);
    // Position, half width and height of each pair of claws.
    let ribs = [
        [-1.36, 1.42, 2.56],
        [-0.5, 1.38, 2.5],
        [0.38, 1.32, 2.42],
        [1.26, 1.22, 2.3],
    ];
    let arc = |w: f64, h: f64, t: f64| {
        let (s, c) = libm::sincos(0.25 * TAU * t);
        let c0 = libm::pow(c.max(0.), 0.74);
        // The tip bends over the middle a little.
        [
            w * c0 - 0.05 * ease(0.86, 1., t),
            h * libm::pow(s.max(0.), 0.7),
        ]
    };
    let cut = 0.6;
    let mut s = String::new();
    let rib = |i: f64| -> Point {
        let k = (i as usize).min(ribs.len() - 2);
        std::array::from_fn(|j| mix(ribs[k][j], ribs[k + 1][j], i - k as f64))
    };
    let shard = |mat: &str, at: Point, d: Point, w: f64, l: f64| {
        let rows = [(1., -0.1), (1.05, 0.15), (0.6, 0.62), (0.04, 1.)];
        let plain = [(1., -0.1), (0.66, 0.6), (0.04, 1.)];
        let rows = q.pick(&plain[..], &plain, &rows);
        let out = [[-1., -0.4], [0., -1.], [1., -0.3], [0.7, 0.8], [-0.7, 0.8]];
        let up = if d[2].abs() > 0.8 { Y } else { Z };
        let line: Vec<_> = rows
            .iter()
            .map(|(k, f)| (go(at, f * l, d), [w * k, w * k]))
            .collect();
        sweep(mat, &out, &line, up, "")
    };
    for side in [-1., 1.] {
        for (i, [y, w, h]) in ribs.into_iter().enumerate() {
            let big = if i == 0 { 1.25 } else { 1. };
            let at = |t: f64| {
                let [x, z] = arc(w, h, t);
                [side * x, y - 0.1 * t * t * big + 0.02, z]
            };
            // Thick at the foot, with knuckles, sharp at the end.
            let radius = |t: f64| {
                let knee = libm::exp(-((t - 0.34) / 0.05) * ((t - 0.34) / 0.05));
                let last = 1. - ease(0.8, 1., t);
                // Coarse skins keep more distance.
                let big = big * q.pick(1.16, 1., 1.);
                big * (mix(0.062, 0.034, t) + 0.018 * knee + 0.02 * (1. - ease(0., 0.1, t)))
                    * mix(0.12, 1., last)
            };
            let k = q.pick(3, 5, 14);
            for (a, b) in [(0., cut), (cut, 1.)] {
                let line: Vec<_> = (0..=k)
                    .map(|j| {
                        let t = mix(a, b, j as f64 / k as f64);
                        let p = at(t);
                        ([p[0], p[1], p[2]], radius(t))
                    })
                    .collect();
                s += &rod(&bone, &line, sides);
            }
            // Rock grips the foot. A cold light glows in the cracks.
            let foot = at(0.);
            for (dx, dy, l, r) in [
                (0.06, 0.07, 0.3, 0.062),
                (-0.075, -0.03, 0.2, 0.055),
                (0.03, -0.085, 0.24, 0.056),
            ] {
                let p = [foot[0] + side * dx, foot[1] + dy, 0.1 * l * big - 0.004];
                s += &shard(
                    &stone,
                    p,
                    unit([side * 0.2 * dx, 0.3 * dy, 1.]),
                    r * big.min(1.1),
                    l * big,
                );
            }
            if q != Quality::Blockout {
                let p = [foot[0] - side * 0.02, foot[1] - 0.1, 0.015];
                s += &shard(&glow, p, unit([-0.25 * side, -0.2, 1.]), 0.02, 0.17);
                // Thorns stand along the back of the bone.
                for j in 0..q.pick(0, 3, 5) {
                    let t = 0.48 + (j as f64 + 0.25 * side) * q.pick(1., 0.15, 0.085);
                    let (p, a, b) = (at(t), at(t - 0.02), at(t + 0.02));
                    let d = go(b, -1., a);
                    let out = unit([side * d[2].abs(), 0., d[0].abs()]);
                    let l = 0.15 * big * (1. - 0.45 * t);
                    s += &shard(
                        &black,
                        go(p, 0.7 * radius(t), out),
                        unit(go(out, 0.35, unit(d))),
                        0.024,
                        l,
                    );
                }
            }
        }
        // Skins hang between the claws and sink in like wings.
        for i in 0..3 {
            let f = |u: f64, v: f64| {
                let (t, [y, w, h]) = (v, rib(i as f64 + u));
                let sink = wave(0.5 * u);
                let [x, z] = arc(w - 0.11 * sink, h - 0.1 * sink, t);
                [
                    side * x,
                    y - 0.1 * t * t + 0.02 + 0.03 * wave(u) * (1. - t),
                    z.max(0.012),
                ]
            };
            let mat = if i == 1 { &ash } else { &skins };
            let n = q.pick([2, 3], [4, 6], [11, 15]);
            // The hem is torn, it ends in points above the ground.
            s += &cloth(mat, n, [0., 1.], [0.012, cut], 0.014, &f);
            s += &cloth(
                mat,
                q.pick([2, 2], [4, 4], [11, 10]),
                [0., 1.],
                [cut, 1.],
                0.014,
                &f,
            );
            if q != Quality::Blockout {
                // Sinews run through the skin.
                for u in q.pick(&[][..], &[0.5], &[0.34, 0.67]) {
                    for (a, b) in [(0.02, cut), (cut, 0.97)] {
                        let k = q.pick(2, 4, 8);
                        let line: Vec<_> = (0..=k)
                            .map(|j| (f(*u, mix(a, b, j as f64 / k as f64)), 0.0125))
                            .collect();
                        s += &rod(&sinew, &line, q.pick(3, 3, 6));
                    }
                }
            }
        }
        // Torn strips hang from the first claw beside the entrance.
        let [y, w, h] = ribs[0];
        let n = q.pick(3, 7, 7);
        for i in 0..n {
            let t = mix(0.2, 0.52, i as f64 / (n - 1) as f64);
            let [x, z] = arc(w, h, t);
            let l = g.rng.between(0.4, 0.75) * z * (1. - 0.45 * i as f64 / n as f64);
            let phase = g.rng.unit();
            let f = |u: f64, v: f64| {
                let half = 0.062 * (1. - 0.94 * v * v) * (2. * u - 1.);
                let z = z - l * v - 0.03 * (2. * u - 1.).abs() * v;
                [
                    side * (x - 0.02 - 0.02 * v) + half,
                    y - 0.015 + 0.022 * v * wave(1.2 * v + phase),
                    z,
                ]
            };
            let mat = if i % 3 == 1 { &ash } else { &skins };
            s += &sheet(
                mat,
                q.pick([1, 2], [2, 3], [4, 9]),
                [0., 1.],
                [0., 1.],
                &f,
                &|_, _| [0., 0.012, 0.],
            );
        }
        for (i, t, b) in [(0.5, 0.3, [1.555, -1.2]), (2.4, 0.33, [1.545, 1.2])] {
            let [y, w, h] = rib(i);
            let [x, z] = arc(
                w - q.pick(0.13, 0.105, 0.105),
                h - q.pick(0.12, 0.095, 0.095),
                t,
            );
            s += &guy(
                q,
                [&sinew, &bone],
                [side * x, y - 0.1 * t * t + 0.02, z],
                [b[0] * side, b[1]],
            );
        }
    }
    // The spine along the top.
    let k = q.pick(3, 8, 24);
    let line: Vec<_> = (0..=k)
        .map(|i| {
            let [y, _, h] = rib(3. * i as f64 / k as f64);
            (
                [
                    0.,
                    y - 0.08,
                    h - 0.012 + 0.012 * wave(4.5 * i as f64 / k as f64).abs(),
                ],
                0.036,
            )
        })
        .collect();
    s += &rod(&bone, &line, sides);
    for i in 0..q.pick(4, 8, 10) {
        let f = i as f64 / q.pick(3, 7, 9) as f64;
        let [y, _, h] = rib(3. * f);
        let l = mix(0.19, 0.13, f);
        s += &shard(
            &black,
            [0., y - 0.08, h + 0.01],
            unit([0., 0.5, 1.]),
            0.034,
            l,
        );
    }
    // The back is closed by one skin with a cold crack.
    let [y, w, h] = ribs[3];
    let edge = |x: f64| {
        // Where the last claw is at a distance from the middle.
        let (mut a, mut b) = (0., 1.);
        for _ in 0..30 {
            let t = 0.5 * (a + b);
            if arc(w, h, t)[0] > x.abs() {
                a = t
            } else {
                b = t
            }
        }
        let t = 0.5 * (a + b);
        [0.02 - 0.1 * t * t, arc(w, h, t)[1]]
    };
    let f = |u: f64, v: f64| {
        let x = mix(-w + 0.02, w - 0.02, u);
        let deep = 0.16 * wave(0.5 * v) * wave(0.5 * u) + 0.016 * v * wave(7. * u);
        let [near, top] = edge(x);
        [
            x,
            y + mix(near, -0.03, v.sqrt()) + deep,
            mix(top.max(0.12) - 0.006, 0.012, v),
        ]
    };
    s += &cloth(
        &skins,
        q.pick([6, 1], [18, 3], [44, 10]),
        [0., 1.],
        [0., 1.],
        0.014,
        &f,
    );
    s += &slab(&stone, [0., -0.05], [1.3, 1.24], [0., 0.006], 0.2);
    s += &pelt(
        g,
        &black,
        [-0.3, -0.85],
        -0.015,
        [0.52, 1.7],
        [0.003, 0.018],
    );
    s + &pelt(g, &ash, [0.55, -0.6], 0.03, [0.4, 1.35], [0.003, 0.015])
}
