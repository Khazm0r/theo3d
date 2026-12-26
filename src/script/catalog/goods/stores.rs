//! Shelf, chest, barrel and crate.
use super::*;
use std::f64::consts::{PI, TAU};
mod held;
pub(in super::super) use held::{COPIES, Hold};

type Point = [f64; 3];
type Flat = [f64; 2];

// Ways for the heads of nails, which look upwards otherwise.
pub(super) const FRONT: &str = "90,0,0";
const RIGHT: &str = "0,90,0";
const LEFT: &str = "0,-90,0";
const UP: &str = "0,0,0";

pub(super) fn mats<const N: usize>(g: &Good, roles: [&str; N]) -> [String; N] {
    roles.map(|r| g.mat(r))
}
/// `base` of this style in another brightness, with its grain along an axis.
pub(super) fn tone(g: &mut Good, role: &str, base: &str, k: f64, axis: usize) -> String {
    let look = LOOKS.iter().find(|l| l.style == g.style);
    let all = look.map_or(&LOOKS[0].materials, |l| &l.materials);
    let settings = all.iter().find(|(r, _)| *r == base).map_or("", |(_, s)| s);
    let at = settings.find("\"color\":\"").map_or(0, |i| i + 9);
    let color: String = settings.as_bytes()[at..at + 6]
        .chunks(2)
        .map(|c| {
            let c = std::str::from_utf8(c).unwrap_or("80");
            let v = u32::from_str_radix(c, 16).unwrap_or(128);
            format!("{:02x}", (f64::from(v) * k).round().clamp(0., 255.) as u32)
        })
        .collect();
    let axis = ["[1,0,0]", "[0,1,0]", "[0,0,1]"][axis];
    let tail = settings[at + 6..]
        .replace("[1,0,0]", axis)
        .replace("[0,0,1]", axis);
    g.own(role, &format!("{}{color}{tail}", &settings[..at]))
}
/// The same shapes with an option on every line, such as a turn or a place.
fn with(s: &str, option: &str) -> String {
    s.lines().map(|l| format!("{l} {option}\n")).collect()
}
fn moved(s: &str, p: Point) -> String {
    with(s, &format!("at={}", show(p)))
}
/// The front of a square thing on all four sides. Boards along X need the
/// second material of a pair where they run along Y.
fn around(front: &str, swap: &[[&str; 2]]) -> String {
    let side = swap.iter().fold(front.to_owned(), |s, [a, b]| {
        s.replace(&format!(" {a} "), &format!(" {b} "))
    });
    [front, &side, front, &side]
        .iter()
        .zip(["", "rot=0,0,90", "rot=0,0,180", "rot=0,0,-90"])
        .map(|(s, turn)| {
            if turn.is_empty() {
                (*s).to_owned()
            } else {
                with(s, turn)
            }
        })
        .collect()
}
/// Equal rings of points. Small things need more decimals than a wall.
pub(super) fn loft(mat: &str, rings: &[Vec<Point>]) -> String {
    let fine = |x: f64| ((x * 1e5).round() / 1e5 + 0.).to_string();
    let line: Vec<_> = rings
        .iter()
        .map(|r| {
            let r: Vec<_> = r.iter().map(|p| p.map(fine).join(",")).collect();
            r.join("|")
        })
        .collect();
    format!("  loft {mat} {}\n", line.join(" "))
}
/// The same without ends: the last ring leads to the first one.
pub(super) fn wreath(mat: &str, rings: &[Vec<Point>]) -> String {
    loft(mat, rings).replace('\n', " caps=closed\n")
}
fn longest(a: Point, b: Point) -> usize {
    (0..3).fold(0, |k, i| if b[i] - a[i] > b[k] - a[k] { i } else { k })
}
/// A bar between two corners. Its long edges are cut.
pub(super) fn bar(mat: &str, a: Point, b: Point, cut: f64) -> String {
    worn(mat, a, b, cut, &[[0.; 3]; 2])
}
/// The same with more sections, each shifted and with another width.
fn worn(mat: &str, a: Point, b: Point, cut: f64, wear: &[Point]) -> String {
    let k = longest(a, b);
    let (m, n) = ((k + 1) % 3, (k + 2) % 3);
    let c = cut.min(0.3 * (b[m] - a[m]).min(b[n] - a[n]));
    if c < 0.0012 {
        return block(mat, a, b);
    }
    let last = wear.len() - 1;
    let rings: Vec<_> = wear
        .iter()
        .enumerate()
        .map(|(i, [low, high, deep])| {
            let t = a[k] + (b[k] - a[k]) * i as f64 / last as f64;
            // Boards lie or stand: the wider side takes the wear.
            let (wide, thin) = if b[m] - a[m] > b[n] - a[n] {
                (m, n)
            } else {
                (n, m)
            };
            let (mut p, mut q) = (a, b);
            p[wide] += low;
            q[wide] -= high;
            p[thin] += deep;
            q[thin] -= deep;
            [
                [p[m] + c, p[n]],
                [q[m] - c, p[n]],
                [q[m], p[n] + c],
                [q[m], q[n] - c],
                [q[m] - c, q[n]],
                [p[m] + c, q[n]],
                [p[m], q[n] - c],
                [p[m], p[n] + c],
            ]
            .map(|[u, v]| {
                let mut o = [t; 3];
                o[m] = u;
                o[n] = v;
                o
            })
            .to_vec()
        })
        .collect();
    loft(mat, &rings)
}
/// A board for people who look closely: its edges are a little uneven.
fn plank(g: &mut Good, mat: &str, a: Point, b: Point, cut: f64) -> String {
    match g.q {
        Quality::Blockout => block(mat, a, b),
        Quality::Standard => bar(mat, a, b, cut),
        Quality::Hero => {
            let wear: Vec<_> = (0..5)
                .map(|_| [0.6 * cut, 0.6 * cut, 0.12 * cut].map(|w| g.rng.between(0., w)))
                .collect();
            worn(mat, a, b, cut, &wear)
        }
    }
}
/// A block with a chamfer on every edge.
pub(super) fn hewn(mat: &str, a: Point, b: Point, cut: f64) -> String {
    let least = (0..3).map(|i| b[i] - a[i]).fold(f64::MAX, f64::min);
    let c = cut.min(0.3 * least);
    if c < 0.0012 {
        return block(mat, a, b);
    }
    let ring = |inset: f64, cut: f64, z: f64| -> Vec<Point> {
        let ([x, u], [y, v]) = ([a[0] + inset, b[0] - inset], [a[1] + inset, b[1] - inset]);
        [
            [x + cut, y],
            [u - cut, y],
            [u, y + cut],
            [u, v - cut],
            [u - cut, v],
            [x + cut, v],
            [x, v - cut],
            [x, y + cut],
        ]
        .map(|[x, y]| [x, y, z])
        .to_vec()
    };
    let rings = [
        ring(c, 0.4 * c, a[2]),
        ring(0., c, a[2] + c),
        ring(0., c, b[2] - c),
        ring(c, 0.4 * c, b[2]),
    ];
    loft(mat, &rings)
}
/// `hewn` for close views, with only its long edges cut below that.
fn soft(q: Quality, mat: &str, a: Point, b: Point, cut: f64) -> String {
    match q {
        Quality::Hero => hewn(mat, a, b, cut),
        _ => bar(mat, a, b, cut),
    }
}
/// Squares with cut corners around the upright axis: half width and height.
fn tower(mat: &str, cut: f64, levels: &[Flat]) -> String {
    let rings: Vec<_> = levels
        .iter()
        .map(|&[r, z]| {
            let k = r - cut;
            if cut <= 0. {
                return [[-r, -r], [r, -r], [r, r], [-r, r]]
                    .map(|[x, y]| [x, y, z])
                    .to_vec();
            }
            [
                [-k, -r],
                [k, -r],
                [r, -k],
                [r, k],
                [k, r],
                [-k, r],
                [-r, k],
                [-r, -k],
            ]
            .map(|[x, y]| [x, y, z])
            .to_vec()
        })
        .collect();
    super::loft(mat, &rings)
}
/// An outline moved inwards by `d`. It has to turn left, and be convex.
pub(super) fn inset(line: &[Flat], d: f64) -> Vec<Flat> {
    let n = line.len();
    let side = |i: usize| {
        let ([a, b], [c, e]) = (line[i % n], line[(i + 1) % n]);
        let l = (c - a).hypot(e - b);
        [(b - e) / l, (c - a) / l]
    };
    (0..n)
        .map(|i| {
            let (p, q) = (side(i + n - 1), side(i));
            let k = d / (1. + p[0] * q[0] + p[1] * q[1]);
            [0, 1].map(|j| line[i][j] + k * (p[j] + q[j]))
        })
        .collect()
}
/// A convex plate in X and Z with a bevelled front, towards -Y.
pub(super) fn panel(mat: &str, line: &[Flat], [front, back]: Flat, cut: f64) -> String {
    if cut <= 0. {
        return plate(mat, line, [front, back]);
    }
    let ring = |line: &[Flat], y: f64| line.iter().map(|[x, z]| [*x, y, *z]).collect();
    let rings = [
        ring(&inset(line, cut), front),
        ring(line, front + cut),
        ring(line, back),
    ];
    loft(mat, &rings)
}
/// A rectangle in X and Z whose corners are cut.
pub(super) fn tile([a, b]: Flat, [c, d]: Flat, k: f64) -> Vec<Flat> {
    if k <= 0. {
        return vec![[a, c], [b, c], [b, d], [a, d]];
    }
    vec![
        [a + k, c],
        [b - k, c],
        [b, c + k],
        [b, d - k],
        [b - k, d],
        [a + k, d],
        [a, d - k],
        [a, c + k],
    ]
}
pub(super) fn lozenge([x, z]: Flat, [a, h]: Flat) -> [Flat; 4] {
    [[x, z - h], [x + a, z], [x, z + h], [x - a, z]]
}
/// A strip along a line on some surface. `place` takes the way along it, the
/// height and the distance outwards.
pub(super) fn ribbon(
    mat: &str,
    line: &[Flat],
    width: f64,
    [back, front]: Flat,
    closed: bool,
    place: &dyn Fn(f64, f64, f64) -> Point,
) -> String {
    let n = line.len();
    let side = |i: usize| {
        let ([a, b], [c, d]) = (line[i % n], line[(i + 1) % n]);
        let l = (c - a).hypot(d - b).max(1e-9);
        [(b - d) / l, (c - a) / l]
    };
    let rings: Vec<_> = (0..n)
        .map(|i| {
            let p = if i > 0 || closed {
                side(i + n - 1)
            } else {
                side(0)
            };
            let q = if i + 1 < n || closed { side(i) } else { p };
            let k = 0.5 * width / (1. + p[0] * q[0] + p[1] * q[1]).max(0.35);
            let [u, v] = [k * (p[0] + q[0]), k * (p[1] + q[1])];
            let [x, z] = line[i];
            vec![
                place(x - u, z - v, back),
                place(x - u, z - v, front),
                place(x + u, z + v, front),
                place(x + u, z + v, back),
            ]
        })
        .collect();
    if closed {
        wreath(mat, &rings)
    } else {
        loft(mat, &rings)
    }
}
/// A flat front at `y`, for ribbons.
fn wall(y: f64) -> impl Fn(f64, f64, f64) -> Point {
    move |x, z, out| [x, y - out, z]
}
/// Ribbons that pass over and under each other, `half` to both sides of `z`.
/// With whole waves they can lead around a body.
pub(super) fn braid(
    mat: &str,
    [length, z, half]: Point,
    waves: f64,
    fine: usize,
    [width, relief]: Flat,
    closed: bool,
    place: &dyn Fn(f64, f64, f64) -> Point,
) -> String {
    let n = (waves * fine as f64).round() as usize;
    (0..2)
        .map(|k| {
            let rings: Vec<_> = (0..n + usize::from(!closed))
                .map(|i| {
                    let t = i as f64 / n as f64;
                    let (sin, cos) = libm::sincos(TAU * waves * t + PI * f64::from(k));
                    let slope = half * cos * TAU * waves / length;
                    let l = (1. + slope * slope).sqrt();
                    let top = relief * (1. + 0.45 * cos);
                    [(-0.5, -relief), (-0.3, top), (0.3, top), (0.5, -relief)]
                        .map(|(w, out)| {
                            let w = w * width;
                            place(t * length - w * slope / l, z + half * sin + w / l, out)
                        })
                        .to_vec()
                })
                .collect();
            if closed {
                wreath(mat, &rings)
            } else {
                loft(mat, &rings)
            }
        })
        .collect()
}
/// A round bar through points with their radius.
pub(super) fn tube(mat: &str, line: &[[f64; 4]], sides: usize) -> String {
    let line: Vec<_> = line
        .iter()
        .map(|p| p.map(|v| neat(v).to_string()).join(","))
        .collect();
    format!("  tube {mat} {} steps=1 sides={sides}\n", line.join(" "))
}
/// Rounded corners through every point of a coarse line.
pub(super) fn smooth(line: &[[f64; 4]], n: usize) -> Vec<[f64; 4]> {
    let last = line.len() - 1;
    let mut out = vec![];
    for i in 0..last {
        let [a, b, c, d] = [i.max(1) - 1, i, i + 1, (i + 2).min(last)].map(|k| line[k]);
        for j in 0..n {
            let t = j as f64 / n as f64;
            out.push(std::array::from_fn(|k| {
                let (p, q) = (c[k] - a[k], d[k] - b[k]);
                let r = c[k] - b[k];
                let v = b[k]
                    + t * (0.5 * p + t * (3. * r - p - 0.5 * q + t * (0.5 * (p + q) - 2. * r)));
                // The last number is a radius.
                if k == 3 {
                    v.max(0.3 * b[k].min(c[k]))
                } else {
                    v
                }
            }));
        }
    }
    out.push(line[last]);
    out
}
/// The head of a nail or a rivet, sunk into its ground by a third.
pub(super) fn stud(mat: &str, p: Point, way: &str, r: f64, h: f64, sides: usize) -> String {
    let mut p = p;
    let k = h / 6.;
    match way {
        FRONT => p[1] -= k,
        RIGHT => p[0] += k,
        LEFT => p[0] -= k,
        _ => p[2] += k,
    }
    let angle = if way == UP {
        String::new()
    } else {
        format!(" angle={way}")
    };
    format!(
        "  cone {mat} {} {} {} sides={sides}{angle}\n",
        show(p),
        neat(r),
        neat(h)
    )
}
/// A round body whose skin may be wavy: radius, height and depth of the
/// waves, hollow flutes above 0 and round lobes below it.
fn vessel(mat: &str, at: Point, line: &[Point], sides: usize, lobes: usize, twist: f64) -> String {
    let rings: Vec<_> = line
        .iter()
        .map(|&[r, z, k]| {
            (0..sides)
                .map(|i| {
                    let a = TAU * i as f64 / sides as f64;
                    let w = libm::sin(0.5 * lobes as f64 * a).abs();
                    let r = r * (1. - if k > 0. { k * w } else { k * (w - 1.) });
                    let (s, c) = libm::sincos(a + twist * z);
                    [at[0] + r * c, at[1] + r * s, at[2] + z]
                })
                .collect()
        })
        .collect();
    loft(mat, &rings)
}
/// A round shape that looks to the front: radius, distance outwards and depth
/// of its waves, as for a vessel.
fn boss(mat: &str, at: Point, line: &[Point], sides: usize, lobes: usize) -> String {
    let rings: Vec<_> = line
        .iter()
        .map(|&[r, out, k]| {
            (0..sides)
                .map(|i| {
                    let a = TAU * i as f64 / sides as f64;
                    let w = libm::sin(0.5 * lobes as f64 * a).abs();
                    let r = r * (1. - if k > 0. { k * w } else { k * (w - 1.) });
                    let (s, c) = libm::sincos(a);
                    [at[0] + r * c, at[1] - out, at[2] + r * s]
                })
                .collect()
        })
        .collect();
    loft(mat, &rings)
}
/// A ring that hangs in front of a wall from its upper end `at`. Its lower
/// end stands out by `out`.
fn link(mat: &str, at: Point, [r, w, out]: Point, sides: usize, round: usize) -> String {
    let rings: Vec<_> = (0..sides)
        .map(|i| {
            let (s, c) = libm::sincos(TAU * i as f64 / sides as f64);
            (0..round)
                .map(|k| {
                    let (v, u) = libm::sincos(TAU * k as f64 / round as f64);
                    let a = r + w * u;
                    [
                        at[0] + a * s,
                        at[1] - w * v - out * 0.5 * (1. - c),
                        at[2] - r + a * c,
                    ]
                })
                .collect()
        })
        .collect();
    wreath(mat, &rings)
}
/// A folded leaf from `a` to `b`, which bends over by `bend` in the middle.
fn blade(mat: &str, a: Point, b: Point, bend: Point, width: f64, n: usize) -> String {
    let at = |t: f64| -> Point {
        std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t + 4. * t * (1. - t) * bend[k])
    };
    let way: Point = std::array::from_fn(|k| b[k] - a[k]);
    let cross = |p: Point, q: Point| -> Point {
        std::array::from_fn(|k| {
            let (m, n) = ((k + 1) % 3, (k + 2) % 3);
            p[m] * q[n] - p[n] * q[m]
        })
    };
    let one = |p: Point| {
        let l = p.iter().map(|x| x * x).sum::<f64>().sqrt().max(1e-9);
        p.map(|x| x / l)
    };
    let across = one(cross(way, bend));
    let up = one(cross(across, way));
    let rings: Vec<_> = (0..=n)
        .map(|i| {
            let t = i as f64 / n as f64;
            let w = width * (0.12 + 1.6 * t * (1. - t) * (2.1 - 1.3 * t)) * (1. - 0.9 * t * t * t);
            let p = at(t);
            [[-0.5, 0.], [0., 0.18], [0.5, 0.], [0., -0.06]]
                .map(|[u, v]| std::array::from_fn(|k| p[k] + across[k] * u * w + up[k] * v * w))
                .to_vec()
        })
        .collect();
    loft(mat, &rings)
}
/// Boards that fill a circle, with their grain along X.
fn round_boards(mats: &[&str], r: f64, z: Flat, n: usize, gap: f64, fine: usize) -> String {
    let step = 2. * r / n as f64;
    (0..n)
        .map(|i| {
            let y = [i, i + 1].map(|k| -r + k as f64 * step);
            let a = [
                y[0] + if i > 0 { 0.5 * gap } else { 0.02 * r },
                y[1] - if i + 1 < n { 0.5 * gap } else { 0.02 * r },
            ];
            let edge: Vec<_> = (0..=fine)
                .map(|k| {
                    let y = a[0] + (a[1] - a[0]) * k as f64 / fine as f64;
                    [(r * r - y * y).max(0.).sqrt(), y]
                })
                .collect();
            let line = edge
                .iter()
                .copied()
                .chain(edge.iter().rev().map(|[x, y]| [-x, *y]));
            let ring = |z: f64| line.clone().map(|[x, y]| [x, y, z]).collect();
            loft(mats[i % mats.len()], &[ring(z[0]), ring(z[1])])
        })
        .collect()
}

/// A convex section in Y and Z, drawn along X with cut ends.
fn along(mat: &str, section: &[Flat], [a, b]: Flat, cut: f64) -> String {
    let ring = |x: f64, d: f64| -> Vec<Point> {
        let line = if d > 0. {
            inset(section, d)
        } else {
            section.to_vec()
        };
        line.iter().map(|[y, z]| [x, *y, *z]).collect()
    };
    if cut <= 0. {
        return loft(mat, &[ring(a, 0.), ring(b, 0.)]);
    }
    let rings = [
        ring(a, cut),
        ring(a + cut, 0.),
        ring(b - cut, 0.),
        ring(b, cut),
    ];
    loft(mat, &rings)
}
/// An open line moved to its left.
fn beside(line: &[Flat], d: f64) -> Vec<Flat> {
    let n = line.len();
    let side = |i: usize| {
        let ([a, b], [c, e]) = (line[i], line[i + 1]);
        let l = (c - a).hypot(e - b).max(1e-9);
        [(b - e) / l, (c - a) / l]
    };
    (0..n)
        .map(|i| {
            let (p, q) = (side(i.max(1) - 1), side(i.min(n - 2)));
            let k = d / (1. + p[0] * q[0] + p[1] * q[1]);
            [0, 1].map(|j| line[i][j] + k * (p[j] + q[j]))
        })
        .collect()
}
/// A band of metal over a line in Y and Z, which leads up in front and down
/// behind. It lies between two distances from the line.
fn strap(mat: &str, line: &[Flat], [low, high]: Flat, x: Flat) -> String {
    let outer = beside(line, high);
    let inner = beside(line, low);
    let ring = |x: f64| -> Vec<Point> {
        let all = outer.iter().chain(inner.iter().rev());
        all.map(|[y, z]| [x, *y, *z]).collect()
    };
    loft(mat, &[ring(x[0]), ring(x[1])]).replace('\n', " caps=strip\n")
}
/// A bar along a line in an upright plane through `at` towards `dir`. The
/// line holds the way along, the height, then half the depth and the width.
fn carved(mat: &str, at: Point, dir: Flat, line: &[[f64; 4]], soft: f64) -> String {
    let last = line.len() - 1;
    let rings: Vec<_> = line
        .iter()
        .enumerate()
        .map(|(i, &[u, v, a, b])| {
            let (p, q) = (line[i.max(1) - 1], line[(i + 1).min(last)]);
            let (du, dv) = (q[0] - p[0], q[1] - p[1]);
            let l = du.hypot(dv).max(1e-9);
            let (nu, nv) = (-dv / l, du / l);
            let c = soft * a.min(b);
            [
                [a, b - c],
                [a, c - b],
                [a - c, -b],
                [c - a, -b],
                [-a, c - b],
                [-a, b - c],
                [c - a, b],
                [a - c, b],
            ]
            .map(|[k, w]| {
                let (u, v) = (u + k * nu, v + k * nv);
                [
                    at[0] + dir[0] * u - dir[1] * w,
                    at[1] + dir[1] * u + dir[0] * w,
                    at[2] + v,
                ]
            })
            .to_vec()
        })
        .collect();
    loft(mat, &rings)
}
/// The head of a beast on its neck, `s` for its size.
fn beast(q: Quality, [wood, dark, eye]: [&str; 3], at: Point, dir: Flat, s: f64) -> String {
    let n = q.pick(1, 1, 3);
    let part = |mat: &str, line: &[[f64; 4]]| {
        let line: Vec<_> = line.iter().map(|p| p.map(|v| v * s)).collect();
        carved(mat, at, dir, &smooth(&line, n), 0.55)
    };
    // Neck and snout in one piece, whose tip curls up.
    let neck = [
        [0., 0., 0.34, 0.2],
        [0.12, 0.42, 0.3, 0.2],
        [0.12, 0.85, 0.25, 0.18],
        [0.22, 1.22, 0.27, 0.22],
        [0.55, 1.45, 0.27, 0.23],
        [0.94, 1.38, 0.17, 0.17],
        [1.3, 1.3, 0.13, 0.14],
        [1.55, 1.42, 0.1, 0.12],
        [1.53, 1.62, 0.06, 0.08],
        [1.4, 1.68, 0.03, 0.05],
    ];
    let mut t = part(wood, &neck);
    if q == Quality::Blockout {
        return t;
    }
    // An open jaw, a crest that curls back and dark spines.
    t += &part(
        wood,
        &[
            [0.26, 1.08, 0.13, 0.15],
            [0.6, 0.92, 0.11, 0.13],
            [0.94, 0.82, 0.08, 0.1],
            [1.2, 0.86, 0.05, 0.08],
            [1.28, 0.98, 0.03, 0.05],
        ],
    );
    t += &part(
        wood,
        &[
            [0.5, 1.56, 0.13, 0.1],
            [0.26, 1.76, 0.11, 0.08],
            [-0.05, 1.78, 0.08, 0.06],
            [-0.24, 1.62, 0.05, 0.045],
            [-0.18, 1.46, 0.02, 0.03],
        ],
    );
    for [u, v] in [[-0.14, 0.42], [-0.1, 0.72], [-0.04, 1.02]] {
        t += &part(
            dark,
            &[
                [u + 0.08, v - 0.06, 0.13, 0.06],
                [u - 0.12, v + 0.14, 0.03, 0.02],
            ],
        );
    }
    for side in [-1., 1.] {
        let (u, w) = (0.62 * s, side * 0.2 * s);
        t += &format!(
            "  orb {eye} {} {} sides={}\n",
            show([
                at[0] + dir[0] * u - dir[1] * w,
                at[1] + dir[1] * u + dir[0] * w,
                at[2] + 1.52 * s
            ]),
            show([0.08 * s; 3]),
            q.pick(4, 6, 10)
        );
    }
    t
}
/// A skull that looks to the front, `s` for its height, standing on `at`.
fn skull(q: Quality, [bone, dark]: [&str; 2], at: Point, s: f64) -> String {
    let p = |x: f64, y: f64, z: f64| [at[0] + s * x, at[1] + s * y, at[2] + s * z];
    let ring = |z: f64, [w, front, back]: Point| {
        vec![
            p(-0.55 * w, front, z),
            p(0.55 * w, front, z),
            p(w, front + 0.14, z),
            p(w, back - 0.1, z),
            p(0.6 * w, back, z),
            p(-0.6 * w, back, z),
            p(-w, back - 0.1, z),
            p(-w, front + 0.14, z),
        ]
    };
    let all = [
        (0., [0.2, -0.36, -0.02]),
        (0.2, [0.25, -0.4, 0.1]),
        (0.36, [0.32, -0.36, 0.36]),
        (0.46, [0.4, -0.35, 0.46]),
        (0.62, [0.42, -0.42, 0.5]),
        (0.8, [0.39, -0.36, 0.46]),
        (0.94, [0.27, -0.2, 0.3]),
        (1., [0.12, -0.16, 0.2]),
    ];
    let rings: Vec<_> = all.iter().map(|(z, k)| ring(*z, *k)).collect();
    let mut t = loft(bone, &rings);
    let n = q.pick(4, 5, 9);
    for m in [-1., 1.] {
        t += &format!(
            "  orb {dark} {} {} sides={n}\n",
            show(p(0.165 * m, -0.345, 0.47)),
            show([0.11 * s, 0.075 * s, 0.105 * s])
        );
    }
    t += &format!(
        "  cone {dark} {} {} {} sides=3 angle=18,0,0\n",
        show(p(0., -0.385, 0.29)),
        neat(0.06 * s),
        neat(0.12 * s)
    );
    // Dark gaps between the teeth.
    for i in 0..q.pick(0, 1, 4) {
        let x = (f64::from(i) - q.pick(0., 0., 1.5)) * 0.065;
        t += &block(dark, p(x - 0.01, -0.402, 0.03), p(x + 0.01, -0.33, 0.14));
    }
    t
}

/// Half the width and depth of a shelf, and its height.
const SHELF: Point = [0.6, 0.2, 1.9];

pub(super) fn shelf(g: &mut Good) {
    let start = Rng(g.rng.0);
    let mut s = filled(g);
    let all = s.lines().count();
    if g.variant > 0 && all > PARTS {
        // Fewer things on richly carved shelves.
        g.load = (PARTS + g.load).saturating_sub(all);
        g.rng = start;
        s = filled(g);
    }
    g.add(&s);
}
fn filled(g: &mut Good) -> String {
    match g.style {
        "castle" => castle_shelf(g),
        "temple" => temple_shelf(g),
        "industrial" => steel_shelf(g),
        "timber" => timber_shelf(g),
        "elven" => elven_shelf(g),
        "dwarven" => dwarven_shelf(g),
        "desert" => desert_shelf(g),
        "station" => station_shelf(g),
        "nordic" => nordic_shelf(g),
        "underworld" => dark_shelf(g),
        _ => plain_shelf(g),
    }
}

/// Room for things on a board: its ends, the middle of its depth, its top and
/// the height that is free.
struct Bay {
    x: Flat,
    y: f64,
    z: f64,
    room: f64,
}
/// Bays between boards of this thickness, up to `top`.
fn bays(x: f64, y: f64, levels: &[f64], thick: f64, top: f64) -> Vec<Bay> {
    let next = levels.iter().skip(1).map(|z| z - thick).chain([top]);
    levels
        .iter()
        .zip(next)
        .map(|(&z, end)| Bay {
            x: [-x, x],
            y,
            z,
            room: end - z,
        })
        .collect()
}
/// Things in every bay from the lowest one upwards. A dot is a gap, all gaps
/// of a board are equally wide.
fn stock(g: &mut Good, bays: &[Bay], plan: &[&str]) -> String {
    if g.q == Quality::Blockout || g.load == 0 {
        return String::new();
    }
    if g.variant > 0 {
        return held::mixed(g, bays, plan);
    }
    let mut s = String::new();
    for (bay, plan) in bays.iter().zip(plan) {
        let all: Vec<_> = plan
            .split(' ')
            .map(|name| {
                let (name, n) = held::split(name);
                (name != ".").then(|| item(g, name, n, bay.room))
            })
            .collect();
        let used: f64 = all.iter().flatten().map(|(_, w)| w).sum();
        let gaps = all.iter().filter(|i| i.is_none()).count().max(1);
        let gap = (bay.x[1] - bay.x[0] - used) / gaps as f64;
        let mut x = bay.x[0];
        for thing in &all {
            match thing {
                Some((t, w)) => {
                    // Things stand a hair in the wood, so that they touch it.
                    s += &moved(t, [x, bay.y, bay.z - 0.0008]);
                    x += w;
                }
                None => x += gap,
            }
        }
    }
    s
}
fn paper(g: &mut Good) -> String {
    g.own(
        "ShelfPaper",
        "d9cba8 detail=fabric frequency=14 contrast=.16 bump=.03 rough=.9 smooth=40",
    )
}
fn clay(g: &mut Good) -> String {
    let color = match g.style {
        "castle" => "6f6a5c",
        "nordic" => "5b4a3c",
        "timber" => "8f8468",
        _ => "a8623d",
    };
    g.own(
        "ShelfClay",
        &format!("{color} detail=stone frequency=4 contrast=.3 bump=.04 rough=.7 smooth=40"),
    )
}
fn wicker(g: &mut Good) -> String {
    g.own(
        "ShelfWicker",
        "b08a55 detail=fabric frequency=26 contrast=.5 bump=.25 rough=.85 smooth=24",
    )
}
fn glass(g: &mut Good) -> String {
    g.own(
        "ShelfGlass",
        if g.style == "underworld" {
            "3fae7c glow=.02,.3,.14 rough=.3 smooth=40"
        } else {
            "3b7468 detail=stone frequency=3 contrast=.15 bump=.005 rough=.12 smooth=50"
        },
    )
}
/// A thing on a board, from 0 to its width, with its middle at Y 0. It keeps
/// within 12 cm of that middle, so that it fits the boards of all styles.
fn item(g: &mut Good, name: &str, n: usize, room: f64) -> (String, f64) {
    let q = g.q;
    let [wood, board, frame, metal, cloth] = mats(g, ["Wood", "Board", "Frame", "Metal", "Cloth"]);
    let round = q.pick(6, 10, 20);
    let mut s = String::new();
    let w = match name {
        "books" | "lean" => {
            let [red, green] =
                [("ShelfRed", "6e2a20"), ("ShelfGreen", "33483d")].map(|(role, c)| {
                    g.own(
                        role,
                        &format!("{c} detail=stone frequency=9 contrast=.3 bump=.04 rough=.62"),
                    )
                });
            let page = paper(g);
            let hide = held::leather(g);
            let covers = [&red, &cloth, &green, &hide];
            // Books of one size and mostly one colour stand together.
            let main = (g.rng.unit() * 4.) as usize % 4;
            let size = g.rng.between(0.17, 0.255);
            let mut x = 0.;
            let mut before = 1.;
            for i in 0..n {
                let t = g.rng.between(0.024, 0.052);
                let tall = (size + g.rng.between(-0.018, 0.024)).min(room - 0.025);
                let d = g.rng.between(0.13, 0.17);
                let shy = g.rng.between(0., 0.02);
                let cover = if g.rng.unit() < 0.5 {
                    covers[main]
                } else {
                    covers[(g.rng.unit() * 4.) as usize % 4]
                };
                if name == "lean" && i + 1 == n {
                    // The last one leans against the others.
                    let tall = tall.min(before);
                    let (sin, cos) = libm::sincos(0.24);
                    let at = x + tall * sin + 0.001;
                    s += &book(q, [cover, &page], [t, d, tall], &|[u, v, w]| {
                        [at + u * cos - w * sin, v + shy, u * sin + w * cos]
                    });
                    x = at + t * cos;
                } else {
                    s += &book(q, [cover, &page], [t, d, tall], &|[u, v, w]| {
                        [x + u, v + shy, w]
                    });
                    x += t + 0.0012;
                }
                before = tall;
            }
            x
        }
        "pile" => {
            let red = g.own(
                "ShelfRed",
                "6e2a20 detail=stone frequency=9 contrast=.3 bump=.04 rough=.62",
            );
            let page = paper(g);
            let hide = held::leather(g);
            let first = (g.rng.unit() * 3.) as usize;
            let mut z = 0.;
            for i in 0..n {
                let t = g.rng.between(0.026, 0.05).min((room - 0.02) / n as f64);
                let tall = 0.236 - g.rng.between(0.012, 0.022) * i as f64;
                let d = g.rng.between(0.145, 0.165);
                let (sin, cos) = libm::sincos(g.rng.between(-0.2, 0.2));
                let cover = [&cloth, &red, &hide][(i + first) % 3];
                s += &book(q, [cover, &page], [t, d, tall], &|[u, v, w]| {
                    let w = w - 0.5 * tall;
                    [0.135 + w * cos - v * sin, w * sin + v * cos, z + u]
                });
                z += t - 0.0005;
            }
            0.27
        }
        "scrolls" => {
            let page = paper(g);
            let r = 0.0265;
            let mut row = 0;
            let (mut count, mut left) = (n.min(4), n);
            let wide = count;
            while left > 0 && count > 0 {
                for i in 0..count.min(left) {
                    let x = r * (1. + row as f64 + 2. * i as f64);
                    let z = r * (1. + 1.7 * row as f64);
                    let l = [g.rng.between(0.085, 0.115), g.rng.between(0.085, 0.115)];
                    let k = r;
                    s += &tube(
                        &page,
                        &[[x, -l[0], z, k], [x, l[1], z, k]],
                        q.pick(4, 7, 14),
                    );
                    let line = [
                        [x, -l[0] - 0.024, z, 0.007],
                        [x, -l[0] - 0.014, z, 0.0105],
                        [x, -l[0] + 0.004, z, 0.0075],
                    ];
                    let line = &line[q.pick(1, 1, 0)..];
                    s += &tube(&wood, line, q.pick(4, 4, 8));
                    if q == Quality::Hero {
                        s += &tube(
                            &cloth,
                            &[[x, -0.03, z, r + 0.0008], [x, -0.015, z, r + 0.0008]],
                            14,
                        );
                    }
                }
                left -= count.min(left);
                count -= 1;
                row += 1;
            }
            2. * r * wide as f64
        }
        "bowls" => {
            let mat = match g.style {
                "temple" | "desert" => metal.clone(),
                "nordic" | "elven" => wood.clone(),
                _ => clay(g),
            };
            let mut line = vec![
                [0.012, 0.],
                [0.04, 0.],
                [0.042, 0.01],
                [0.072, 0.03],
                [0.086, 0.056],
            ];
            let mut z = 0.056;
            for _ in 1..n {
                line.extend([[0.08, z + 0.004], [0.078, z + 0.007], [0.086, z + 0.019]]);
                z += 0.019;
            }
            line.extend([
                [0.08, z + 0.002],
                [0.062, z - 0.02],
                [0.03, z - 0.032],
                [0.012, z - 0.034],
            ]);
            s += &pot(q, &mat, [0.087, 0., 0.], &line);
            0.174
        }
        "jar" | "crock" | "urn" => {
            let mat = match g.style {
                "temple" => frame.clone(),
                "desert" => g.own(
                    "ShelfGlaze",
                    "2589ae detail=stone frequency=3 contrast=.3 bump=.012 rough=.24 smooth=40",
                ),
                "elven" => frame.clone(),
                _ if g.variant > 0 && g.rng.unit() < 0.35 => held::cream(g),
                _ => clay(g),
            };
            let k = (0.92 * room / 0.27).min(if n > 1 { 0.1 * n as f64 } else { 0.8 });
            let line: &[Flat] = match name {
                "jar" => &[
                    [0.01, 0.],
                    [0.052, 0.],
                    [0.062, 0.012],
                    [0.088, 0.07],
                    [0.092, 0.115],
                    [0.076, 0.165],
                    [0.05, 0.192],
                    [0.047, 0.21],
                    [0.06, 0.228],
                    [0.052, 0.229],
                    [0.038, 0.205],
                    [0.01, 0.2],
                ],
                "crock" => &[
                    [0.01, 0.],
                    [0.07, 0.],
                    [0.08, 0.014],
                    [0.084, 0.09],
                    [0.08, 0.15],
                    [0.064, 0.172],
                    [0.066, 0.186],
                    [0.01, 0.187],
                ],
                _ => &[
                    [0.01, 0.],
                    [0.046, 0.],
                    [0.046, 0.01],
                    [0.022, 0.026],
                    [0.024, 0.036],
                    [0.066, 0.09],
                    [0.08, 0.135],
                    [0.068, 0.172],
                    [0.034, 0.2],
                    [0.031, 0.235],
                    [0.05, 0.25],
                    [0.042, 0.251],
                    [0.022, 0.23],
                    [0.01, 0.229],
                ],
            };
            let line: Vec<_> = line.iter().map(|[r, z]| [k * r, k * z]).collect();
            let c = 0.093 * k;
            s += &pot(q, &mat, [c, 0., 0.], &line);
            if name == "crock" {
                // A cloth tied over the mouth.
                let lid = [
                    [0.01, 0.18],
                    [0.069, 0.166],
                    [0.08, 0.158],
                    [0.073, 0.178],
                    [0.07, 0.192],
                    [0.04, 0.204],
                    [0.01, 0.206],
                ]
                .map(|[r, z]| [k * r, k * z]);
                s += &pot(q, &cloth, [c, 0., 0.], &lid);
                if q == Quality::Hero {
                    s += &format!(
                        "  hoop {frame} {} {} {} sides={round}\n",
                        show([c, 0., 0.177 * k]),
                        neat(0.0725 * k),
                        neat(0.0042 * k)
                    );
                }
            }
            if name == "urn" {
                for m in [-1., 1.] {
                    let line = [
                        [0.03, 0.228, 0.006],
                        [0.062, 0.232, 0.006],
                        [0.078, 0.2, 0.006],
                        [0.068, 0.158, 0.006],
                    ];
                    let line = line.map(|[x, z, r]| [c + m * k * x, 0., k * z, k * r]);
                    s += &tube(&metal, &smooth(&line, q.pick(1, 1, 3)), q.pick(4, 4, 7));
                }
            }
            2. * c
        }
        "box" => {
            let (mut w, d, mut h) = (0.22, 0.075, 0.1);
            if g.variant > 0 {
                (w, h) = (g.rng.between(0.17, 0.27), g.rng.between(0.075, 0.125));
            }
            s += &bar(
                &board,
                [0.004, -d + 0.004, 0.],
                [w - 0.004, d - 0.004, h],
                0.004,
            );
            s += &bar(&board, [0., -d, h + 0.002], [w, d, h + 0.034], 0.007);
            s += &block(
                &frame,
                [0.01, -d + 0.01, h - 0.003],
                [w - 0.01, d - 0.01, h + 0.005],
            );
            for x in [0.035, w - 0.035] {
                s += &bar(
                    &metal,
                    [x - 0.009, -d + 0.0015, 0.],
                    [x + 0.009, -d + 0.01, h - 0.002],
                    0.001,
                );
                s += &bar(
                    &metal,
                    [x - 0.009, -d - 0.0025, h + 0.004],
                    [x + 0.009, -d + 0.01, h + 0.032],
                    0.001,
                );
            }
            s += &hewn(
                &metal,
                [0.5 * w - 0.016, -d - 0.005, h - 0.024],
                [0.5 * w + 0.016, -d + 0.008, h + 0.016],
                0.003,
            );
            w
        }
        "basket" => {
            let wicker = wicker(g);
            let rows = q.pick(2, 4, 7);
            let mut line = vec![[0.02, 0.], [0.082, 0.]];
            for i in 0..rows {
                let t = (f64::from(i) + 0.5) / f64::from(rows);
                let r = 0.086 + 0.026 * t;
                line.extend([
                    [r + 0.004, 0.11 * t],
                    [r, 0.11 * (t + 0.44 / f64::from(rows))],
                ]);
            }
            line.extend([
                [0.117, 0.112],
                [0.117, 0.124],
                [0.104, 0.126],
                [0.098, 0.1],
                [0.02, 0.096],
            ]);
            s += &pot(q, &wicker, [0.118, 0., 0.], &line);
            // Round loaves, apples or folded cloth in it.
            let kind = match Hold::read(g.variant) {
                _ if g.variant == 0 => 0.,
                Hold::Linen | Hold::Tools => 1.,
                _ => g.rng.unit(),
            };
            if kind < 0.4 {
                let bread = g.own(
                    "ShelfBread",
                    "a8693a detail=stone frequency=16 contrast=.35 bump=.12 rough=.85",
                );
                for (x, y, r) in [
                    (0.075, -0.02, 0.044),
                    (0.15, -0.032, 0.046),
                    (0.122, 0.042, 0.048),
                ] {
                    s += &format!(
                        "  orb {bread} {} {} sides={}\n",
                        show([x, y, 0.112]),
                        show([r, r, 0.75 * r]),
                        q.pick(5, 6, 12)
                    );
                }
            } else if kind < 0.7 {
                let [red, green] = [("ShelfRed", RED), ("ShelfGreen", GREEN)]
                    .map(|(role, look)| g.own(role, look));
                let turn = g.rng.between(0., TAU);
                for i in 0..5 {
                    let (sn, cs) = libm::sincos(turn + 0.2 * TAU * f64::from(i));
                    let mat = if i == 3 { &green } else { &red };
                    s += &format!(
                        "  orb {mat} {} .031,.031,.031 sides={}\n",
                        show([0.118 + 0.054 * cs, 0.054 * sn, 0.112]),
                        q.pick(4, 5, 10)
                    );
                }
            } else {
                for (y, h) in [(-0.062, 0.128), (-0.008, 0.142)] {
                    s += &soft(q, &cloth, [0.05, y, 0.09], [0.186, y + 0.066, h], 0.012);
                }
            }
            0.236
        }
        "cloths" => {
            let page = paper(g);
            let mut z = 0.;
            let first = if g.variant > 0 { g.rng.unit() } else { 0. };
            for i in 0..n {
                let h = g.rng.between(0.032, 0.045).min((room - 0.02) / n as f64);
                let x = g.rng.between(0., 0.012);
                let mat = [&cloth, &page][(i + usize::from(first > 0.5)) % 2];
                let y = -0.08 + g.rng.between(0., 0.01);
                // Folded edges are round in front.
                let half = 0.5 * h;
                let line = [
                    [y + 0.3 * half, z],
                    [0.08, z],
                    [0.08, z + h],
                    [y + 0.3 * half, z + h],
                    [y - 0.2 * half, z + 0.75 * h],
                    [y - 0.2 * half, z + 0.25 * h],
                ];
                s += &along(mat, &line, [x, x + 0.23], 0.005);
                z += h - 0.0006;
            }
            0.245
        }
        "roll" => {
            let r = 0.055;
            let l = 0.27;
            let mut line = vec![
                [0.004, 0., r, 0.8 * r],
                [0.016, 0., r, r],
                [l - 0.016, 0., r, r],
                [l - 0.004, 0., r, 0.8 * r],
            ];
            if q == Quality::Standard {
                line = vec![line[1], line[2]];
            }
            s += &tube(&cloth, &line, q.pick(6, 9, 18));
            for x in [0.07, l - 0.07] {
                s += &tube(
                    &frame,
                    &[
                        [x - 0.008, 0., r, r + 0.0022],
                        [x + 0.008, 0., r, r + 0.0022],
                    ],
                    q.pick(6, 9, 18),
                );
            }
            l
        }
        "flask" => {
            let glass = glass(g);
            let k = (0.9 * room / 0.25).min(if n > 1 { 0.1 * n as f64 } else { 0.85 });
            let line = [
                [0.01, 0.],
                [0.045, 0.],
                [0.062, 0.02],
                [0.066, 0.06],
                [0.05, 0.1],
                [0.022, 0.13],
                [0.018, 0.18],
                [0.026, 0.186],
                [0.026, 0.198],
                [0.01, 0.198],
            ]
            .map(|[r, z]| [k * r, k * z]);
            let c = 0.067 * k;
            s += &pot(q, &glass, [c, 0., 0.], &line);
            s += &format!(
                "  cone {} {} {} {} top={} sides={}\n",
                if g.style == "underworld" {
                    &frame
                } else {
                    &board
                },
                show([c, 0., 0.206 * k]),
                neat(0.015 * k),
                neat(0.036 * k),
                neat(0.021 * k),
                q.pick(5, 7, 12)
            );
            2. * c
        }
        "tin" => {
            let paint = g.own(
                "ShelfPaint",
                ["b07a22 rough=.5", "7d3324 rough=.5", "40606a rough=.5"][0],
            );
            let mut x = 0.;
            for i in 0..n {
                let (r, h) = [(0.06, 0.13), (0.05, 0.11), (0.06, 0.1)][i % 3];
                let c = [x + r, [-0.01, 0.012, 0.][i % 3], 0.];
                let line = [
                    [0.01, 0.],
                    [r, 0.],
                    [r, 0.006],
                    [r - 0.003, 0.009],
                    [r - 0.003, h - 0.009],
                    [r, h - 0.006],
                    [r, h],
                    [r - 0.007, h],
                    [r - 0.009, h - 0.006],
                    [0.01, h - 0.006],
                ];
                s += &pot(q, &metal, c, &line);
                let label = [
                    [0.01, 0.022],
                    [r - 0.0015, 0.022],
                    [r - 0.0015, h - 0.022],
                    [0.01, h - 0.022],
                ];
                s += &pot(q, if i == 1 { &cloth } else { &paint }, c, &label);
                x += 2. * r + 0.006;
            }
            x - 0.006
        }
        "carton" => {
            let card = g.own(
                "ShelfCard",
                "a88458 detail=fabric frequency=7 contrast=.16 bump=.03 rough=.92",
            );
            let tape = g.own("ShelfTape", "c9b184 rough=.4");
            let (mut w, d, mut h) = (0.25, 0.115, (0.62 * room).min(0.2));
            if g.variant > 0 {
                w = g.rng.between(0.2, 0.32);
                h *= g.rng.between(0.65, 1.15);
            }
            s += &bar(&card, [0., -d, 0.], [w, d, h], q.pick(0., 0., 0.003));
            s += &block(
                &tape,
                [0.5 * w - 0.02, -d - 0.001, h - 0.06],
                [0.5 * w + 0.02, d, h + 0.0012],
            );
            let dark = g.own("ShelfDark", "1f2224 rough=.7");
            for (a, b, z) in [(0.03, 0.09, 0.05), (0.03, 0.075, 0.035)] {
                s += &block(
                    &dark,
                    [a, -d - 0.0008, z - 0.004],
                    [b, -d + 0.004, z + 0.004],
                );
            }
            w
        }
        "drawers" => {
            // Small parts sorted in a cabinet.
            let (w, d, h) = (0.3, 0.1, 0.17);
            s += &bar(&frame, [0., -d, 0.], [w, d, h], 0.004);
            let label = g.own("ShelfPaint", "b07a22 rough=.5");
            let cut = q.pick(0., 0., 0.002);
            for i in 0..3 {
                for k in 0..2 {
                    let x = 0.012 + 0.0945 * f64::from(i);
                    let z = 0.012 + 0.076 * f64::from(k);
                    s += &panel(
                        &metal,
                        &tile([x, x + 0.087], [z, z + 0.07], 0.),
                        [-d - 0.006, -d + 0.003],
                        cut,
                    );
                    s += &bar(
                        &frame,
                        [x + 0.026, -d - 0.016, z + 0.018],
                        [x + 0.061, -d - 0.004, z + 0.026],
                        cut,
                    );
                    s += &block(
                        &label,
                        [x + 0.024, -d - 0.0072, z + 0.042],
                        [x + 0.063, -d, z + 0.057],
                    );
                }
            }
            w
        }
        "toolbox" => {
            let (w, d) = (0.32, 0.085);
            let red = g.own(
                "ShelfTool",
                "8f3423 detail=plain edges=.6 rust=.2 rough=.5 smooth=24",
            );
            s += &bar(&red, [0., -d, 0.], [w, d, 0.11], 0.005);
            let lid = [
                [-d - 0.003, 0.112],
                [d + 0.003, 0.112],
                [d + 0.003, 0.126],
                [0.03, 0.156],
                [-0.03, 0.156],
                [-d - 0.003, 0.126],
            ];
            s += &along(&red, &lid, [-0.002, w + 0.002], 0.003);
            s += &block(
                &metal,
                [0.006, -d + 0.004, 0.106],
                [w - 0.006, d - 0.004, 0.116],
            );
            for x in [0.07, w - 0.07] {
                s += &soft(
                    q,
                    &metal,
                    [x - 0.014, -d - 0.007, 0.085],
                    [x + 0.014, -d + 0.003, 0.13],
                    0.002,
                );
            }
            let line = [
                [0.09, 0., 0.15, 0.006],
                [0.095, 0., 0.186, 0.006],
                [w - 0.095, 0., 0.186, 0.006],
                [w - 0.09, 0., 0.15, 0.006],
            ];
            s += &tube(&metal, &line, q.pick(4, 5, 10));
            w
        }
        "ingots" => {
            let mut row = 0;
            let (mut count, mut left) = (n.min(3), n);
            let wide = count;
            while left > 0 && count > 0 {
                for i in 0..count.min(left) {
                    let x = 0.042 * (1. + row as f64 + 2. * i as f64);
                    let z = 0.0395 * row as f64;
                    let l = 0.085 + g.rng.between(0., 0.006);
                    let y = g.rng.between(-0.012, 0.006);
                    let ring = |k: f64, z: f64| {
                        [[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]]
                            .map(|[u, v]| [x + 0.039 * u * k, y + v * (l - 0.039 * (1. - k)), z])
                            .to_vec()
                    };
                    let mut rings = vec![ring(1., z), ring(0.78, z + 0.034), ring(0.66, z + 0.04)];
                    if q != Quality::Hero {
                        rings.remove(1);
                    }
                    s += &loft(&metal, &rings);
                }
                left -= count.min(left);
                count -= 1;
                row += 1;
            }
            0.084 * wide as f64
        }
        "tablet" => {
            // A slab with carved lines leans on the wall behind it.
            let (w, h) = (0.17, (0.8 * room).min(0.24));
            let line = [
                [0., 0.],
                [w, 0.],
                [w, h - 0.035],
                [w - 0.035, h],
                [0.035, h],
                [0., h - 0.035],
            ];
            let ring = |d: f64, y: f64| -> Vec<Point> {
                inset(&line, d)
                    .iter()
                    .map(|[x, z]| [*x, y + 0.06 - 0.02 - 0.22 * (h - z), *z])
                    .collect()
            };
            let trim = tone(g, "ShelfTrim", "Frame", 1.35, 2);
            s += &loft(
                &trim,
                &[ring(0.006, -0.02), ring(0., -0.014), ring(0., 0.02)],
            );
            let place = |x: f64, z: f64, o: f64| [x, 0.04 - 0.22 * (h - z) - 0.02 - o, z];
            let mid = [0.5 * w, 0.56 * h];
            s += &ribbon(
                &metal,
                &lozenge(mid, [0.045, 0.055]),
                0.011,
                [-0.004, 0.004],
                true,
                &place,
            );
            for z in [0.13, 0.22] {
                s += &ribbon(
                    &metal,
                    &[[0.035, z * h], [w - 0.035, z * h]],
                    0.008,
                    [-0.004, 0.003],
                    false,
                    &place,
                );
            }
            w
        }
        "geode" => {
            let glow = g.mat("Glow");
            let dark = tone(g, "ShelfStone", "Frame", 0.7, 2);
            s += &format!("  ico {dark} .085,0,.022 .085,.07,.034 level=1\n");
            for (x, y, r, h, a, b) in [
                (0.08, 0.01, 0.024, 0.15, 4., -4.),
                (0.045, -0.01, 0.018, 0.1, 10., -26.),
                (0.118, -0.012, 0.019, 0.11, 14., 24.),
                (0.09, -0.034, 0.014, 0.075, 34., 6.),
            ] {
                s += &format!(
                    "  cone {glow} {} {r} {h} top={} sides=5 angle={a},{b},0\n",
                    show([x, y, 0.035 + 0.42 * h]),
                    neat(0.35 * r)
                );
            }
            0.17
        }
        "mugs" => {
            let mat = if g.style == "dwarven" { &metal } else { &wood };
            for i in 0..n {
                let c = [0.048 + 0.118 * i as f64, [-0.02, 0.01, -0.005][i % 3], 0.];
                let line = [
                    [0.01, 0.],
                    [0.046, 0.],
                    [0.04, 0.014],
                    [0.036, 0.09],
                    [0.04, 0.104],
                    [0.034, 0.104],
                    [0.031, 0.09],
                    [0.01, 0.085],
                ];
                s += &pot(q, mat, c, &line);
                let grip = [
                    [0.036, 0.085],
                    [0.066, 0.08],
                    [0.066, 0.032],
                    [0.038, 0.026],
                ]
                .map(|[x, z]| [c[0] + x, c[1] - 0.2 * x, z, 0.006]);
                s += &tube(mat, &smooth(&grip, q.pick(1, 1, 3)), q.pick(4, 4, 8));
            }
            0.118 * n as f64
        }
        "horn" => {
            let bone = g.own(
                "ShelfHorn",
                "cdb992 detail=stone frequency=5 contrast=.35 bump=.03 rough=.4 smooth=40",
            );
            let line = [
                [0.03, 0., 0.175, 0.034],
                [0.055, 0., 0.125, 0.031],
                [0.1, 0., 0.08, 0.026],
                [0.17, 0., 0.058, 0.019],
                [0.235, 0., 0.07, 0.011],
                [0.275, 0., 0.108, 0.003],
            ];
            s += &tube(&bone, &smooth(&line, q.pick(1, 1, 3)), q.pick(5, 7, 14));
            s += &tube(
                &metal,
                &[[0.029, 0., 0.178, 0.0365], [0.038, 0., 0.158, 0.035]],
                q.pick(5, 7, 14),
            );
            for x in [0.085, 0.19] {
                s += &bar(
                    &wood,
                    [x - 0.008, -0.035, 0.],
                    [x + 0.008, 0.035, 0.05],
                    0.003,
                );
            }
            s += &bar(&wood, [0.05, -0.016, 0.], [0.225, 0.016, 0.014], 0.003);
            0.285
        }
        "shield" => {
            let red = g.own(
                "ShelfRed",
                "77342a detail=stone frequency=5 contrast=.26 bump=.05 rough=.88 smooth=40",
            );
            let bone = g.own(
                "ShelfHorn",
                "cdb992 detail=stone frequency=5 contrast=.35 bump=.03 rough=.4 smooth=40",
            );
            let r = (0.46 * room).min(0.15);
            let n = q.pick(8, 14, 28);
            let at = [r, 0.06, r];
            s += &boss(
                &red,
                at,
                &[
                    [0.02, 0., 0.],
                    [r - 0.004, 0., 0.],
                    [r - 0.004, 0.012, 0.],
                    [0.02, 0.016, 0.],
                ],
                n,
                0,
            );
            s += &boss(
                &metal,
                at,
                &[
                    [0.01, 0.008, 0.],
                    [0.036, 0.008, 0.],
                    [0.034, 0.02, 0.],
                    [0.022, 0.036, 0.],
                    [0.01, 0.04, 0.],
                ],
                n,
                0,
            );
            let edge: Vec<_> = (0..n)
                .map(|i| {
                    let (s, c) = libm::sincos(TAU * i as f64 / n as f64);
                    [at[0] + (r - 0.004) * c, at[2] + (r - 0.004) * s]
                })
                .collect();
            s += &ribbon(&metal, &edge, 0.011, [-0.003, 0.017], true, &wall(at[1]));
            let cross: Vec<_> = [45., 135., 225., 315.].map(f64::to_radians).to_vec();
            for a in cross {
                let (sn, c) = libm::sincos(a);
                let line = [
                    [r + 0.03 * c, r + 0.03 * sn],
                    [r + (r - 0.01) * c, r + (r - 0.01) * sn],
                ];
                s += &ribbon(&bone, &line, 0.02, [0.004, 0.0165], false, &wall(at[1]));
            }
            2. * r
        }
        "canister" => {
            let red = g.own(
                "ShelfAccent",
                "c4501c detail=plain edges=.3 dirt=.15 rough=.5 smooth=24",
            );
            for i in 0..n {
                let h = [0.24_f64, 0.24, 0.17][i % 3].min(room - 0.03);
                let c = [0.056 + 0.12 * i as f64, 0., 0.];
                let line = [
                    [0.01, 0.012],
                    [0.047, 0.012],
                    [0.053, 0.02],
                    [0.053, h - 0.028],
                    [0.043, h - 0.014],
                    [0.01, h - 0.014],
                ];
                s += &pot(q, &wood, c, &line);
                for (z, r) in q.pick(
                    vec![],
                    vec![(0., 0.055), (h - 0.02, 0.036)],
                    vec![(0., 0.055), (0.45 * h, 0.055), (h - 0.02, 0.036)],
                ) {
                    let line = [[0.01, z], [r, z], [r, z + 0.016], [0.01, z + 0.02]];
                    s += &pot(q, &frame, c, &line);
                }
                let mark = [
                    [0.01, 0.6 * h],
                    [0.054, 0.6 * h],
                    [0.054, 0.67 * h],
                    [0.01, 0.67 * h],
                ];
                s += &pot(q, if i == 1 { &cloth } else { &red }, c, &mark);
            }
            0.12 * n as f64 - 0.008
        }
        "case" => {
            let red = g.own(
                "ShelfAccent",
                "c4501c detail=plain edges=.3 dirt=.15 rough=.5 smooth=24",
            );
            let (w, d) = (0.29, 0.105);
            s += &bar(
                &frame,
                [0.008, -d + 0.008, 0.],
                [w - 0.008, d - 0.008, 0.16],
                q.pick(0., 0., 0.008),
            );
            s += &soft(q, &wood, [0., -d, 0.012], [w, d, 0.092], 0.012);
            s += &soft(q, &wood, [0., -d, 0.102], [w, d, 0.152], 0.012);
            for x in [0.06, w - 0.06] {
                s += &panel(
                    &board,
                    &tile([x - 0.016, x + 0.016], [0.07, 0.125], 0.005),
                    [-d - 0.005, -d + 0.004],
                    0.002,
                );
            }
            s += &panel(
                &red,
                &tile([0.105, 0.185], [0.035, 0.05], 0.),
                [-d - 0.001, -d + 0.004],
                0.,
            );
            w
        }
        "cells" => {
            // Slim memory blocks in a rack, each with a light.
            let glow = g.mat("Glow");
            let h = 0.19_f64.min(room - 0.04);
            let w = 0.034 * n as f64 + 0.018;
            s += &bar(&frame, [0., -0.085, 0.], [w, 0.085, 0.03], 0.006);
            for i in 0..n {
                let x = 0.012 + 0.034 * i as f64;
                let mat = if i % 3 == 1 { &board } else { &wood };
                let up = [0., 0.004, -0.006, 0.][i % 4];
                s += &bar(
                    mat,
                    [x, -0.078, 0.022],
                    [x + 0.027, 0.075, h + up],
                    q.pick(0., 0., 0.005),
                );
                s += &block(
                    &glow,
                    [x + 0.01, -0.0795, h - 0.05],
                    [x + 0.017, -0.07, h - 0.022],
                );
            }
            w
        }
        "plant" => {
            let green = g.own(
                "ShelfLeaf",
                "7d9469 detail=foliage frequency=3 contrast=.3 bump=.05 rough=.6 smooth=60",
            );
            let line = [
                [0.01, 0.],
                [0.036, 0.],
                [0.052, 0.05],
                [0.055, 0.075],
                [0.048, 0.077],
                [0.044, 0.064],
                [0.01, 0.062],
            ];
            let c = 0.1;
            s += &pot(q, &frame, [c, 0., 0.], &line);
            let count = q.pick(3, 7, 11);
            let k = (0.86 * room).min(0.3) - 0.07;
            for i in 0..count {
                let a = 2.4 * f64::from(i);
                let (sn, cs) = libm::sincos(a);
                let t = f64::from(i) / f64::from(count);
                let out = 0.095 - 0.05 * t;
                s += &blade(
                    &green,
                    [c + 0.012 * cs, 0.012 * sn, 0.058],
                    [c + out * cs, out * sn, 0.075 + k * (0.45 + 0.55 * t)],
                    [-0.02 * cs, -0.02 * sn, 0.02],
                    0.042,
                    q.pick(2, 3, 6),
                );
            }
            2. * c
        }
        "skull" => {
            let bone = frame.clone();
            let size = (0.8 * room).min(0.17);
            s += &skull(q, [&bone, &wood], [0.45 * size, 0., 0.], size);
            0.9 * size
        }
        "shards" => {
            let glow = g.own("ShelfCrystal", "3fae7c glow=.05,.62,.3 rough=.3 smooth=40");
            for (i, (x, y, r, h, a, b)) in [
                (0.06, 0.02, 0.032, 0.2, 3., -7.),
                (0.112, -0.01, 0.028, 0.15, 6., 13.),
                (0.024, -0.02, 0.022, 0.1, 9., -18.),
                (0.08, -0.045, 0.02, 0.075, 20., 4.),
            ]
            .into_iter()
            .enumerate()
            {
                let h = h * (room / 0.3).min(1.);
                s += &format!(
                    "  cone {} {} {r} {} top=.003 sides=5 angle={a},{b},0\n",
                    if i == 2 { &glow } else { &board },
                    show([x + 0.01, y, 0.5 * h - 0.006]),
                    neat(h)
                );
            }
            0.16
        }
        _ => return held::more(g, name, n, room),
    };
    (s, w)
}
/// A turned thing from a line of radii and heights around its axis. Coarser
/// qualities leave out the points that hardly change the outline.
fn pot(q: Quality, mat: &str, at: Point, line: &[Flat]) -> String {
    // The ends on the axis become flat caps.
    let line = slim(&line[1..line.len() - 1], q.pick(0.01, 0.0058, 0.));
    let line: Vec<_> = line.iter().map(|[r, z]| [*r, *z, 0.]).collect();
    vessel(mat, at, &line, q.pick(6, 8, 20), 0, 0.)
}
/// A line without the points that lie closer than `far` to it.
fn slim(line: &[Flat], far: f64) -> Vec<Flat> {
    let (a, b) = (line[0], line[line.len() - 1]);
    let l = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-9);
    let off = |p: &Flat| {
        let side = (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
        if l > 1e-6 {
            side.abs() / l
        } else {
            (p[0] - a[0]).hypot(p[1] - a[1])
        }
    };
    let mut most = (0, 0.);
    for (i, p) in line.iter().enumerate().take(line.len() - 1).skip(1) {
        if off(p) > most.1 {
            most = (i, off(p));
        }
    }
    if most.0 == 0 || most.1 < far {
        return if line.len() < 2 {
            line.to_vec()
        } else {
            vec![a, b]
        };
    }
    let mut all = slim(&line[..=most.0], far);
    all.pop();
    all.extend(slim(&line[most.0..], far));
    all
}
/// A book of thickness, depth and height. Its spine looks to -Y.
fn book(
    q: Quality,
    [cover, page]: [&str; 2],
    [t, d, h]: Point,
    place: &dyn Fn(Point) -> Point,
) -> String {
    let (front, back, b) = (-0.5 * d, 0.5 * d, 0.0035);
    let ring = |z: f64, out: f64| -> Vec<Point> {
        [
            [0., back],
            [0., front + 0.003],
            [0.25 * t, front - 0.003 - out],
            [0.75 * t, front - 0.003 - out],
            [t, front + 0.003],
            [t, back],
            [t - b, back],
            [t - b, front + 0.007],
            [0.7 * t, front + 0.004],
            [0.3 * t, front + 0.004],
            [b, front + 0.007],
            [b, back],
        ]
        .map(|[x, y]| place([x, y, z]))
        .to_vec()
    };
    let mut rings = vec![ring(0., 0.)];
    if q == Quality::Hero {
        // Two raised cords below the leather of the spine.
        for z in [0.2 * h, 0.8 * h] {
            rings.extend([
                ring(z - 0.006, 0.),
                ring(z - 0.003, 0.0022),
                ring(z + 0.003, 0.0022),
                ring(z + 0.006, 0.),
            ]);
        }
    }
    rings.push(ring(h, 0.));
    let ring = |z: f64| -> Vec<Point> {
        let (x, y) = ([b - 0.0005, t - b + 0.0005], [front + 0.006, back - 0.004]);
        [[x[0], y[0]], [x[1], y[0]], [x[1], y[1]], [x[0], y[1]]]
            .map(|[x, y]| place([x, y, z]))
            .to_vec()
    };
    loft(cover, &rings).replace('\n', " caps=strip\n")
        + &loft(page, &[ring(0.003), ring(h - 0.004)])
}

/// Stone: two boards on each side with a notch between the feet, boards that
/// come through them, a rail with brackets at the top.
fn plain_shelf(g: &mut Good) -> String {
    let [a, b, h] = SHELF;
    let [wood, board, metal, frame] = mats(g, ["Wood", "Board", "Metal", "Frame"]);
    let levels = [0.16, 0.57, 0.97, 1.36];
    let t = 0.03;
    if g.q == Quality::Blockout {
        let mut s = block(&wood, [-a + 0.02, 0.17, 0.12], [a - 0.02, 0.19, h - 0.03]);
        for m in [-1., 1.] {
            s += &block(
                &wood,
                [m * (a - 0.035) - 0.015, -b + 0.01, 0.],
                [m * (a - 0.035) + 0.015, b - 0.01, h - 0.03],
            );
        }
        for z in levels {
            s += &block(&board, [-a + 0.04, -b + 0.02, z - t], [a - 0.04, 0.18, z]);
        }
        return s + &block(&board, [-a, -b, h - 0.035], [a, b, h]);
    }
    let aged = tone(g, "ShelfAged", "Wood", 0.8, 2);
    let old = tone(g, "ShelfOld", "Board", 0.84, 0);
    let mut s = String::new();
    let mut e = String::new();
    let x = [a - 0.052, a - 0.02];
    for (y, mat) in [([-b + 0.012, -0.002], &wood), ([0.002, b - 0.008], &aged)] {
        e += &plank(g, mat, [x[0], y[0], 0.12], [x[1], y[1], h - 0.034], 0.005);
    }
    for m in [-1., 1.] {
        let ring = |z: f64, y: f64| {
            let y = [m * (b - 0.012), m * y];
            vec![
                [x[0], y[0], z],
                [x[1], y[0], z],
                [x[1], y[1], z],
                [x[0], y[1], z],
            ]
        };
        e += &loft(
            &wood,
            &[ring(0., 0.12), ring(0.07, 0.09), ring(0.122, 0.01)],
        );
        // Tenons of the boards.
        for z in levels {
            let y = 0.095 * m;
            e += &bar(
                &frame,
                [x[1] - 0.004, y - 0.035, z - t + 0.003],
                [x[1] + 0.009, y + 0.035, z - 0.003],
                0.003,
            );
        }
    }
    s += &both_ends(&e);
    for (i, z) in levels.into_iter().enumerate() {
        let mat = if i % 2 == 0 { &board } else { &old };
        s += &plank(
            g,
            mat,
            [-x[0] - 0.001, -b + 0.022, z - t],
            [x[0] + 0.001, b - 0.028, z],
            0.005,
        );
    }
    // Upright boards close the back, a thin sheet hides their joints.
    let dark = tone(g, "ShelfBack", "Wood", 0.45, 2);
    s += &block(&dark, [-x[0], b - 0.016, 0.1], [x[0], b - 0.0105, h - 0.04]);
    s += &rows(
        g,
        &[&wood, &wood, &aged],
        6,
        0.008,
        [-x[1] + 0.004, x[1] - 0.004],
        0.003,
        &|a, x| [[a, b - 0.03, 0.09], [x, b - 0.012, h - 0.034]],
    );
    s += &plank(g, &board, [-a, -b, h - 0.036], [a, b, h], 0.008);
    // Rails in front: a low one, and one with brackets under the top.
    s += &plank(
        g,
        &old,
        [-x[0] - 0.001, -b + 0.03, 0.055],
        [x[0] + 0.001, -b + 0.052, 0.132],
        0.004,
    );
    s += &plank(
        g,
        &old,
        [-x[0] - 0.001, -b + 0.02, h - 0.105],
        [x[0] + 0.001, -b + 0.042, h - 0.035],
        0.004,
    );
    for m in [-1., 1.] {
        let mut line = vec![
            [m * x[0], h - 0.24],
            [m * x[0], h - 0.1],
            [m * (x[0] - 0.14), h - 0.1],
            [m * (x[0] - 0.105), h - 0.128],
            [m * (x[0] - 0.04), h - 0.18],
        ];
        // The curve is hollow, so the bracket is a fan from its corner.
        line.rotate_left(1);
        if m > 0. {
            line[1..].reverse();
        }
        s += &plate(&old, &line, [-b + 0.022, -b + 0.041]);
        for z in levels {
            let p = [m * (x[0] + 0.016), -b + 0.013, z - 0.5 * t];
            s += &stud(&metal, p, FRONT, 0.008, 0.006, g.q.pick(3, 4, 6));
        }
    }
    let bays = bays(0.535, -0.008, &levels, t, h - 0.11);
    s + &stock(
        g,
        &bays,
        &[
            ". basket . crock . box .",
            ". cloths3 . bowls4 . jar .",
            ". jar7 jar6 . . pile3 . bowls2 .",
            ". crock . . basket . .",
        ],
    )
}
/// Castle: oak posts with iron spikes, a crown of battlements and pointed
/// arches, iron along the boards.
fn castle_shelf(g: &mut Good) -> String {
    let [a, b, h] = SHELF;
    let [wood, board, metal, frame] = mats(g, ["Wood", "Board", "Metal", "Frame"]);
    let levels = [0.15, 0.55, 0.93, 1.29];
    let (t, w) = (0.042, 0.075);
    let top = h - 0.11;
    let mut s = String::new();
    let posts = [-a + 0.5 * w, a - 0.5 * w];
    let beam = tone(g, "ShelfBeam", "Frame", 1.1, 0);
    let side = tone(g, "ShelfSide", "Frame", 1.1, 1);
    for x in posts {
        for y in [-b + 0.5 * w, b - 0.5 * w] {
            s += &plank(
                g,
                &frame,
                [x - 0.5 * w, y - 0.5 * w, 0.],
                [x + 0.5 * w, y + 0.5 * w, top],
                0.009,
            );
            let r = 0.5 * w;
            s += &moved(
                &tower(
                    &metal,
                    0.,
                    &[
                        [r + 0.003, 0.],
                        [r + 0.003, 0.018],
                        [0.6 * r, 0.03],
                        [0.004, 0.11],
                    ],
                ),
                [x, y, top - 0.0005],
            );
        }
    }
    for z in levels {
        s += &plank(
            g,
            &board,
            [-a + 0.02, -b + 0.012, z - t],
            [a - 0.02, b - 0.02, z],
            0.006,
        );
    }
    s += &plank(
        g,
        &beam,
        [-a + w - 0.01, -b + 0.008, 0.018],
        [a - w + 0.01, -b + 0.06, 0.112],
        0.008,
    );
    if g.q == Quality::Blockout {
        return s
            + &block(
                &wood,
                [-a + 0.03, b - 0.04, 0.05],
                [a - 0.03, b - 0.015, top - 0.02],
            )
            + &block(
                &beam,
                [-a + w - 0.01, -b + 0.01, 1.69],
                [a - w + 0.01, -b + 0.06, top],
            );
    }
    let old = tone(g, "ShelfOld", "Wood", 0.78, 2);
    let dark = tone(g, "ShelfBack", "Wood", 0.45, 2);
    s += &block(
        &dark,
        [-a + 0.035, b - 0.018, 0.06],
        [a - 0.035, b - 0.0125, top - 0.035],
    );
    s += &rows(
        g,
        &[&wood, &wood, &old],
        6,
        0.006,
        [-a + 0.03, a - 0.03],
        0.003,
        &|a, x| [[a, b - 0.034, 0.05], [x, b - 0.014, top - 0.03]],
    );
    // Sides: rails with a cross between them.
    let y = [-b + w - 0.004, b - w + 0.004];
    let mut e = String::new();
    for z in [0.06, 0.93 - 0.5 * t, top - 0.06] {
        e += &bar(
            &side,
            [a - 0.055, y[0], z - 0.035],
            [a - 0.02, y[1], z + 0.035],
            0.006,
        );
    }
    for z in [[0.095, 0.875], [0.945, top - 0.095]] {
        for (k, m) in [(0., 1.), (0.003, -1.)] {
            e += &beam_y(
                &frame,
                a - 0.038 + k,
                [[m * y[0], z[0]], [m * y[1], z[1]]],
                [0.034, 0.015],
            );
        }
    }
    s += &both_ends(&e);
    // The crown: a rail, pointed arches below and merlons above it.
    let zr = 1.71;
    s += &plank(
        g,
        &beam,
        [-a + w - 0.004, -b + 0.008, zr - 0.03],
        [a - w + 0.004, -b + 0.055, zr + 0.03],
        0.007,
    );
    s += &plank(
        g,
        &board,
        [-a + 0.03, -b + 0.05, zr - 0.012],
        [a - 0.03, b - 0.02, zr + 0.022],
        0.004,
    );
    let n = 5;
    let step = (2. * (a - w)) / f64::from(n);
    for i in 0..n {
        let x = -a + w + step * (f64::from(i) + 0.5);
        s += &hewn(
            &frame,
            [x - 0.29 * step, -b + 0.012, zr + 0.026],
            [x + 0.29 * step, -b + 0.05, top + 0.01],
            0.006,
        );
        s += &hewn(
            &beam,
            [x - 0.35 * step, -b + 0.007, top - 0.002],
            [x + 0.35 * step, -b + 0.055, top + 0.026],
            0.006,
        );
    }
    let arches = 4;
    let step = (2. * (a - w)) / f64::from(arches);
    let steps = g.q.pick(1, 3, 7);
    for i in 0..arches {
        let x = -a + w + step * (f64::from(i) + 0.5);
        for m in [-1., 1.] {
            let line: Vec<_> = (0..=steps)
                .map(|k| {
                    // A quarter of a wider circle ends in a point.
                    let t = f64::from(k) / f64::from(steps);
                    let (sn, c) = libm::sincos(0.92 * t);
                    let end = 1. - libm::cos(0.92_f64);
                    [
                        x + m * 0.5 * step * (1. - (1. - c) / end),
                        zr - 0.165 + 0.135 * sn / libm::sin(0.92_f64),
                    ]
                })
                .collect();
            s += &ribbon(&frame, &line, 0.02, [-0.03, 0.], false, &wall(-b + 0.014));
        }
    }
    for i in 1..arches {
        let x = -a + w + step * f64::from(i);
        let drop = [
            [0.004, -0.05],
            [0.012, -0.03],
            [0.02, 0.],
            [0.013, 0.012],
            [0.004, 0.012],
        ];
        s += &lathe(
            &metal,
            [x, -b + 0.028, zr - 0.17],
            &drop,
            g.q.pick(4, 6, 10),
        );
    }
    // Iron edges with nails, and straps around the posts.
    for z in levels {
        s += &bar(
            &metal,
            [-a + w - 0.002, -b + 0.0075, z - t + 0.005],
            [a - w + 0.002, -b + 0.02, z - 0.006],
            0.002,
        );
        for i in 0..g.q.pick(0, 4, 7) {
            let x = 0.44 * (2. * f64::from(i) / g.q.pick(1., 3., 6.) - 1.);
            s += &stud(
                &metal,
                [x, -b + 0.008, z - 0.5 * t],
                FRONT,
                0.0085,
                0.007,
                g.q.pick(3, 4, 6),
            );
        }
        for x in posts {
            let r = 0.5 * w + 0.0035;
            let y = -b + 0.5 * w;
            s += &bar(
                &metal,
                [x - r, y - r, z - t],
                [x + r, y + 0.4 * w, z - 0.004],
                0.003,
            );
            s += &stud(
                &metal,
                [x, y - r, z - 0.5 * t - 0.002],
                FRONT,
                0.011,
                0.01,
                g.q.pick(3, 4, 6),
            );
        }
    }
    let bays = bays(0.515, -0.004, &levels, t, zr - 0.175);
    s + &stock(
        g,
        &bays,
        &[
            ". box . pile4 . crock .",
            ". lean6 . . books3 .",
            ". scrolls6 . . jar .",
            ". books5 . . bowls2 . lean4 .",
        ],
    )
}
/// A flat bar in a plane across X, between two points in Y and Z.
fn beam_y(mat: &str, x: f64, [p, q]: [Flat; 2], [w, t]: Flat) -> String {
    let l = (q[0] - p[0]).hypot(q[1] - p[1]);
    let n = [-(q[1] - p[1]) / l * 0.5 * w, (q[0] - p[0]) / l * 0.5 * w];
    let ring = |[y, z]: Flat| {
        vec![
            [x - 0.5 * t, y - n[0], z - n[1]],
            [x + 0.5 * t, y - n[0], z - n[1]],
            [x + 0.5 * t, y + n[0], z + n[1]],
            [x - 0.5 * t, y + n[0], z + n[1]],
        ]
    };
    loft(mat, &[ring(p), ring(q)])
}
/// Temple: a little shrine with fluted columns, marble boards with a bead of
/// bronze and a gable.
fn temple_shelf(g: &mut Good) -> String {
    let [a, b, h] = SHELF;
    let [stone, wood, metal] = mats(g, ["Frame", "Wood", "Metal"]);
    let levels = [0.14, 0.5, 0.86, 1.2];
    let t = 0.032;
    let long = |mat: &str, levels: &[Point]| {
        let rings: Vec<_> = levels
            .iter()
            .map(|&[x, y, z]| vec![[-x, -y, z], [x, -y, z], [x, y, z], [-x, y, z]])
            .collect();
        loft(mat, &rings)
    };
    let mut s = long(
        &stone,
        &[
            [a, b, 0.],
            [a, b, 0.06],
            [a - 0.012, b - 0.012, 0.072],
            [a - 0.012, b - 0.012, 0.105],
            [a - 0.024, b - 0.024, 0.117],
            [a - 0.024, b - 0.024, 0.14],
        ],
    );
    // Beam and cornice.
    let low = 1.54;
    s += &long(
        &stone,
        &[
            [a - 0.05, b - 0.045, low],
            [a - 0.05, b - 0.045, low + 0.045],
            [a - 0.042, b - 0.037, low + 0.05],
            [a - 0.042, b - 0.037, low + 0.1],
            [a - 0.008, b - 0.008, low + 0.128],
            [a, b, low + 0.134],
            [a, b, low + 0.16],
        ],
    );
    s += &bar(
        &wood,
        [-a + 0.05, b - 0.05, 0.13],
        [a - 0.05, b - 0.024, low + 0.01],
        0.,
    );
    let blue = g.own(
        "ShelfBlue",
        "5d7f8c detail=stone frequency=1.3 contrast=.24 bump=.04 rough=.6 smooth=30",
    );
    // The gable: a field below two slopes.
    let (foot, peak) = (low + 0.158, h - 0.035);
    s += &plate(
        &blue,
        &[[-a + 0.08, foot], [a - 0.08, foot], [0., peak - 0.03]],
        [-b + 0.03, b - 0.03],
    );
    for m in [-1., 1.] {
        let line = [
            [m * a, foot],
            [m * a, foot + 0.022],
            [0., peak + 0.012],
            [0., peak - 0.032],
            [m * (a - 0.09), foot],
        ];
        s += &panel(
            &stone,
            &if m > 0. {
                line.to_vec()
            } else {
                line.into_iter().rev().collect()
            },
            [-b, b],
            0.,
        );
    }
    let (x, y) = (a - 0.095, -b + 0.078);
    let z = [levels[0], low];
    let r = 0.046;
    if g.q == Quality::Blockout {
        for x in [-x, x] {
            s += &cylinder(
                &stone,
                [x, y, 0.5 * (z[0] + z[1])],
                r,
                z[1] - z[0] + 0.01,
                8,
                "",
            );
        }
        for z in &levels[1..] {
            s += &block(
                &stone,
                [-a + 0.05, -b + 0.05, z - t],
                [a - 0.05, b - 0.03, *z],
            );
        }
        return s;
    }
    let (sides, lobes) = g.q.pick((8, 0), (16, 8), (64, 16));
    let ring = g.q.pick(8, 8, 24);
    for m in [-1., 1.] {
        let at = [m * x, y, 0.];
        // Base, shaft and capital.
        let base = [
            [0.01, z[0] - 0.002],
            [0.06, z[0] - 0.002],
            [0.062, z[0] + 0.012],
            [0.052, z[0] + 0.022],
            [0.056, z[0] + 0.034],
            [0.01, z[0] + 0.036],
        ];
        s += &lathe(&metal, at, &base, ring);
        let k = 0.11;
        s += &vessel(
            &stone,
            at,
            &[
                [r, z[0] + 0.03, 0.],
                [r, z[0] + 0.06, k],
                [0.86 * r, z[1] - 0.1, k],
                [0.86 * r, z[1] - 0.075, 0.],
            ],
            sides,
            lobes,
            0.,
        );
        let head = [
            [0.01, z[1] - 0.082],
            [0.043, z[1] - 0.082],
            [0.045, z[1] - 0.07],
            [0.041, z[1] - 0.06],
            [0.062, z[1] - 0.026],
            [0.01, z[1] - 0.026],
        ];
        s += &lathe(&metal, at, &head, ring);
        s += &hewn(
            &stone,
            [at[0] - 0.068, y - 0.068, z[1] - 0.028],
            [at[0] + 0.068, y + 0.068, z[1] + 0.002],
            0.005,
        );
        // A pilaster behind it.
        s += &bar(
            &stone,
            [m * (a - 0.095) - 0.045, b - 0.09, z[0] - 0.002],
            [m * (a - 0.095) + 0.045, b - 0.022, z[1] + 0.002],
            0.008,
        );
        for z in &levels[1..] {
            // Brackets of bronze below the boards.
            let line = [
                [-0.02, z - t - 0.06],
                [0.055, z - t - 0.008],
                [0.055, z - t + 0.002],
                [-0.02, z - t + 0.002],
            ];
            let ring = |x: f64| {
                line.iter()
                    .map(|[u, z]| [x, 0.1 - u - 0.02, *z])
                    .collect::<Vec<_>>()
            };
            s += &loft(
                &metal,
                &[ring(m * (a - 0.095) - 0.009), ring(m * (a - 0.095) + 0.009)],
            );
        }
    }
    for z in &levels[1..] {
        s += &bar(
            &stone,
            [-a + 0.042, -b + 0.058, z - t],
            [a - 0.042, b - 0.045, *z],
            0.006,
        );
        s += &tube(
            &metal,
            &[
                [-a + 0.15, -b + 0.058, z - 0.5 * t, 0.0085],
                [a - 0.15, -b + 0.058, z - 0.5 * t, 0.0085],
            ],
            g.q.pick(4, 6, 10),
        );
    }
    // Teeth of the cornice, a sun and leaves on the gable.
    let n = g.q.pick(0, 11, 23);
    let mut line = vec![[-a + 0.045, -b + 0.037]];
    let step = (2. * a - 0.09) / f64::from(n);
    for i in 0..n {
        let x = -a + 0.045 + step * f64::from(i);
        line.extend([
            [x + 0.2 * step, -b + 0.037],
            [x + 0.26 * step, -b + 0.016],
            [x + 0.74 * step, -b + 0.016],
            [x + 0.8 * step, -b + 0.037],
        ]);
    }
    line.push([a - 0.045, -b + 0.037]);
    s += &sheet(&stone, &line, 0.012, [low + 0.072, low + 0.102]);
    let mid = [0., -b + 0.03, foot + 0.07];
    s += &boss(
        &metal,
        mid,
        &[
            [0.012, -0.004, 0.],
            [0.052, -0.004, 0.35],
            [0.05, 0.007, 0.35],
            [0.03, 0.014, 0.2],
            [0.012, 0.015, 0.],
        ],
        10 * g.q.pick(2, 2, 6),
        10,
    );
    for x in [-0.14, 0.14] {
        s += &blade(
            &metal,
            [0.45 * x, -b + 0.031, foot + 0.05],
            [2.1 * x, -b + 0.028, foot + 0.03],
            [0., -0.008, 0.012],
            0.05,
            g.q.pick(2, 3, 8),
        );
    }
    for (x, z) in [
        (0., peak - 0.004),
        (-a + 0.03, foot + 0.018),
        (a - 0.03, foot + 0.018),
    ] {
        let k = if x == 0. { 0.04 } else { 0.05 };
        for (d, up) in [(-0.028, 0.75), (0., 1.), (0.028, 0.75)] {
            s += &blade(
                &metal,
                [x, -b + 0.016, z - 0.004],
                [x + d, -b + 0.012, z + k * up],
                [0., -0.006, 0.],
                0.024,
                g.q.pick(2, 2, 5),
            );
        }
    }
    let bays = bays(0.44, -0.012, &levels, t, low);
    s + &stock(
        g,
        &bays,
        &[
            ". urn9 . scrolls6 . box .",
            ". scrolls6 . . bowls3 . .",
            ". books4 . urn8 . . scrolls3 .",
            ". bowls1 . urn10 . pile2 .",
        ],
    )
}
/// Industrial: slotted angle posts, worn planks in steel frames, a cross of
/// flat bars behind.
fn steel_shelf(g: &mut Good) -> String {
    let [a, b, h] = SHELF;
    let [board, metal, frame] = mats(g, ["Board", "Metal", "Frame"]);
    let levels = [0.13, 0.54, 0.95, 1.36, 1.77];
    let (t, w) = (0.045, 0.05);
    let mut s = String::new();
    let fine = g.q != Quality::Blockout;
    // An angle post is a V in plan.
    let dark = g.own("ShelfDark", "1f2224 rough=.7");
    let mut e = String::new();
    for m in [-1., 1.] {
        let (x, y) = (a - 0.004, m * (b - 0.004));
        let k = 0.006;
        let line = [
            [x - w, y],
            [x, y],
            [x, y - m * w],
            [x - k, y - m * w],
            [x - k, y - m * k],
            [x - w, y - m * k],
        ];
        let ring = |z: f64| line.iter().map(|[x, y]| [*x, *y, z]).collect::<Vec<_>>();
        e += &loft(&frame, &[ring(0.006), ring(h)]).replace('\n', " caps=strip\n");
        e += &block(
            &frame,
            [x - w - 0.008, y - 0.5 * w - 0.5 * m * w - 0.004, 0.],
            [x + 0.003, y + 0.5 * w - 0.5 * m * w + 0.003, 0.008],
        );
        // Slots along the front of the posts.
        if m < 0. {
            for i in 0..g.q.pick(0, 7, 21) {
                let z = 0.21 + g.q.pick(0., 0.27, 0.08) * f64::from(i);
                e += &block(
                    &dark,
                    [x - 0.62 * w, y - 0.0008, z],
                    [x - 0.36 * w, y + 0.003, z + 0.03],
                );
            }
        }
    }
    // Ends: struts in a zigzag.
    if fine {
        let y = b - 0.014;
        for (i, z) in levels.windows(2).enumerate() {
            let m = if i % 2 == 0 { 1. } else { -1. };
            e += &beam_y(
                &frame,
                a - 0.014,
                [[-m * y, z[0] - 0.02], [m * y, z[1] - 0.03]],
                [0.02, 0.005],
            );
        }
    }
    // The other end is the mirror image, not a turned copy.
    s += &e;
    let mirrored: String = e.lines().map(|l| mirror(l) + "\n").collect();
    s += &mirrored;
    let aged = tone(g, "ShelfAged", "Board", 0.8, 0);
    let pale = tone(g, "ShelfPale", "Board", 1.12, 0);
    // Edges that the angles hide are only worth it from close by.
    let cut = g.q.pick(0., 0., 0.0015);
    for (i, z) in levels.into_iter().enumerate() {
        if !fine {
            s += &block(
                &board,
                [-a + 0.009, -b + 0.009, z - t],
                [a - 0.009, b - 0.009, z],
            );
            continue;
        }
        let c = [a - 0.0105, b - 0.0105];
        for m in [-1., 1.] {
            let y = [m * (c[1] - 0.004) - 0.004, m * (c[1] - 0.004) + 0.004];
            s += &bar(&frame, [-c[0], y[0], z - t], [c[0], y[1], z - 0.001], cut);
            let x = [m * (c[0] - 0.004) - 0.004, m * (c[0] - 0.004) + 0.004];
            s += &bar(
                &frame,
                [x[0], -c[1] + 0.006, z - t + 0.002],
                [x[1], c[1] - 0.006, z - 0.002],
                cut,
            );
            for u in g.q.pick(vec![], vec![0.556], vec![0.546, 0.572]) {
                let up = if u < 0.55 { 0.008 } else { -0.008 };
                s += &stud(
                    &metal,
                    [m * u, -b + 0.0045, z - 0.5 * t + up],
                    FRONT,
                    0.0075,
                    0.007,
                    g.q.pick(4, 6, 6),
                );
            }
        }
        let mats = [&board, if i % 2 == 0 { &aged } else { &pale }, &board];
        s += &rows(
            g,
            &mats,
            3,
            0.006,
            [-b + 0.0195, b - 0.0195],
            2. * cut,
            &|p, q| [[-a + 0.02, p, z - 0.03], [a - 0.02, q, z]],
        );
        s += &block(
            &frame,
            [-0.02, -b + 0.016, z - t + 0.004],
            [0.02, b - 0.016, z - 0.029],
        );
    }
    if !fine {
        return s;
    }
    // The cross behind, with a plate in its middle.
    let y = b - 0.012;
    for (k, m) in [(0., 1.), (0.0052, -1.)] {
        s += &ribbon(
            &frame,
            &[
                [-m * (a - 0.03), levels[0]],
                [m * (a - 0.03), levels[4] - 0.03],
            ],
            0.026,
            [-0.0025, 0.0025],
            false,
            &wall(y - k),
        );
    }
    let mid = 0.5 * (levels[0] + levels[4] - 0.03);
    s += &panel(
        &metal,
        &lozenge([0., mid], [0.045, 0.045]),
        [y - 0.0105, y - 0.004],
        0.002,
    );
    // Signs on the edges of two boards.
    let mark = g.own(
        "ShelfMark",
        "cf9327 detail=plain edges=.5 rust=.25 rough=.58 smooth=24",
    );
    for (x, z) in [(-0.36, levels[2]), (0.3, levels[1]), (-0.2, levels[3])] {
        s += &panel(
            &mark,
            &tile([x - 0.06, x + 0.06], [z - t + 0.003, z - 0.004], 0.004),
            [-b + 0.0075, -b + 0.013],
            0.001,
        );
        s += &block(
            &dark,
            [x - 0.045, -b + 0.0068, z - 0.028],
            [x + 0.03, -b + 0.012, z - 0.018],
        );
    }
    let bays = bays(0.55, -0.01, &levels, t, h + 0.2);
    s + &stock(
        g,
        &bays,
        &[
            ". toolbox . . tin2 . carton .",
            ". drawers . carton . . tin1 .",
            ". tin3 . . drawers .",
            ". carton . lean5 . . tin2 .",
        ],
    )
}
/// The mirror image of boxes and lofts across X. The compiler turns the
/// faces of a loft outwards by itself.
fn mirror(line: &str) -> String {
    let mut words = line.split_ascii_whitespace();
    let flip = |p: &str| {
        let (x, rest) = p.split_once(',').unwrap_or((p, ""));
        let x: f64 = x.parse().unwrap_or(0.);
        format!("{},{rest}", neat(-x))
    };
    let (Some(kind), Some(mat)) = (words.next(), words.next()) else {
        return line.to_owned();
    };
    let mut s = format!("  {kind} {mat}");
    for (i, word) in words.enumerate() {
        s.push(' ');
        if word.contains('=') || (kind == "box" && i > 0) {
            s += word;
        } else {
            let all: Vec<_> = word.split('|').map(flip).collect();
            s += &all.join("|");
        }
    }
    s
}
/// Timber: an open frame, whose rails run through the posts and are held by
/// wedges, with bent braces below the top.
fn timber_shelf(g: &mut Good) -> String {
    let [a, b, h] = SHELF;
    let [wood, board, frame] = mats(g, ["Wood", "Board", "Frame"]);
    let levels = [0.2, 0.58, 0.96, 1.33];
    let (t, w) = (0.028, 0.065);
    let (px, py) = (a - 0.09, b - 0.5 * w - 0.014);
    let top = h - 0.04;
    let mut s = String::new();
    for x in [-px, px] {
        for y in [-py, py] {
            s += &plank(
                g,
                &wood,
                [x - 0.5 * w, y - 0.5 * w, 0.],
                [x + 0.5 * w, y + 0.5 * w, top + 0.001],
                0.007,
            );
        }
    }
    let aged = tone(g, "ShelfAged", "Board", 0.84, 0);
    if g.q == Quality::Blockout {
        for z in levels {
            s += &block(&board, [-px, -py - 0.01, z - t - 0.05], [px, py + 0.01, z]);
        }
        return s + &block(&board, [-a, -b, top], [a, b, h]);
    }
    let rail = tone(g, "ShelfRail", "Frame", 1.12, 0);
    let side = tone(g, "ShelfSide", "Wood", 1., 1);
    let dark = tone(g, "ShelfTenon", "Board", 0.6, 0);
    let c = px - 0.5 * w;
    for (i, z) in levels.into_iter().enumerate() {
        // Two boards lie on the rails.
        for (k, y) in [[-py - 0.022, -0.002], [0.002, py + 0.012]]
            .into_iter()
            .enumerate()
        {
            let mat = if (i + k) % 2 == 0 { &board } else { &aged };
            s += &plank(
                g,
                mat,
                [-c + 0.001, y[0], z - t],
                [c - 0.001, y[1], z],
                0.004,
            );
        }
        let mid = z - t - 0.024;
        for m in [-1., 1.] {
            let y = m * py;
            s += &bar(
                &rail,
                [-c - 0.004, y - 0.014, mid - 0.025],
                [c + 0.004, y + 0.014, mid + 0.025],
                0.004,
            );
            s += &bar(
                &side,
                [m * px - 0.014, -c.min(py) + 0.5 * w - 0.004, mid - 0.02],
                [m * px + 0.014, py - 0.5 * w + 0.004, mid + 0.025],
                0.004,
            );
            if m > 0. && g.q == Quality::Standard {
                continue;
            }
            for n in [-1., 1.] {
                let x = [n * (px + 0.5 * w - 0.004), n * (a - 0.002)];
                s += &bar(
                    &dark,
                    [x[0].min(x[1]), y - 0.011, mid - 0.021],
                    [x[0].max(x[1]), y + 0.011, mid + 0.021],
                    0.003,
                );
                let u = n * (px + 0.5 * w + 0.014);
                let ring = |z: f64, w: f64| {
                    vec![
                        [u - w, y - 0.006, z],
                        [u + w, y - 0.006, z],
                        [u + w, y + 0.006, z],
                        [u - w, y + 0.006, z],
                    ]
                };
                s += &loft(
                    &frame,
                    &[ring(mid - 0.034, 0.006), ring(mid + 0.036, 0.011)],
                );
            }
        }
        // A low board stops things at the back.
        s += &bar(
            &rail,
            [-c - 0.004, py - 0.008, z + 0.05],
            [c + 0.004, py + 0.008, z + 0.105],
            0.004,
        );
    }
    // Rails and bent braces carry the top.
    for m in [-1., 1.] {
        let y = m * py;
        s += &bar(
            &rail,
            [-c - 0.004, y - 0.016, top - 0.062],
            [c + 0.004, y + 0.016, top + 0.001],
            0.005,
        );
        s += &bar(
            &side,
            [m * px - 0.016, -py + 0.5 * w - 0.004, top - 0.062],
            [m * px + 0.016, py - 0.5 * w + 0.004, top + 0.001],
            0.005,
        );
        for n in [-1., 1.] {
            let steps = g.q.pick(1, 2, 6);
            let line: Vec<_> = (0..=steps)
                .map(|i| {
                    let t = f64::from(i) / f64::from(steps);
                    let (sn, cs) = libm::sincos(0.5 * PI * t);
                    [n * (c + 0.012 - 0.2 * (1. - cs)), top - 0.25 + 0.2 * sn]
                })
                .collect();
            s += &ribbon(&wood, &line, 0.036, [-0.013, 0.013], false, &wall(y));
            for (x, z) in [(c - 0.012, -0.2), (c - 0.155, -0.052)] {
                if m < 0. && g.q == Quality::Hero {
                    s += &stud(&frame, [n * x, y - 0.013, top + z], FRONT, 0.007, 0.006, 8);
                }
            }
        }
    }
    // The top between two bread board ends.
    let cleat = tone(g, "ShelfCleat", "Frame", 1.15, 1);
    for (mat, y) in [(&board, [-b, -0.002]), (&aged, [0.002, b])] {
        s += &plank(
            g,
            mat,
            [-a + 0.065, y[0], top],
            [a - 0.065, y[1], h - 0.001],
            0.006,
        );
    }
    for m in [-1., 1.] {
        let x = m * (a - 0.034);
        s += &plank(
            g,
            &cleat,
            [x - 0.034, -b, top - 0.001],
            [x + 0.034, b, h],
            0.007,
        );
        for y in [-0.12, 0., 0.12] {
            s += &cylinder(
                &dark,
                [x, y, h - 0.002],
                0.009,
                0.0045,
                g.q.pick(4, 5, 8),
                "",
            );
        }
    }
    let bays = bays(0.46, -0.006, &levels, t + 0.049, top - 0.06);
    s + &stock(
        g,
        &bays,
        &[
            ". box . basket . crock .",
            ". cloths3 . . mugs2 . bowls3 .",
            ". lean6 . jar . . pile2 .",
            ". bowls2 . books3 . .",
        ],
    )
}
/// Elven: two pairs of stems grow from their roots and meet in a pointed
/// arch, the boards follow them with a soft front.
fn elven_shelf(g: &mut Good) -> String {
    let h = SHELF[2];
    let [wood, board, frame, metal] = mats(g, ["Wood", "Board", "Frame", "Metal"]);
    let levels = [0.17, 0.55, 0.93, 1.28];
    let t = 0.026;
    let stem = [
        [0.575, 0., 0.012, 0.012],
        [0.5, 0., 0.05, 0.034],
        [0.468, 0., 0.17, 0.031],
        [0.478, 0., 0.5, 0.027],
        [0.518, 0., 0.9, 0.025],
        [0.505, 0., 1.22, 0.024],
        [0.415, 0., 1.5, 0.023],
        [0.235, 0., 1.71, 0.02],
        [-0.004, 0., 1.853, 0.014],
    ];
    let fine = smooth(&stem, 4);
    let at = |z: f64| {
        let i = (1..fine.len())
            .find(|i| fine[*i][2] >= z)
            .unwrap_or(fine.len() - 1);
        let (p, q) = (fine[i - 1], fine[i]);
        p[0] + (q[0] - p[0]) * (z - p[2]) / (q[2] - p[2])
    };
    let mut s = String::new();
    let line = smooth(&stem, g.q.pick(1, 1, 3));
    for m in [-1., 1.] {
        for y in [-0.135, 0.15] {
            let path: Vec<_> = line.iter().map(|[x, _, z, r]| [m * x, y, *z, *r]).collect();
            s += &tube(&frame, &path, g.q.pick(4, 7, 12));
        }
    }
    // A pointed panel behind, in two halves like a leaf.
    let n = g.q.pick(3, 6, 14);
    for m in [-1., 1.] {
        let mut edge = vec![[m * 0.004, 0.1]];
        for i in 0..=n {
            let z = 0.1 + 1.72 * i as f64 / n as f64;
            edge.push([m * at(z), z]);
        }
        edge.push([m * 0.004, 1.84]);
        // The sides swing inwards and outwards, so rows of quads fill it.
        let ring = |y: f64| {
            edge[1..=n + 1]
                .iter()
                .map(|[x, z]| [*x, y, *z])
                .collect::<Vec<_>>()
        };
        let mut rings = Vec::new();
        for (p, q) in ring(0.146).iter().zip(ring(0.162)) {
            rings.push(vec![
                [m * 0.003, 0.143, p[2]],
                *p,
                q,
                [m * 0.003, 0.159, p[2]],
            ]);
        }
        s += &loft(&board, &rings);
    }
    let rib = [
        [0., 0.148, 0.09, 0.011],
        [0., 0.146, 1., 0.0095],
        [0., 0.148, 1.845, 0.007],
    ];
    s += &tube(&frame, &rib, g.q.pick(4, 5, 8));
    // Boards with a swinging front.
    let steps = g.q.pick(2, 5, 12);
    for z in levels {
        let x = at(z) + 0.016;
        let outline = |d: f64| -> Vec<Flat> {
            let mut line = vec![[-x + d, 0.17 - d]];
            for i in 0..=steps {
                let u = 2. * f64::from(i) / f64::from(steps) - 1.;
                line.push([u * (x - d), -0.148 - 0.048 * (1. - u * u) + d]);
            }
            line.push([x - d, 0.17 - d]);
            line
        };
        let ring = |d: f64, z: f64| {
            outline(d)
                .iter()
                .map(|[x, y]| [*x, *y, z])
                .collect::<Vec<_>>()
        };
        s += &loft(
            &wood,
            &if g.q == Quality::Hero {
                vec![
                    ring(0.012, z - t),
                    ring(0.002, z - 0.6 * t),
                    ring(0., z - 0.2 * t),
                    ring(0.004, z),
                ]
            } else {
                vec![ring(0.012, z - t), ring(0., z)]
            },
        );
    }
    if g.q == Quality::Blockout {
        return s;
    }
    let green = g.own(
        "ShelfLeaf",
        "7d9469 detail=foliage frequency=3 contrast=.3 bump=.05 rough=.6 smooth=60",
    );
    let size = g.q.pick(2, 3, 7);
    for m in [-1., 1.] {
        // Roots part from the stems.
        for (y, way) in [(-0.135, -0.05), (0.15, 0.035)] {
            let root = [
                [m * 0.495, y, 0.07, 0.022],
                [m * 0.47, y + 0.5 * way, 0.028, 0.018],
                [m * 0.42, y + way, 0.007, 0.006],
            ];
            s += &tube(&frame, &root, g.q.pick(4, 5, 8));
        }
        // Twigs carry every board, with a leaf at the fork.
        for (i, z) in levels.into_iter().enumerate() {
            let x = at(z - 0.11);
            let twig = [
                [m * (x - 0.004), -0.135, z - 0.13, 0.011],
                [m * (x - 0.045), -0.142, z - 0.075, 0.009],
                [m * (x - 0.13), -0.15, z - 0.02, 0.006],
            ];
            if i > 0 {
                s += &tube(&frame, &twig, g.q.pick(4, 4, 7));
                s += &blade(
                    &green,
                    [m * (x - 0.03), -0.143, z - 0.09],
                    [m * (x - 0.105), -0.158, z - 0.125],
                    [0., -0.012, 0.],
                    0.046,
                    size,
                );
            }
        }
        // Leaves climb the arch.
        for (k, z) in [1.42, 1.56, 1.69, 1.78].into_iter().enumerate() {
            let x = at(z);
            let out = [0.075, 0.08, 0.07, 0.05][k];
            s += &blade(
                &green,
                [m * x, -0.14, z],
                [m * (x + out), -0.158, z + 0.075],
                [0., -0.014, 0.008],
                0.05,
                size,
            );
        }
        // Fine lines of gold in the point of the arch.
        let curl = [
            [m * 0.4, -0.135, 1.52, 0.008],
            [m * 0.26, -0.14, 1.53, 0.0075],
            [m * 0.13, -0.142, 1.6, 0.007],
            [m * 0.075, -0.142, 1.69, 0.0065],
            [m * 0.13, -0.142, 1.73, 0.006],
            [m * 0.165, -0.142, 1.68, 0.005],
        ];
        s += &tube(&metal, &smooth(&curl, g.q.pick(1, 1, 3)), g.q.pick(4, 4, 8));
    }
    // A bud of gold leaves closes the arch.
    let peak = 1.8;
    s += &blade(
        &metal,
        [0., -0.14, peak],
        [0., -0.145, h],
        [0., -0.012, 0.],
        0.06,
        size,
    );
    for m in [-1., 1.] {
        s += &blade(
            &metal,
            [0., -0.142, peak],
            [m * 0.07, -0.15, peak + 0.06],
            [0., -0.012, 0.01],
            0.04,
            size,
        );
    }
    s += &blade(
        &metal,
        [0., -0.142, peak + 0.02],
        [0., -0.155, peak - 0.1],
        [0., -0.014, 0.],
        0.05,
        size,
    );
    let mut bays = bays(0.42, -0.02, &levels, t, 1.56);
    bays[2].x = [-0.45, 0.45];
    bays[3].x = [-0.4, 0.4];
    s + &stock(
        g,
        &bays,
        &[
            ". urn8 . . books4 . bowls1 .",
            ". lean5 . . plant .",
            ". scrolls6 . flask8 . . books3 .",
            ". bowls2 . plant . .",
        ],
    )
}
/// Dwarven: stepped piers of stone with thick slabs in bronze edges, below a
/// crown of steps with a lit diamond.
fn dwarven_shelf(g: &mut Good) -> String {
    let [a, b, h] = SHELF;
    let [stone, metal, glow] = mats(g, ["Frame", "Metal", "Glow"]);
    let dark = tone(g, "ShelfDark", "Frame", 0.62, 2);
    let trim = tone(g, "ShelfTrim", "Frame", 1.45, 2);
    let levels = [0.16, 0.55, 0.93, 1.29];
    let t = 0.055;
    let c = g.q.pick(0., 0.009, 0.011);
    let crown = 1.6;
    let mut s = hewn(&stone, [-a, -b, 0.], [a, b, 0.1], c);
    s += &hewn(
        &trim,
        [-a + 0.02, -b + 0.012, 0.09],
        [a - 0.02, b - 0.01, 0.16],
        c,
    );
    // The crown in three steps.
    for (i, (x, z)) in [
        (a, [crown, crown + 0.08]),
        (0.43, [crown + 0.07, crown + 0.175]),
        (0.26, [crown + 0.165, h]),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 0.02 * i as f64;
        s += &hewn(
            if i == 1 { &trim } else { &stone },
            [-x, -b + y, z[0]],
            [x, b - y, z[1]],
            c,
        );
    }
    let post = 0.09;
    for m in [-1., 1.] {
        let mid = m * (a - 0.02 - 0.5 * post);
        let x = [mid - 0.5 * post, mid + 0.5 * post];
        s += &hewn(
            &stone,
            [x[0], -b + 0.02, 0.15],
            [x[1], b - 0.01, crown + 0.01],
            c,
        );
    }
    s += &block(
        &dark,
        [-a + 0.06, b - 0.045, 0.15],
        [a - 0.06, b - 0.015, crown + 0.01],
    );
    for z in &levels[1..] {
        s += &hewn(
            &trim,
            [-a + 0.09, -b + 0.026, z - t],
            [a - 0.09, b - 0.03, *z],
            g.q.pick(0., 0.006, 0.008),
        );
    }
    if g.q == Quality::Blockout {
        return s;
    }
    let q = g.q.pick(4, 5, 8);
    let inner = a - 0.02 - post;
    for m in [-1., 1.] {
        let mid = m * (a - 0.02 - 0.5 * post);
        // Feet and heads of the piers step outwards.
        for (z, w) in [
            ([0.15, 0.24], 0.07),
            ([0.235, 0.29], 0.058),
            ([1.49, 1.55], 0.058),
            ([1.54, 1.605], 0.07),
        ] {
            let x = [mid - w, mid + w].map(|x| x.clamp(-a + 0.004, a - 0.004));
            s += &hewn(
                &trim,
                [x[0], -b + 0.004 + 0.012 * (w - 0.07).abs() / 0.012, z[0]],
                [x[1], -b + 0.09, z[1]],
                if w > 0.06 { 0.008 } else { 0. },
            );
        }
        for z in &levels[1..] {
            // Bronze clamps hold the slabs to the piers.
            let z = [z - t - 0.012, z + 0.012];
            s += &hewn(
                &metal,
                [mid - 0.053, -b + 0.012, z[0]],
                [mid + 0.053, -b + 0.1, z[1]],
                0.006,
            );
            for d in g.q.pick(vec![], vec![0.], vec![-0.028, 0.028]) {
                s += &stud(
                    &metal,
                    [mid + d, -b + 0.012, 0.5 * (z[0] + z[1])],
                    FRONT,
                    0.011,
                    0.01,
                    q,
                );
            }
            // Stepped consoles below them.
            for (w, d) in [(0.09, [0.012, 0.045]), (0.045, [0.043, 0.085])] {
                let x = [m * inner, m * (inner - w)];
                s += &hewn(
                    &stone,
                    [x[0].min(x[1]) - 0.004, -b + 0.05, z[0] + 0.012 - d[1]],
                    [
                        x[0].max(x[1]) + 0.004,
                        b - 0.04,
                        z[0] + 0.012 - d[0] + 0.014,
                    ],
                    g.q.pick(0., 0., 0.006),
                );
            }
        }
        // A line of diamonds in the piers.
        for (i, z) in levels.windows(2).enumerate() {
            let p = [
                mid,
                0.5 * (z[0] + z[1]) - 0.02 + if i == 0 { 0.04 } else { 0. },
            ];
            s += &panel(
                &metal,
                &lozenge(p, [0.026, 0.07]),
                [-b + 0.012, -b + 0.03],
                g.q.pick(0., 0., 0.004),
            );
            s += &panel(
                &dark,
                &lozenge(p, [0.013, 0.04]),
                [-b + 0.0095, -b + 0.02],
                0.,
            );
        }
    }
    for z in &levels[1..] {
        s += &bar(
            &metal,
            [-inner - 0.002, -b + 0.0185, z - t + 0.012],
            [inner + 0.002, -b + 0.04, z - 0.012],
            0.004,
        );
        for i in 0..g.q.pick(0, 0, 7) {
            let x = 0.38 * (f64::from(i) / 3. - 1.);
            s += &stud(&metal, [x, -b + 0.019, z - 0.5 * t], FRONT, 0.008, 0.007, 8);
        }
    }
    // The crown: a diamond with an ember, angles and bronze steps.
    let mid = [0., crown + 0.155];
    let y = -b;
    s += &panel(
        &dark,
        &lozenge(mid, [0.115, 0.12]),
        [y - 0.0005 + 0.002, y + 0.06],
        0.006,
    );
    s += &ribbon(
        &metal,
        &lozenge(mid, [0.095, 0.1]),
        0.024,
        [-y - 0.02, -y],
        true,
        &wall(0.),
    );
    s += &panel(
        &glow,
        &lozenge(mid, [0.05, 0.054]),
        [y + 0.0012, y + 0.02],
        0.006,
    );
    for m in [-1., 1.] {
        for (k, mat) in [(0., &metal), (1., &dark)] {
            let x = 0.15 + 0.065 * k;
            let z = crown + 0.122;
            let line = [
                [m * (x + 0.03), z - 0.036],
                [m * x, z],
                [m * (x + 0.03), z + 0.036],
            ];
            s += &ribbon(mat, &line, 0.018, [-0.01, 0.009], false, &wall(y + 0.02));
        }
        let x = m * 0.5;
        s += &hewn(
            &metal,
            [x - 0.06, y + 0.002, crown + 0.012],
            [x + 0.06, y + 0.03, crown + 0.068],
            0.006,
        );
        for d in [-0.032, 0.032] {
            s += &stud(
                &metal,
                [x + d, y + 0.002, crown + 0.04],
                FRONT,
                0.01,
                0.0018,
                g.q.pick(4, 4, 8),
            );
        }
    }
    // The brackets take their part of the upper corners.
    let mut bays = bays(inner - 0.05, -0.006, &levels, t, crown);
    for bay in &mut bays {
        bay.room = bay.room.min(0.258);
    }
    s + &stock(
        g,
        &bays,
        &[
            ". ingots3 . . geode . . box .",
            ". . tablet . mugs3 . .",
            ". . books4 . ingots3 . .",
            ". . mugs1 . . tablet . .",
        ],
    )
}
/// Desert: a cabinet of arches with glazed tiles behind, stepped merlons and
/// balls of brass on top.
fn desert_shelf(g: &mut Good) -> String {
    let [a, b, h] = SHELF;
    let [wood, board, white, metal] = mats(g, ["Wood", "Board", "Frame", "Metal"]);
    let levels = [0.15, 0.54, 0.92, 1.3];
    let t = 0.03;
    let top = 1.7;
    let x0 = a - 0.055;
    let mut s = String::new();
    s += &hewn(
        &board,
        [-a, -b, 0.045],
        [a, b, 0.12],
        g.q.pick(0., 0.01, 0.01),
    );
    s += &hewn(
        &board,
        [-a, -b, top - 0.02],
        [a, b, top + 0.035],
        g.q.pick(0., 0.01, 0.01),
    );
    let side = tone(g, "ShelfSide", "Board", 1., 2);
    for m in [-1., 1.] {
        s += &bar(
            &side,
            [m * (x0 + 0.017) - 0.017, -b + 0.02, 0.11],
            [m * (x0 + 0.017) + 0.017, b - 0.01, top],
            0.004,
        );
    }
    for z in levels {
        s += &bar(
            &board,
            [-x0 - 0.002, -b + 0.034, z - t],
            [x0 + 0.002, b - 0.02, z],
            0.003,
        );
    }
    if g.q == Quality::Blockout {
        s += &block(&wood, [-x0, b - 0.03, 0.1], [x0, b - 0.012, top]);
        s += &block(
            &white,
            [-0.4, -b + 0.02, top + 0.03],
            [0.4, -b + 0.05, h - 0.06],
        );
        return s + &block(&board, [-0.54, -0.16, 0.], [0.54, 0.16, 0.05]);
    }
    let blue = g.own(
        "ShelfTile",
        "2589ae detail=stone frequency=3 contrast=.3 bump=.012 rough=.24 smooth=40",
    );
    let q = g.q.pick(4, 5, 8);
    // Turned feet.
    for x in [-0.53, 0.53] {
        for y in [-0.14, 0.14] {
            let foot = [
                [0.04, 0., 0.],
                [0.05, 0.018, 0.],
                [0.042, 0.038, 0.],
                [0.034, 0.05, 0.],
            ];
            s += &vessel(&wood, [x, y, 0.], &foot, g.q.pick(4, 7, 14), 0, 0.);
        }
    }
    // Tiles behind: white and blue diamonds in every bay.
    s += &block(&blue, [-x0, b - 0.03, 0.1], [x0, b - 0.012, top]);
    let next = [levels[1] - t, levels[2] - t, levels[3] - t, top - 0.02];
    for (z, end) in levels.into_iter().zip(next) {
        let n = g.q.pick(4, 4, 5);
        let step = 2. * x0 / f64::from(n);
        let mid = 0.5 * (z + end);
        for i in 0..n {
            let x = -x0 + step * (f64::from(i) + 0.5);
            let half = [0.5 * step, 0.5 * (end - z)];
            s += &ribbon(
                &white,
                &lozenge([x, mid], [half[0] - 0.008, half[1] - 0.008]),
                0.012,
                [-0.004, 0.003],
                true,
                &wall(b - 0.03),
            );
            if g.q == Quality::Hero {
                s += &panel(
                    &white,
                    &lozenge([x, mid], [0.3 * half[0], 0.3 * half[1]]),
                    [b - 0.0325, b - 0.028],
                    0.,
                );
            }
        }
    }
    // Two arches per bay on a slender column.
    let steps = g.q.pick(2, 3, 8);
    let y = [-b + 0.022, -b + 0.044];
    for (z, end) in levels.into_iter().zip(next) {
        let column = [
            [0.022, z - 0.001, 0.],
            [0.022, z + 0.012, 0.],
            [0.011, z + 0.028, 0.],
            [0.01, end - 0.128, 0.],
            [0.021, end - 0.095, 0.],
        ];
        s += &vessel(
            &white,
            [0., -b + 0.056, 0.],
            &column,
            g.q.pick(4, 5, 12),
            0,
            0.,
        );
        for m in [-1., 1.] {
            // Half of an arch is a fan from its upper corner.
            let w = 0.5 * x0 + 0.001;
            for n in [-1., 1.] {
                let corner = [m * w + n * w, end + 0.002];
                let mut line = vec![corner];
                for i in 0..=steps {
                    let t = f64::from(i) / f64::from(steps);
                    // An ogee: it swings back near its point.
                    let u = 1. - t;
                    let rise = (1. - u.powf(2.4)).powf(0.62) * 0.84 + 0.16 * t.powi(4);
                    line.push([m * w + n * (w - 0.012) * u, end - 0.1 + 0.092 * rise]);
                }
                line.push([m * w, end + 0.002]);
                line.insert(1, [m * w + n * w, end - 0.1]);
                if n < 0. {
                    line[1..].reverse();
                }
                s += &plate(&side, &line, y);
            }
            s += &stud(
                &metal,
                [m * w, y[0], end + 0.012],
                FRONT,
                0.014,
                0.012,
                2 * q,
            );
        }
        // Inlay along the edge of the board.
        s += &block(
            &white,
            [-x0, -b + 0.0315, z - 0.7 * t],
            [x0, -b + 0.04, z - 0.3 * t],
        );
    }
    for m in [-1., 1.] {
        let x = m * (x0 + 0.017);
        s += &block(
            &white,
            [x - 0.005, -b + 0.0178, 0.14],
            [x + 0.005, -b + 0.03, top - 0.04],
        );
        for z in &next[..3] {
            s += &panel(
                &metal,
                &lozenge([x, z + 0.015], [0.016, 0.03]),
                [-b + 0.013, -b + 0.03],
                g.q.pick(0., 0., 0.002),
            );
        }
    }
    // Stepped merlons with a star, balls of brass between them.
    let base = top + 0.034;
    s += &bar(
        &wood,
        [-a + 0.03, -b + 0.012, base - 0.002],
        [a - 0.03, -b + 0.05, base + 0.03],
        0.004,
    );
    let n = 5;
    let step = (2. * a - 0.06) / f64::from(n);
    for i in 0..n {
        let x = -a + 0.03 + step * (f64::from(i) + 0.5);
        let w = 0.5 * step - 0.012;
        for (k, z) in [
            (1., [0.028, 0.085]),
            (0.66, [0.083, 0.125]),
            (0.32, [0.123, 0.165]),
        ] {
            s += &bar(
                &white,
                [x - k * w, -b + 0.016, base + z[0]],
                [x + k * w, -b + 0.044, base + z[1]],
                g.q.pick(0., 0., 0.004),
            );
        }
        s += &panel(
            &blue,
            &lozenge([x, base + 0.078], [0.034, 0.038]),
            [-b + 0.0125, -b + 0.03],
            g.q.pick(0., 0., 0.002),
        );
        s += &stud(
            &metal,
            [x, -b + 0.013, base + 0.078],
            FRONT,
            0.011,
            0.008,
            2 * q,
        );
    }
    for m in [-1., 1.] {
        for y in [-b + 0.035, b - 0.04] {
            let ball = [
                [0.018, top + 0.033, 0.],
                [0.011, top + 0.048, 0.],
                [0.027, top + 0.07, 0.],
                [0.027, top + 0.09, 0.],
                [0.008, top + 0.112, 0.],
                [0.002, top + 0.15, 0.],
            ];
            let x = m * (a - 0.028);
            if y > 0. {
                s += &vessel(&metal, [x, y, 0.], &ball, g.q.pick(4, 6, 12), 0, 0.);
            }
        }
    }
    let bays = bays(0.52, 0.03, &levels, t, top - 0.03);
    s + &stock(
        g,
        &bays,
        &[
            ". jar . basket . . cloths3 .",
            ". roll . . bowls3 . flask8 .",
            ". books4 . . . scrolls6 .",
            ". jar7 . . lean4 .",
        ],
    )
}
/// Station: white shells on both sides, boards with a strip of light below
/// their dark lips and a housing with a screen on top.
fn station_shelf(g: &mut Good) -> String {
    let [a, b, h] = SHELF;
    let [shell, shade, dark, metal, glow] = mats(g, ["Wood", "Board", "Frame", "Metal", "Glow"]);
    let levels = [0.17, 0.57, 0.97, 1.36];
    let t = 0.05;
    let top = 1.72;
    let mut s = String::new();
    // Side shells: a section in plan with cut corners.
    let post = |mat: &str, [x0, x1]: Flat, [y0, y1]: Flat, z: Flat, c: f64, d: f64| {
        let ring = |z: f64, d: f64| {
            let line = [
                [x0, y0 + 0.3 * c],
                [x0 + 0.3 * c, y0],
                [x1 - c, y0],
                [x1, y0 + c],
                [x1, y1 - 0.5 * c],
                [x1 - 0.5 * c, y1],
                [x0 + 0.3 * c, y1],
                [x0, y1 - 0.3 * c],
            ];
            inset(&line, d)
                .iter()
                .map(|[x, y]| [*x, *y, z])
                .collect::<Vec<_>>()
        };
        if d > 0. {
            loft(
                mat,
                &[
                    ring(z[0], d),
                    ring(z[0] + d, 0.),
                    ring(z[1] - d, 0.),
                    ring(z[1], d),
                ],
            )
        } else {
            loft(mat, &[ring(z[0], 0.), ring(z[1], 0.)])
        }
    };
    let x = [a - 0.075, a];
    let edge = g.q.pick(0., 0.008, 0.008);
    let mut e = post(
        &dark,
        [x[0] + 0.012, x[1] - 0.012],
        [-b + 0.014, b - 0.004],
        [0.02, top + 0.02],
        0.03,
        0.,
    );
    // Three shells per side leave dark joints.
    for z in [[0.075, 0.545], [0.557, 1.345], [1.357, top + 0.02]] {
        e += &post(&shell, x, [-b, b], z, 0.035, edge);
    }
    e += &post(
        &dark,
        [x[0] - 0.01, x[1] - 0.004],
        [-b + 0.006, b - 0.002],
        [0., 0.068],
        0.03,
        0.,
    );
    s += &e;
    s += &e.lines().map(|l| mirror(l) + "\n").collect::<String>();
    s += &block(
        &dark,
        [-x[0] - 0.01, b - 0.04, 0.05],
        [x[0] + 0.01, b - 0.015, top + 0.01],
    );
    for z in levels {
        s += &bar(
            &shell,
            [-x[0] - 0.004, -b + 0.03, z - t],
            [x[0] + 0.004, b - 0.03, z - 0.004],
            0.005,
        );
        s += &bar(
            &dark,
            [-x[0] - 0.004, -b + 0.018, z - 0.024],
            [x[0] + 0.004, b - 0.034, z],
            0.004,
        );
    }
    // The housing.
    let hood = [
        [-b, top + 0.03],
        [-b + 0.02, top + 0.01],
        [b, top + 0.01],
        [b, h],
        [-b + 0.06, h],
        [-b, h - 0.06],
    ];
    s += &along(&shell, &hood, [-a, a], edge);
    if g.q == Quality::Blockout {
        return s;
    }
    let red = g.own(
        "ShelfAccent",
        "c4501c detail=plain edges=.3 dirt=.15 rough=.5 smooth=24",
    );
    let screen = g.own("ShelfScreen", "0b2a38 glow=.03,.16,.22 rough=.3");
    let y = -b;
    s += &panel(
        &dark,
        &tile([-0.4, 0.4], [top + 0.045, h - 0.07], 0.016),
        [y - 0.0005, y + 0.02],
        0.,
    );
    s += &panel(
        &screen,
        &tile([-0.38, -0.02], [top + 0.056, h - 0.081], 0.008),
        [y - 0.0015, y + 0.01],
        0.,
    );
    for (i, l) in [0.2, 0.12].into_iter().enumerate() {
        let z = top + 0.069 + 0.02 * i as f64;
        s += &block(
            &glow,
            [-0.365, y - 0.0022, z],
            [-0.365 + l, y + 0.006, z + 0.007],
        );
    }
    for i in 0..4 {
        let x = 0.06 + 0.055 * f64::from(i);
        let mat = [&red, &shade, &shade, &metal][i as usize];
        s += &panel(
            mat,
            &tile([x, x + 0.04], [top + 0.062, h - 0.087], 0.004),
            [y - 0.0035, y + 0.01],
            0.001,
        );
    }
    s += &block(
        &glow,
        [0.3, y - 0.002, top + 0.075],
        [0.37, y + 0.01, top + 0.085],
    );
    for z in &levels[1..] {
        // Light falls from below the lip.
        s += &bar(
            &glow,
            [-x[0] + 0.02, -b + 0.04, z - t - 0.004],
            [x[0] - 0.02, -b + 0.052, z - t + 0.004],
            0.,
        );
    }
    s += &bar(
        &glow,
        [-x[0] + 0.02, -b + 0.05, top + 0.006],
        [x[0] - 0.02, -b + 0.062, top + 0.014],
        0.,
    );
    // Panels behind the boards, with a groove down their middle.
    let next = [levels[1] - t, levels[2] - t, levels[3] - t, top];
    for (z, end) in levels.into_iter().zip(next) {
        for m in [-1., 1.] {
            let u = [m * 0.012, m * (x[0] - 0.012)];
            let u = [u[0].min(u[1]), u[0].max(u[1])];
            s += &panel(
                &shade,
                &tile(u, [z + 0.012, end - 0.012], 0.02),
                [b - 0.046, b - 0.036],
                g.q.pick(0., 0., 0.003),
            );
        }
    }
    for m in [-1., 1.] {
        // Marks and handles on the shells.
        let u = m * (a - 0.0425);
        s += &panel(
            &red,
            &tile([u - 0.014, u + 0.014], [1.25, 1.31], 0.),
            [y - 0.0008, y + 0.01],
            0.,
        );
        s += &panel(
            &dark,
            &tile([u - 0.016, u + 0.016], [0.86, 1.06], 0.006),
            [y - 0.0006, y + 0.012],
            0.,
        );
        s += &tube(
            &metal,
            &[
                [u, y + 0.006, 0.88, 0.006],
                [u, y - 0.004, 0.895, 0.006],
                [u, y - 0.004, 1.025, 0.006],
                [u, y + 0.006, 1.04, 0.006],
            ],
            g.q.pick(4, 5, 8),
        );
        s += &panel(
            &dark,
            &tile([u - 0.012, u + 0.012], [0.12, 0.19], 0.),
            [y - 0.0006, y + 0.01],
            0.,
        );
    }
    for (z, k) in [(levels[1], -0.3), (levels[2], 0.24), (levels[3], -0.12)] {
        s += &block(
            &red,
            [k - 0.04, -b + 0.0165, z - 0.018],
            [k + 0.04, -b + 0.022, z - 0.007],
        );
    }
    let bays = bays(0.505, -0.01, &levels, t + 0.004, top);
    s + &stock(
        g,
        &bays,
        &[
            ". case . . canister3 .",
            ". cells6 . . case .",
            ". canister2 . . cells4 . .",
            ". case . . canister2 .",
        ],
    )
}
/// Nordic: carved posts, boards that pass through them, and crossed gable
/// boards that end in the heads of beasts.
fn nordic_shelf(g: &mut Good) -> String {
    let [a, b, _] = SHELF;
    let [board, metal, frame] = mats(g, ["Board", "Metal", "Frame"]);
    let levels = [0.17, 0.52, 0.87, 1.2];
    let (t, w) = (0.034, 0.075);
    let top = 1.5;
    let px = 0.49;
    let mut s = String::new();
    let old = tone(g, "ShelfOld", "Board", 0.8, 0);
    for x in [-px, px] {
        for y in [-b + 0.5 * w, b - 0.5 * w] {
            s += &plank(
                g,
                &frame,
                [x - 0.5 * w, y - 0.5 * w, 0.],
                [x + 0.5 * w, y + 0.5 * w, top - t + 0.002],
                0.009,
            );
        }
    }
    for (i, z) in levels.into_iter().enumerate() {
        let mat = if i % 2 == 0 { &board } else { &old };
        s += &plank(
            g,
            mat,
            [-a + 0.02, -b + 0.014, z - t],
            [a - 0.02, b - 0.014, z],
            0.006,
        );
    }
    s += &plank(
        g,
        &board,
        [-a + 0.004, -b, top - t],
        [a - 0.004, b, top],
        0.008,
    );
    let field = [[-0.5, top - 0.004], [0.5, top - 0.004], [0., top + 0.27]];
    let y = -b + 0.05;
    let red = g.own(
        "ShelfRed",
        "77342a detail=wood contrast=.3 age=.3 rough=.88 smooth=40",
    );
    s += &plate(&red, &field, [y, y + 0.022]);
    let carve = g.own(
        "ShelfCarve",
        "b28a58 detail=wood contrast=.4 edges=.2 rough=.6 smooth=44",
    );
    // Crossed boards of the gable: one lies in front of the other.
    let slope = (0.27_f64).atan2(0.52);
    for (m, d) in [(-1., 0.), (1., 0.021)] {
        let y = [y - 0.032 + d, y - 0.01 + d];
        let (sn, c) = libm::sincos(slope);
        let end = [-m * 0.075, top + 0.02 + 0.27 / 0.52 * (0.52 + 0.075)];
        let foot = [m * 0.52, top + 0.02];
        let half = 0.032;
        let n = [m * sn * half, c * half];
        let line = [
            [foot[0] - n[0], (foot[1] - n[1]).max(top - 0.002)],
            [end[0] - n[0], end[1] - n[1]],
            [end[0] + n[0], end[1] + n[1]],
            [foot[0] + n[0], foot[1] + n[1]],
        ];
        s += &panel(
            &frame,
            &if m > 0. {
                line
            } else {
                [line[1], line[0], line[3], line[2]]
            },
            y,
            g.q.pick(0., 0.004, 0.004),
        );
        // Heads look outwards from the crossing.
        s += &beast(
            g.q,
            [&carve, &frame, &metal],
            [end[0] + m * 0.012, 0.5 * (y[0] + y[1]), end[1] - 0.02],
            [-m, 0.],
            0.058,
        );
    }
    if g.q == Quality::Blockout {
        return s;
    }
    // Three planks behind, one over the other.
    let aged = tone(g, "ShelfAged", "Wood", 0.8, 0);
    let plain = tone(g, "ShelfPlain", "Wood", 1., 0);
    for i in 0..7 {
        let z = 0.06 + 0.2 * f64::from(i);
        let ring = |x: f64| {
            vec![
                [x, b - 0.032, z - 0.014],
                [x, b - 0.014, z - 0.014],
                [x, b - 0.022, z + 0.2],
                [x, b - 0.034, z + 0.2],
            ]
        };
        let z1 = f64::from(i) * 0.004;
        s += &loft(
            if i % 2 == 0 { &plain } else { &aged },
            &[ring(-px + 0.02 - z1), ring(px - 0.02 + z1)],
        );
    }
    let q = g.q.pick(4, 5, 8);
    for m in [-1., 1.] {
        // A braid climbs the front of the posts.
        let x = m * px;
        s += &bar(
            &red,
            [x - 0.022, -b - 0.0005, 0.06],
            [x + 0.022, -b + 0.01, top - 0.07],
            0.,
        );
        for (i, z) in levels.windows(2).enumerate() {
            let z0 = z[0] + if i == 0 { 0.02 } else { 0.012 };
            let l = z[1] - t - 0.012 - z0;
            s += &braid(
                &carve,
                [l, 0., 0.0135],
                2.,
                g.q.pick(3, 4, 10),
                [0.0085, 0.003],
                false,
                &|u, v, o| [x + v, -b - 0.001 - 0.6 * o, z0 + u],
            );
        }
        // Wooden pins hold the boards at the posts.
        for z in levels {
            let pin = m * (px + 0.5 * w + 0.016);
            for y in [-b + 0.055, b - 0.055] {
                if y < 0. || g.q == Quality::Hero {
                    s += &tube(
                        &carve,
                        &[[pin, y, z - t - 0.028, 0.008], [pin, y, z + 0.026, 0.012]],
                        q,
                    );
                }
            }
            s += &hewn(
                &metal,
                [x - 0.5 * w - 0.002, -b + 0.0005, z - t - 0.004],
                [x + 0.5 * w + 0.002, -b + 0.05, z + 0.004],
                0.004,
            );
            s += &stud(
                &metal,
                [x, -b + 0.001, z - 0.5 * t],
                FRONT,
                0.0115,
                0.007,
                q,
            );
        }
        // Side rails.
        for z in [0.36, 1.03] {
            s += &bar(
                &frame,
                [x - 0.012, -b + w - 0.004, z - 0.03],
                [x + 0.012, b - w + 0.004, z + 0.03],
                0.005,
            );
        }
    }
    // A ring around a diamond in the gable, with a short braid on both sides.
    let mid = [0., top + 0.085];
    let n = g.q.pick(8, 14, 36);
    let ring: Vec<_> = (0..n)
        .map(|i| {
            let (s, c) = libm::sincos(TAU * f64::from(i) / f64::from(n));
            [mid[0] + 0.058 * c, mid[1] + 0.058 * s]
        })
        .collect();
    s += &ribbon(&carve, &ring, 0.013, [-0.004, 0.009], true, &wall(y));
    s += &ribbon(
        &carve,
        &lozenge(mid, [0.034, 0.034]),
        0.011,
        [-0.004, 0.007],
        true,
        &wall(y),
    );
    s += &stud(&metal, [mid[0], y, mid[1]], FRONT, 0.013, 0.012, 2 * q);
    for m in [-1., 1.] {
        s += &braid(
            &carve,
            [0.21, top + 0.043, 0.02],
            1.,
            g.q.pick(3, 5, 12),
            [0.012, 0.003],
            false,
            &|u, z, o| {
                let t = u / 0.21;
                [
                    m * (0.09 + u),
                    y - 0.004 - o,
                    top + 0.043 + (z - top - 0.043) * (1. - 0.45 * t) - 0.012 * t,
                ]
            },
        );
    }
    let bays = bays(0.44, -0.004, &levels, t, top - t);
    s + &stock(
        g,
        &bays,
        &[
            ". box . . cloths3 .",
            ". . horn . bowls3 .",
            ". shield . . mugs3 .",
            ". cloths2 . . crock .",
        ],
    )
}
/// Underworld: broken slabs between pillars of bone, thorns grow over the top
/// and cold light comes through the cracks behind.
fn dark_shelf(g: &mut Good) -> String {
    let [a, b, h] = SHELF;
    let [dark, slab, bone] = mats(g, ["Wood", "Board", "Frame"]);
    let levels = [0.15, 0.54, 0.92, 1.28];
    let t = 0.05;
    let top = 1.64;
    let mut s = String::new();
    // A slab with a chipped front edge.
    let steps = g.q.pick(2, 4, 9);
    let chipped = |g: &mut Good, x: f64, z: Flat, y: Flat, deep: f64| {
        let front: Vec<_> = (0..=steps)
            .map(|i| {
                let u = 2. * f64::from(i) / f64::from(steps) - 1.;
                let edge = i == 0 || i == steps;
                let k = if edge {
                    0.
                } else {
                    g.rng.between(-0.3, 0.3) / f64::from(steps)
                };
                (
                    x * (u + k),
                    if edge { 0. } else { g.rng.between(0., deep) },
                    g.rng.between(0.006, 0.022),
                )
            })
            .collect();
        // Rings run along X, so that every notch stays a simple shape.
        let rings: Vec<_> = front
            .iter()
            .map(|(x, d, k)| {
                vec![
                    [*x, y[1], z[0]],
                    [*x, y[1], z[1]],
                    [*x, y[0] + d, z[1]],
                    [*x, y[0] + d - 0.6 * k, 0.45 * z[1] + 0.55 * z[0]],
                    [*x, y[0] + d + k, z[0]],
                ]
            })
            .collect();
        loft(&slab, &rings)
    };
    s += &chipped(g, a - 0.004, [0., 0.102], [-b + 0.014, b], 0.02);
    for (i, z) in levels.into_iter().enumerate() {
        let x = a - 0.03 - 0.008 * f64::from(i as u8 % 2);
        s += &chipped(g, x, [z - t, z], [-b + 0.03, b - 0.014], 0.034);
    }
    s += &chipped(g, a - 0.004, [top, top + 0.06], [-b + 0.014, b], 0.03);
    if g.q == Quality::Blockout {
        s += &block(
            &dark,
            [-a + 0.03, b - 0.04, 0.07],
            [a - 0.03, b - 0.01, top + 0.01],
        );
        for m in [-1., 1.] {
            s += &block(
                &bone,
                [m * (a - 0.06) - 0.025, -b + 0.04, 0.07],
                [m * (a - 0.06) + 0.025, -b + 0.09, top + 0.01],
            );
            s += &format!(
                "  cone {dark} {} .05 .22 sides=4\n",
                show([m * 0.45, -0.05, top + 0.15])
            );
        }
        return s + &format!(
            "  cone {dark} {} .06 .23 sides=4\n",
            show([0., 0., h - 0.115])
        );
    }
    let glow = g.own("ShelfCold", "3fae7c glow=.05,.62,.3 rough=.5");
    s += &block(
        &glow,
        [-a + 0.05, b - 0.022, 0.07],
        [a - 0.05, b - 0.012, top + 0.01],
    );
    let back = splinters(
        g,
        [&dark, &slab],
        [-a + 0.035, a - 0.035],
        g.q.pick(4, 6, 9),
        [0.07, top + 0.01],
        [b - 0.05, b - 0.016],
    );
    s += &back;
    let (n, sides) = (g.q.pick(1, 1, 3), g.q.pick(4, 5, 10));
    // Splinters as sides, pillars of long bones in front of them.
    for m in [-1., 1.] {
        let x = m * (a - 0.034);
        let lean = m * g.rng.between(0.004, 0.012);
        let ring = |z: f64, y: Flat, d: f64| {
            vec![
                [x - 0.018 + d, y[0] + 0.01, z],
                [x + d, y[0], z],
                [x + 0.02 + d, y[0] + 0.02, z],
                [x + 0.02 + d, y[1], z],
                [x - 0.018 + d, y[1], z],
            ]
        };
        s += &loft(
            &dark,
            &[
                ring(0.07, [-0.06, b - 0.02], 0.),
                ring(0.62, [-0.1, b - 0.02], -lean),
                ring(1.1, [-0.045, b - 0.02], lean),
                ring(top + 0.01, [-0.11, b - 0.02], 0.),
            ],
        );
        let mut from = 0.07;
        let u = m * (a - 0.062);
        for (i, z) in levels.iter().skip(1).chain(&[top + t]).enumerate() {
            let end = z - t;
            let start = if i == 0 { from } else { from - 0.004 };
            // Two knuckles below and above a slender shaft.
            let (l, y) = (end + 0.006 - start, -b + 0.066);
            let bend = 0.008 * if i % 2 == 0 { m } else { -m };
            let line = [
                [u, y, start, 0.02],
                [u, y, start + 0.02, 0.03],
                [u + 0.3 * bend, y, start + 0.055, 0.0205],
                [u + bend, y, start + 0.12, 0.0145],
                [u + bend, y, start + l - 0.12, 0.0145],
                [u + 0.3 * bend, y, start + l - 0.055, 0.0205],
                [u, y, start + l - 0.02, 0.031],
                [u, y, start + l, 0.021],
            ];
            s += &tube(&bone, &smooth(&line, n), sides);
            from = *z;
        }
        // Ribs reach from the pillars below the boards.
        for z in levels.iter().skip(1).chain(&[top + t]) {
            let z = z - t;
            let rib = [
                [m * (a - 0.06), -b + 0.075, z - 0.13, 0.013],
                [m * (a - 0.085), -b + 0.07, z - 0.07, 0.0125],
                [m * (a - 0.145), -b + 0.066, z - 0.025, 0.0105],
                [m * (a - 0.24), -b + 0.064, z - 0.004, 0.003],
            ];
            s += &tube(&bone, &smooth(&rib, n), g.q.pick(4, 4, 8));
        }
    }
    // A crown of thorns, the highest in the middle.
    let base = top + 0.055;
    for (x, y, tall, r, lean) in [
        (-0.5, -0.05, 0.13, 0.034, -0.05),
        (-0.36, 0.04, 0.15, 0.036, -0.035),
        (-0.2, -0.02, 0.18, 0.042, -0.025),
        (0.02, 0.02, h - top - 0.055, 0.05, 0.008),
        (0.2, -0.04, 0.17, 0.04, 0.03),
        (0.35, 0.03, 0.14, 0.035, 0.03),
        (0.5, -0.04, 0.15, 0.036, 0.055),
    ] {
        let line = [
            [x, y, base - 0.01, r],
            [x + 0.25 * lean, y, base + 0.32 * tall, 0.62 * r],
            [x + 0.6 * lean, y - 0.004, base + 0.68 * tall, 0.33 * r],
            [x + lean, y - 0.01, base + tall, 0.0015],
        ];
        s += &tube(&dark, &smooth(&line, n), g.q.pick(3, 4, 6));
    }
    // A skull watches from the lintel.
    let size = 0.135;
    s += &skull(g.q, [&bone, &dark], [0., -b + 0.0585, top - 0.045], size);
    for m in [-1., 1.] {
        s += &format!(
            "  orb {glow} {} .006,.005,.006 sides={}\n",
            show([
                m * 0.165 * size,
                -b + 0.0585 - 0.4 * size,
                top - 0.045 + 0.47 * size
            ]),
            g.q.pick(4, 5, 8)
        );
    }
    let bays = bays(0.49, 0.006, &levels, t, top);
    s + &stock(
        g,
        &bays,
        &[
            ". . shards . . . box .",
            ". books4 . flask9 . . skull .",
            ". shards . pile3 . . . .",
            ". lean4 . . . flask7 . .",
        ],
    )
}
/// Half the width and depth of a chest, and its height.
const CHEST: Point = [0.5, 0.275, 0.6];

pub(super) fn chest(g: &mut Good) {
    let s = match g.style {
        "castle" => banded(g),
        "temple" => sarcophagus(g),
        "industrial" => locker(g),
        "timber" => framed(g),
        "elven" => shell(g),
        "dwarven" => hoard(g),
        "desert" => dowry(g),
        "station" => capsule(g),
        "nordic" => ship(g),
        "underworld" => coffin(g),
        _ => planks(g),
    };
    g.add(&s);
}
/// Boards of a chest along X in two tones, and along Y.
fn chest_boards(g: &mut Good, k: f64) -> [String; 3] {
    [
        g.mat("Board"),
        tone(g, "ChestAged", "Board", k, 0),
        tone(g, "ChestSide", "Board", 1., 1),
    ]
}
/// The same on both ends: `s` is made for the right one.
fn both_ends(s: &str) -> String {
    s.to_owned() + &with(s, "rot=0,0,180")
}
/// Stone: six boards, whose ends stand on the floor, hasp and rope.
fn planks(g: &mut Good) -> String {
    let [a, b, h] = CHEST;
    let [wood, metal, frame] = mats(g, ["Wood", "Metal", "Frame"]);
    let [board, aged, side] = chest_boards(g, 0.8);
    let lid = h - 0.045;
    if g.q == Quality::Blockout {
        return block(
            &board,
            [-a + 0.03, -b + 0.02, 0.09],
            [a - 0.03, b - 0.02, lid],
        ) + &block(
            &wood,
            [-a + 0.03, -b + 0.02, 0.],
            [-a + 0.07, b - 0.02, 0.1],
        ) + &block(&wood, [a - 0.07, -b + 0.02, 0.], [a - 0.03, b - 0.02, 0.1])
            + &block(&board, [-a, -b, lid], [a, b, h]);
    }
    let cut = 0.005;
    let mut s = String::new();
    // Front and back lie in rebates of the ends.
    for (y, k) in [([-b + 0.018, -b + 0.046], 0.), ([b - 0.046, b - 0.018], 1.)] {
        let z = 0.315 + 0.03 * k;
        s += &plank(
            g,
            &board,
            [-a + 0.045, y[0], 0.095],
            [a - 0.045, y[1], z - 0.002],
            cut,
        );
        s += &plank(
            g,
            &aged,
            [-a + 0.045, y[0], z + 0.002],
            [a - 0.045, y[1], lid + 0.002],
            cut,
        );
    }
    let mut e = String::new();
    let x = [a - 0.058, a - 0.024];
    for y in [[-b + 0.006, -0.002], [0.002, b - 0.006]] {
        e += &plank(g, &wood, [x[0], y[0], 0.12], [x[1], y[1], lid + 0.001], cut);
    }
    // A notch between the feet.
    for m in [-1., 1.] {
        let ring = |z: f64, y: f64| {
            let y = [m * (b - 0.006), m * y];
            vec![
                [x[0], y[0], z],
                [x[1], y[0], z],
                [x[1], y[1], z],
                [x[0], y[1], z],
            ]
        };
        e += &loft(
            &wood,
            &[ring(0., 0.15), ring(0.07, 0.115), ring(0.122, 0.01)],
        );
    }
    for z in [0.15, 0.27, 0.36, 0.5] {
        for y in [-b + 0.032, b - 0.032] {
            e += &stud(
                &metal,
                [x[1] - 0.001, y, z],
                RIGHT,
                0.008,
                0.007,
                g.q.pick(3, 4, 6),
            );
        }
    }
    // A cleat with a loop of rope.
    let rope = g.own(
        "ChestRope",
        "a58a5c detail=fabric frequency=30 contrast=.4 bump=.2 rough=.95 smooth=50",
    );
    e += &bar(
        &side,
        [a - 0.026, -0.12, 0.39],
        [a - 0.001, 0.12, 0.44],
        0.007,
    );
    let line = [
        [a - 0.012, -0.085, 0.4, 0.0105],
        [a - 0.01, -0.082, 0.35, 0.0105],
        [a - 0.012, -0.05, 0.3, 0.0105],
        [a - 0.012, 0.05, 0.3, 0.0105],
        [a - 0.01, 0.082, 0.35, 0.0105],
        [a - 0.012, 0.085, 0.4, 0.0105],
    ];
    e += &tube(&rope, &smooth(&line, g.q.pick(1, 1, 3)), g.q.pick(4, 5, 8));
    s += &both_ends(&e);
    s += &block(
        &board,
        [-a + 0.05, -b + 0.03, 0.1],
        [a - 0.05, b - 0.03, 0.12],
    );
    // The lid and the battens that keep it flat.
    s += &plank(
        g,
        &board,
        [-a, -b, lid + 0.006],
        [a, -0.043, h - 0.003],
        0.008,
    );
    s += &plank(
        g,
        &aged,
        [-a, -0.039, lid + 0.006],
        [a, b, h - 0.003],
        0.008,
    );
    for x in [-0.3, 0.3] {
        // Hinges behind reach over the lid and end in a spear.
        let y = b + 0.0005;
        let z = h - 0.004;
        s += &bar(
            &metal,
            [x - 0.022, y - 0.02, 0.4],
            [x + 0.022, y - 0.013, lid],
            0.002,
        );
        let line = [
            [x - 0.024, y - 0.004],
            [x - 0.017, 0.02],
            [x - 0.034, -0.02],
            [x, -0.09],
            [x + 0.034, -0.02],
            [x + 0.017, 0.02],
            [x + 0.024, y - 0.004],
        ];
        // The spear has a waist, so shaft and head are two plates.
        for part in [vec![0, 1, 5, 6], vec![2, 3, 4]] {
            let ring = |z: f64| part.iter().map(|i| [line[*i][0], line[*i][1], z]).collect();
            s += &loft(&metal, &[ring(z - 0.003), ring(z + 0.004)]);
        }
        s += &tube(
            &metal,
            &[
                [x - 0.03, y - 0.011, lid + 0.004, 0.0105],
                [x + 0.03, y - 0.011, lid + 0.004, 0.0105],
            ],
            g.q.pick(4, 6, 10),
        );
        for y in
            g.q.pick(vec![], vec![0.2, 0.06], vec![0.235, 0.15, 0.06, -0.03])
        {
            s += &stud(
                &metal,
                [x, y, z + 0.0035],
                UP,
                0.009,
                0.006,
                g.q.pick(4, 5, 8),
            );
        }
    }
    // Lock plate, hasp and a wooden peg through its eye.
    let y = -b + 0.018;
    s += &panel(
        &metal,
        &tile([-0.055, 0.055], [0.36, 0.475], 0.014),
        [y - 0.006, y + 0.005],
        0.002,
    );
    let line = [
        [-b - 0.0005, 0.42],
        [-b - 0.0005, h - 0.006],
        [-0.18, h - 0.003],
    ];
    s += &strap(&metal, &line, [-0.004, 0.002], [-0.021, 0.021]);
    s += &bar(
        &metal,
        [-0.026, y - 0.017, 0.4],
        [0.026, y - 0.004, 0.43],
        0.004,
    );
    s += &tube(
        &frame,
        &[[0., y - 0.014, 0.378, 0.005], [0., y - 0.014, 0.462, 0.009]],
        g.q.pick(4, 5, 8),
    );
    for (x, z) in [
        (-0.042, 0.373),
        (0.042, 0.373),
        (-0.042, 0.462),
        (0.042, 0.462),
    ] {
        s += &stud(
            &metal,
            [x, y - 0.006, z],
            FRONT,
            0.007,
            0.006,
            g.q.pick(3, 4, 6),
        );
    }
    s
}
/// Front, top and back of a round lid with a level strip in the middle.
fn dome([b, low]: Flat, h: f64, flat: f64, n: usize) -> Vec<Flat> {
    let half: Vec<Flat> = (0..=n)
        .map(|i| {
            let (s, c) = libm::sincos(0.5 * PI * i as f64 / n as f64);
            [-flat - (b - flat) * c, low + (h - low) * s]
        })
        .collect();
    let back = half.iter().rev().map(|[y, z]| [-y, *z]);
    half.iter().copied().chain(back).collect()
}
/// Castle: a round lid of staves below broad straps, with a heavy lock.
fn banded(g: &mut Good) -> String {
    let [a, _, h] = CHEST;
    let [metal, frame] = mats(g, ["Metal", "Frame"]);
    let [board, aged, side] = chest_boards(g, 0.76);
    let (b, low) = (0.262, 0.355);
    let n = g.q.pick(2, 3, 4);
    let arc = dome([b, low + 0.03], h - 0.008, 0.07, n);
    let mut full = vec![[-b, low]];
    full.extend(&arc);
    full.push([b, low]);
    if g.q == Quality::Blockout {
        return block(&board, [-a + 0.02, -b, 0.03], [a - 0.02, b, low])
            + &along(&board, &full, [-a + 0.02, a - 0.02], 0.)
            + &block(&frame, [-a, -0.275, 0.], [a, 0.275, 0.07]);
    }
    let cut = 0.005;
    let mut s = String::new();
    let x = [-a + 0.02, a - 0.02];
    // Body: boards on all sides, on a plinth.
    for m in [-1., 1.] {
        let y = if m < 0. {
            [-b, -b + 0.03]
        } else {
            [b - 0.03, b]
        };
        for (i, z) in [[0.05, 0.205], [0.209, low - 0.004]]
            .into_iter()
            .enumerate()
        {
            let mat = if (i == 0) == (m < 0.) { &board } else { &aged };
            s += &plank(g, mat, [x[0], y[0], z[0]], [x[1], y[1], z[1]], cut);
        }
        s += &plank(
            g,
            &frame,
            [-a, 0.275 * m - 0.0225 - 0.0225 * m, 0.],
            [a, 0.275 * m + 0.0225 - 0.0225 * m, 0.075],
            0.01,
        );
    }
    let mut e = plank(
        g,
        &side,
        [x[1] - 0.035, -b + 0.028, 0.05],
        [x[1] - 0.004, b - 0.028, 0.205],
        cut,
    );
    e += &plank(
        g,
        &side,
        [x[1] - 0.035, -b + 0.028, 0.209],
        [x[1] - 0.004, b - 0.028, low + 0.02],
        cut,
    );
    e += &bar(
        &frame,
        [a - 0.045, -0.23, 0.002],
        [a - 0.001, 0.23, 0.073],
        0.01,
    );
    // End of the lid: one board cut round.
    let inner: Vec<_> = beside(&full, -0.022).into_iter().rev().collect();
    e += &along(&side, &inner, [x[1] - 0.034, x[1] - 0.006], 0.);
    // Straps along the corners and across the end.
    e += &strap(&metal, &full, [-0.024, 0.006], [x[1] - 0.05, x[1] + 0.0065]);
    for m in [-1., 1.] {
        let y = m * (b - 0.025);
        e += &bar(
            &metal,
            [x[1] - 0.05, y - 0.031, 0.07],
            [x[1] + 0.006, y + 0.031, low - 0.012],
            0.003,
        );
        for z in
            g.q.pick(vec![], vec![0.11, 0.3], vec![0.1, 0.17, 0.24, 0.315])
        {
            e += &stud(
                &metal,
                [x[1] + 0.005, m * (b - 0.026), z],
                RIGHT,
                0.0125,
                0.01,
                g.q.pick(4, 5, 8),
            );
        }
    }
    // A drop handle between two eyes.
    let hx = x[1] + 0.006;
    for y in [-0.075, 0.075] {
        e += &hewn(
            &metal,
            [x[1] - 0.01, y - 0.02, 0.255],
            [hx + 0.004, y + 0.02, 0.305],
            0.004,
        );
    }
    let line = [
        [hx + 0.004, -0.075, 0.285, 0.008],
        [hx + 0.004, -0.078, 0.215, 0.008],
        [hx + 0.004, -0.045, 0.19, 0.0095],
        [hx + 0.004, 0.045, 0.19, 0.0095],
        [hx + 0.004, 0.078, 0.215, 0.008],
        [hx + 0.004, 0.075, 0.285, 0.008],
    ];
    e += &tube(&metal, &smooth(&line, g.q.pick(1, 1, 3)), g.q.pick(4, 5, 8));
    s += &both_ends(&e);
    s += &block(
        &board,
        [x[0] + 0.03, -b + 0.02, 0.05],
        [x[1] - 0.03, b - 0.02, 0.065],
    );
    // Staves of the lid, each between two points of the arc.
    let outer = &full;
    let deep = beside(&full, -0.022);
    for i in 0..outer.len() - 1 {
        let (p, q, u, v) = (outer[i], outer[i + 1], deep[i + 1], deep[i]);
        let mix = |a: Flat, b: Flat, t: f64| [0, 1].map(|k| a[k] + (b[k] - a[k]) * t);
        let l = (q[0] - p[0]).hypot(q[1] - p[1]);
        let k = 0.0035 / l;
        // The joints open outwards.
        let ring = [
            v,
            u,
            mix(q, u, 0.25),
            mix(q, p, k),
            mix(p, q, k),
            mix(p, v, 0.25),
        ];
        let mat = if i % 3 == 1 { &aged } else { &board };
        s += &along(mat, &ring, [x[0] + 0.03, x[1] - 0.03], 0.);
    }
    // Two broad straps with rivets, over the lid and down the body.
    for x in [-0.2, 0.2] {
        let w = 0.032;
        s += &strap(&metal, &full, [-0.004, 0.007], [x - w, x + w]);
        for m in [-1., 1.] {
            let y = if m < 0. {
                [-b - 0.007, -b + 0.004]
            } else {
                [b - 0.004, b + 0.007]
            };
            s += &bar(
                &metal,
                [x - w, y[0], 0.07],
                [x + w, y[1], low - 0.012],
                0.003,
            );
        }
        for z in
            g.q.pick(vec![], vec![0.13, 0.28], vec![0.11, 0.18, 0.25, 0.32])
        {
            for d in g.q.pick(vec![0.], vec![0.], vec![-0.017, 0.017]) {
                s += &stud(
                    &metal,
                    [x + d, -b - 0.006, z],
                    FRONT,
                    0.0095,
                    0.01,
                    g.q.pick(4, 5, 8),
                );
            }
        }
        // Rivets follow the curve of the lid in front.
        for i in 1..=n {
            let (p, q) = (full[i], full[i + 1]);
            let mid = [0.5 * (p[0] + q[0]), 0.5 * (p[1] + q[1])];
            let tilt = (q[0] - p[0]).atan2(q[1] - p[1]).to_degrees();
            let l = (q[0] - p[0]).hypot(q[1] - p[1]);
            let out = 0.0085;
            s += &format!(
                "  cone {metal} {} .0095 .008 sides={} angle={},0,0\n",
                show([
                    x,
                    mid[0] - out * (q[1] - p[1]) / l,
                    mid[1] + out * (q[0] - p[0]) / l
                ]),
                g.q.pick(4, 5, 8),
                neat(90. - tilt)
            );
        }
        // Barrels of the hinges.
        let line = [
            [x - 0.045, b + 0.004, low - 0.004, 0.0085],
            [x + 0.045, b + 0.004, low - 0.004, 0.0085],
        ];
        s += &tube(&metal, &line, g.q.pick(4, 6, 10));
    }
    // Rims of iron where the lid meets the body.
    for y in [-b - 0.004, b - 0.004] {
        s += &bar(
            &metal,
            [x[0] + 0.05, y, low + 0.001],
            [x[1] - 0.05, y + 0.008, low + 0.03],
            0.002,
        );
    }
    // Lock plate like a shield, with a keyhole, hasp and padlock.
    let y = -b - 0.007;
    let shield = [
        [0., 0.185],
        [0.055, 0.225],
        [0.068, 0.275],
        [0.068, 0.345],
        [-0.068, 0.345],
        [-0.068, 0.275],
        [-0.055, 0.225],
    ];
    s += &panel(&metal, &shield, [y - 0.003, -b + 0.004], 0.003);
    s += &panel(
        &metal,
        &tile([-0.024, 0.024], [0.3, 0.44], 0.01),
        [y - 0.0105, y + 0.012],
        0.003,
    );
    s += &link(
        &metal,
        [0., y - 0.01, 0.335],
        [0.021, 0.005, 0.],
        g.q.pick(6, 8, 16),
        g.q.pick(4, 4, 7),
    );
    s += &hewn(
        &metal,
        [-0.032, y - 0.02 + 0.004, 0.237],
        [0.032, y + 0.001, 0.3],
        0.006,
    );
    let dark = g.own("ChestDark", "131211 rough=.9");
    s += &block(&dark, [-0.004, y - 0.0168, 0.25], [0.004, y - 0.01, 0.275]);
    for (x, z) in [
        (-0.055, 0.33),
        (0.055, 0.33),
        (-0.054, 0.245),
        (0.054, 0.245),
    ] {
        s += &stud(
            &metal,
            [x, y - 0.003, z],
            FRONT,
            0.008,
            0.008,
            g.q.pick(4, 5, 8),
        );
    }
    s
}
/// Temple: a marble sarcophagus with waved flutes on bronze paws, its lid is
/// a roof with a level ridge.
fn sarcophagus(g: &mut Good) -> String {
    let [a, b, h] = CHEST;
    let [stone, metal] = mats(g, ["Frame", "Metal"]);
    let long = |mat: &str, levels: &[Point]| {
        let rings: Vec<_> = levels
            .iter()
            .map(|&[x, y, z]| vec![[-x, -y, z], [x, -y, z], [x, y, z], [-x, y, z]])
            .collect();
        loft(mat, &rings)
    };
    // Foot, body and cornice are one block of stone.
    let mut s = long(
        &stone,
        &[
            [a - 0.02, b - 0.02, 0.055],
            [a - 0.005, b - 0.005, 0.063],
            [a - 0.005, b - 0.005, 0.09],
            [a - 0.034, b - 0.034, 0.112],
            [a - 0.034, b - 0.034, 0.385],
            [a - 0.018, b - 0.018, 0.4],
            [a - 0.018, b - 0.018, 0.42],
        ],
    );
    let roof = [
        [-b, 0.417],
        [b, 0.417],
        [b, 0.452],
        [b - 0.012, 0.464],
        [0.075, h - 0.006],
        [-0.075, h - 0.006],
        [-b + 0.012, 0.464],
        [-b, 0.452],
    ];
    s += &along(&stone, &roof, [-a, a], g.q.pick(0., 0., 0.004));
    // Paws of bronze.
    let paw = |x: f64, y: f64, out: f64| {
        let q = g.q.pick(4, 6, 10);
        let mut t = tube(
            &metal,
            &[
                [x, y - 0.02 * out, 0.07, 0.03],
                [x, y + 0.012 * out, 0.045, 0.032],
                [x, y + 0.008 * out, 0.012, 0.022],
            ],
            q,
        );
        if g.q != Quality::Blockout {
            for d in [-0.024, 0., 0.024] {
                let y = y + out * (0.034 - 0.25 * f64::abs(d));
                t += &format!(
                    "  orb {metal} {} .014,.02,.014 sides={}\n",
                    show([x + d, y, 0.014]),
                    g.q.pick(4, 4, 8)
                );
            }
        }
        t
    };
    for x in [-0.43, 0.43] {
        for m in [-1., 1.] {
            s += &paw(x, m * 0.212, m);
        }
    }
    if g.q == Quality::Blockout {
        return s;
    }
    let y = -b + 0.034;
    // Flutes that swing like water to both sides of the middle.
    let n = g.q.pick(0, 7, 12);
    let steps = g.q.pick(3, 4, 9);
    for face in 0..g.q.pick(1, 1, 2) {
        let mut f = String::new();
        for m in [-1., 1.] {
            for i in 0..n {
                let x0 = 0.135 + 0.27 * (f64::from(i) + 0.5) / f64::from(n);
                let line: Vec<_> = (0..=steps)
                    .map(|k| {
                        let t = f64::from(k) / f64::from(steps);
                        [m * (x0 + 0.021 * libm::sin(TAU * t)), 0.133 + 0.232 * t]
                    })
                    .collect();
                let w = 0.27 / f64::from(n) * 0.56;
                f += &ribbon(&stone, &line, w, [-0.004, 0.009], false, &wall(y));
            }
            // Pilasters at the corners.
            f += &bar(
                &stone,
                [m * 0.446 - 0.026, y - 0.012, 0.11],
                [m * 0.446 + 0.026, y + 0.01, 0.388],
                0.006,
            );
            f += &hewn(
                &metal,
                [m * 0.446 - 0.03, y - 0.017, 0.356],
                [m * 0.446 + 0.03, y + 0.01, 0.378],
                0.004,
            );
        }
        for z in [0.122, 0.375] {
            f += &bar(
                &stone,
                [-0.42, y - 0.007, z - 0.009],
                [0.42, y + 0.005, z + 0.009],
                0.003,
            );
        }
        s += &if face == 0 {
            f
        } else {
            with(&f, "rot=0,0,180")
        };
    }
    // A bronze wreath around a head of the sun is the lock.
    let mid = [0., y, 0.25];
    let q = g.q.pick(2, 2, 6);
    s += &boss(
        &metal,
        mid,
        &[
            [0.03, -0.006, 0.],
            [0.108, -0.006, 0.],
            [0.108, 0.008, 0.],
            [0.1, 0.014, 0.],
            [0.03, 0.012, 0.],
        ],
        g.q.pick(8, 14, 40),
        0,
    );
    s += &boss(
        &stone,
        mid,
        &[
            [0.03, 0.002, 0.],
            [0.09, 0.002, 0.],
            [0.088, 0.017, 0.],
            [0.03, 0.017, 0.],
        ],
        g.q.pick(8, 14, 32),
        0,
    );
    s += &boss(
        &metal,
        mid,
        &[
            [0.02, 0.01, 0.],
            [0.084, 0.01, 0.42],
            [0.08, 0.021, 0.42],
            [0.05, 0.027, 0.2],
            [0.02, 0.026, 0.],
        ],
        12 * q,
        12,
    );
    s += &boss(
        &metal,
        mid,
        &[
            [0.02, 0.012, 0.],
            [0.043, 0.02, 0.],
            [0.036, 0.034, 0.],
            [0.018, 0.041, 0.],
        ],
        g.q.pick(6, 10, 24),
        0,
    );
    // The lid: ribs of the roof, a ridge and ornaments at the corners.
    let slope = |t: f64, out: f64| {
        let (y0, z0, y1, z1) = (-b + 0.012, 0.464, -0.075, h - 0.006);
        let l = (y1 - y0).hypot(z1 - z0);
        let n = [-(z1 - z0) / l, (y1 - y0) / l];
        [
            y0 + (y1 - y0) * t + n[0] * out,
            z0 + (z1 - z0) * t + n[1] * out,
        ]
    };
    let count = g.q.pick(3, 7, 11);
    let mut f = String::new();
    for i in 0..count {
        let x = -0.44 + 0.88 * f64::from(i) / f64::from(count - 1);
        let ring = |t: f64| {
            [
                [-0.017, -0.003],
                [-0.011, 0.012],
                [0.011, 0.012],
                [0.017, -0.003],
            ]
            .map(|[u, o]| {
                let [y, z] = slope(t, o);
                [x + u, y, z]
            })
            .to_vec()
        };
        f += &loft(&stone, &[ring(0.01), ring(0.985)]);
    }
    s += &f;
    s += &with(&f, "rot=0,0,180");
    s += &bar(
        &metal,
        [-a + 0.012, -0.071, h - 0.012],
        [a - 0.012, 0.071, h],
        0.004,
    );
    for (x, turn) in [
        (-1., ""),
        (1., ""),
        (-1., "rot=0,0,180"),
        (1., "rot=0,0,180"),
    ] {
        // A palmette of three leaves.
        let mut t = String::new();
        for (d, z) in [(-0.034, 0.05), (0., 0.066), (0.034, 0.05)] {
            t += &blade(
                &metal,
                [x * 0.462, -b + 0.018, 0.452],
                [x * 0.462 + d, -b + 0.012, 0.456 + z],
                [0., -0.008, 0.],
                0.03,
                g.q.pick(2, 2, 5),
            );
        }
        s += &if turn.is_empty() { t } else { with(&t, turn) };
    }
    // Rings to carry it, and a round boss in the gable.
    let e = with(
        &(boss(
            &metal,
            [0., -a + 0.034, 0.29],
            &[
                [0.012, -0.005, 0.],
                [0.036, -0.005, 0.],
                [0.034, 0.008, 0.],
                [0.012, 0.014, 0.],
            ],
            g.q.pick(6, 8, 20),
            0,
        ) + &link(
            &metal,
            [0., -a + 0.02, 0.292],
            [0.052, 0.008, 0.006],
            g.q.pick(8, 8, 24),
            g.q.pick(4, 4, 8),
        ) + &boss(
            &metal,
            [0., -a, 0.505],
            &[
                [0.01, -0.004, 0.],
                [0.032, -0.004, -0.2],
                [0.028, 0.005, -0.2],
                [0.01, 0.005, 0.],
            ],
            8 * q,
            8,
        )),
        "rot=0,0,90",
    );
    s + &e + &e.replace("rot=0,0,90", "rot=0,0,-90")
}
/// Industrial: a steel trunk with pressed beads, worn slats and clasps.
fn locker(g: &mut Good) -> String {
    let [a, b, h] = CHEST;
    let [frame, metal, board] = mats(g, ["Frame", "Metal", "Board"]);
    let (x, y, lid) = (a - 0.016, b - 0.014, 0.44);
    if g.q == Quality::Blockout {
        return block(&frame, [-x, -y, 0.03], [x, y, h - 0.012])
            + &block(&board, [-0.44, -b, 0.], [0.44, b, 0.04]);
    }
    let aged = tone(g, "ChestAged", "Board", 0.8, 0);
    let mark = g.own(
        "ChestMark",
        "cf9327 detail=plain edges=.5 rust=.25 rough=.58 smooth=24",
    );
    let dark = tone(g, "ChestDark", "Frame", 0.72, 2);
    // Upright edges are rounded by a wide cut.
    let long = |mat: &str, c: f64, levels: &[Flat]| {
        let rings: Vec<_> = levels
            .iter()
            .map(|&[o, z]| {
                let (x, y, k) = (x + o, y + o, c + 0.4 * o);
                [
                    [k - x, -y],
                    [x - k, -y],
                    [x, k - y],
                    [x, y - k],
                    [x - k, y],
                    [k - x, y],
                    [-x, y - k],
                    [-x, k - y],
                ]
                .map(|[x, y]| [x, y, z])
                .to_vec()
            })
            .collect();
        loft(mat, &rings)
    };
    // Beads run around the body, and one around the lid.
    let mut body = vec![[-0.008, 0.035], [0., 0.043]];
    for z in [0.155, 0.285] {
        body.extend([
            [0., z - 0.02],
            [0.007, z - 0.011],
            [0.007, z + 0.011],
            [0., z + 0.02],
        ]);
    }
    body.push([0., lid - 0.008]);
    let mut s = long(&frame, 0.02, &body);
    s += &long(&dark, 0.02, &[[-0.006, lid - 0.01], [-0.006, lid + 0.01]]);
    s += &long(
        &frame,
        0.02,
        &[
            [0.003, lid + 0.003],
            [0.003, h - 0.034],
            [-0.004, h - 0.021],
            [-0.02, h - 0.014],
        ],
    );
    for z in [[lid - 0.026, lid - 0.004], [lid + 0.002, lid + 0.022]] {
        s += &long(
            &metal,
            0.021,
            &[
                [0.002, z[0]],
                [0.006, z[0] + 0.003],
                [0.006, z[1] - 0.003],
                [0.002, z[1]],
            ],
        );
    }
    // Slats on the lid, runners below.
    for (i, y) in [-0.2, -0.0665, 0.0665, 0.2].into_iter().enumerate() {
        let mat = if i == 1 { &aged } else { &board };
        s += &plank(
            g,
            mat,
            [-0.43, y - 0.038, h - 0.018],
            [0.43, y + 0.038, h - 0.001],
            0.005,
        );
        for x in g.q.pick(vec![], vec![-0.4, 0.4], vec![-0.4, 0., 0.4]) {
            s += &stud(
                &metal,
                [x, y, h - 0.002],
                UP,
                0.01,
                0.006,
                g.q.pick(4, 5, 8),
            );
        }
    }
    for y in [-0.18, 0.18] {
        s += &bar(&aged, [-0.45, y - 0.04, 0.], [0.45, y + 0.04, 0.04], 0.008);
    }
    // Caps on all eight corners.
    for (z, up) in [(0.033, 1.), (h - 0.012, -1.)] {
        for k in 0..4 {
            let (mx, my) = ([-1., 1., 1., -1.][k], [-1., -1., 1., 1.][k]);
            let ring = |r: f64, z: f64| {
                let p = |u: f64, v: f64| [mx * (x + 0.009 - u), my * (y + 0.009 - v), z];
                vec![
                    p(0., r),
                    p(0., 0.026),
                    p(0.026, 0.),
                    p(r, 0.),
                    p(r, 0.03),
                    p(0.03, r),
                ]
            };
            s += &loft(
                &metal,
                &[
                    ring(0.07, z),
                    ring(0.085, z + 0.012 * up),
                    ring(0.05, z + 0.07 * up),
                ],
            );
        }
    }
    // Clasps, and a hasp with a padlock between them.
    let f = -y - 0.003;
    for x in [-0.27, 0.27] {
        s += &soft(
            g.q,
            &metal,
            [x - 0.032, f - 0.008, lid - 0.075],
            [x + 0.032, f + 0.006, lid + 0.045],
            0.004,
        );
        s += &soft(
            g.q,
            &metal,
            [x - 0.021, f - 0.016, lid - 0.06],
            [x + 0.021, f - 0.004, lid + 0.02],
            0.005,
        );
        s += &tube(
            &metal,
            &[
                [x - 0.036, f - 0.008, lid + 0.028, 0.0065],
                [x + 0.036, f - 0.008, lid + 0.028, 0.0065],
            ],
            g.q.pick(4, 6, 8),
        );
    }
    s += &panel(
        &metal,
        &tile([-0.03, 0.03], [lid - 0.07, lid + 0.06], 0.01),
        [f - 0.0065, f + 0.006],
        0.002,
    );
    s += &link(
        &metal,
        [0., f - 0.01, lid - 0.018],
        [0.018, 0.0045, 0.],
        g.q.pick(6, 8, 16),
        g.q.pick(4, 4, 7),
    );
    let brass = g.own(
        "ChestBrass",
        "b98d3c detail=metal rough=.4 metal=.45 smooth=30",
    );
    s += &soft(
        g.q,
        &brass,
        [-0.027, f - 0.0165, lid - 0.098],
        [0.027, f + 0.001, lid - 0.046],
        0.005,
    );
    // Stencil and type plate.
    s += &panel(
        &mark,
        &tile([-0.43, -0.34], [0.19, 0.25], 0.),
        [f - 0.0005, f + 0.006],
        0.,
    );
    for i in 0..3 {
        let x = -0.422 + 0.028 * f64::from(i);
        s += &plate(
            &dark,
            &[
                [x, 0.197],
                [x + 0.013, 0.197],
                [x + 0.026, 0.243],
                [x + 0.013, 0.243],
            ],
            [f - 0.0015, f + 0.005],
        );
    }
    s += &panel(
        &metal,
        &tile([0.33, 0.43], [0.195, 0.245], 0.006),
        [f - 0.002, f + 0.006],
        0.001,
    );
    // Grips at the ends, hinges behind.
    let mut e = panel(
        &metal,
        &tile([-0.085, 0.085], [0.32, 0.385], 0.015),
        [-x - 0.007, -x + 0.006],
        0.003,
    );
    let grip = [
        [-0.06, -x - 0.006, 0.355, 0.007],
        [-0.06, -x - 0.009, 0.262, 0.007],
        [0.06, -x - 0.009, 0.262, 0.007],
        [0.06, -x - 0.006, 0.355, 0.007],
    ];
    e += &tube(&metal, &grip, g.q.pick(4, 6, 10));
    s += &with(&e, "rot=0,0,90");
    s += &with(&e, "rot=0,0,-90");
    for x in [-0.28, 0.28] {
        s += &soft(
            g.q,
            &metal,
            [x - 0.05, y - 0.004, lid - 0.05],
            [x + 0.05, y + 0.009, lid + 0.05],
            0.003,
        );
        s += &tube(
            &metal,
            &[
                [x - 0.052, y + 0.007, lid, 0.007],
                [x + 0.052, y + 0.007, lid, 0.007],
            ],
            g.q.pick(4, 6, 10),
        );
    }
    s
}
/// Timber: posts and rails with wedged tenons around raised panels.
fn framed(g: &mut Good) -> String {
    let [a, b, h] = CHEST;
    let [wood, frame] = mats(g, ["Wood", "Frame"]);
    let [board, aged, side] = chest_boards(g, 0.84);
    let (px, py, w) = (a - 0.075, b - 0.055, 0.075);
    let lid = h - 0.045;
    if g.q == Quality::Blockout {
        return block(&board, [-px, -py - 0.02, 0.08], [px, py + 0.02, lid])
            + &block(&frame, [-a, -b, lid], [a, b, h])
            + &[-1., 1.]
                .map(|m| {
                    block(
                        &wood,
                        [m * px - 0.04, -b + 0.01, 0.],
                        [m * px + 0.04, -b + 0.085, lid],
                    ) + &block(
                        &wood,
                        [m * px - 0.04, b - 0.085, 0.],
                        [m * px + 0.04, b - 0.01, lid],
                    )
                })
                .concat();
    }
    let cut = 0.007;
    let mut s = String::new();
    for x in [-px, px] {
        for y in [-py, py] {
            s += &plank(
                g,
                &wood,
                [x - 0.5 * w, y - 0.5 * w, 0.],
                [x + 0.5 * w, y + 0.5 * w, lid + 0.001],
                cut,
            );
        }
    }
    let rails = [[0.085, 0.16], [lid - 0.075, lid - 0.004]];
    let dark = tone(g, "ChestDark", "Board", 0.6, 0);
    // Long rails run through the posts, wedges hold them.
    for m in [-1., 1.] {
        for z in rails {
            let y = m * (py + 0.004);
            s += &plank(
                g,
                &aged,
                [-px + 0.5 * w - 0.005, y - 0.02, z[0]],
                [px - 0.5 * w + 0.005, y + 0.02, z[1]],
                cut,
            );
        }
        // Two raised panels and a post between them.
        let y = m * (py + 0.002);
        s += &bar(
            &wood,
            [-0.032, y - 0.02, rails[0][1] - 0.004],
            [0.032, y + 0.02, rails[1][0] + 0.004],
            cut,
        );
        for x in [
            [-px + 0.5 * w - 0.004, -0.028],
            [0.028, px - 0.5 * w + 0.004],
        ] {
            let z = [rails[0][1] - 0.004, rails[1][0] + 0.004];
            let k = 0.034;
            let ring = |d: f64, y: f64| {
                [
                    [x[0] + d, z[0] + d],
                    [x[1] - d, z[0] + d],
                    [x[1] - d, z[1] - d],
                    [x[0] + d, z[1] - d],
                ]
                .map(|[u, v]| [u, y, v])
                .to_vec()
            };
            let f = |d: f64| m * (py - 0.012 + d);
            s += &loft(
                &board,
                &[
                    ring(0., f(-0.012)),
                    ring(0., f(0.004)),
                    ring(k, f(0.02)),
                    ring(k + 0.003, f(0.0245)),
                ],
            );
        }
    }
    // Ends: rails with tenons that come out of the posts.
    let mut e = String::new();
    for z in &rails {
        let x = px + 0.004;
        e += &plank(
            g,
            &side,
            [x - 0.02, -py + 0.5 * w - 0.005, z[0]],
            [x + 0.02, py - 0.5 * w + 0.005, z[1]],
            cut,
        );
        for m in [-1., 1.] {
            // The end of a long rail with its wedge.
            let mid = 0.5 * (z[0] + z[1]);
            let y = m * (py + 0.004);
            let t = [px + 0.5 * w - 0.004, a - 0.002];
            e += &hewn(
                &dark,
                [t[0], y - 0.014, mid - 0.024],
                [t[1], y + 0.014, mid + 0.024],
                0.004,
            );
            let c = t[0] + 0.019;
            let ring = |z: f64, w: f64| {
                vec![
                    [c - w, y - 0.006, z],
                    [c + w, y - 0.006, z],
                    [c + w, y + 0.006, z],
                    [c - w, y + 0.006, z],
                ]
            };
            e += &loft(
                &frame,
                &[ring(mid - 0.037, 0.006), ring(mid + 0.037, 0.011)],
            );
        }
    }
    let y = [-py + 0.5 * w - 0.004, py - 0.5 * w + 0.004];
    for k in 0..3 {
        let step = (y[1] - y[0]) / 3.;
        let v = y[0] + step * f64::from(k);
        e += &bar(
            &wood,
            [px - 0.012, v + 0.0015, rails[0][1] - 0.004],
            [px + 0.008, v + step - 0.0015, rails[1][0] + 0.004],
            0.004,
        );
    }
    s += &both_ends(&e);
    s += &block(&aged, [-px, -py, 0.1], [px, py, 0.12]);
    // Pegs in the joints of the front.
    let q = g.q.pick(4, 5, 8);
    for x in [-px, px] {
        for z in rails {
            for d in g.q.pick(vec![], vec![0.], vec![-0.018, 0.018]) {
                let p = [x + 0.6 * d, -py - 0.5 * w, 0.5 * (z[0] + z[1]) + d];
                s += &stud(&frame, p, FRONT, 0.008, 0.009, q);
            }
        }
    }
    // The lid: boards between two bread board ends.
    for (i, y) in [[-b, -0.095], [-0.092, 0.092], [0.095, b]]
        .into_iter()
        .enumerate()
    {
        let mat = if i == 1 { &aged } else { &board };
        s += &plank(
            g,
            mat,
            [-a + 0.07, y[0], lid],
            [a - 0.07, y[1], h - 0.001],
            0.006,
        );
    }
    let cleat = tone(g, "ChestCleat", "Frame", 1.15, 1);
    for m in [-1., 1.] {
        let x = [m * (a - 0.036) - 0.036, m * (a - 0.036) + 0.036];
        s += &plank(g, &cleat, [x[0], -b, lid - 0.001], [x[1], b, h], 0.007);
        for y in g.q.pick(
            vec![],
            vec![-0.19, 0., 0.19],
            vec![-0.2, -0.1, 0., 0.1, 0.2],
        ) {
            s += &cylinder(&dark, [m * (a - 0.036), y, h - 0.002], 0.009, 0.0045, q, "");
        }
    }
    // A wooden turn-button keeps it shut, two pins are the hinges.
    let y = -py - 0.024;
    s += &hewn(
        &frame,
        [-0.02, y - 0.022, lid - 0.105],
        [0.02, y - 0.002, lid + 0.03],
        0.005,
    );
    s += &stud(&dark, [0., y - 0.022, lid - 0.045], FRONT, 0.012, 0.012, q);
    s += &hewn(
        &frame,
        [-0.045, -b - 0.0005, lid + 0.006],
        [0.045, -b + 0.02, lid + 0.036],
        0.004,
    );
    for x in [-0.27, 0.27] {
        s += &hewn(
            &frame,
            [x - 0.03, b - 0.036, lid - 0.07],
            [x + 0.03, b - 0.002, lid + 0.004],
            0.005,
        );
    }
    s
}
/// Elven: a casket under a keel arch. Stems grow from curled roots up the
/// corners and on over the lid, arches with sprays fill the sides.
fn shell(g: &mut Good) -> String {
    let h = CHEST[2];
    let [frame, metal] = mats(g, ["Frame", "Metal"]);
    let green = g.own(
        "ChestLeaf",
        "7d9469 detail=foliage frequency=3 contrast=.3 bump=.05 rough=.6 smooth=60",
    );
    let wood = tone(g, "ChestWood", "Wood", 1., 2);
    let pale = tone(g, "ChestPale", "Wood", 0.8, 0);
    let (w, d) = (0.42, 0.205);
    let [low, seam] = [0.085, 0.372];
    // Half of the lid from the seam to the ridge: round shoulders, then hollow.
    let keel = [
        [0.222, 0.38],
        [0.224, 0.41],
        [0.208, 0.448],
        [0.172, 0.482],
        [0.12, 0.507],
        [0.07, 0.527],
        [0.03, 0.55],
        [0.008, 0.578],
    ];
    let keel: Vec<_> = if g.q == Quality::Blockout {
        [0, 2, 4, 7].map(|i| keel[i]).to_vec()
    } else {
        keel.to_vec()
    };
    let lid = |mat: &str, x: Flat, grow: f64| {
        let rings: Vec<Vec<Point>> = x
            .map(|x| {
                let side = |m: f64| {
                    keel.iter().map(move |[y, z]| {
                        [x, m * (y + grow), z + if *z > 0.4 { grow } else { 0. }]
                    })
                };
                side(-1.).chain(side(1.).rev()).collect()
            })
            .to_vec();
        loft(mat, &rings).replace('\n', " caps=strip\n")
    };
    // The box reaches a little into the lid.
    let mut s = hewn(&pale, [-w, -d, low], [w, d, seam + 0.014], 0.008);
    s += &lid(&pale, [-w - 0.004, w + 0.004], 0.);
    if g.q == Quality::Blockout {
        for x in [-w, w] {
            for y in [-d, d] {
                s += &tube(
                    &frame,
                    &[[x * 1.08, y * 1.15, 0., 0.02], [x, y, seam, 0.016]],
                    4,
                );
            }
        }
        return s;
    }
    // A sill and the rims on both sides of the joint.
    for (z, grow) in [
        ([low - 0.012, low + 0.022], 0.012),
        ([seam - 0.03, seam - 0.003], 0.014),
    ] {
        s += &hewn(
            &frame,
            [-w - grow, -d - grow, z[0]],
            [w + grow, d + grow, z[1]],
            0.007,
        );
    }
    s += &hewn(
        &frame,
        [-w - 0.014, -d - 0.024, seam + 0.001],
        [w + 0.014, d + 0.024, seam + 0.026],
        0.007,
    );
    let sides = g.q.pick(4, 6, 10);
    let steps = g.q.pick(1, 1, 3);
    // Ribs follow the lid and end in a bud on the ridge.
    for x in [-w + 0.004, -0.14, 0.14, w - 0.004] {
        let r = if x.abs() > 0.2 { 0.016 } else { 0.012 };
        let rib = |m: f64| keel[1..].iter().map(move |[y, z]| [x, m * y, *z, r]);
        let line: Vec<_> = rib(-1.).chain(rib(1.).rev()).collect();
        s += &tube(&frame, &line, sides);
    }
    let ridge = h - 0.016;
    s += &tube(
        &frame,
        &[
            [-w - 0.045, 0., ridge + 0.004, 0.005],
            [-w, 0., ridge, 0.011],
            [w, 0., ridge, 0.011],
            [w + 0.045, 0., ridge + 0.004, 0.005],
        ],
        sides,
    );
    // The front, the back is the same.
    let y = -d - 0.006;
    let mut f = String::new();
    for m in [-1., 1.] {
        // Roots curl away from the corners.
        let line = [
            [0.485, -0.262, 0.012, 0.006],
            [0.462, -0.245, 0.014, 0.013],
            [0.428, -0.216, 0.045, 0.021],
            [0.418, -0.206, 0.11, 0.018],
            [0.418, -0.206, 0.22, 0.015],
            [0.418, -0.206, seam - 0.01, 0.017],
        ];
        let line = line.map(|[x, y, z, r]| [m * x, y, z, r]);
        f += &tube(&frame, &smooth(&line, steps), sides);
        let line = [[m * 0.14, y, low, 0.013], [m * 0.14, y, seam - 0.01, 0.011]];
        f += &tube(&frame, &line, sides);
    }
    let [foot, top] = [low + 0.02, seam - 0.034];
    for x in [-0.277, 0., 0.277] {
        // A pointed arch with a lighter field behind it.
        let half = 0.118;
        let arch = |k: f64| -> [Flat; 7] {
            let (a, t) = (half * k, top - foot);
            [
                [-a, 0.],
                [-a, 0.45 * t],
                [-0.72 * a, 0.75 * t],
                [0., t * (0.93 + 0.07 * k)],
                [0.72 * a, 0.75 * t],
                [a, 0.45 * t],
                [a, 0.],
            ]
        };
        let field = |out: f64| -> Vec<Point> {
            arch(0.96)
                .iter()
                .map(|[u, v]| [x + u, -d - out, foot + v])
                .collect()
        };
        f += &loft(&wood, &[field(-0.004), field(0.005)]);
        let line: Vec<_> = arch(1.)
            .iter()
            .map(|[u, v]| [x + u, y - 0.002, foot + v, 0.0085])
            .collect();
        f += &tube(&frame, &smooth(&line, g.q.pick(1, 2, 4)), sides - 1);
        // A spray of leaves on a thin stalk.
        let n = g.q.pick(2, 2, 6);
        let stalk = [
            [x, y - 0.002, foot, 0.006],
            [x, y - 0.002, foot + 0.17, 0.003],
        ];
        f += &tube(&metal, &stalk, 4);
        let mut leaf = |mat: &str, a: Flat, b: Flat, wide: f64| {
            f += &blade(
                mat,
                [x + a[0], y - 0.003, foot + a[1]],
                [x + b[0], y - 0.006, foot + b[1]],
                [0., -0.009, 0.],
                wide,
                n,
            );
        };
        for (z, l) in [(0.02, 0.08), (0.075, 0.07), (0.125, 0.045)] {
            for m in [-1., 1.] {
                leaf(&green, [0., z], [m * l, z + 0.75 * l], 0.4 * l);
            }
        }
        leaf(&metal, [0., 0.155], [0., 0.225], 0.034);
    }
    s += &both_ends(&f);
    // A leaf of gold falls from the lid over the joint.
    let c = -d - 0.03;
    for (x, a, b, wide) in [
        (0., 0.465, 0.27, 0.085),
        (-0.075, 0.44, 0.345, 0.05),
        (0.075, 0.44, 0.345, 0.05),
    ] {
        s += &blade(
            &metal,
            [0.1 * x, -d - 0.004, a],
            [x, c - 0.004, b],
            [0., -0.024, 0.008],
            wide,
            g.q.pick(2, 4, 8),
        );
    }
    // Each end has a handle and leaves in its gable.
    for m in [-1., 1.] {
        let line = [
            [w, -0.08, 0.27, 0.007],
            [w + 0.046, -0.066, 0.255, 0.008],
            [w + 0.056, 0., 0.232, 0.0085],
            [w + 0.046, 0.066, 0.255, 0.008],
            [w, 0.08, 0.27, 0.007],
        ];
        let line = line.map(|[x, y, z, r]| [m * x, y, z, r]);
        s += &tube(&metal, &smooth(&line, steps), sides - 1);
        for (b, wide) in [
            ([0., 0.545], 0.05),
            ([-0.12, 0.468], 0.042),
            ([0.12, 0.468], 0.042),
        ] {
            s += &blade(
                &metal,
                [m * (w + 0.003), 0.1 * b[0], 0.41],
                [m * (w + 0.012), b[0], b[1]],
                [m * 0.01, 0., 0.],
                wide,
                g.q.pick(2, 3, 6),
            );
        }
    }
    s
}
/// Dwarven: a block of stone below a stepped lid, bronze over every step and
/// a lock with embers.
fn hoard(g: &mut Good) -> String {
    let [a, b, h] = CHEST;
    let [stone, metal, glow] = mats(g, ["Frame", "Metal", "Glow"]);
    let dark = tone(g, "ChestDark", "Frame", 0.66, 2);
    let trim = tone(g, "ChestTrim", "Frame", 1.5, 2);
    let c = g.q.pick(0., 0.012, 0.014);
    let slab =
        |mat: &str, [x, y]: Flat, z: Flat, c: f64| hewn(mat, [-x, -y, z[0]], [x, y, z[1]], c);
    let mut s = slab(&trim, [a, b], [0., 0.07], c);
    s += &slab(&stone, [0.44, 0.222], [0.05, 0.41], c);
    s += &slab(&stone, [0.485, 0.262], [0.395, 0.47], c);
    s += &slab(&trim, [0.44, 0.212], [0.46, 0.54], c);
    s += &slab(&stone, [0.385, 0.158], [0.53, h - 0.002], c);
    if g.q == Quality::Blockout {
        return s;
    }
    let q = g.q.pick(4, 4, 8);
    // Corner blocks in bronze shoes.
    for x in [-0.425, 0.425] {
        for y in [-0.205, 0.205] {
            s += &hewn(
                &trim,
                [x - 0.044, y - 0.044, 0.06],
                [x + 0.044, y + 0.044, 0.4],
                g.q.pick(0., 0., 0.01),
            );
            for z in [[0.066, 0.116], [0.345, 0.392]] {
                s += &hewn(
                    &metal,
                    [x - 0.05, y - 0.05, z[0]],
                    [x + 0.05, y + 0.05, z[1]],
                    g.q.pick(0., 0., 0.006),
                );
                let mid = 0.5 * (z[0] + z[1]);
                for d in g.q.pick(vec![], vec![0.], vec![-0.024, 0.024]) {
                    let m = y.signum();
                    let t = stud(
                        &metal,
                        [m * (x + d), -(y.abs() + 0.05), mid],
                        FRONT,
                        0.009,
                        0.01,
                        q,
                    );
                    s += &if m > 0. {
                        with(&t, "rot=0,0,180")
                    } else {
                        stud(&metal, [x + d, y - 0.05, mid], FRONT, 0.009, 0.01, q)
                    };
                }
            }
        }
    }
    // Bands climb the steps.
    let line = [
        [-0.262, 0.4],
        [-0.262, 0.47],
        [-0.212, 0.47],
        [-0.212, 0.54],
        [-0.158, 0.54],
        [-0.158, h - 0.008],
        [0.158, h - 0.008],
        [0.158, 0.54],
        [0.212, 0.54],
        [0.212, 0.47],
        [0.262, 0.47],
        [0.262, 0.4],
    ];
    for x in [-0.27, 0.27] {
        s += &strap(&metal, &line, [-0.012, 0.008], [x - 0.04, x + 0.04]);
        for m in [-1., 1.] {
            let y = [m * 0.222 - 0.009, m * 0.222 + 0.009];
            s += &bar(
                &metal,
                [x - 0.036, y[0], 0.068],
                [x + 0.036, y[1], 0.4],
                0.004,
            );
        }
        for d in g.q.pick(vec![], vec![0.], vec![-0.022, 0.022]) {
            for (y, z) in [
                (-0.27, 0.434),
                (-0.22, 0.506),
                (-0.166, 0.57),
                (-0.231, 0.13),
                (-0.231, 0.33),
            ] {
                s += &stud(&metal, [x + d, y, z], FRONT, 0.0105, 0.012, q);
            }
        }
        for y in g.q.pick(vec![], vec![-0.09, 0.09], vec![-0.12, 0., 0.12]) {
            s += &stud(&metal, [x, y, h - 0.0025], UP, 0.0105, 0.0035, q);
        }
    }
    // Angles beside the lock, bronze around dark stone.
    let y = -0.222;
    for m in [-1., 1.] {
        for (k, mat) in [(0., &metal), (1., &trim)] {
            let x = 0.115 + 0.045 * k;
            let line = [[m * x, 0.13], [m * (x + 0.052), 0.235], [m * x, 0.34]];
            s += &ribbon(
                mat,
                &line,
                0.02,
                [-0.01, 0.012 - 0.003 * k],
                false,
                &wall(y),
            );
        }
        let line = [[m * 0.36, 0.135], [m * 0.32, 0.235], [m * 0.36, 0.335]];
        s += &ribbon(&trim, &line, 0.018, [-0.01, 0.009], false, &wall(y));
    }
    // The lock: nested diamonds that hold the lid down.
    let mid = [0., 0.3];
    s += &panel(&dark, &lozenge(mid, [0.125, 0.165]), [-0.268, -0.21], 0.005);
    s += &ribbon(
        &metal,
        &lozenge(mid, [0.108, 0.143]),
        0.026,
        [0.25, 0.2765],
        true,
        &wall(0.),
    );
    s += &panel(&glow, &lozenge(mid, [0.056, 0.076]), [-0.272, -0.25], 0.007);
    s += &bar(
        &metal,
        [-0.066, -0.2755, 0.29],
        [0.066, -0.262, 0.31],
        0.003,
    );
    s += &hewn(
        &metal,
        [-0.022, -0.279, 0.276],
        [0.022, -0.262, 0.324],
        0.005,
    );
    if g.q == Quality::Hero {
        for [x, z] in lozenge(mid, [0.108, 0.143]) {
            s += &stud(&metal, [x, -0.276, z], FRONT, 0.012, 0.01, 8);
        }
    }
    // Rings in bronze plates at the ends.
    let e = panel(
        &metal,
        &lozenge([0., 0.25], [0.07, 0.085]),
        [-0.452, -0.43],
        0.005,
    ) + &panel(
        &dark,
        &lozenge([0., 0.25], [0.042, 0.052]),
        [-0.456, -0.44],
        0.003,
    ) + &hewn(
        &metal,
        [-0.022, -0.476, 0.255],
        [0.022, -0.44, 0.292],
        0.005,
    ) + &link(
        &metal,
        [0., -0.466, 0.278],
        [0.056, 0.0095, 0.012],
        g.q.pick(8, 8, 24),
        g.q.pick(4, 4, 8),
    );
    s += &with(&e, "rot=0,0,90");
    s + &with(&e, "rot=0,0,-90")
}
/// Desert: a domed bridal chest on turned feet, with an arcade of inlay.
fn dowry(g: &mut Good) -> String {
    let [a, _, h] = CHEST;
    let [wood, white, metal, cloth] = mats(g, ["Wood", "Frame", "Metal", "Cloth"]);
    let [board, _, side] = chest_boards(g, 0.8);
    let (x, b, low) = (a - 0.02, 0.255, 0.335);
    let n = g.q.pick(2, 4, 8);
    let arc = dome([b, low], h - 0.007, 0.05, n);
    if g.q == Quality::Blockout {
        return block(&board, [-x, -b, 0.05], [x, b, low])
            + &along(&board, &arc, [-x, x], 0.)
            + &block(&metal, [-a, -0.27, 0.05], [a, 0.27, 0.09])
            + &block(&wood, [-0.44, -0.22, 0.], [0.44, 0.22, 0.06]);
    }
    let glaze = g.own(
        "ChestGlaze",
        "2589ae detail=stone frequency=3 contrast=.3 bump=.012 rough=.24 smooth=40",
    );
    let q = g.q.pick(4, 5, 8);
    let foot = [
        [0.004, 0.],
        [0.024, 0.],
        [0.042, 0.016],
        [0.044, 0.032],
        [0.028, 0.05],
        [0.034, 0.066],
        [0.004, 0.066],
    ];
    let mut s = String::new();
    for x in [-0.435, 0.435] {
        for y in [-0.205, 0.205] {
            s += &lathe(&wood, [x, y, 0.], &foot, g.q.pick(4, 6, 16));
        }
    }
    s += &block(&board, [-x, -b, 0.07], [x, b, low]);
    s += &hewn(&board, [-a, -0.275, 0.06], [a, 0.275, 0.1], 0.01);
    s += &along(&board, &arc, [-x, x], 0.);
    // Ends with their own grain, inside a brass edge.
    let mut e = block(
        &side,
        [x - 0.01, -b + 0.004, 0.095],
        [x + 0.003, b - 0.004, low],
    );
    let inner: Vec<_> = beside(&arc, -0.004).into_iter().rev().collect();
    e += &along(&side, &inner, [x - 0.01, x + 0.003], 0.);
    e += &strap(&metal, &arc, [-0.022, 0.006], [x - 0.03, x + 0.008]);
    for y in [-b + 0.014, b - 0.014] {
        e += &bar(
            &metal,
            [x - 0.03, y - 0.02, 0.1],
            [x + 0.008, y + 0.02, low - 0.012],
            0.003,
        );
    }
    // A star of brass with a ring.
    let star = |mid: Flat, a: f64, y: Flat, mat: &str| {
        let k = a / 2_f64.sqrt();
        panel(mat, &lozenge(mid, [a, a]), y, 0.002)
            + &panel(
                mat,
                &tile([mid[0] - k, mid[0] + k], [mid[1] - k, mid[1] + k], 0.),
                [y[0] + 0.0006, y[1]],
                0.002,
            )
    };
    let ring = star([0., 0.26], 0.055, [-x - 0.008, -x], &metal)
        + &boss(
            &metal,
            [0., -x - 0.006, 0.26],
            &[
                [0.005, 0., 0.],
                [0.018, 0., 0.],
                [0.012, 0.012, 0.],
                [0.005, 0.014, 0.],
            ],
            g.q.pick(4, 6, 12),
            0,
        )
        + &link(
            &metal,
            [0., -x - 0.01, 0.266],
            [0.045, 0.006, 0.004],
            g.q.pick(6, 8, 24),
            g.q.pick(4, 4, 7),
        );
    s += &both_ends(&e);
    s += &with(&ring, "rot=0,0,90");
    s += &with(&ring, "rot=0,0,-90");
    // Rims where the lid closes.
    for z in [low - 0.012, low + 0.013] {
        let y = b + 0.007;
        s += &bar(
            &metal,
            [-x - 0.006, -y, z - 0.011],
            [x + 0.006, y, z + 0.011],
            0.004,
        );
    }
    // Brass bands over the lid.
    for x in [-0.285, -0.095, 0.095, 0.285] {
        s += &strap(
            &metal,
            &arc[1..arc.len() - 1],
            [-0.006, 0.006],
            [x - 0.012, x + 0.012],
        );
    }
    // Inlay between them: a diamond on the slope of every field.
    let (p, q2) = (arc[n / 2], arc[n / 2 + 1]);
    let l = (q2[0] - p[0]).hypot(q2[1] - p[1]);
    for m in [-1., 1.] {
        for x in [-0.38, -0.19, 0., 0.19, 0.38] {
            let place = |u: f64, w: f64, d: f64| {
                // Follow the arc, so that the inlay lies on it.
                let t = w / l + 0.5 + (n / 2) as f64;
                let i = (t.floor().max(0.) as usize).min(arc.len() - 2);
                let k = t - i as f64;
                let (p, q) = (arc[i], arc[i + 1]);
                let g = (q[0] - p[0]).hypot(q[1] - p[1]);
                let y = p[0] + (q[0] - p[0]) * k - d * (q[1] - p[1]) / g;
                let z = p[1] + (q[1] - p[1]) * k + d * (q[0] - p[0]) / g;
                [x + u, m * y, z]
            };
            let (a, c) = (0.066, 0.07);
            let line = [[0., -c], [a, 0.], [0., c], [-a, 0.]];
            let cut = g.q.pick(1, 2, 3);
            let line: Vec<_> = (0..4 * cut)
                .map(|k| {
                    let (i, t) = (k / cut, (k % cut) as f64 / cut as f64);
                    let (p, q) = (line[i], line[(i + 1) % 4]);
                    [0, 1].map(|j| p[j] + (q[j] - p[j]) * t)
                })
                .collect();
            s += &ribbon(&white, &line, 0.011, [-0.006, 0.004], true, &place);
        }
    }
    // Five arches of white inlay around tiles, with studs above.
    let y = -b;
    let mut f = String::new();
    let steps = g.q.pick(2, 4, 9);
    for i in 0..5 {
        let x = -0.38 + 0.19 * f64::from(i);
        if i == 2 {
            continue;
        }
        let arch = |r: f64, foot: f64| -> Vec<Flat> {
            // The arch closes a little below its widest point.
            let mut line = vec![[x + 0.86 * r, foot]];
            for k in 0..=steps {
                let a = -0.16 * PI + 1.32 * PI * f64::from(k) / f64::from(steps);
                let (s, c) = libm::sincos(a);
                line.push([x + r * c, 0.225 + r * s]);
            }
            line.push([x - 0.86 * r, foot]);
            line
        };
        f += &ribbon(
            &white,
            &arch(0.062, 0.118),
            0.013,
            [-0.004, 0.005],
            false,
            &wall(y),
        );
        let mut inner = arch(0.05, 0.118);
        // A tile has to be convex, so its sides are straight.
        inner.remove(1);
        let last = inner.len() - 2;
        inner.remove(last);
        inner[0][0] = x + 0.043;
        let last = inner.len() - 1;
        inner[last][0] = x - 0.043;
        f += &panel(
            if i % 2 == 0 { &glaze } else { &cloth },
            &inner,
            [y - 0.0025, y + 0.004],
            0.,
        );
        f += &stud(&metal, [x, y - 0.002, 0.225], FRONT, 0.014, 0.01, 2 * q);
        for d in [-0.075, 0.075] {
            f += &stud(&metal, [x + d, y, 0.292], FRONT, 0.007, 0.006, q);
        }
    }
    f += &bar(
        &white,
        [-x + 0.03, y - 0.004, 0.108],
        [x - 0.03, y + 0.004, 0.118],
        0.,
    );
    s += &f;
    s += &with(&f, "rot=0,0,180");
    // The lock: a big star below a hasp.
    s += &star([0., 0.215], 0.094, [y - 0.007, y + 0.004], &metal);
    s += &star([0., 0.215], 0.07, [y - 0.0085, y], &glaze);
    s += &star([0., 0.215], 0.042, [y - 0.0125, y], &metal);
    s += &panel(
        &metal,
        &[
            [0., 0.2],
            [0.026, 0.235],
            [0.021, 0.385],
            [-0.021, 0.385],
            [-0.026, 0.235],
        ],
        [y - 0.018, y - 0.0065],
        0.003,
    );
    s += &boss(
        &metal,
        [0., y - 0.017, 0.243],
        &[
            [0.004, 0., 0.],
            [0.013, 0., 0.],
            [0.009, 0.003, 0.],
            [0.004, 0.003, 0.],
        ],
        g.q.pick(4, 6, 12),
        0,
    );
    s + &bar(&metal, [-0.12, -0.048, h - 0.009], [0.12, 0.048, h], 0.004)
}
/// Station: a case of three white shells between dark ribs.
fn capsule(g: &mut Good) -> String {
    let [a, b, h] = CHEST;
    let [shell, shade, dark, metal] = mats(g, ["Wood", "Board", "Frame", "Metal"]);
    let glow = g.mat("Glow");
    let (y, low) = (b - 0.012, 0.34);
    // Sections of the case, by how far they lie below its skin.
    let trunk = |d: f64| {
        inset(
            &[
                [-y + 0.05, 0.03],
                [y - 0.05, 0.03],
                [y, 0.085],
                [y, low],
                [-y, low],
                [-y, 0.085],
            ],
            d,
        )
    };
    let hood = |d: f64| {
        inset(
            &[
                [-y, low + 0.032],
                [y, low + 0.032],
                [y, 0.47],
                [y - 0.115, h - 0.006],
                [0.115 - y, h - 0.006],
                [-y, 0.47],
            ],
            d,
        )
    };
    let x = a - 0.045;
    let mut s = along(&dark, &trunk(0.014), [-x, x], 0.) + &along(&dark, &hood(0.014), [-x, x], 0.);
    if g.q == Quality::Blockout {
        return s
            + &along(&shell, &trunk(0.), [-0.42, 0.42], 0.)
            + &along(&shell, &hood(0.), [-0.42, 0.42], 0.)
            + &block(
                &dark,
                [-x, -y + 0.02, low - 0.01],
                [x, y - 0.02, low + 0.05],
            )
            + &block(&dark, [-a, -y + 0.05, 0.], [a, y - 0.05, 0.05]);
    }
    let red = g.own(
        "ChestAccent",
        "c4501c detail=plain edges=.3 dirt=.15 rough=.5 smooth=24",
    );
    s += &block(
        &dark,
        [-x + 0.02, -y + 0.03, low - 0.02],
        [x - 0.02, y - 0.03, low + 0.05],
    );
    s += &bar(
        &glow,
        [-x + 0.03, -y + 0.016, low + 0.009],
        [x - 0.03, y - 0.016, low + 0.023],
        0.003,
    );
    let c = 0.007;
    for x in [[-0.43, -0.165], [-0.135, 0.135], [0.165, 0.43]] {
        s += &along(&shell, &trunk(0.), x, c);
        s += &along(&shell, &hood(0.), x, c);
    }
    // Ribs and collars stand out a little.
    for (x, w) in [(-0.15, 0.011), (0.15, 0.011)] {
        s += &along(&shade, &trunk(-0.006), [x - w, x + w], 0.003);
        s += &along(&shade, &hood(-0.004), [x - w, x + w], 0.003);
    }
    for m in [-1., 1.] {
        let x = [m * (a - 0.034) - 0.03, m * (a - 0.034) + 0.03];
        s += &along(&dark, &trunk(-0.009), x, 0.008);
        s += &along(&dark, &hood(-0.006), x, 0.008);
    }
    // Feet.
    for x in [-0.36, 0.36] {
        s += &soft(
            g.q,
            &dark,
            [x - 0.06, -y + 0.035, 0.],
            [x + 0.06, y - 0.035, 0.04],
            0.008,
        );
    }
    let f = -y;
    // Latches on both sides of a panel that shows the lock.
    for x in [-0.3, 0.3] {
        s += &panel(
            &dark,
            &tile([x - 0.05, x + 0.05], [low - 0.085, low + 0.09], 0.016),
            [f - 0.007, f + 0.01],
            0.003,
        );
        s += &panel(
            &metal,
            &tile([x - 0.033, x + 0.033], [low - 0.05, low + 0.07], 0.01),
            [f - 0.0125, f],
            0.004,
        );
        s += &panel(
            &red,
            &tile([x - 0.024, x + 0.024], [low - 0.076, low - 0.06], 0.),
            [f - 0.0085, f],
            0.,
        );
    }
    s += &panel(
        &dark,
        &tile([-0.105, 0.105], [low - 0.14, low + 0.085], 0.028),
        [f - 0.009, f + 0.01],
        0.004,
    );
    s += &panel(
        &shade,
        &tile([-0.09, 0.09], [low + 0.012, low + 0.072], 0.014),
        [f - 0.0125, f],
        0.003,
    );
    let screen = g.own("ChestScreen", "0b2a38 glow=.03,.16,.22 rough=.3");
    s += &panel(
        &screen,
        &tile([-0.085, 0.085], [low - 0.118, low - 0.012], 0.014),
        [f - 0.0105, f],
        0.,
    );
    for (i, l) in
        g.q.pick(vec![], vec![0.09, 0.05], vec![0.1, 0.06, 0.12, 0.04])
            .into_iter()
            .enumerate()
    {
        let z = low - 0.036 - 0.019 * i as f64;
        s += &block(
            &glow,
            [-0.07, f - 0.0115, z - 0.003],
            [-0.07 + l, f - 0.005, z + 0.003],
        );
    }
    s += &block(
        &glow,
        [-0.03, f - 0.0135, low + 0.038],
        [0.03, f - 0.005, low + 0.046],
    );
    // Signs on the shells.
    s += &panel(
        &red,
        &tile([0.35, 0.42], [0.11, 0.128], 0.),
        [f - 0.0012, f + 0.006],
        0.,
    );
    s += &panel(
        &dark,
        &tile([0.2, 0.33], [0.105, 0.165], 0.008),
        [f - 0.0012, f + 0.006],
        0.,
    );
    for (i, l) in [0.1, 0.06, 0.08]
        .into_iter()
        .take(g.q.pick(0, 2, 3))
        .enumerate()
    {
        let z = 0.117 + 0.015 * i as f64;
        s += &block(
            &shell,
            [0.212, f - 0.0022, z],
            [0.212 + l, f + 0.004, z + 0.006],
        );
    }
    // Dark inlays with grip on the lid, level with each other.
    for x in [[-0.4, -0.19], [-0.11, 0.11], [0.19, 0.4]] {
        s += &soft(
            g.q,
            &dark,
            [x[0], -0.115, h - 0.02],
            [x[1], 0.115, h - 0.001],
            0.004,
        );
        for i in 0..g.q.pick(0, 0, 4) {
            let y = -0.075 + 0.05 * f64::from(i);
            s += &bar(
                &shade,
                [x[0] + 0.02, y - 0.007, h - 0.008],
                [x[1] - 0.02, y + 0.007, h],
                0.002,
            );
        }
    }
    // Handles at the ends, hinges behind.
    let xe = a - 0.004;
    let mut e = panel(
        &shade,
        &tile([-0.12, 0.12], [0.13, 0.29], 0.025),
        [-xe - 0.0005, -xe + 0.02],
        0.004,
    );
    e += &tube(
        &metal,
        &[
            [-0.085, -xe + 0.002, 0.245, 0.0085],
            [-0.08, -xe - 0.004, 0.225, 0.0085],
            [0.08, -xe - 0.004, 0.225, 0.0085],
            [0.085, -xe + 0.002, 0.245, 0.0085],
        ],
        g.q.pick(4, 6, 10),
    );
    s += &with(&e, "rot=0,0,90");
    s += &with(&e, "rot=0,0,-90");
    for x in [-0.28, 0.28] {
        s += &tube(
            &metal,
            &[
                [x - 0.08, y - 0.006, low + 0.016, 0.0115],
                [x + 0.08, y - 0.006, low + 0.016, 0.0115],
            ],
            g.q.pick(4, 6, 10),
        );
    }
    s
}
/// Nordic: built like a boat, of planks that lie over each other between
/// two carved heads, with a painted ribbon along the front.
fn ship(g: &mut Good) -> String {
    let h = CHEST[2];
    let [wood, metal, frame] = mats(g, ["Wood", "Metal", "Frame"]);
    let [board, aged, _] = chest_boards(g, 0.8);
    let carve = g.own(
        "ChestCarve",
        "b28a58 detail=wood contrast=.4 edges=.2 rough=.6 smooth=44",
    );
    let half = 0.35;
    // The sides swing inwards at both ends.
    let bow = |x: f64| 1. - 0.24 * (x / half) * (x / half);
    let steps = g.q.pick(2, 4, 8);
    let strake = |mat: &str, line: &[Flat], l: f64| {
        let rings: Vec<_> = (0..=steps)
            .map(|i| {
                let x = l * (2. * f64::from(i) / f64::from(steps) - 1.);
                line.iter().map(|[y, z]| [x, y * bow(x), *z]).collect()
            })
            .collect();
        loft(mat, &rings)
    };
    let side = [
        [-0.165, 0.07],
        [-0.212, 0.16],
        [-0.244, 0.265],
        [-0.262, 0.385],
    ];
    let lid = [
        [-0.262, 0.4],
        [-0.242, 0.478],
        [-0.185, 0.545],
        [-0.088, h - 0.008],
        [0.088, h - 0.008],
    ];
    let mut s = String::new();
    if g.q == Quality::Blockout {
        let mut all = side.to_vec();
        all.extend(lid);
        all.extend(
            lid.iter()
                .chain(&side)
                .filter(|p| p[0] < -0.1)
                .map(|[y, z]| [-y, *z])
                .collect::<Vec<_>>()
                .iter()
                .rev()
                .copied()
                .collect::<Vec<_>>(),
        );
        all.sort_by(|p, q| (p[0].atan2(p[1] - 0.35)).total_cmp(&q[0].atan2(q[1] - 0.35)));
        s += &strake(&board, &all, half);
    } else {
        // Thick planks: each one starts outside the lower one.
        let shell = |line: &[Flat], over: f64| {
            let mut s = String::new();
            for (i, p) in line.windows(2).enumerate() {
                let v = [p[1][0] - p[0][0], p[1][1] - p[0][1]];
                let l = v[0].hypot(v[1]);
                let n = [-v[1] / l, v[0] / l];
                let u = v.map(|v| v / l);
                let at = |along: f64, out: f64| [0, 1].map(|k| p[0][k] + u[k] * along + n[k] * out);
                let low = if i > 0 { -0.012 } else { 0. };
                let ring = [
                    at(low, 0.012),
                    at(l + 0.004, 0.001),
                    at(l + 0.004, -0.02),
                    at(low, -0.014),
                ];
                let mat = if i % 2 == 0 { &board } else { &aged };
                let t = strake(mat, &ring, half + over);
                s += &t;
                s += &with(&t, "rot=0,0,180");
            }
            s
        };
        s += &shell(&side, 0.);
        s += &shell(&lid[..4], 0.008);
        s += &strake(
            &board,
            &[
                lid[3],
                [0.088, h - 0.008],
                [0.088, h - 0.03],
                [-0.088, h - 0.03],
            ],
            half + 0.008,
        );
    }
    // Ends of upright boards, narrower towards the keel.
    for m in [-1., 1.] {
        let k = bow(half);
        let mut line: Vec<Flat> = side
            .iter()
            .chain(&lid[..4])
            .map(|[y, z]| [k * (y + 0.01), z - 0.006])
            .collect();
        let back: Vec<_> = line.iter().rev().map(|[y, z]| [-y, *z]).collect();
        line.extend(back);
        line.reverse();
        s += &along(
            &wood,
            &line,
            [m * (half - 0.012) - 0.014, m * (half - 0.012) + 0.014],
            0.,
        );
        // The stem carries a head that looks out.
        s += &bar(
            &frame,
            [m * half - 0.022, -0.03, 0.05],
            [m * half + 0.022, 0.03, 0.4],
            0.01,
        );
        s += &beast(
            g.q,
            [&carve, &frame, &metal],
            [m * (half - 0.006), 0., 0.355],
            [m, 0.],
            0.112,
        );
        // Feet across the keel.
        let x = m * 0.22;
        let foot = [
            [-0.225, 0.],
            [0.225, 0.],
            [0.225, 0.045],
            [0.185, 0.095],
            [-0.185, 0.095],
            [-0.225, 0.045],
        ];
        s += &along(
            &frame,
            &foot,
            [x - 0.03, x + 0.03],
            g.q.pick(0., 0.007, 0.007),
        );
    }
    if g.q == Quality::Blockout {
        return s;
    }
    s += &block(
        &aged,
        [-half + 0.02, -0.16, 0.075],
        [half - 0.02, 0.16, 0.095],
    );
    // A painted field with a carved ribbon on the upper planks.
    let red = g.own(
        "ChestRed",
        "77342a detail=wood contrast=.3 age=.3 rough=.88 smooth=40",
    );
    let (p, q) = (side[2], side[3]);
    let place = |u: f64, z: f64, out: f64| {
        let t = (z - p[1]) / (q[1] - p[1]);
        let y = p[0] - 0.012 + (q[0] + 0.011 - p[0]) * t - out;
        [u, y * bow(u), z]
    };
    let mut f = String::new();
    for m in [-1., 1.] {
        let x = [0.072, 0.3175];
        let n = g.q.pick(1, 3, 6);
        let line: Vec<_> = (0..=n)
            .map(|i| {
                [
                    m * (x[0] + (x[1] - x[0]) * f64::from(i) / f64::from(n)),
                    0.325,
                ]
            })
            .collect();
        f += &ribbon(&red, &line, 0.09, [-0.006, 0.0025], false, &place);
        for z in [0.276, 0.374] {
            let line: Vec<_> = line.iter().map(|[x, _]| [*x, z]).collect();
            f += &ribbon(&carve, &line, 0.012, [-0.006, 0.006], false, &place);
        }
        f += &braid(
            &carve,
            [0.246, 0.325, 0.028],
            2.,
            g.q.pick(4, 7, 14),
            [0.018, 0.004],
            false,
            &|u, z, o| place(m * (x[0] + u), z, 0.004 + o),
        );
    }
    s += &f;
    // Iron over the lid, in front with a square lock.
    for x in [-0.2, 0.2] {
        let k = bow(x);
        let mut line: Vec<Flat> = lid[..4].iter().map(|[y, z]| [k * y, *z]).collect();
        let back: Vec<_> = line.iter().rev().map(|[y, z]| [-y, *z]).collect();
        line.extend(back);
        s += &strap(&metal, &line, [0.002, 0.0135], [x - 0.018, x + 0.018]);
        // Tinned nails along the straps.
        for i in g.q.pick(vec![], vec![0, 1], vec![0, 1, 2]) {
            let (p, q) = (line[i], line[i + 1]);
            let l = (q[0] - p[0]).hypot(q[1] - p[1]);
            let tilt = (q[0] - p[0]).atan2(q[1] - p[1]).to_degrees();
            for t in g.q.pick(vec![], vec![0.5], vec![0.28, 0.72]) {
                let at = [0, 1].map(|j| p[j] + (q[j] - p[j]) * t);
                let o = 0.015;
                s += &format!(
                    "  cone {metal} {} .0095 .008 sides={} angle={},0,0\n",
                    show([
                        x,
                        at[0] - o * (q[1] - p[1]) / l,
                        at[1] + o * (q[0] - p[0]) / l
                    ]),
                    g.q.pick(4, 5, 8),
                    neat(90. - tilt)
                );
            }
        }
    }
    let y = -0.262;
    s += &panel(
        &metal,
        &tile([-0.055, 0.055], [0.27, 0.385], 0.008),
        [y - 0.011, y + 0.02],
        0.003,
    );
    s += &panel(
        &metal,
        &[[-0.018, 0.31], [0.018, 0.31], [0.026, 0.45], [-0.026, 0.45]],
        [y - 0.0165, y + 0.03],
        0.003,
    );
    s += &link(
        &metal,
        [0., y - 0.017, 0.345],
        [0.026, 0.005, 0.],
        g.q.pick(6, 8, 16),
        g.q.pick(4, 4, 7),
    );
    for (x, z) in [
        (-0.042, 0.283),
        (0.042, 0.283),
        (-0.042, 0.372),
        (0.042, 0.372),
    ] {
        s += &stud(
            &metal,
            [x, y - 0.011, z],
            FRONT,
            0.008,
            0.007,
            g.q.pick(4, 5, 8),
        );
    }
    s
}
/// Underworld: a coffin of splinters in the claws of ribs. The lid is
/// broken and leaves cracks for the light, a skull guards it.
fn coffin(g: &mut Good) -> String {
    let [a, b, h] = CHEST;
    let [dark, slab, bone] = mats(g, ["Wood", "Board", "Frame"]);
    let (x, y, low) = (0.455, 0.226, 0.4);
    let foot = [
        [[a - 0.03, b - 0.03], [0., 0.]],
        [[a - 0.01, b - 0.01], [0.012, 0.]],
        [[a - 0.01, b - 0.01], [0.04, 0.]],
        [[a - 0.035, b - 0.035], [0.062, 0.]],
    ]
    .map(|[[x, y], [z, _]]| {
        let c = 0.05;
        [
            [c - x, -y],
            [x - c, -y],
            [x, c - y],
            [x, y - c],
            [x - c, y],
            [c - x, y],
            [-x, y - c],
            [-x, c - y],
        ]
        .map(|[x, y]| [x, y, z])
        .to_vec()
    });
    let mut s = loft(&slab, &foot);
    let roof = [
        [-b, low + 0.01],
        [b, low + 0.01],
        [b, low + 0.045],
        [0.125, h],
        [-0.125, h],
        [-b, low + 0.045],
    ];
    if g.q == Quality::Blockout {
        return s
            + &block(&dark, [-x, -y, 0.05], [x, y, low + 0.02])
            + &along(&slab, &roof, [-a, a], 0.);
    }
    let glow = g.own("ChestCold", "3fae7c glow=.05,.62,.3 rough=.5");
    let core = inset(&roof, 0.022);
    s += &block(
        &glow,
        [-x + 0.035, -y + 0.035, 0.05],
        [x - 0.035, y - 0.035, low + 0.02],
    );
    s += &along(&glow, &core, [-a + 0.03, a - 0.03], 0.);
    // Walls of splinters.
    s += &splinters(
        g,
        [&dark, &slab],
        [-x, x],
        g.q.pick(6, 5, 6),
        [0.055, low + 0.02],
        [-y, -y + 0.045],
    );
    let back = splinters(
        g,
        [&dark, &slab],
        [-x, x],
        g.q.pick(6, 5, 6),
        [0.055, low + 0.02],
        [-y, -y + 0.045],
    );
    s += &with(&back, "rot=0,0,180");
    for turn in [90, -90] {
        let e = splinters(
            g,
            [&dark, &slab],
            [-y + 0.01, y - 0.01],
            3,
            [0.055, low + 0.02],
            [-x, -x + 0.045],
        );
        s += &with(&e, &format!("rot=0,0,{turn}"));
    }
    // Four pieces of the lid, broken at a slant.
    let cuts = [[-a, 0.], [-0.27, 0.2], [0.05, -0.28], [0.29, 0.16], [a, 0.]];
    for (i, c) in cuts.windows(2).enumerate() {
        let gap = |k: usize| if k == 0 || k == 4 { 0. } else { 0.006 };
        let ring = |[at, lean]: Flat, more: f64, d: f64| -> Vec<Point> {
            let line = if d > 0. {
                inset(&roof, d)
            } else {
                roof.to_vec()
            };
            line.iter()
                .map(|[y, z]| [at + more + lean * y, *y, *z])
                .collect()
        };
        let (l, r) = (gap(i), -gap(i + 1));
        let k = 0.006;
        let rings = [
            ring(c[0], l, k),
            ring(c[0], l + k, 0.),
            ring(c[1], r - k, 0.),
            ring(c[1], r, k),
        ];
        s += &loft(if i == 2 { &dark } else { &slab }, &rings);
    }
    // Ribs rise from the foot and close over the lid like fingers.
    let sides = g.q.pick(4, 4, 9);
    let fine = g.q.pick(1, 1, 3);
    for (i, m) in [-1., 1.].into_iter().enumerate() {
        for (k, at) in [-0.41, -0.265, 0.265, 0.41].into_iter().enumerate() {
            let lean = 0.018 * (k as f64 - 1.5);
            let line = [
                [at, -0.232, 0.045, 0.026],
                [at + 0.2 * lean, -0.246, 0.085, 0.024],
                [at + 0.4 * lean, -0.251, 0.16, 0.0155],
                [at + 0.6 * lean, -0.252, 0.29, 0.0155],
                [at + 0.8 * lean, -0.258, 0.375, 0.0185],
                [at + lean, -0.27, 0.44, 0.022],
                [at + 1.2 * lean, -0.232, 0.498, 0.0145],
                [at + 1.3 * lean, -0.175, 0.549, 0.011],
                [at + 1.4 * lean, -0.128, 0.578, 0.002],
            ];
            let line = line.map(|[x, y, z, r]| [x * if i == 0 { 1. } else { -1. }, m * y, z, r]);
            s += &tube(&bone, &smooth(&line, fine), sides);
            // Thorns beside the joints.
            let (x, y) = (line[4][0], line[4][1]);
            for d in [-1., 1.] {
                let thorn = [
                    [x, y, 0.36, 0.013],
                    [x + 0.028 * d, y + 0.004 * m, 0.385, 0.0085],
                    [x + 0.045 * d, y + 0.004 * m, 0.425, 0.0008],
                ];
                s += &tube(&dark, &thorn, g.q.pick(3, 3, 5));
            }
        }
    }
    // Bones along the foot of the ends, a loop of sinew to carry it.
    for turn in [90, -90] {
        let line = [
            [-0.17, -x - 0.012, 0.31, 0.015],
            [-0.145, -x - 0.018, 0.3, 0.022],
            [-0.1, -x - 0.02, 0.29, 0.012],
            [0.1, -x - 0.02, 0.29, 0.012],
            [0.145, -x - 0.018, 0.3, 0.022],
            [0.17, -x - 0.012, 0.31, 0.015],
        ];
        s += &with(
            &tube(&bone, &smooth(&line, fine), sides),
            &format!("rot=0,0,{turn}"),
        );
    }
    let size = 0.215;
    s += &skull(g.q, [&bone, &dark], [0., -0.184, 0.2], size);
    for m in [-1., 1.] {
        s += &format!(
            "  orb {glow} {} .009,.007,.009 sides={}\n",
            show([m * 0.165 * size, -0.184 - 0.4 * size, 0.2 + 0.47 * size]),
            g.q.pick(4, 5, 8)
        );
    }
    let jaw = [
        [-0.036, 0.132],
        [0.036, 0.132],
        [0.052, 0.158],
        [0.052, 0.203],
        [-0.052, 0.203],
        [-0.052, 0.158],
    ];
    s + &panel(&bone, &jaw, [-0.262, -0.21], 0.008)
}

pub(super) fn barrel(g: &mut Good) {
    let s = match g.style {
        "temple" => krater(g),
        "desert" => jar(g),
        "industrial" => drum(g),
        "station" => canister(g),
        "dwarven" => keg(g),
        "elven" => pod(g),
        "underworld" => cage(g),
        "timber" => vat(g),
        _ => cask(g),
    };
    g.add(&s);
}
/// Staves around the axis. `line` holds the radius and the height, `low` lifts
/// the lower end of some of them.
fn staves(
    mats: &[&str],
    line: &[Flat],
    n: usize,
    [thick, gap]: Flat,
    fine: bool,
    low: &dyn Fn(usize) -> f64,
) -> String {
    let half = PI / n as f64;
    (0..n)
        .map(|i| {
            let mid = half + TAU * i as f64 / n as f64;
            let rings: Vec<_> = line
                .iter()
                .enumerate()
                .map(|(k, &[r, z])| {
                    let z = if k == 0 { z + low(i) } else { z };
                    let a = half - 0.5 * gap / r;
                    let b = a - 0.007 / r;
                    let p = |r: f64, a: f64| {
                        let (s, c) = libm::sincos(mid + a);
                        [r * c, r * s, z]
                    };
                    let mut ring = vec![p(r - thick, -a)];
                    if fine {
                        ring.extend([p(r - 0.006, -a), p(r, -b), p(r, b), p(r - 0.006, a)]);
                    } else {
                        ring.extend([p(r, -a), p(r, a)]);
                    }
                    ring.push(p(r - thick, a));
                    ring
                })
                .collect();
            loft(mats[(i * 7 + i / 3) % mats.len()], &rings)
        })
        .collect()
}
/// A band around a body with this radius at each height.
fn band(mat: &str, r: &dyn Fn(f64) -> f64, z: Flat, [deep, out]: Flat, sides: usize) -> String {
    let [a, b] = z.map(r);
    let c = 0.25 * out;
    let line = [
        [a - deep, z[0]],
        [a + out - c, z[0]],
        [a + out, z[0] + c],
        [b + out, z[1] - c],
        [b + out - c, z[1]],
        [b - deep, z[1]],
    ];
    lathe(mat, [0.; 3], &line, sides)
}
/// Apples heaped in an open barrel, none above `h`.
fn apples(g: &mut Good, r: f64, h: f64) -> String {
    let red = g.own(
        "BarrelApple",
        "b3281f detail=stone frequency=7 contrast=.4 bump=.01 rough=.34 smooth=70",
    );
    let green = g.own(
        "BarrelPear",
        "a9a03a detail=stone frequency=7 contrast=.3 bump=.01 rough=.4 smooth=70",
    );
    let size = 0.046;
    let mut s = String::new();
    // Rings from the staves to the middle, which is the highest.
    for (k, share) in [1., 0.62, 0.24].into_iter().enumerate() {
        let out = share * (r - size);
        let n = ((TAU * out / (1.96 * size)) as usize).max(3);
        for i in 0..n {
            let a = TAU * (i as f64 + 0.5 * k as f64) / n as f64;
            let (sin, cos) = libm::sincos(a);
            let z = h - 0.112 + 0.024 * k as f64 + g.rng.between(-0.006, 0.006);
            let b = size * g.rng.between(0.94, 1.06);
            let mat = if g.rng.unit() < 0.2 { &green } else { &red };
            s += &format!(
                "  orb {mat} {} {} sides={}\n",
                show([out * cos, out * sin, z]),
                show([b, b, 0.9 * b]),
                g.q.pick(5, 7, 12)
            );
        }
    }
    s
}
/// The classic barrel: stone with withies and apples, castle with straps and rivets,
/// nordic with withies and a carved belt.
fn cask(g: &mut Good) -> String {
    let h = g.size[2];
    let [board, metal, frame] = mats(g, ["Board", "Metal", "Frame"]);
    let wood = g.mat("Wood");
    let [ends, belly, out] = match g.style {
        "castle" => [0.276, 0.32, 0.008],
        "nordic" => [0.262, 0.313, 0.013],
        _ => [0.262, 0.33, 0.006],
    };
    let r = move |z: f64| {
        let t = 2. * z / h - 1.;
        ends + (belly - ends) * (1. - t * t)
    };
    let rows = g.q.pick(4, 5, 8);
    let line: Vec<_> = (0..=rows)
        .map(|i| {
            let z = h * i as f64 / rows as f64;
            [r(z), z]
        })
        .collect();
    if g.q == Quality::Blockout {
        let mut line = line;
        line.insert(0, [0.01, 0.]);
        line.push([0.01, h]);
        return lathe(&wood, [0.; 3], &line, 12)
            + &band(&metal, &r, [0.12, 0.17], [0.03, out], 12)
            + &band(&metal, &r, [h - 0.17, h - 0.12], [0.03, out], 12);
    }
    let fine = g.q == Quality::Hero;
    let n = g.q.pick(12, 14, 18);
    // An open barrel of pale wood below withies, or a dark one full of wine.
    let open = g.style == "stone";
    let k = if open { 1.32 } else { 1. };
    let wood = if open {
        tone(g, "BarrelStave", "Wood", k, 2)
    } else {
        wood
    };
    let aged = tone(g, "BarrelAged", "Wood", 0.8 * k, 2);
    let pale = tone(g, "BarrelPale", "Wood", 1.14 * k, 2);
    let mut s = staves(
        &[&wood, &aged, &wood, &pale],
        &line,
        n,
        [0.026, 0.005],
        fine,
        &|_| 0.,
    );
    // Nobody looks through the joints.
    let dark = tone(g, "BarrelDark", "Wood", 0.4, 2);
    let high = h - if open { 0.2 } else { 0.14 };
    s += &cylinder(
        &dark,
        [0., 0., 0.07 + 0.5 * high],
        ends - 0.024,
        high,
        10,
        "",
    );
    let sides = if fine { 2 * n } else { n };
    let deep = 0.33 * (1. - libm::cos(PI / n as f64)) + 0.003;
    let top = h - 0.055;
    let lid = tone(g, "BarrelLid", "Board", 0.86, 0);
    for z in [[0.05, 0.075], [top - 0.022, top]] {
        if open && z[1] == top {
            s += &apples(g, r(top) - 0.03, h);
            continue;
        }
        let r = r(z[1]) - 0.022;
        s += &round_boards(&[&board, &lid], r, z, 5, 0.005, g.q.pick(1, 3, 5));
    }
    match g.style {
        "nordic" => {
            let carve = g.own(
                "BarrelCarve",
                "b28a58 detail=bark frequency=7 contrast=.24 bump=.07 rough=.6 smooth=44",
            );
            let red = g.own(
                "BarrelRed",
                "77342a detail=stone frequency=5 contrast=.26 bump=.05 rough=.88 smooth=40",
            );
            for z in [0.045, 0.1, 0.19, h - 0.19, h - 0.1, h - 0.045] {
                // Two peeled rods lie around the staves.
                let line = [
                    [r(z) - deep, z - 0.022],
                    [r(z) + 0.007, z - 0.02],
                    [r(z) + 0.013, z - 0.01],
                    [r(z) + 0.004, z],
                    [r(z) + 0.013, z + 0.01],
                    [r(z) + 0.007, z + 0.02],
                    [r(z) - deep, z + 0.022],
                ];
                let line = if fine {
                    line.to_vec()
                } else {
                    [0, 2, 4, 6].map(|i| line[i]).to_vec()
                };
                s += &lathe(&frame, [0.; 3], &line, sides);
            }
            s += &band(&red, &|_| belly, [0.34, 0.56], [deep, 0.004], sides);
            for z in [[0.325, 0.345], [0.555, 0.575]] {
                s += &band(&carve, &|_| belly, z, [deep, 0.011], sides);
            }
            let r = belly + 0.007;
            let place = move |u: f64, z: f64, out: f64| {
                let (sin, cos) = libm::sincos(u / r);
                [(r + out) * cos, (r + out) * sin, z]
            };
            let size = [TAU * r, 0.45, 0.066];
            s += &braid(
                &carve,
                size,
                7.,
                g.q.pick(4, 6, 12),
                [0.03, 0.005],
                true,
                &place,
            );
        }
        _ => {
            let castle = g.style == "castle";
            let rows: &[[f64; 2]] = if castle {
                &[[0., 0.06], [0.14, 0.19], [0.29, 0.33]]
            } else {
                &[[0.012, 0.05], [0.105, 0.138], [0.24, 0.27]]
            };
            let mut bands = rows.to_vec();
            bands.extend(rows.iter().rev().map(|[a, b]| [h - b, h - a]));
            let withy = if castle {
                metal.clone()
            } else {
                g.own("BarrelWithy", "c29a62 detail=wood smooth=40")
            };
            for z in &bands {
                let z = z.map(|z| z.clamp(0.004, h - 0.004));
                if !castle {
                    // Three rods lie side by side.
                    let [a, b] = [z[0] - 0.006, z[1] + 0.006].map(|z| z.clamp(0.002, h - 0.002));
                    let mut line = vec![[r(a) - deep, a]];
                    for i in 0..3 {
                        let at = |t: f64| a + (b - a) * (i as f64 + t) / 3.;
                        let bump = |t: f64, out: f64| [r(at(t)) + out, at(t)];
                        line.extend([bump(0.08, 0.004), bump(0.5, 0.013), bump(0.92, 0.004)]);
                    }
                    line.push([r(b) - deep, b]);
                    s += &lathe(&withy, [0.; 3], &line, sides);
                    continue;
                }
                s += &band(&metal, &r, z, [deep, out], sides);
            }
            // The ends of every hoop lie over each other below rivets.
            for [a, b] in &bands {
                let z = 0.5 * (a + b);
                let turns: Vec<f64> = if castle {
                    (0..g.q.pick(0, 4, 8))
                        .map(|k| 45. + 360. * f64::from(k) / g.q.pick(1., 4., 8.))
                        .collect()
                } else {
                    vec![]
                };
                for a in turns {
                    let k = if castle { 0.013 } else { 0.007 };
                    s += &with(
                        &stud(&metal, [r(z) + out - 0.003, 0., z], RIGHT, k, 0.015, 6),
                        &format!("rot=0,0,{}", neat(a)),
                    );
                }
            }
            if castle {
                for a in [45., 135., 225., 315.] {
                    let rings: Vec<_> = (0..=g.q.pick(2, 4, 8))
                        .map(|i| {
                            let z = 0.03 + (h - 0.06) * f64::from(i) / g.q.pick(2., 4., 8.);
                            let r = r(z);
                            [
                                [r - 0.02, -0.024],
                                [r + 0.004, -0.024],
                                [r + 0.004, 0.024],
                                [r - 0.02, 0.024],
                            ]
                            .map(|[x, y]| [x, y, z])
                            .to_vec()
                        })
                        .collect();
                    s += &with(&loft(&metal, &rings), &format!("rot=0,0,{a}"));
                }
                // A cross of iron on the head, with a ring to lift it.
                let a = r(top) - 0.02;
                let z = [top - 0.004, top + 0.008];
                s += &block(&metal, [-a, -0.022, z[0]], [a, 0.022, z[1]]);
                s += &block(&metal, [-0.022, -a, z[0]], [0.022, a, z[1] + 0.003]);
                s += &format!(
                    "  hoop {metal} 0,0,{} .05 .007 sides={} rot=0,0,20\n",
                    neat(top + 0.016),
                    g.q.pick(8, 12, 24)
                );
            } else {
                // Bung in the belly.
                let c = [0., -belly - 0.002, 0.47];
                s += &cylinder(&frame, c, 0.026, 0.03, g.q.pick(6, 8, 14), " angle=90,0,0");
            }
        }
    }
    s
}
/// Timber: a standing vat that grows narrower, on four long staves, with
/// hoops of split hazel and a lid between the staves.
fn vat(g: &mut Good) -> String {
    let h = g.size[2];
    let r = move |z: f64| 0.3175 - 0.045 * z / h;
    let [wood, board, frame] = mats(g, ["Wood", "Board", "Frame"]);
    if g.q == Quality::Blockout {
        let line = [[0.01, 0.09], [r(0.), 0.09], [r(h), h], [0.01, h]];
        return lathe(&wood, [0.; 3], &line, 12)
            + &around(&block(&wood, [-0.05, -0.31, 0.], [0.05, -0.27, 0.12]), &[]);
    }
    let fine = g.q == Quality::Hero;
    let aged = tone(g, "BarrelAged", "Wood", 0.82, 2);
    let pale = tone(g, "BarrelPale", "Wood", 1.1, 2);
    let hazel = g.own(
        "BarrelHazel",
        "b98d55 detail=wood contrast=.4 edges=.2 rough=.7 smooth=40",
    );
    let n = 16;
    let line: Vec<_> = [0., 0.14, h].map(|z| [r(z), z]).to_vec();
    let mut s = staves(
        &[&wood, &aged, &wood, &pale],
        &line,
        n,
        [0.03, 0.005],
        fine,
        &|i| if i % 4 == 0 { 0. } else { 0.095 },
    );
    let dark = tone(g, "BarrelDark", "Wood", 0.4, 2);
    s += &cylinder(&dark, [0., 0., 0.49], r(h) - 0.028, 0.72, 10, "");
    let deep = 0.32 * (1. - libm::cos(PI / n as f64)) + 0.003;
    let sides = if fine { 2 * n } else { n };
    for (i, z) in [0.17, 0.235, 0.62, 0.7, 0.775].into_iter().enumerate() {
        let k = [
            [r(z) - deep, z - 0.026],
            [r(z) + 0.004, z - 0.026],
            [r(z) + 0.014, z - 0.012],
            [r(z) + 0.014, z + 0.012],
            [r(z) + 0.004, z + 0.026],
            [r(z) - deep, z + 0.026],
        ];
        s += &lathe(&hazel, [0.; 3], &k, sides);
        // The ends hook into each other.
        let turn = [-62., -118., -80., -128., -55.][i];
        let x = r(z) + 0.012;
        let mut lock = String::new();
        for k in [-1., 1.] {
            lock += &beam(
                &frame,
                [x, -0.035, z + 0.016 * k],
                [x, 0.035, z - 0.016 * k],
                0.012,
                0.014,
            );
        }
        s += &with(&lock, &format!("rot=0,0,{turn}"));
    }
    // The floor between the legs, then the lid on two battens.
    s += &round_boards(&[&board], r(0.13) - 0.025, [0.115, 0.14], 4, 0.005, 3);
    let lid = tone(g, "BarrelLid", "Board", 0.84, 0);
    let top = h - 0.036;
    let a = r(top) - 0.027;
    s += &round_boards(
        &[&board, &lid],
        a,
        [top - 0.024, top],
        5,
        0.006,
        g.q.pick(1, 3, 5),
    );
    let batten = tone(g, "BarrelBatten", "Frame", 1., 1);
    for x in [-0.12, 0.12] {
        let y = (a * a - 0.15_f64 * 0.15).sqrt() - 0.004;
        s += &bar(
            &batten,
            [x - 0.03, -y, top - 0.002],
            [x + 0.03, y, top + 0.022],
            0.006,
        );
        for i in 0..g.q.pick(0, 0, 5) {
            let y = -0.19 + 0.095 * f64::from(i);
            s += &stud(&frame, [x, y, top + 0.022], UP, 0.008, 0.008, 6);
        }
    }
    // Rope through two of the staves.
    let rope = g.own(
        "BarrelRope",
        "a58a5c detail=fabric frequency=30 contrast=.4 bump=.2 rough=.95 smooth=50",
    );
    for turn in ["0,0,0", "0,0,180"] {
        let x = r(0.5);
        let line = [
            [x - 0.015, -0.06, 0.52, 0.009],
            [x + 0.012, -0.062, 0.515, 0.009],
            [x + 0.019, -0.045, 0.44, 0.009],
            [x + 0.02, 0., 0.415, 0.009],
            [x + 0.019, 0.045, 0.44, 0.009],
            [x + 0.012, 0.062, 0.515, 0.009],
            [x - 0.015, 0.06, 0.52, 0.009],
        ];
        s += &with(
            &tube(&rope, &smooth(&line, g.q.pick(1, 1, 3)), g.q.pick(4, 5, 8)),
            &format!("rot={turn}"),
        );
    }
    s
}
/// Temple: a marble mixing bowl with flutes, bronze handles and a square foot.
fn krater(g: &mut Good) -> String {
    let [stone, metal] = mats(g, ["Frame", "Metal"]);
    let (sides, lobes) = g.q.pick((12, 0), (32, 16), (96, 24));
    let k = if g.q == Quality::Blockout { 0. } else { -0.055 };
    let line = [
        [0.165, 0.045, 0.],
        [0.165, 0.065, 0.],
        [0.13, 0.085, 0.],
        [0.066, 0.115, 0.],
        [0.058, 0.15, 0.],
        [0.085, 0.17, 0.5 * k],
        [0.185, 0.215, k],
        [0.262, 0.3, k],
        [0.292, 0.4, k],
        [0.292, 0.43, 0.5 * k],
        [0.282, 0.445, 0.],
        [0.27, 0.46, 0.],
        [0.262, 0.6, 0.],
        [0.262, 0.7, 0.],
        [0.278, 0.78, 0.],
        [0.308, 0.85, 0.],
        [0.326, 0.875, 0.],
        [0.33, 0.9, 0.],
        [0.3, 0.9, 0.],
        [0.27, 0.86, 0.],
        [0.225, 0.7, 0.],
        [0.215, 0.5, 0.],
        [0.1, 0.36, 0.],
    ];
    let line: Vec<_> = if g.q == Quality::Hero {
        line.to_vec()
    } else {
        // The coarser one leaves out what only softens the curve.
        let out = [1, 9, 12, 16, 20];
        let keep = |i: &usize| !out.contains(i);
        (0..line.len()).filter(keep).map(|i| line[i]).collect()
    };
    let mut s = vessel(&stone, [0.; 3], &line, sides, lobes, 0.);
    s += &hewn(
        &stone,
        [-0.19, -0.19, 0.],
        [0.19, 0.19, 0.05],
        g.q.pick(0., 0.006, 0.008),
    );
    let sides = g.q.pick(8, 16, 48);
    // Rounded bronze rings at the stem, below the frieze and at the lip.
    let ring = |r: f64, z: f64, a: f64| {
        let all = [
            [r - 0.012, z - a],
            [r + 0.4 * a, z - a],
            [r + a, z - 0.4 * a],
            [r + a, z + 0.4 * a],
            [r + 0.4 * a, z + a],
            [r - 0.012, z + a],
        ];
        lathe(&metal, [0.; 3], &all, sides)
    };
    s += &ring(0.06, 0.135, 0.013);
    if g.q != Quality::Blockout {
        s += &ring(0.27, 0.472, 0.009);
        s += &ring(0.264, 0.69, 0.009);
    }
    let place = |u: f64, z: f64, out: f64| {
        let (s, c) = libm::sincos(u / 0.263);
        [(0.263 + out) * c, (0.263 + out) * s, z]
    };
    // A running key between the two rings.
    let n = g.q.pick(0, 10, 14);
    let step = TAU * 0.263 / f64::from(n.max(1));
    for i in 0..n {
        let x = step * f64::from(i);
        let hook = [
            [0., 0.],
            [0., 1.],
            [0.76, 1.],
            [0.76, 0.32],
            [0.36, 0.32],
            [0.36, 0.66],
        ]
        .map(|[u, v]| [x + step * (0.12 + u), 0.51 + 0.14 * v]);
        let w = [0.012, -0.004, 0.005];
        s += &ribbon(&metal, &hook, w[0], [w[1], w[2]], false, &place);
    }
    // Handles rise from the bowl and roll up below the lip.
    let line = [
        [0.24, 0.31, 0.017],
        [0.29, 0.335, 0.017],
        [0.3175, 0.42, 0.015],
        [0.32, 0.56, 0.0135],
        [0.312, 0.68, 0.0135],
        [0.29, 0.745, 0.0135],
        [0.262, 0.74, 0.014],
    ];
    for turn in ["0,0,0", "0,0,180"] {
        for y in [-0.075, 0.075] {
            let line: Vec<_> = line.iter().map(|&[x, z, r]| [x, y, z, r]).collect();
            s += &with(
                &tube(
                    &metal,
                    &smooth(&line, g.q.pick(1, 1, 4)),
                    g.q.pick(4, 6, 10),
                ),
                &format!("rot={turn}"),
            );
        }
        let bar = [[0.319, -0.085, 0.5, 0.011], [0.319, 0.085, 0.5, 0.011]];
        s += &with(
            &tube(&metal, &bar, g.q.pick(4, 6, 10)),
            &format!("rot={turn}"),
        );
    }
    s
}
/// Desert: a big clay jar with a glazed shoulder, in a stand of turned legs.
fn jar(g: &mut Good) -> String {
    let [wood, white, metal] = mats(g, ["Wood", "Frame", "Metal"]);
    let clay = g.own(
        "BarrelClay",
        "b9683f detail=stone frequency=2.4 contrast=.3 bump=.05 rough=.82 smooth=40",
    );
    let glaze = g.own(
        "BarrelGlaze",
        "2589ae detail=stone frequency=3 contrast=.3 bump=.012 rough=.24 smooth=40",
    );
    let sides = g.q.pick(12, 20, 48);
    let line = [
        [0.02, 0.05],
        [0.1, 0.05],
        [0.17, 0.1],
        [0.235, 0.19],
        [0.292, 0.32],
        [0.322, 0.46],
        [0.324, 0.54],
        [0.3, 0.64],
        [0.245, 0.715],
        [0.19, 0.75],
        [0.17, 0.78],
        [0.168, 0.82],
        [0.185, 0.86],
        [0.215, 0.875],
        [0.222, 0.9],
        [0.185, 0.9],
        [0.15, 0.86],
        [0.14, 0.79],
        [0.2, 0.7],
        [0.2, 0.5],
        [0.02, 0.4],
    ];
    let mut s = lathe(
        &clay,
        [0.; 3],
        &slim(&line, g.q.pick(0.02, 0.009, 0.)),
        sides,
    );
    // Radius of the shoulder between the points above.
    let r = move |z: f64| {
        let i = (1..13).find(|i| line[*i][1] >= z).unwrap_or(12);
        let ([a, b], [c, d]) = (line[i - 1], line[i]);
        a + (c - a) * (z - b) / (d - b)
    };
    let skin = |mat: &str, rows: &[f64], out: f64| {
        let mut line: Vec<_> = rows.iter().map(|z| [r(*z) + out, *z]).collect();
        line.push([r(rows[rows.len() - 1]) - 0.012, rows[rows.len() - 1]]);
        line.push([r(rows[0]) - 0.012, rows[0]]);
        lathe(mat, [0.; 3], &line, sides)
    };
    s += &skin(&glaze, &[0.47, 0.54, 0.64, 0.715], 0.004);
    if g.q != Quality::Blockout {
        s += &skin(&white, &[0.45, 0.472], 0.007);
        s += &skin(&white, &[0.7, 0.722], 0.007);
        s += &skin(&metal, &[0.775, 0.785, 0.815, 0.825], 0.009);
        // A net of white lozenges with a brass stud in each.
        let n = g.q.pick(0, 10, 14);
        for i in 0..n {
            let a = TAU * f64::from(i) / f64::from(n);
            let half = PI / f64::from(n);
            let line = [[-1., 0.], [0., 1.], [1., 0.], [0., -1.]];
            let cut = g.q.pick(1, 1, 3);
            let line: Vec<_> = (0..4 * cut)
                .map(|k| {
                    let (i, t) = (k / cut, (k % cut) as f64 / cut as f64);
                    let (p, q) = (line[i], line[(i + 1) % 4]);
                    [0, 1].map(|j| p[j] + (q[j] - p[j]) * t)
                })
                .map(|[u, v]| [a + 0.96 * half * u, 0.585 + 0.098 * v])
                .rev()
                .collect();
            let place = |u: f64, z: f64, out: f64| {
                let (s, c) = libm::sincos(u);
                let z = z.clamp(0.474, 0.698);
                [(r(z) + out) * c, (r(z) + out) * s, z]
            };
            // Angles become lengths, so that the strip is equally wide.
            let k = 0.3;
            let flat: Vec<_> = line.iter().map(|[u, v]| [u * k, *v]).collect();
            s += &ribbon(&white, &flat, 0.011, [-0.004, 0.0085], true, &|u, z, o| {
                place(u / k, z, o)
            });
            let p = [r(0.585) + 0.004, 0., 0.585];
            s += &with(
                &stud(&metal, p, RIGHT, 0.017, 0.012, g.q.pick(4, 6, 10)),
                &format!("rot=0,0,{}", neat(a.to_degrees())),
            );
        }
    }
    // Three legs with two rings carry the belly.
    let turned = [
        [0.004, 0.],
        [0.016, 0.],
        [0.022, 0.02],
        [0.013, 0.045],
        [0.017, 0.07],
        [0.024, 0.11],
        [0.02, 0.17],
        [0.013, 0.2],
        [0.023, 0.215],
        [0.023, 0.235],
        [0.012, 0.25],
        [0.012, 0.29],
        [0.004, 0.29],
    ];
    let turned: Vec<_> = if g.q == Quality::Hero {
        turned.to_vec()
    } else {
        [0, 1, 2, 3, 5, 7, 8, 9, 12].map(|i| turned[i]).to_vec()
    };
    for i in 0..4 {
        let turn = 45 + 90 * i;
        s += &with(
            &lathe(&wood, [0.292, 0., 0.], &turned, g.q.pick(4, 7, 12)),
            &format!("rot=0,0,{turn}"),
        );
        let spoke = bar(
            &wood,
            [0.07, -0.012, 0.06],
            [0.29, 0.012, 0.085],
            g.q.pick(0., 0.004, 0.004),
        );
        s += &with(&spoke, &format!("rot=0,0,{turn}"));
    }
    let hoop = |r: f64, z: f64, a: f64, b: f64| {
        let line = [
            [r - a, z - b],
            [r + a, z - b],
            [r + a, z + b],
            [r - a, z + b],
        ];
        lathe(&wood, [0.; 3], &line, sides)
    };
    s += &hoop(0.292, 0.225, 0.017, 0.012);
    if g.q == Quality::Hero {
        s += &hoop(0.292, 0.072, 0.012, 0.01);
    }
    s
}
/// Industrial: a steel drum with rolled beads, a clamping ring and two bungs.
fn drum(g: &mut Good) -> String {
    let [frame, metal] = mats(g, ["Frame", "Metal"]);
    let sides = g.q.pick(12, 24, 48);
    let mut line = vec![[0.01, 0.018], [0.3, 0.018], [0.3, 0.], [0.32, 0.]];
    line.extend([[0.32, 0.018], [0.312, 0.026]]);
    for z in [0.305, 0.595] {
        if g.q != Quality::Blockout {
            line.push([0.312, z - 0.02]);
            if g.q == Quality::Hero {
                line.push([0.32, z - 0.013]);
            }
            line.extend([[0.328, z - 0.006], [0.328, z + 0.006]]);
            if g.q == Quality::Hero {
                line.push([0.32, z + 0.013]);
            }
            line.push([0.312, z + 0.02]);
        }
    }
    line.extend([[0.312, 0.872], [0.312, 0.9], [0.297, 0.9]]);
    line.extend([[0.297, 0.868], [0.27, 0.864], [0.265, 0.87], [0.01, 0.87]]);
    let mut s = lathe(&frame, [0.; 3], &line, sides);
    if g.q == Quality::Blockout {
        return s;
    }
    let paint = g.own(
        "BarrelPaint",
        "cf9327 detail=plain edges=.5 rust=.25 rough=.58 smooth=24",
    );
    let r = |_: f64| 0.312;
    s += &band(&paint, &r, [0.365, 0.535], [0.012, 0.0025], sides);
    // The ring around the lid is drawn together by a bolt.
    let clamp = [
        [0.307, 0.862],
        [0.322, 0.862],
        [0.33, 0.87],
        [0.33, 0.886],
        [0.322, 0.894],
        [0.307, 0.894],
    ];
    s += &lathe(&metal, [0.; 3], &clamp, sides);
    let turn = |s: &str, a: f64| with(s, &format!("rot=0,0,{a}"));
    let mut bolt = String::new();
    for y in [-0.028, 0.028] {
        bolt += &bar(
            &metal,
            [0.3175, y - 0.012, 0.852],
            [0.342, y + 0.012, 0.893],
            0.003,
        );
    }
    bolt += &tube(
        &metal,
        &[[0.332, -0.062, 0.872, 0.006], [0.332, 0.062, 0.872, 0.006]],
        6,
    );
    s += &turn(&bolt, -40.);
    // Bungs on the head, both lower than the rim.
    for (x, y, r) in [(0.17, 0.1, 0.045), (-0.19, -0.07, 0.03)] {
        let n = g.q.pick(6, 8, 16);
        s += &cylinder(&metal, [x, y, 0.872], r, 0.012, n, "");
        s += &cylinder(&metal, [x, y, 0.88], 0.62 * r, 0.018, 6, "");
    }
    // Weld, then a warning sign and a stencilled line in front.
    s += &turn(
        &block(&frame, [0.305, -0.005, 0.03], [0.3155, 0.005, 0.86]),
        60.,
    );
    let place = |u: f64, z: f64, out: f64| {
        let (s, c) = libm::sincos(u / 0.3145 - 0.5 * PI);
        [(0.3145 + out) * c, (0.3145 + out) * s, z]
    };
    let sign = |a: f64| lozenge([0., 0.45], [a, a]);
    let dark = g.own("BarrelMark", "1f2224 rough=.7");
    s += &ribbon(&dark, &sign(0.052), 0.009, [-0.004, 0.0015], true, &place);
    s += &ribbon(
        &dark,
        &[[0., 0.485], [0., 0.442]],
        0.011,
        [-0.004, 0.0015],
        false,
        &place,
    );
    s += &ribbon(
        &dark,
        &[[0., 0.43], [0., 0.419]],
        0.011,
        [-0.004, 0.0015],
        false,
        &place,
    );
    for z in [[0.372, 0.381], [0.519, 0.528]] {
        s += &band(&dark, &r, z, [0.012, 0.004], sides);
    }
    s
}
/// Station: a pressure canister in a cage, its valve inside a collar.
fn canister(g: &mut Good) -> String {
    let [shell, shade, dark, metal] = mats(g, ["Wood", "Board", "Frame", "Metal"]);
    let glow = g.mat("Glow");
    let sides = g.q.pick(8, 16, 32);
    let solid = |mat: &str, line: &[Flat]| {
        let mut all = vec![[0.01, line[0][1]]];
        all.extend(line);
        all.push([0.01, line[line.len() - 1][1]]);
        lathe(mat, [0.; 3], &all, sides)
    };
    let core = if g.q == Quality::Blockout { 0.86 } else { 0.79 };
    let mut s = solid(&dark, &[[0.27, 0.03], [0.27, core]]);
    let c = 0.022;
    for [a, b] in [[0.075, 0.405], [0.475, 0.755]] {
        let line = [
            [0.265, a],
            [0.3 - c, a],
            [0.3, a + c],
            [0.3, b - c],
            [0.3 - c, b],
            [0.265, b],
        ];
        s += &lathe(&shell, [0.; 3], &line, sides);
    }
    let ring = |mat: &str, r: Flat, z: Flat, c: f64| {
        let line = [
            [r[0], z[0]],
            [r[1] - c, z[0]],
            [r[1], z[0] + c],
            [r[1], z[1] - c],
            [r[1] - c, z[1]],
            [r[0], z[1]],
        ];
        lathe(mat, [0.; 3], &line, sides)
    };
    s += &ring(&dark, [0.2, 0.305], [0., 0.055], 0.012);
    s += &ring(&dark, [0.262, 0.305], [0.845, 0.9], 0.01);
    if g.q == Quality::Blockout {
        return s;
    }
    s += &ring(&glow, [0.262, 0.279], [0.43, 0.45], 0.003);
    s += &ring(&shade, [0.2, 0.285], [0.765, 0.8], 0.012);
    // Four guards carry the collar.
    let k = g.q.pick(0., 0.006, 0.008);
    for i in 0..4 {
        let turn = format!("rot=0,0,{}", 45 + 90 * i);
        let mut t = bar(&dark, [0.268, -0.036, 0.02], [0.322, 0.036, 0.87], k);
        t += &bar(&shade, [0.31, -0.018, 0.1], [0.33, 0.018, 0.73], 0.5 * k);
        if g.q == Quality::Hero {
            for z in [0.07, 0.76, 0.84] {
                t += &stud(&metal, [0.322, 0., z], RIGHT, 0.01, 0.008, 6);
            }
        }
        s += &with(&t, &turn);
    }
    // The valve with its wheel, lower than the collar.
    let n = g.q.pick(6, 8, 16);
    s += &cylinder(&metal, [0., 0., 0.81], 0.075, 0.05, n, "");
    s += &cylinder(&dark, [0., 0., 0.845], 0.03, 0.06, n, "");
    let red = g.own(
        "BarrelAccent",
        "c4501c detail=plain edges=.3 dirt=.15 rough=.5 smooth=24",
    );
    s += &format!(
        "  hoop {red} 0,0,.868 .105 .012 sides={}\n",
        g.q.pick(8, 14, 28)
    );
    for turn in ["", " angle=0,0,60", " angle=0,0,120"] {
        s += &format!("  box {red} 0,0,.866 .2,.014,.01{turn}\n");
    }
    // Label and gauge in front.
    let place = |u: f64, z: f64, out: f64| {
        let (s, c) = libm::sincos(u / 0.3 - 0.5 * PI);
        [(0.3 + out) * c, (0.3 + out) * s, z]
    };
    let strip = |mat: &str, x: f64, z: Flat, w: f64, out: f64| {
        ribbon(
            mat,
            &[[x, z[0]], [x, z[1]]],
            w,
            [-0.012, out],
            false,
            &place,
        )
    };
    s += &strip(&red, -0.085, [0.51, 0.72], 0.02, 0.002);
    s += &strip(&dark, 0.02, [0.53, 0.7], 0.12, 0.003);
    s += &strip(&glow, 0.055, [0.55, 0.65], 0.014, 0.006);
    s += &strip(&shade, 0.055, [0.65, 0.685], 0.014, 0.006);
    for i in 0..g.q.pick(0, 2, 4) {
        let z = 0.555 + 0.036 * f64::from(i);
        s += &strip(&metal, 0.0, [z, z + 0.012], 0.055, 0.005);
    }
    s += &strip(&red, 0., [0.3, 0.33], 0.19, 0.002);
    s
}
/// Dwarven: an eight-sided stone keg between bronze hoops, a pressure window
/// with embers in front.
fn keg(g: &mut Good) -> String {
    let [stone, metal, glow] = mats(g, ["Frame", "Metal", "Glow"]);
    let dark = tone(g, "BarrelDark", "Frame", 0.66, 2);
    let trim = tone(g, "BarrelTrim", "Frame", 1.5, 2);
    // The corners keep their share of the width, so all faces stay flat.
    let shaft = |mat: &str, levels: &[Flat]| {
        let rings: Vec<_> = levels
            .iter()
            .map(|&[r, z]| {
                let k = 0.4142 * r;
                [
                    [-k, -r],
                    [k, -r],
                    [r, -k],
                    [r, k],
                    [k, r],
                    [-k, r],
                    [-r, k],
                    [-r, -k],
                ]
                .map(|[x, y]| [x, y, z])
                .to_vec()
            })
            .collect();
        loft(mat, &rings)
    };
    let mut s = shaft(
        &stone,
        &[
            [0.255, 0.08],
            [0.292, 0.25],
            [0.306, 0.45],
            [0.292, 0.65],
            [0.255, 0.83],
        ],
    );
    s += &shaft(
        &trim,
        &[[0.3175, 0.], [0.33, 0.012], [0.33, 0.055], [0.285, 0.1]],
    );
    // The crown is hollow, with a plate of bronze in it.
    s += &shaft(
        &trim,
        &[
            [0.285, 0.8],
            [0.33, 0.845],
            [0.33, 0.888],
            [0.3175, 0.9],
            [0.25, 0.9],
            [0.24, 0.862],
        ],
    );
    if g.q == Quality::Blockout {
        return s + &shaft(&metal, &[[0.3175, 0.4], [0.3175, 0.5]]);
    }
    s += &shaft(&dark, &[[0.262, 0.1], [0.272, 0.112], [0.272, 0.15]]);
    let r = |z: f64| 0.306 - 0.33 * (z - 0.45_f64).powi(2);
    for z in [[0.165, 0.23], [0.67, 0.735]] {
        let o = 0.013;
        s += &shaft(
            &metal,
            &[
                [r(z[0]) + 0.3 * o, z[0]],
                [r(z[0]) + o, z[0] + 0.008],
                [r(z[1]) + o, z[1] - 0.008],
                [r(z[1]) + 0.3 * o, z[1]],
            ],
        );
        let mid = 0.5 * (z[0] + z[1]);
        for i in 0..8 {
            let turn = format!("rot=0,0,{}", 45 * i);
            for x in if g.q == Quality::Hero {
                vec![-0.09, 0., 0.09]
            } else {
                vec![0.]
            } {
                let p = [r(mid) + o - 0.001, x, mid];
                let n = g.q.pick(4, 6, 8);
                s += &with(&stud(&metal, p, RIGHT, 0.016, 0.015, n), &turn);
            }
        }
    }
    s += &shaft(&metal, &[[0.235, 0.855], [0.235, 0.874], [0.22, 0.88]]);
    s += &shaft(&dark, &[[0.1, 0.87], [0.1, 0.888], [0.085, 0.894]]);
    // Nested diamonds on four faces, the front one glows.
    let y = -0.306;
    let mut face = String::new();
    face += &panel(
        &dark,
        &lozenge([0., 0.45], [0.118, 0.17]),
        [y - 0.004, y + 0.03],
        0.004,
    );
    let outer = lozenge([0., 0.45], [0.1, 0.146]);
    face += &ribbon(&metal, &outer, 0.022, [-0.02, 0.013], true, &wall(y));
    let core = panel(
        &glow,
        &lozenge([0., 0.45], [0.05, 0.075]),
        [y - 0.012, y + 0.02],
        0.007,
    );
    let plain = panel(
        &trim,
        &lozenge([0., 0.45], [0.05, 0.075]),
        [y - 0.012, y + 0.02],
        0.007,
    );
    s += &face;
    s += &core;
    for turn in [90, 180, 270] {
        s += &with(&format!("{face}{plain}"), &format!("rot=0,0,{turn}"));
    }
    // Ribs of dark stone on the slanting faces.
    for turn in [45, 135, 225, 315] {
        let rings: Vec<_> = [0.235, 0.34, 0.45, 0.56, 0.665]
            .iter()
            .map(|&z| {
                [
                    [r(z) - 0.02, -0.05],
                    [r(z) + 0.012, -0.038],
                    [r(z) + 0.012, 0.038],
                    [r(z) - 0.02, 0.05],
                ]
                .map(|[x, y]| [x, y, z])
                .to_vec()
            })
            .collect();
        s += &with(&loft(&trim, &rings), &format!("rot=0,0,{turn}"));
    }
    s
}
/// Elven: a bud of wooden leaves on roots, with a smooth lip.
fn pod(g: &mut Good) -> String {
    let [wood, frame, metal] = mats(g, ["Wood", "Frame", "Metal"]);
    let green = g.own(
        "BarrelLeaf",
        "7d9469 detail=foliage frequency=3 contrast=.3 bump=.05 rough=.6 smooth=60",
    );
    let pale = tone(g, "BarrelPale", "Wood", 0.8, 2);
    let line = [
        [0.1, 0.05],
        [0.175, 0.085],
        [0.247, 0.17],
        [0.287, 0.29],
        [0.296, 0.41],
        [0.28, 0.53],
        [0.243, 0.64],
        [0.203, 0.73],
        [0.187, 0.79],
        [0.2, 0.845],
        [0.235, 0.885],
    ];
    let r = move |z: f64| {
        let i = (1..line.len()).find(|i| line[*i][1] >= z).unwrap_or(10);
        let ([a, b], [c, d]) = (line[i - 1], line[i]);
        a + (c - a) * (z - b) / (d - b)
    };
    let mut body = line.to_vec();
    body.extend([
        [0.246, 0.9],
        [0.222, 0.9],
        [0.178, 0.85],
        [0.162, 0.79],
        [0.02, 0.77],
    ]);
    let body: Vec<_> = if g.q == Quality::Hero {
        body
    } else {
        [0, 1, 3, 5, 7, 8, 9, 11, 12, 14, 15]
            .map(|i| body[i])
            .to_vec()
    };
    let mut s = lathe(&pale, [0.; 3], &body, g.q.pick(10, 18, 36));
    if g.q == Quality::Blockout {
        let foot = [[0.02, 0.], [0.325, 0.], [0.13, 0.1], [0.02, 0.1]];
        return s + &lathe(&frame, [0.; 3], &foot, 8);
    }
    // A leaf that hugs the body between two heights, its tip bends away.
    let hug = |mat: &str, a: f64, [low, high]: Flat, wide: f64, [out, tip]: Flat, n: usize| {
        let rings: Vec<_> = (0..=n)
            .map(|i| {
                let t = i as f64 / n as f64;
                let z = low + (high - low) * t;
                let w = wide * (0.42 + 2.3 * t * (1. - 0.62 * t)).min(1.15) * (1. - t.powi(5));
                let w = w.max(0.012);
                let d = out + tip * t.powi(4);
                // The ridge fades out at both ends.
                let rib = if i == 0 || i == n { 0. } else { 1. };
                let p = |u: f64, o: f64| {
                    let r = r(z) + o;
                    let (s, c) = libm::sincos(a + u * w / r);
                    [r * c, r * s, z]
                };
                let soft = d + 0.007 * (1. - t) * rib;
                vec![
                    p(0., d + 0.014 * rib),
                    p(0.1, d + 0.006 * rib),
                    p(0.5, soft),
                    p(1., d - 0.004),
                    p(0.5, d - 0.012),
                    p(-0.5, d - 0.012),
                    p(-1., d - 0.004),
                    p(-0.5, soft),
                    p(-0.1, d + 0.006 * rib),
                ]
            })
            .collect();
        loft(mat, &rings)
    };
    let n = g.q.pick(3, 6, 13);
    for i in 0..6 {
        let a = TAU * f64::from(i) / 6.;
        s += &hug(&wood, a, [0.075, 0.755], 0.142, [0.013, 0.035], n);
        s += &hug(
            &green,
            a + TAU / 12.,
            [0.07, 0.43],
            0.085,
            [0.026, 0.02],
            n - n / 3,
        );
        s += &hug(
            &metal,
            a + TAU / 12.,
            [0.6, 0.835],
            0.046,
            [0.0075, 0.032],
            n - n / 3,
        );
        // Roots part from the foot.
        let line = [
            [0.09, 0.075, 0.03],
            [0.17, 0.062, 0.03],
            [0.255, 0.026, 0.02],
            [0.327, 0.009, 0.008],
        ];
        let line: Vec<_> = line
            .iter()
            .enumerate()
            .map(|(k, [r, z, w])| {
                let (s, c) = libm::sincos(a + TAU / 12. + 0.13 * k as f64);
                [r * c, r * s, *z, *w]
            })
            .collect();
        s += &tube(&frame, &smooth(&line, g.q.pick(1, 1, 3)), g.q.pick(4, 6, 9));
    }
    // Lip and neck ring.
    let ring = |mat: &str, r: f64, z: f64, a: f64| {
        let line = [[-0.6, -1.], [0.6, -1.], [1.1, 0.], [0.6, 1.], [-0.6, 1.]]
            .map(|[u, v]| [r + a * u, z + a * v]);
        lathe(mat, [0.; 3], &line, g.q.pick(10, 18, 36))
    };
    s += &ring(&frame, 0.236, 0.888, 0.012);
    s + &ring(&metal, 0.19, 0.785, 0.009)
}
/// Underworld: broken slabs in the grip of bone, something cold burns inside.
fn cage(g: &mut Good) -> String {
    let [dark, slab, bone, metal] = mats(g, ["Wood", "Board", "Frame", "Metal"]);
    let glow = g.own("BarrelCold", "3fae7c glow=.05,.62,.3 rough=.5");
    let n = 9;
    let r = |z: f64| 0.192 + 0.105 * libm::sin(PI * (0.16 + 0.68 * z / 0.9));
    let mut s = String::new();
    for i in 0..n {
        let half = PI / f64::from(n);
        let mid = TAU * f64::from(i) / f64::from(n);
        let tall = g.rng.between(0.8, 0.86);
        let deep = [0; 4].map(|_| g.rng.between(-0.014, 0.012));
        let lean = g.rng.between(-0.12, 0.12);
        let rows = [0.03, 0.27, 0.56, tall];
        let rings: Vec<_> = (0..4)
            .map(|k| {
                let z = rows[k];
                let r = r(z) + deep[k];
                let w = half * (0.965 - 0.07 * (k as f64 - 1.4).abs());
                let slant = if k == 3 { 0.05 } else { 0. };
                let p = |r: f64, a: f64, z: f64| {
                    let (s, c) = libm::sincos(mid + a + lean * (z - 0.45));
                    [r * c, r * s, z]
                };
                vec![
                    p(r - 0.05, -w, z),
                    p(r - 0.014, -w, z - slant),
                    p(r + 0.012, -0.35 * w, z),
                    p(r + 0.004, 0.45 * w, z + slant),
                    p(r - 0.02, w, z),
                    p(r - 0.05, w, z),
                ]
            })
            .collect();
        s += &loft(if i % 3 == 1 { &dark } else { &slab }, &rings);
    }
    // The light between the slabs, and the level of the brew.
    let line = [
        [0.01, 0.04],
        [0.225, 0.04],
        [0.245, 0.45],
        [0.225, 0.79],
        [0.01, 0.8],
    ];
    s += &lathe(&glow, [0.; 3], &line, n as usize);
    let sides = g.q.pick(9, 12, 36);
    let ring = |mat: &str, r: f64, z: Flat, a: f64| {
        let c = (0.3 * (z[1] - z[0])).min(0.6 * a);
        let line = [
            [r - a, z[0] + c],
            [r - a + c, z[0]],
            [r + a - c, z[0]],
            [r + a, z[0] + c],
            [r + a, z[1] - c],
            [r + a - c, z[1]],
            [r - a + c, z[1]],
            [r - a, z[1] - c],
        ];
        lathe(mat, [0.; 3], &line, sides)
    };
    s += &ring(&bone, 0.268, [0.85, 0.9], 0.028);
    s += &ring(&dark, 0.262, [0., 0.06], 0.042);
    if g.q == Quality::Blockout {
        return s;
    }
    s += &ring(&metal, 0.3, [0.42, 0.465], 0.012);
    // A lid in pieces, with the light in its cracks.
    let edge = |k: i32| {
        let (s, c) = libm::sincos(TAU * f64::from(k) / 10. + 0.2);
        [0.234 * c, 0.234 * s]
    };
    for (i, (from, to, p)) in [
        (0, 3, [0.05, 0.03]),
        (3, 5, [-0.01, 0.05]),
        (5, 8, [-0.04, -0.01]),
        (8, 10, [0.03, -0.03]),
    ]
    .into_iter()
    .enumerate()
    {
        let mut line = vec![p];
        line.extend((from..=to).map(edge));
        let line = inset(&line, 0.008);
        let z = 0.838 + 0.006 * f64::from([1, 3, 0, 2][i]);
        let ring = |line: &[Flat], z: f64| line.iter().map(|[x, y]| [*x, *y, z]).collect();
        s += &loft(
            if i == 1 { &dark } else { &slab },
            &[
                ring(&line, 0.79),
                ring(&line, z - 0.006),
                ring(&inset(&line, 0.006), z),
            ],
        );
    }
    // Ribs like fingers, with knuckles and a thorn on each.
    let ribs = 6;
    for i in 0..ribs {
        let turn = format!(
            "rot=0,0,{}",
            neat(360. / f64::from(ribs) * f64::from(i) + 12.)
        );
        let line = [
            [0.314, 0., 0.006, 0.006],
            [0.298, 0., 0.05, 0.033],
            [0.298, 0., 0.1, 0.03],
            [0.304, 0., 0.17, 0.018],
            [0.307, 0., 0.33, 0.019],
            [0.304, 0., 0.41, 0.033],
            [0.304, 0., 0.475, 0.033],
            [0.303, 0., 0.55, 0.018],
            [0.29, 0., 0.7, 0.018],
            [0.274, 0., 0.79, 0.034],
            [0.268, 0., 0.85, 0.032],
            [0.262, 0., 0.876, 0.018],
        ];
        let path = smooth(&line, g.q.pick(1, 1, 3));
        let mut t = tube(&bone, &path, g.q.pick(4, 4, 10));
        for (z, up) in [(0.3, 0.09), (0.6, 0.1)] {
            let x = 0.309;
            t += &tube(
                &dark,
                &[
                    [x - 0.01, 0., z, 0.013],
                    [x + 0.013, 0.014, z + 0.5 * up, 0.009],
                    [x + 0.012, 0.03, z + up, 0.0008],
                ],
                g.q.pick(3, 3, 5),
            );
        }
        s += &with(&t, &turn);
    }
    // Spikes on the iron between the ribs.
    for i in 0..ribs {
        let turn = neat(360. / f64::from(ribs) * (f64::from(i) + 0.5) + 12.);
        let line = [[0.305, 0., 0.443, 0.018], [0.332, 0., 0.45, 0.001]];
        s += &with(&tube(&metal, &line, 4), &format!("rot=0,0,{turn}"));
    }
    s
}

/// Half the width of a crate, and its height.
const CRATE: Flat = [0.35, 0.6];

pub(super) fn crate_(g: &mut Good) {
    let s = match g.style {
        "castle" => braced(g),
        "temple" => coffer(g),
        "industrial" => pressed(g),
        "timber" => jointed(g),
        "elven" => arbour(g),
        "dwarven" => vault(g),
        "desert" => lattice(g),
        "station" => pack(g),
        "nordic" => logs(g),
        "underworld" => ossuary(g),
        _ => slats(g),
    };
    g.add(&s);
}
/// Boards of a crate in two tones: those along X, then the same along Y.
fn crate_boards(g: &mut Good, k: f64) -> [[String; 2]; 2] {
    [
        [g.mat("Board"), tone(g, "CrateSide", "Board", 1., 1)],
        [
            tone(g, "CrateAged", "Board", k, 0),
            tone(g, "CrateAgedSide", "Board", k, 1),
        ],
    ]
}
/// One of the four sides, turned from the front.
fn turned(front: &str, i: usize, swap: &[[String; 2]]) -> String {
    let mut s = front.to_owned();
    if i % 2 == 1 {
        for [a, b] in swap {
            s = s.replace(&format!(" {a} "), &format!(" {b} "));
        }
    }
    match i {
        0 => s,
        _ => with(&s, &format!("rot=0,0,{}", [0, 90, 180, -90][i])),
    }
}
/// Lying boards above each other or side by side: `at` gives the corners of
/// the board between two shares of the way.
fn rows(
    g: &mut Good,
    mats: &[&String],
    n: usize,
    gap: f64,
    [from, to]: Flat,
    cut: f64,
    at: &dyn Fn(f64, f64) -> [Point; 2],
) -> String {
    let step = (to - from) / n as f64;
    let mut edge = from;
    let mut s = String::new();
    for i in 0..n {
        let end = if i + 1 == n {
            to
        } else {
            from + step * (i as f64 + 1. + g.rng.between(-0.12, 0.12))
        };
        let [a, b] = at(
            edge + if i > 0 { 0.5 * gap } else { 0. },
            end - if i + 1 < n { 0.5 * gap } else { 0. },
        );
        let mat = mats[(g.rng.unit() * mats.len() as f64) as usize % mats.len()];
        s += &plank(g, mat, a, b, cut);
        edge = end;
    }
    s
}
/// Stone: boards with gaps on battens, held by nails.
fn slats(g: &mut Good) -> String {
    let [r, h] = CRATE;
    let [wood, metal, frame] = mats(g, ["Wood", "Metal", "Frame"]);
    if g.q == Quality::Blockout {
        return block(&g.mat("Board"), [-r, -r, 0.], [r, r, h]);
    }
    let boards = crate_boards(g, 0.8);
    let light = &boards[0][0];
    let (b, t, cut) = (r - 0.026, 0.02, 0.004);
    // Straw fills it, so that no light falls through the gaps.
    let straw = g.own(
        "CrateStraw",
        "8a6f3a detail=fabric frequency=40 contrast=.6 bump=.3 rough=.95",
    );
    let c = b - t - 0.004;
    let mut s = block(&straw, [-c, -c, 0.045], [c, c, h - 0.035]);
    for i in 0..4 {
        let mut f = rows(
            g,
            &[light, light, &boards[1][0]],
            4,
            0.02,
            [0.035, 0.57],
            cut,
            &|a, z| [[-b, -b, a], [b - t, t - b, z]],
        );
        for x in [[-r, -r + 0.075], [b - 0.075, b]] {
            f += &plank(
                g,
                &wood,
                [x[0], -r, 0.],
                [x[1], -b + 0.001, h - 0.022],
                0.005,
            );
            let mid = 0.5 * (x[0] + x[1]);
            for k in 0..4 {
                let z = 0.1 + 0.134 * f64::from(k);
                for d in g.q.pick(vec![], vec![0.], vec![-1., 1.]) {
                    let p = [mid + 0.018 * d, -r + 0.003, z + 0.026 * d];
                    f += &stud(&metal, p, FRONT, 0.0075, 0.007, g.q.pick(3, 4, 6));
                }
            }
        }
        if i % 2 == 1 {
            // A grip with room for the fingers behind it.
            let z = 0.405;
            f += &plank(
                g,
                light,
                [-0.12, -r + 0.002, z],
                [0.12, -b - 0.008, z + 0.042],
                0.006,
            );
            for x in [-0.12, 0.08] {
                f += &bar(
                    light,
                    [x, -r + 0.006, z - 0.012],
                    [x + 0.04, -b + 0.001, z + 0.054],
                    0.003,
                );
            }
        }
        s += &turned(&f, i, &boards);
    }
    // Lid and floor.
    s += &rows(
        g,
        &[light, light, &boards[1][0]],
        5,
        0.014,
        [-r, r],
        cut,
        &|a, y| [[-r, a, h - 0.0235], [r, y, h]],
    );
    for x in [-0.27, 0.22] {
        s += &block(
            light,
            [x, t - b - 0.001, h - 0.05],
            [x + 0.05, b - t + 0.001, h - 0.022],
        );
    }
    s += &rows(g, &[light], 4, 0.01, [t - b, b - t], 0., &|a, y| {
        [[t - b, a, 0.036], [b - t, y, 0.054]]
    });
    for x in [-0.245, 0.245] {
        for i in 0..g.q.pick(0, 0, 5) {
            let y = -0.28 + 0.14 * f64::from(i);
            s += &stud(&metal, [x, y, h - 0.0035], UP, 0.0085, 0.006, 6);
        }
    }
    s + &bar(
        &frame,
        [-0.05, -r + 0.027, 0.0],
        [0.05, r - 0.027, 0.036],
        0.004,
    )
}
/// Castle: heavy frames with a brace, corners and rings of iron.
fn braced(g: &mut Good) -> String {
    let [r, h] = CRATE;
    let [metal, frame] = mats(g, ["Metal", "Frame"]);
    let fine = g.q != Quality::Blockout;
    let boards = crate_boards(g, 0.76);
    let light = boards[0][0].clone();
    let beam = tone(g, "CrateBeam", "Frame", 1.12, 0);
    let beam_side = tone(g, "CrateBeamSide", "Frame", 1.12, 1);
    let swap = [
        boards[0].clone(),
        boards[1].clone(),
        [beam.clone(), beam_side],
    ];
    if !fine {
        return block(&light, [-0.32, -0.32, 0.02], [0.32, 0.32, h - 0.03])
            + &around(
                &(block(&frame, [-r, -r, 0.], [-r + 0.09, -r + 0.09, h])
                    + &block(&beam, [-r + 0.09, -r + 0.005, 0.01], [r - 0.09, -0.3, 0.09])
                    + &block(
                        &beam,
                        [-r + 0.09, -r + 0.005, h - 0.09],
                        [r - 0.09, -0.3, h],
                    )),
                &[],
            );
    }
    let (w, y, cut) = (0.085, -r + 0.004, 0.007);
    let mut s = String::new();
    for i in 0..4 {
        let mut f = rows(
            g,
            &[&light, &boards[1][0]],
            4,
            0.008,
            [0.03, h - 0.03],
            0.004,
            &|a, z| [[-0.316, -0.316, a], [0.296, -0.29, z]],
        );
        f += &plank(
            g,
            &frame,
            [-r + 0.004, y, 0.],
            [-r + 0.004 + w, y + w, h - 0.004],
            cut,
        );
        let (a, b) = (-r + 0.002 + w, r - 0.002 - w);
        for z in [[0.005, w], [h - 0.004 - w, h - 0.006]] {
            f += &plank(g, &beam, [a, y + 0.002, z[0]], [b, -0.31, z[1]], cut);
        }
        // The brace leans the other way on the next side.
        let k = 0.055;
        let (lo, hi) = (w - 0.004, h - w);
        let brace = [
            [a, lo],
            [a + k, lo],
            [b, hi - k],
            [b, hi],
            [b - k, hi],
            [a, lo + k],
        ];
        f += &panel(&beam, &brace, [y + 0.008, -0.312], 0.006);
        // Iron around both ends of every corner.
        for (z, up) in [(0.006, 1.), (h - 0.006, -1.)] {
            for (x, side) in [(-r, 1.), (r, -1.)] {
                let mut line = vec![
                    [x + 0.001 * side, z],
                    [x + 0.135 * side, z],
                    [x + 0.135 * side, z + 0.045 * up],
                    [x + 0.045 * side, z + 0.135 * up],
                    [x + 0.001 * side, z + 0.135 * up],
                ];
                if side * up < 0. {
                    line.reverse();
                }
                f += &panel(&metal, &line, [-r, y + 0.004], 0.002);
                for [u, v] in [[0.028, 0.024], [0.112, 0.022], [0.024, 0.112]] {
                    f += &stud(
                        &metal,
                        [x + u * side, -r + 0.002, z + v * up],
                        FRONT,
                        0.011,
                        0.007,
                        g.q.pick(3, 4, 6),
                    );
                }
            }
        }
        for d in if g.q == Quality::Hero {
            vec![0.12, 0.38, 0.62, 0.88]
        } else {
            vec![]
        } {
            let p = [a + (b - a) * d, y + 0.009, lo + (hi - lo) * d];
            f += &stud(&metal, p, FRONT, 0.011, 0.012, 6);
        }
        if i % 2 == 1 {
            f += &hewn(
                &metal,
                [-0.035, y - 0.002, 0.355],
                [0.035, -0.3, 0.4],
                0.004,
            );
            let at = [0., y + 0.007, 0.384];
            f += &link(
                &metal,
                at,
                [0.056, 0.0075, 0.],
                g.q.pick(8, 12, 24),
                g.q.pick(4, 5, 8),
            );
        }
        s += &turned(&f, i, &swap);
    }
    for x in [-0.24, 0.2] {
        s += &block(&light, [x, -0.3, h - 0.06], [x + 0.04, 0.3, h - 0.033]);
    }
    // The lid reaches below the upper beams on every side.
    let c = 0.3095;
    s + &rows(
        g,
        &[&light, &boards[1][0]],
        4,
        0.006,
        [-c, c],
        0.004,
        &|a, y| [[-c, a, h - 0.035], [c, y, h - 0.008]],
    ) + &block(&light, [-0.3, -0.3, 0.012], [0.3, 0.3, 0.035])
}
/// A strip that stands on edge: points in X and Y, drawn upwards.
fn sheet(mat: &str, line: &[Flat], t: f64, [low, high]: Flat) -> String {
    let ring = |z: f64| -> Vec<Point> {
        let front = line.iter().map(|[x, y]| [*x, *y, z]);
        let back = line.iter().rev().map(|[x, y]| [*x, y + t, z]);
        front.chain(back).collect()
    };
    loft(mat, &[ring(low), ring(high)]).replace('\n', " caps=strip\n")
}
/// Temple: a chest for offerings between a marble foot and a cornice with
/// dentils, a bronze rosette on every side.
fn coffer(g: &mut Good) -> String {
    let [r, h] = CRATE;
    let [stone, metal] = mats(g, ["Frame", "Metal"]);
    let boards = crate_boards(g, 0.84);
    let foot = [
        [0.342, 0.],
        [r, 0.008],
        [r, 0.045],
        [0.332, 0.056],
        [0.332, 0.066],
        [0.31, 0.085],
    ];
    let head = [
        [0.3, 0.488],
        [0.316, 0.5],
        [0.316, 0.535],
        [0.334, 0.553],
        [0.338, 0.566],
        [r, 0.57],
        [r, h],
        [0.27, h],
        [0.262, 0.588],
    ];
    let mut s = tower(&stone, 0., &foot) + &tower(&stone, 0., &head);
    if g.q == Quality::Blockout {
        return s + &block(&boards[0][0], [-0.3, -0.3, 0.05], [0.3, 0.3, 0.5]);
    }
    let mut f = String::new();
    // Upright pilasters with a foot and a head of bronze.
    f += &bar(
        &stone,
        [-0.3175, -0.3175, 0.08],
        [-0.248, -0.248, 0.495],
        0.01,
    );
    for z in [[0.082, 0.108], [0.452, 0.478]] {
        f += &hewn(&metal, [-0.326, -0.326, z[0]], [-0.24, -0.24, z[1]], 0.005);
    }
    for (i, z) in [[0.07, 0.216], [0.22, 0.352], [0.356, 0.5]]
        .into_iter()
        .enumerate()
    {
        f += &bar(
            &boards[usize::from(i == 1)][0],
            [-0.27, -0.3, z[0]],
            [0.27, -0.27, z[1]],
            g.q.pick(0., 0., 0.003),
        );
    }
    // Dentils below the cornice are one toothed strip.
    let n = g.q.pick(8, 7, 12);
    let step = 0.62 / f64::from(n);
    let mut line = vec![[-0.31, -0.314]];
    for i in 0..n {
        let x = -0.31 + step * f64::from(i);
        line.extend([
            [x + 0.2 * step, -0.314],
            [x + 0.26 * step, -0.332],
            [x + 0.74 * step, -0.332],
            [x + 0.8 * step, -0.314],
        ]);
    }
    line.push([0.31, -0.314]);
    f += &sheet(&stone, &line, 0.01, [0.51, 0.54]);
    // A moulded field with the rosette.
    let field = [[-0.2, 0.135], [0.2, 0.135], [0.2, 0.425], [-0.2, 0.425]];
    f += &ribbon(&metal, &field, 0.014, [-0.004, 0.009], true, &wall(-0.3));
    if g.q == Quality::Hero {
        let field = [
            [-0.176, 0.159],
            [0.176, 0.159],
            [0.176, 0.401],
            [-0.176, 0.401],
        ];
        f += &ribbon(&metal, &field, 0.005, [-0.004, 0.005], true, &wall(-0.3));
        for (x, z) in [(-0.2, 0.135), (0.2, 0.135), (-0.2, 0.425), (0.2, 0.425)] {
            f += &stud(&metal, [x, -0.306, z], FRONT, 0.016, 0.014, 8);
        }
    }
    let mut flower = |r: f64, d: f64, lobes: usize, k: f64| {
        let line = [
            [0.2 * r, -0.006, 0.],
            [r, -0.006, k],
            [r, 0.4 * d, k],
            [0.72 * r, d, k],
            [0.2 * r, 0.6 * d, 0.],
        ];
        f += &boss(
            &metal,
            [0., -0.3, 0.28],
            &if g.q == Quality::Hero {
                line.to_vec()
            } else {
                vec![line[0], line[1], line[2], line[4]]
            },
            lobes * g.q.pick(2, 2, 6),
            lobes,
        );
    };
    flower(0.092, 0.014, 12, -0.24);
    flower(0.05, 0.022, 8, -0.3);
    f += &format!(
        "  orb {metal} 0,-.32,.28 .018,.012,.018 sides={}\n",
        g.q.pick(6, 6, 14)
    );
    s += &around(
        &f,
        &[
            [&boards[0][0], &boards[0][1]],
            [&boards[1][0], &boards[1][1]],
        ],
    );
    s + &rows(
        g,
        &[&boards[0][0]],
        3,
        0.004,
        [-0.262, 0.262],
        0.003,
        &|a, y| [[-0.262, a, 0.58], [0.262, y, 0.596]],
    )
}
/// Industrial: a transport box of ribbed sheet in a frame of steel, on feet
/// that leave room for a fork, with a lid of worn planks.
fn pressed(g: &mut Good) -> String {
    let [r, h] = CRATE;
    let [frame, metal, board] = mats(g, ["Frame", "Metal", "Board"]);
    if g.q == Quality::Blockout {
        return block(&frame, [-0.33, -0.33, 0.07], [0.33, 0.33, h - 0.01])
            + &around(
                &block(&metal, [-r, -r, 0.], [-r + 0.055, -r + 0.055, h]),
                &[],
            );
    }
    let mark = g.own(
        "CrateMark",
        "cf9327 detail=plain edges=.5 rust=.25 rough=.58 smooth=24",
    );
    let dark = g.own("CrateDark", "1f2224 rough=.7");
    let aged = tone(g, "CrateAged", "Board", 0.8, 0);
    let mut s = String::new();
    let k = g.q.pick(0., 0.004, 0.004);
    for i in 0..4 {
        let mut f = bar(&metal, [-r, -r, 0.012], [-r + 0.052, -r + 0.052, h], 0.006);
        f += &hewn(&metal, [-r, -r, 0.], [-r + 0.095, -r + 0.095, 0.014], 0.003);
        for z in [[0.075, 0.12], [h - 0.048, h - 0.003]] {
            f += &bar(
                &metal,
                [-r + 0.05, -r + 0.004, z[0]],
                [r - 0.05, -r + 0.034, z[1]],
                k,
            );
        }
        // Six ribs pressed into the sheet, fewer behind the sign.
        let n = 6;
        let step = 0.6 / f64::from(n);
        let mut line = vec![[-0.31, -0.314]];
        for j in 0..n {
            let x = -0.3 + step * f64::from(j);
            line.extend([
                [x + 0.16 * step, -0.314],
                [x + 0.3 * step, -0.336],
                [x + 0.7 * step, -0.336],
                [x + 0.84 * step, -0.314],
            ]);
        }
        line.push([0.31, -0.314]);
        f += &sheet(&frame, &line, 0.012, [0.09, h - 0.02]);
        if i % 2 == 0 {
            let y = -0.344;
            f += &panel(
                &mark,
                &tile([-0.15, 0.15], [0.27, 0.43], 0.012),
                [y, -0.334],
                0.0015,
            );
            for j in 0..4 {
                let x = -0.112 + 0.058 * f64::from(j);
                let line = [
                    [x, 0.285],
                    [x + 0.026, 0.285],
                    [x + 0.05, 0.32],
                    [x + 0.024, 0.32],
                ];
                f += &plate(&dark, &line, [y - 0.0015, y + 0.003]);
            }
            for (z, l) in [(0.395, 0.1), (0.37, 0.06), (0.345, 0.08)] {
                f += &block(
                    &dark,
                    [-0.12, y - 0.0015, z - 0.007],
                    [-0.12 + 1.9 * l, y + 0.003, z + 0.007],
                );
            }
            for [x, z] in if g.q == Quality::Hero {
                vec![
                    [-0.138, 0.415],
                    [0.138, 0.415],
                    [-0.138, 0.285],
                    [0.138, 0.285],
                ]
            } else {
                vec![]
            } {
                f += &stud(&metal, [x, y + 0.001, z], FRONT, 0.006, 0.005, 6);
            }
        } else {
            // A folding grip.
            let y = -0.343;
            f += &panel(
                &metal,
                &tile([-0.1, 0.1], [0.4, 0.45], 0.012),
                [-0.341, -0.33],
                0.002,
            );
            let line = [
                [-0.075, y + 0.004, 0.425, 0.007],
                [-0.075, y, 0.345, 0.007],
                [0.075, y, 0.345, 0.007],
                [0.075, y + 0.004, 0.425, 0.007],
            ];
            f += &tube(&metal, &line, g.q.pick(4, 6, 10));
        }
        // Clamps hold the lid.
        for x in [-0.2, 0.2] {
            f += &bar(
                &frame,
                [x - 0.02, -r + 0.001, h - 0.075],
                [x + 0.02, -r + 0.02, h - 0.001],
                0.003,
            );
            f += &stud(
                &metal,
                [x, -r + 0.002, h - 0.06],
                FRONT,
                0.008,
                0.005,
                g.q.pick(4, 5, 8),
            );
        }
        s += &turned(&f, i, &[]);
    }
    s += &rows(
        g,
        &[&board, &board, &aged],
        5,
        0.008,
        [-0.314, 0.314],
        0.004,
        &|a, y| [[-0.314, a, h - 0.032], [0.314, y, h - 0.006]],
    );
    s + &block(&frame, [-0.31, -0.31, 0.078], [0.31, 0.31, 0.095])
}
/// Timber: boards that interlock in fingers at the corners, with slots for
/// the hands and two keys across the lid.
fn jointed(g: &mut Good) -> String {
    let [r, h] = CRATE;
    if g.q == Quality::Blockout {
        return block(&g.mat("Board"), [-r, -r, 0.], [r, r, h]);
    }
    let boards = crate_boards(g, 0.88);
    let light = boards[0][0].clone();
    // Fingers show the end of the grain.
    let ends = tone(g, "CrateEnd", "Board", 0.68, 0);
    let ends_side = tone(g, "CrateEndSide", "Board", 0.68, 1);
    let swap = [
        boards[0].clone(),
        boards[1].clone(),
        [ends.clone(), ends_side],
    ];
    let (t, o) = (0.034, 0.0025);
    let (z0, z1) = (0.03, h - 0.03);
    let b = r - o;
    let row = (z1 - z0) / 4.;
    let finger = 0.5 * row;
    let cut = 0.003;
    let mut s = String::new();
    for i in 0..4 {
        let mut f = String::new();
        for k in 0..4 {
            let z = z0 + row * k as f64;
            let mat = &boards[usize::from((k + i) % 3 == 1)][0];
            let (lo, hi) = (z + 0.0015, z + row - 0.0015);
            if i % 2 == 1 && k == 2 {
                // Room for four fingers in the third board.
                for x in [[t - b, -0.07], [0.07, b - t]] {
                    f += &bar(mat, [x[0], -b, lo], [x[1], t - b, hi], cut);
                }
                f += &bar(
                    mat,
                    [-0.071, 0.001 - b, lo],
                    [0.071, t - b - 0.001, lo + 0.058],
                    cut,
                );
                f += &bar(
                    mat,
                    [-0.071, 0.001 - b, hi - 0.032],
                    [0.071, t - b - 0.001, hi],
                    cut,
                );
            } else {
                f += &plank(g, mat, [t - b, -b, lo], [b - t, t - b, hi], cut);
            }
            // Two fingers of each board, on this side or on the next one.
            let z = z + if i % 2 == 0 { 0. } else { finger };
            for x in [[-r, t - b + 0.002], [b - t - 0.002, r]] {
                f += &bar(
                    &ends,
                    [x[0], -b + 0.001, z],
                    [x[1], t - b - 0.001, z + finger],
                    0.002,
                );
            }
        }
        s += &turned(&f, i, &swap);
    }
    // The lid is let into two dark keys.
    let key = tone(g, "CrateKey", "Frame", 1., 1);
    s += &rows(
        g,
        &[&light, &light, &boards[1][0]],
        4,
        0.005,
        [-r, r],
        0.004,
        &|a, y| [[-r, a, z1 - 0.001], [r, y, h - 0.002]],
    );
    for x in [-0.2, 0.2] {
        let ring = |w: f64, z: f64| {
            [[-w, -0.7], [w, -0.7], [0.72 * w, 0.7], [-0.72 * w, 0.7]]
                .map(|[u, v]| [x + u, 0.5 * v, z])
                .to_vec()
        };
        s += &loft(&key, &[ring(0.036, z1 + 0.002), ring(0.036, h)]);
        s += &bar(&key, [x - 0.045, -r, 0.], [x + 0.045, r, z0 + 0.001], 0.005);
        // Pegs beside the keys.
        for y in if g.q == Quality::Hero {
            vec![-0.26, -0.09, 0.09, 0.26]
        } else {
            vec![]
        } {
            s += &cylinder(
                &ends,
                [x + 0.065 * x.signum(), y, h - 0.004],
                0.01,
                0.007,
                8,
                "",
            );
        }
    }
    s + &rows(g, &[&light], 3, 0.004, [t - b, b - t], 0., &|a, y| {
        [[t - b, a, z0], [b - t, y, z0 + 0.02]]
    })
}
/// Elven: slender slats behind stems that meet in a pointed arch.
fn arbour(g: &mut Good) -> String {
    let [r, h] = CRATE;
    let [wood, frame, metal] = mats(g, ["Wood", "Frame", "Metal"]);
    let leaf = g.own(
        "CrateLeaf",
        "7d9469 detail=foliage frequency=3 contrast=.3 bump=.05 rough=.6 smooth=60",
    );
    let sides = g.q.pick(4, 5, 8);
    let steps = g.q.pick(1, 1, 3);
    let mut f = String::new();
    // Corner stems with a swelling at both ends.
    let c = r - 0.03;
    let post = [
        [-c, -c, 0., 0.029],
        [-c, -c, 0.05, 0.027],
        [-c, -c, 0.13, 0.019],
        [-c, -c, 0.3, 0.017],
        [-c, -c, 0.47, 0.019],
        [-c, -c, 0.55, 0.027],
        [-c, -c, h - 0.002, 0.029],
    ];
    f += &tube(&frame, &post, sides);
    for z in [[0.018, 0.058], [h - 0.045, h]] {
        f += &bar(&frame, [-c, -r + 0.004, z[0]], [c, -r + 0.045, z[1]], 0.012);
    }
    if g.q == Quality::Blockout {
        return around(&f, &[]) + &block(&wood, [-0.31, -0.31, 0.03], [0.31, 0.31, h - 0.01]);
    }
    // Slats whose edges swing like reeds.
    let n = 6;
    let step = 0.6 / f64::from(n);
    let pale = tone(g, "CratePale", "Wood", 0.86, 2);
    for i in 0..n {
        let x = -0.3 + step * (f64::from(i) + 0.5);
        let rings: Vec<_> = (0..=g.q.pick(2, 2, 5))
            .map(|k| {
                let t = f64::from(k) / g.q.pick(2., 2., 5.);
                let w = 0.5 * step * (0.93 - 0.24 * libm::sin(PI * t));
                let z = 0.045 + (h - 0.075) * t;
                [
                    [x - w, -0.303],
                    [x, -0.312],
                    [x + w, -0.303],
                    [x + w, -0.29],
                    [x - w, -0.29],
                ]
                .map(|[x, y]| [x, y, z])
                .to_vec()
            })
            .collect();
        f += &loft(if i % 2 == 0 { &wood } else { &pale }, &rings);
    }
    let y = -0.322;
    for m in [-1., 1.] {
        let arch = [
            [m * 0.312, y, 0.05, 0.017],
            [m * 0.292, y, 0.2, 0.0145],
            [m * 0.215, y, 0.33, 0.013],
            [m * 0.09, y, 0.43, 0.012],
            [m * 0.024, y, 0.5, 0.0115],
            [m * 0.006, y, h - 0.04, 0.011],
        ];
        f += &tube(&frame, &smooth(&arch, steps), sides);
        let inner = [
            [m * 0.012, y + 0.002, 0.05, 0.014],
            [m * 0.03, y + 0.002, 0.13, 0.012],
            [m * 0.11, y + 0.002, 0.2, 0.0105],
            [m * 0.17, y + 0.002, 0.285, 0.009],
            [m * 0.13, y + 0.002, 0.355, 0.007],
            [m * 0.075, y + 0.002, 0.335, 0.005],
        ];
        f += &tube(&frame, &smooth(&inner, steps), sides);
        // Leaves in the corners and beside the arch.
        let n = g.q.pick(2, 2, 5);
        for (a, b, w, mat) in [
            ([0.25, 0.285], [0.275, 0.45], 0.066, &leaf),
            ([0.15, 0.39], [0.225, 0.5], 0.056, &leaf),
            ([0.11, 0.2], [0.205, 0.145], 0.05, &metal),
        ] {
            f += &blade(
                mat,
                [m * a[0], y - 0.004, a[1]],
                [m * b[0], y - 0.006, b[1]],
                [0., -0.012, 0.],
                w,
                n,
            );
        }
    }
    // A clasp over the widest gap carries the leaf in the middle.
    f += &bar(&metal, [-0.03, -0.316, 0.2], [0.03, -0.3, 0.216], 0.004);
    f += &blade(
        &metal,
        [0., -0.312, 0.205],
        [0., -0.3175, 0.42],
        [0., -0.018, 0.],
        0.085,
        g.q.pick(2, 3, 8),
    );
    let mut s = around(&f, &[]);
    // The lid: slats that follow a leaf in the middle.
    let [side, side_pale] = [
        tone(g, "CrateLid", "Wood", 1., 1),
        tone(g, "CrateLidPale", "Wood", 0.86, 1),
    ];
    for i in 0..6_u32 {
        let x = -0.312 + 0.104 * (f64::from(i) + 0.5);
        s += &bar(
            if i % 2 == 0 { &side } else { &side_pale },
            [x - 0.049, -0.31, h - 0.03],
            [x + 0.049, 0.31, h - 0.006],
            0.006,
        );
    }
    // A leaf with its veins lies on the slats.
    let flat = |x: f64, y: f64, o: f64| [x, y, h - 0.006 + o];
    let half = |m: f64, t: f64| {
        let w = 0.13 * libm::sin(PI * t.powf(0.8)).max(0.).powf(0.85);
        [m * w * (1. - 0.25 * t), -0.25 + 0.5 * t]
    };
    let n = g.q.pick(4, 6, 14);
    for m in [-1., 1.] {
        let line: Vec<_> = (0..=n)
            .map(|k| half(m, f64::from(k) / f64::from(n)))
            .collect();
        s += &ribbon(&metal, &line, 0.012, [-0.006, 0.0055], false, &flat);
        for k in 0..g.q.pick(0, 3, 4) {
            let t = 0.2 + 0.17 * f64::from(k);
            let [x, y] = half(m, t + 0.14);
            let line = [
                [0., -0.25 + 0.5 * t],
                [0.55 * x, -0.25 + 0.5 * t + 0.03],
                [x, y],
            ];
            s += &ribbon(&metal, &line, 0.008, [-0.006, 0.0045], false, &flat);
        }
    }
    s + &ribbon(
        &metal,
        &[[0., -0.285], [0., 0.25]],
        0.011,
        [-0.006, 0.005],
        false,
        &flat,
    )
}
/// Dwarven: a strongbox of stone with stepped corners below bronze.
fn vault(g: &mut Good) -> String {
    let h = CRATE[1];
    let [stone, metal, glow] = mats(g, ["Frame", "Metal", "Glow"]);
    let dark = tone(g, "CrateDark", "Frame", 0.66, 2);
    let trim = tone(g, "CrateTrim", "Frame", 1.5, 2);
    let k = g.q.pick(0., 0.014, 0.014);
    let mut corner = hewn(&stone, [-0.342, -0.342, 0.], [-0.235, -0.235, h], k);
    if g.q == Quality::Blockout {
        return block(&dark, [-0.31, -0.31, 0.01], [0.31, 0.31, h - 0.01])
            + &around(&corner, &[])
            + &block(&metal, [-0.346, -0.346, 0.4], [0.346, 0.346, 0.46]);
    }
    for z in [[0.07, 0.125], [h - 0.125, h - 0.07]] {
        corner += &hewn(
            &metal,
            [-0.347, -0.347, z[0]],
            [-0.23, -0.23, z[1]],
            g.q.pick(0., 0., 0.006),
        );
        for x in if g.q == Quality::Hero {
            vec![-0.32, -0.255]
        } else {
            vec![-0.288]
        } {
            let mid = 0.5 * (z[0] + z[1]);
            let n = g.q.pick(4, 4, 8);
            corner += &stud(&metal, [x, -0.3465, mid], FRONT, 0.011, 0.006, n);
            corner += &stud(&metal, [-0.3465, x, mid], LEFT, 0.011, 0.006, n);
        }
    }
    let mut f = hewn(&stone, [-0.24, -0.336, 0.004], [0.24, -0.28, 0.085], 0.012);
    f += &hewn(
        &trim,
        [-0.24, -0.324, 0.08],
        [0.24, -0.28, 0.115],
        g.q.pick(0., 0., 0.008),
    );
    f += &hewn(
        &trim,
        [-0.24, -0.324, h - 0.115],
        [0.24, -0.28, h - 0.08],
        g.q.pick(0., 0., 0.008),
    );
    f += &hewn(
        &stone,
        [-0.24, -0.336, h - 0.085],
        [0.24, -0.28, h - 0.004],
        0.012,
    );
    // Steps that lead to the diamond in the middle.
    let y = -0.3;
    let mid = 0.5 * h;
    for m in [-1., 1.] {
        for (x, z) in [(0.225, 0.13), (0.19, 0.092), (0.155, 0.054)] {
            f += &panel(
                &stone,
                &tile(
                    if m < 0. {
                        [-x - 0.03, 0.005 - x]
                    } else {
                        [x - 0.005, x + 0.03]
                    },
                    [mid - z, mid + z],
                    0.,
                ),
                [y - 0.006 - 0.12 * (x - 0.15), y + 0.02],
                g.q.pick(0., 0., 0.004),
            );
        }
    }
    f += &ribbon(
        &metal,
        &lozenge([0., mid], [0.132, 0.132]),
        0.024,
        [-0.02, 0.022],
        true,
        &wall(y),
    );
    f += &ribbon(
        &trim,
        &lozenge([0., mid], [0.086, 0.086]),
        0.018,
        [-0.02, 0.014],
        true,
        &wall(y),
    );
    let core = panel(
        &glow,
        &lozenge([0., mid], [0.05, 0.05]),
        [y - 0.016, y + 0.02],
        0.01,
    );
    let ring = hewn(
        &metal,
        [-0.03, y - 0.03, mid - 0.03],
        [0.03, y + 0.01, mid + 0.03],
        0.006,
    ) + &link(
        &metal,
        [0., y - 0.034, mid + 0.012],
        [0.062, 0.009, 0.004],
        g.q.pick(8, 8, 28),
        g.q.pick(4, 4, 8),
    );
    let mut s = around(&corner, &[]) + &around(&f, &[]);
    for (i, t) in [&core, &ring, &core, &ring].into_iter().enumerate() {
        s += &turned(t, i, &[]);
    }
    s += &block(&dark, [-0.302, -0.302, 0.02], [0.302, 0.302, h - 0.02]);
    // The lid steps down to a plate with the same diamond.
    s += &tower(
        &trim,
        0.03,
        &[[0.245, h - 0.03], [0.245, h - 0.012], [0.237, h - 0.006]],
    );
    let flat = |x: f64, y: f64, o: f64| [x, y, h - 0.006 + o];
    for (a, w) in [(0.2, 0.026), (0.12, 0.018)] {
        s += &ribbon(
            &metal,
            &lozenge([0.; 2], [a, a]),
            w,
            [-0.004, 0.006],
            true,
            &flat,
        );
    }
    s
}
/// The part of a slanting line inside a rectangle: the points with
/// `z = x + c`, or `z = c - x` for the other way.
fn slanting([a, b]: Flat, [c, d]: Flat, up: bool, at: f64) -> Option<[Flat; 2]> {
    let (lo, hi) = if up {
        (a.max(c - at), b.min(d - at))
    } else {
        (a.max(at - d), b.min(at - c))
    };
    let z = |x: f64| if up { x + at } else { at - x };
    (hi - lo > 0.012).then(|| [[lo, z(lo)], [hi, z(hi)]])
}
/// Desert: pierced screens between turned posts, brass at the corners.
fn lattice(g: &mut Good) -> String {
    let [r, h] = CRATE;
    let [wood, white, metal, cloth] = mats(g, ["Wood", "Frame", "Metal", "Cloth"]);
    let boards = crate_boards(g, 0.84);
    let light = boards[0][0].clone();
    let glaze = g.own(
        "CrateGlaze",
        "2589ae detail=stone frequency=3 contrast=.3 bump=.012 rough=.24 smooth=40",
    );
    let c = r - 0.034;
    let post = [
        [0.004, 0.],
        [0.034, 0.],
        [0.034, 0.075],
        [0.022, 0.085],
        [0.031, 0.105],
        [0.022, 0.125],
        [0.018, 0.15],
        [0.026, 0.23],
        [0.029, 0.3],
        [0.026, 0.37],
        [0.018, 0.45],
        [0.022, 0.475],
        [0.031, 0.495],
        [0.022, 0.515],
        [0.034, 0.525],
        [0.034, h],
        [0.004, h],
    ];
    let mut f = String::new();
    if g.q == Quality::Blockout {
        f += &block(&wood, [-r, -r, 0.], [-r + 0.06, -r + 0.06, h]);
        return around(&f, &[]) + &block(&light, [-0.325, -0.325, 0.02], [0.325, 0.325, h - 0.01]);
    }
    let post: Vec<_> = if g.q == Quality::Hero {
        post.to_vec()
    } else {
        [0, 1, 2, 3, 4, 6, 8, 10, 12, 13, 14, 15, 16]
            .map(|i| post[i])
            .to_vec()
    };
    f += &lathe(&wood, [-c, -c, 0.], &post, g.q.pick(4, 8, 16));
    for z in [[0.012, 0.07], [h - 0.07, h - 0.004]] {
        f += &hewn(
            &metal,
            [-r, -r, z[0]],
            [-r + 0.074, -r + 0.074, z[1]],
            0.004,
        );
    }
    for z in [[0.015, 0.075], [h - 0.075, h - 0.006]] {
        f += &bar(&light, [-c, -r + 0.008, z[0]], [c, -r + 0.045, z[1]], 0.006);
        for i in 0..g.q.pick(0, 3, 7) {
            let x = 0.24 * (2. * f64::from(i) / g.q.pick(1., 2., 6.) - 1.);
            let p = [x, -r + 0.009, 0.5 * (z[0] + z[1])];
            f += &stud(&metal, p, FRONT, 0.012, 0.01, g.q.pick(4, 6, 8));
        }
    }
    // Laths in both directions, one behind the other.
    let (x, z) = ([-0.3, 0.3], [0.07, h - 0.07]);
    let step = g.q.pick(0.2, 0.17, 0.1);
    for up in [true, false] {
        let y = if up {
            [-0.325, -0.315]
        } else {
            [-0.3155, -0.3055]
        };
        let mid = 0.5 * h;
        for i in -8..=8 {
            let at = mid + step * (f64::from(i) + 0.5);
            if let Some([a, b]) = slanting(x, z, up, at) {
                f += &ribbon(&white, &[a, b], 0.016, [-y[1], -y[0]], false, &wall(0.));
            }
        }
    }
    // An eight-pointed star in the middle.
    let mid = [0., 0.5 * h];
    let star = |mat: &str, a: f64, y: Flat, cut: f64| {
        let k = a / 2_f64.sqrt();
        panel(mat, &lozenge(mid, [a, a]), y, cut)
            + &panel(
                mat,
                &tile([-k, k], [mid[1] - k, mid[1] + k], 0.),
                [y[0] + 0.0007, y[1]],
                cut,
            )
    };
    f += &star(&wood, 0.118, [-0.332, -0.31], g.q.pick(0., 0., 0.003));
    f += &star(&glaze, 0.096, [-0.336, -0.32], g.q.pick(0., 0., 0.002));
    f += &star(&metal, 0.05, [-0.341, -0.32], 0.004);
    let mut s = around(&f, &[[&boards[0][0], &boards[0][1]]]);
    s += &block(&cloth, [-0.302, -0.302, 0.03], [0.302, 0.302, h - 0.03]);
    s += &rows(
        g,
        &[&light, &light, &boards[1][0]],
        5,
        0.004,
        [-0.31, 0.31],
        0.004,
        &|a, y| [[-0.31, a, h - 0.03], [0.31, y, h - 0.004]],
    );
    // The lid carries the star as an inlay.
    let flat = |x: f64, y: f64, o: f64| [x, y, h - 0.004 + o];
    let a = 0.2;
    let k = a / 2_f64.sqrt();
    for (i, line) in [
        lozenge([0.; 2], [a, a]),
        [[-k, -k], [k, -k], [k, k], [-k, k]],
    ]
    .iter()
    .enumerate()
    {
        s += &ribbon(
            &white,
            line,
            0.022,
            [-0.006, 0.0034 + 0.0005 * i as f64],
            true,
            &flat,
        );
    }
    s + &ribbon(
        &metal,
        &[[-0.27, -0.27], [0.27, -0.27], [0.27, 0.27], [-0.27, 0.27]],
        0.01,
        [-0.006, 0.0035],
        true,
        &flat,
    )
}
/// Station: a transport case of white shells with a strip of light.
fn pack(g: &mut Good) -> String {
    let [r, h] = CRATE;
    let [shell, shade, dark, metal] = mats(g, ["Wood", "Board", "Frame", "Metal"]);
    let glow = g.mat("Glow");
    let mut s = tower(
        &dark,
        0.085,
        &[
            [0.315, 0.],
            [0.327, 0.012],
            [0.327, h - 0.02],
            [0.315, h - 0.006],
        ],
    );
    if g.q == Quality::Blockout {
        return s
            + &tower(&shell, 0.09, &[[r, 0.05], [r, 0.27]])
            + &tower(&shell, 0.09, &[[r, 0.32], [r, h]]);
    }
    let red = g.own(
        "CrateAccent",
        "c4501c detail=plain edges=.3 dirt=.15 rough=.5 smooth=24",
    );
    let cut = 0.007;
    let y = [-r, -0.322];
    let mut f = panel(
        &shell,
        &tile([-0.245, 0.245], [0.045, 0.268], 0.032),
        y,
        cut,
    );
    // The upper shell leaves room for a grip.
    let [a, b] = [0.3175, h - 0.03];
    for m in [-1., 1.] {
        let x = if m < 0. { [-0.245, -0.1] } else { [0.1, 0.245] };
        f += &panel(&shell, &tile(x, [a, b], 0.028), y, cut);
        f += &bar(
            &metal,
            [m * 0.09 - 0.012, -0.344, a + 0.12],
            [m * 0.09 + 0.012, -0.32, a + 0.17],
            0.003,
        );
    }
    f += &panel(
        &shade,
        &tile([-0.092, 0.092], [a, a + 0.09], 0.02),
        [-0.346, -0.322],
        0.005,
    );
    f += &tube(
        &metal,
        &[
            [-0.09, -0.337, a + 0.145, 0.0095],
            [0.09, -0.337, a + 0.145, 0.0095],
        ],
        g.q.pick(4, 6, 12),
    );
    f += &panel(
        &glow,
        &tile([-0.215, 0.215], [0.286, 0.3], 0.004),
        [-0.334, -0.322],
        0.002,
    );
    // Latches across the joint, a marked label and small bolts.
    for x in [-0.17, 0.17] {
        f += &panel(
            &shade,
            &tile([x - 0.026, x + 0.026], [0.235, 0.352], 0.01),
            [-r - 0.0005, -0.335],
            0.004,
        );
        f += &panel(
            &dark,
            &tile([x - 0.014, x + 0.014], [0.25, 0.3], 0.004),
            [-r - 0.002, -0.345],
            0.0015,
        );
    }
    f += &panel(
        &red,
        &tile([-0.215, -0.1], [0.08, 0.1], 0.004),
        [-r - 0.0012, -0.345],
        0.,
    );
    f += &panel(
        &dark,
        &tile([0.05, 0.21], [0.075, 0.165], 0.01),
        [-r - 0.0012, -0.345],
        0.,
    );
    for i in 0..g.q.pick(0, 2, 4) {
        let z = 0.09 + 0.018 * f64::from(i);
        let w = [0.07, 0.1, 0.05, 0.12][i as usize];
        f += &block(
            &shell,
            [0.065, -r - 0.002, z],
            [0.065 + w, -0.346, z + 0.007],
        );
    }
    if g.q == Quality::Hero {
        for (x, z) in [
            (-0.225, 0.075),
            (0.225, 0.238),
            (-0.225, 0.238),
            (0.225, 0.075),
            (-0.225, 0.54),
            (0.225, 0.54),
        ] {
            f += &stud(&metal, [x, -r + 0.001, z], FRONT, 0.006, 0.004, 6);
        }
    }
    s += &around(&f, &[]);
    // Guards on the cut corners.
    let d = (2. * 0.327 - 0.085) / 2_f64.sqrt();
    let mut c = String::new();
    for z in [[0.045, 0.268], [a, b]] {
        c += &panel(
            &shell,
            &tile([-0.048, 0.048], z, 0.014),
            [-d - 0.02, -d + 0.005],
            cut,
        );
    }
    c += &panel(
        &shade,
        &tile([-0.036, 0.036], [0.0, 0.036], 0.006),
        [-d - 0.014, -d + 0.01],
        0.003,
    );
    for i in 0..4 {
        s += &with(&c, &format!("rot=0,0,{}", 45 + 90 * i));
    }
    // Pads on top keep the next case from slipping.
    s += &tower(
        &shell,
        0.07,
        &[[0.28, h - 0.02], [0.28, h - 0.007], [0.274, h - 0.002]],
    );
    let flat = |x: f64, y: f64, o: f64| [x, y, h - 0.002 + o];
    let line: Vec<_> = tile([-0.2, 0.2], [-0.2, 0.2], 0.05);
    s += &ribbon(&dark, &line, 0.03, [-0.006, 0.002], true, &flat);
    s + &ribbon(
        &red,
        &[[-0.07, -0.13], [0., -0.09], [0.07, -0.13]],
        0.022,
        [-0.006, 0.0018],
        false,
        &flat,
    )
}
/// Nordic: squared logs that cross at the corners, with a carved board.
fn logs(g: &mut Good) -> String {
    let [r, h] = CRATE;
    let [frame, metal] = mats(g, ["Frame", "Metal"]);
    let boards = crate_boards(g, 0.78);
    let light = boards[0][0].clone();
    let lid = h - 0.03;
    if g.q == Quality::Blockout {
        return block(&light, [-0.31, -0.31, 0.], [0.31, 0.31, lid])
            + &block(&light, [-r, -r, lid - 0.01], [r, r, h])
            + &around(
                &block(&frame, [-r, -r, 0.], [-r + 0.08, -r + 0.08, lid]),
                &[],
            );
    }
    let n = 5;
    let row = lid / f64::from(n);
    let w = 0.046;
    let mid = r - 0.016 - w;
    let mut s = String::new();
    for i in 0..4 {
        let mut f = String::new();
        // Logs of the next side lie half a row higher.
        let odd = i % 2 == 1;
        for k in 0..n + i32::from(odd) {
            let z = row * (f64::from(k) + if odd { 0. } else { 0.5 });
            let (lo, hi) = ((z - 0.5 * row).max(0.), (z + 0.5 * row).min(lid));
            let mat = &boards[usize::from(g.rng.unit() < 0.4)][0];
            let (a, b) = (lo + 0.001, hi - 0.001);
            let end = r - g.rng.between(0., 0.008);
            let c = 0.38 * (b - a).min(2. * w);
            let ring = |x: f64, k: f64| {
                let (y0, y1) = (-mid - w + k, -mid + w - k);
                let (a, b) = (a + k * 0.6, b - k * 0.6);
                [
                    [y0 + c, a],
                    [y1 - c, a],
                    [y1, a + c],
                    [y1, b - c],
                    [y1 - c, b],
                    [y0 + c, b],
                    [y0, b - c],
                    [y0, a + c],
                ]
                .map(|[y, z]| [x, y, z])
                .to_vec()
            };
            // Notched at the crossing, and cut round at the ends.
            f += &if g.q == Quality::Hero {
                loft(
                    mat,
                    &[
                        ring(-end, 0.008),
                        ring(-end + 0.01, 0.),
                        ring(end - 0.01, 0.),
                        ring(end, 0.008),
                    ],
                )
            } else {
                loft(mat, &[ring(-end, 0.), ring(end, 0.)])
            };
        }
        s += &turned(&f, i, &boards);
    }
    let carve = g.own(
        "CrateCarve",
        "b28a58 detail=wood contrast=.4 edges=.2 rough=.6 smooth=44",
    );
    let red = g.own(
        "CrateRed",
        "77342a detail=wood contrast=.3 age=.3 rough=.88 smooth=40",
    );
    // The carved board, front and back. Rope handles on the other sides.
    let y = -r + 0.013;
    let (z, half) = (0.5 * lid, 0.078);
    let mut f = bar(&red, [-0.235, y, z - half], [0.235, -0.3, z + half], 0.);
    for e in [-1., 1.] {
        f += &bar(
            &carve,
            [-0.245, y - 0.01, z + e * (half + 0.004) - 0.011],
            [0.245, -0.3, z + e * (half + 0.004) + 0.011],
            0.004,
        );
        f += &bar(
            &carve,
            [e * 0.238 - 0.012, y - 0.009, z - half - 0.012],
            [e * 0.238 + 0.012, -0.3, z + half + 0.012],
            0.004,
        );
        for v in [-1., 1.] {
            f += &stud(
                &metal,
                [e * 0.238, y - 0.009, z + v * (half + 0.004)],
                FRONT,
                0.009,
                0.007,
                g.q.pick(4, 5, 8),
            );
        }
    }
    let place = |u: f64, z: f64, out: f64| [u - 0.225, y - 0.004 - out, z];
    f += &braid(
        &carve,
        [0.45, z, 0.045],
        2.5,
        g.q.pick(4, 8, 16),
        [0.03, 0.005],
        false,
        &place,
    );
    s += &f;
    s += &with(&f, "rot=0,0,180");
    let rope = g.own(
        "CrateRope",
        "a58a5c detail=fabric frequency=30 contrast=.4 bump=.2 rough=.95 smooth=50",
    );
    let y = -r + 0.012;
    let line = [
        [-0.085, -0.3, 0.36, 0.011],
        [-0.085, y, 0.355, 0.011],
        [-0.07, y, 0.29, 0.011],
        [0., y, 0.255, 0.011],
        [0.07, y, 0.29, 0.011],
        [0.085, y, 0.355, 0.011],
        [0.085, -0.3, 0.36, 0.011],
    ];
    let grip = tube(&rope, &smooth(&line, g.q.pick(1, 1, 3)), g.q.pick(4, 5, 8));
    s += &with(&grip, "rot=0,0,90");
    s += &with(&grip, "rot=0,0,-90");
    // Lid of split boards with dark battens let in.
    s += &rows(
        g,
        &[&light, &light, &boards[1][0]],
        5,
        0.008,
        [-r, r],
        0.005,
        &|a, y| [[-r, a, lid - 0.002], [r, y, h - 0.003]],
    );
    let key = tone(g, "CrateKey", "Frame", 1., 1);
    for x in [-0.22, 0.22] {
        s += &bar(
            &key,
            [x - 0.03, -r + 0.004, lid + 0.004],
            [x + 0.03, r - 0.004, h],
            0.002,
        );
    }
    s
}
/// Splinters side by side, whose edges meet in slanting cracks. A ridge runs
/// down the front of each.
fn splinters(
    g: &mut Good,
    [dark, slab]: [&str; 2],
    [a, b]: Flat,
    n: usize,
    z: Flat,
    [front, back]: Flat,
) -> String {
    let step = (b - a) / n as f64;
    let mut edge = [a, a];
    let mut s = String::new();
    for k in 0..n {
        let end = if k + 1 == n {
            [b, b]
        } else {
            [0; 2].map(|_| a + step * (k as f64 + 1. + g.rng.between(-0.26, 0.26)))
        };
        let gap = 0.006;
        let front = front + g.rng.between(-0.006, 0.012);
        let ridge = g.rng.between(0.3, 0.7);
        let mut ring = |t: f64| -> Vec<Point> {
            let at = |[p, q]: Flat| p + (q - p) * t;
            let (a, b) = (at(edge) + gap, at(end) - gap);
            let (z, d) = (at(z), g.rng.between(-0.006, 0.01));
            vec![
                [a, back, z],
                [a, front + 0.016, z],
                [a + (b - a) * ridge, front - d, z],
                [b, front + 0.02, z],
                [b, back, z],
            ]
        };
        let rings = [ring(0.), ring(0.55), ring(1.)];
        s += &loft(if g.rng.unit() < 0.35 { dark } else { slab }, &rings);
        edge = end;
    }
    s
}
/// Underworld: splinters of basalt between bones, below a lid in pieces.
fn ossuary(g: &mut Good) -> String {
    let [r, h] = CRATE;
    let [dark, slab, bone] = mats(g, ["Wood", "Board", "Frame"]);
    let foot = tower(
        &slab,
        0.05,
        &[[0.325, 0.], [0.34, 0.012], [0.34, 0.045], [0.322, 0.062]],
    );
    if g.q == Quality::Blockout {
        return foot
            + &block(&dark, [-0.31, -0.31, 0.05], [0.31, 0.31, 0.54])
            + &tower(&slab, 0.05, &[[r, 0.535], [r, h]]);
    }
    let glow = g.own("CrateCold", "3fae7c glow=.05,.62,.3 rough=.5");
    let mut s = foot + &block(&glow, [-0.283, -0.283, 0.05], [0.283, 0.283, 0.57]);
    for i in 0..4 {
        let mut f = String::new();
        f += &splinters(
            g,
            [&dark, &slab],
            [-0.3, 0.3],
            4,
            [0.055, 0.535],
            [-0.3175, -0.27],
        );
        // A finger bone across, with its joints on the corner bones.
        let y = -0.325;
        let z = 0.3 + g.rng.between(-0.02, 0.02);
        let line = [
            [-0.3, y, z - 0.01, 0.018],
            [-0.265, y, z - 0.01, 0.024],
            [-0.22, y, z, 0.0135],
            [0., y - 0.003, z + 0.012, 0.012],
            [0.22, y, z, 0.0135],
            [0.265, y, z - 0.01, 0.024],
            [0.3, y, z - 0.01, 0.018],
        ];
        f += &tube(&bone, &smooth(&line, g.q.pick(1, 1, 3)), g.q.pick(4, 6, 10));
        for (x, dir) in [(-0.19, 1.), (0.06, -1.), (0.17, 1.)] {
            let thorn = [
                [x, y + 0.006, z, 0.013],
                [x + 0.012 * dir, y - 0.012, z + 0.045 * dir, 0.009],
                [x + 0.034 * dir, y - 0.014, z + 0.095 * dir, 0.0008],
            ];
            f += &tube(&dark, &thorn, g.q.pick(3, 4, 5));
        }
        // Corner bone: knuckles at the foot, in the middle and at the lid.
        let c = -0.312;
        let line = [
            [c, c, 0.03, 0.026],
            [c, c, 0.075, 0.035],
            [c, c, 0.115, 0.033],
            [c + 0.004, c + 0.004, 0.175, 0.021],
            [c + 0.006, c + 0.006, 0.29, 0.019],
            [c + 0.004, c + 0.004, 0.42, 0.021],
            [c, c, 0.485, 0.033],
            [c, c, 0.525, 0.035],
            [c, c, 0.56, 0.026],
        ];
        f += &tube(&bone, &smooth(&line, g.q.pick(1, 1, 3)), g.q.pick(4, 6, 10));
        s += &turned(&f, i, &[]);
    }
    // The lid is broken into four pieces.
    let p = [[0.09, -r], [r, 0.12], [-0.08, r], [-r, -0.06]];
    let q = [[-0.05, -0.08], [0.09, 0.03]];
    let c = 0.045;
    let all: [Vec<Flat>; 4] = [
        vec![[c - r, -r], p[0], q[0], p[3], [-r, c - r]],
        vec![p[0], [r - c, -r], [r, c - r], p[1], q[1], q[0]],
        vec![p[1], [r, r - c], [r - c, r], p[2], q[1]],
        vec![p[2], [c - r, r], [-r, r - c], p[3], q[0], q[1]],
    ];
    for (i, line) in all.iter().enumerate() {
        let line = inset(line, 0.004);
        let ring = |d: f64, z: f64| inset(&line, d).iter().map(|[x, y]| [*x, *y, z]).collect();
        s += &loft(
            if i == 1 { &dark } else { &slab },
            &[
                ring(0.012, 0.535),
                ring(0., 0.55),
                ring(0., h - 0.008),
                ring(0.007, h),
            ],
        );
    }
    s
}
