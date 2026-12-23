//! Table, chair, bench and bed. Table, bench and chair of a style are one
//! set, with the same supports, joints and ornaments.
use super::*;
use std::f64::consts::{FRAC_PI_2, PI, TAU};
pub(in super::super) mod decks;
pub(super) mod home;

pub(super) fn table(g: &mut Good) {
    long(g, "Table");
}
pub(super) fn bench(g: &mut Good) {
    long(g, "Bench");
}
/// Tables and benches: a flat top along X on supports near its ends.
fn long(g: &mut Good, kind: &'static str) {
    let s = match g.style {
        "castle" => castle_long(g, kind),
        "temple" => temple_long(g, kind),
        "industrial" => industrial_long(g, kind),
        "timber" => timber_long(g, kind),
        "elven" => elven_long(g, kind),
        "dwarven" => dwarven_long(g, kind),
        "desert" => desert_long(g, kind),
        "station" => station_long(g, kind),
        "nordic" => nordic_long(g, kind),
        "underworld" => underworld_long(g, kind),
        _ => stone_long(g, kind),
    };
    g.add(&s);
}
pub(super) fn chair(g: &mut Good) {
    let s = match g.style {
        "castle" => castle_chair(g),
        "temple" => temple_chair(g),
        "industrial" => industrial_chair(g),
        "timber" => timber_chair(g),
        "elven" => elven_chair(g),
        "dwarven" => dwarven_chair(g),
        "desert" => desert_chair(g),
        "station" => station_chair(g),
        "nordic" => nordic_chair(g),
        "underworld" => underworld_chair(g),
        _ => stone_chair(g),
    };
    g.add(&s);
}
pub(super) fn bed(g: &mut Good) {
    let s = match g.style {
        "castle" => castle_bed(g),
        "temple" => temple_bed(g),
        "industrial" => industrial_bed(g),
        "timber" => timber_bed(g),
        "elven" => elven_bed(g),
        "dwarven" => dwarven_bed(g),
        "desert" => desert_bed(g),
        "station" => station_bed(g),
        "nordic" => nordic_bed(g),
        "underworld" => underworld_bed(g),
        _ => stone_bed(g),
    };
    g.add(&s);
}

// Points and lines.

type Point = [f64; 3];
type Flat = [f64; 2];

fn go(p: Point, k: f64, d: Point) -> Point {
    std::array::from_fn(|i| p[i] + k * d[i])
}
fn less(a: Point, b: Point) -> Point {
    go(a, -1., b)
}
fn dot(a: Point, b: Point) -> f64 {
    (0..3).map(|i| a[i] * b[i]).sum()
}
fn cross(a: Point, b: Point) -> Point {
    std::array::from_fn(|i| {
        let (j, k) = ((i + 1) % 3, (i + 2) % 3);
        a[j] * b[k] - a[k] * b[j]
    })
}
fn unit(a: Point) -> Point {
    let l = dot(a, a).sqrt().max(1e-9);
    a.map(|x| x / l)
}
fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
fn ease(t: f64) -> f64 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
/// A soft hill of height 1 between -1 and 1.
fn hill(x: f64) -> f64 {
    let k = 1. - x * x;
    if k > 0. { k * k } else { 0. }
}
/// `n` steps between two neighbours of a smooth line through every point.
fn flow(line: &[Point], n: usize) -> Vec<Point> {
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
/// An outline moved inwards by `d`.
fn inset(line: &[Flat], d: f64) -> Vec<Flat> {
    let n = line.len();
    let area: f64 = (0..n)
        .map(|i| {
            let ([a, b], [c, d]) = (line[i], line[(i + 1) % n]);
            a * d - c * b
        })
        .sum();
    let side = |i: usize| {
        let ([a, b], [c, e]) = (line[i % n], line[(i + 1) % n]);
        let l = ((c - a) * (c - a) + (e - b) * (e - b)).sqrt() * area.signum();
        [(b - e) / l, (c - a) / l]
    };
    (0..n)
        .map(|i| {
            let (p, q) = (side(i + n - 1), side(i));
            let k = d / (1. + p[0] * q[0] + p[1] * q[1]).max(0.5);
            [
                line[i][0] + k * (p[0] + q[0]),
                line[i][1] + k * (p[1] + q[1]),
            ]
        })
        .collect()
}

// Solids.

/// The section of a timber or bar.
#[derive(Clone, Copy)]
enum Cut {
    Square,
    /// Chamfered by this length.
    Soft(f64),
    Round(usize),
}
impl Cut {
    fn ring(self, w: f64, d: f64) -> Vec<Flat> {
        let [a, b] = [0.5 * w, 0.5 * d];
        match self {
            Self::Square => vec![[-a, -b], [a, -b], [a, b], [-a, b]],
            Self::Soft(c) => {
                let c = c.min(0.6 * a.min(b));
                vec![
                    [c - a, -b],
                    [a - c, -b],
                    [a, c - b],
                    [a, b - c],
                    [a - c, b],
                    [c - a, b],
                    [-a, b - c],
                    [-a, c - b],
                ]
            }
            Self::Round(n) => (0..n)
                .map(|i| {
                    let (s, c) = libm::sincos(TAU * (i as f64 + 0.5) / n as f64);
                    [a * c, b * s]
                })
                .collect(),
        }
    }
}
/// A loft with other ends: `strip` for symmetric outlines, `closed` for rings.
fn capped(mat: &str, rings: &[Vec<Point>], caps: &str) -> String {
    format!("{} caps={caps}\n", loft(mat, rings).trim_end())
}
/// A section led along a line with its width towards `side`. `size` gives
/// width and depth along the way from 0 to 1.
fn sweep(mat: &str, line: &[Point], side: Point, cut: Cut, size: impl Fn(f64) -> Flat) -> String {
    let n = line.len() - 1;
    let dir = |i: usize| unit(less(line[i + 1], line[i]));
    let rings: Vec<_> = (0..=n)
        .map(|i| {
            let (a, b) = (dir(i.max(1) - 1), dir(i.min(n - 1)));
            let t = unit(go(a, 1., b));
            let u = unit(go(side, -dot(side, t), t));
            let v = cross(t, u);
            // A mitre keeps the thickness on both sides of a corner.
            let (e, k) = (unit(less(b, a)), 1. / dot(a, t).max(0.4) - 1.);
            let [w, d] = size(i as f64 / n as f64);
            cut.ring(w, d)
                .into_iter()
                .map(|[p, q]| {
                    let o = go(u.map(|x| x * p), q, v);
                    go(line[i], 1., go(o, k * dot(o, e), e))
                })
                .collect()
        })
        .collect();
    loft(mat, &rings)
}
/// A straight bar between two points.
fn bar(mat: &str, a: Point, b: Point, side: Point, [w, d]: Flat, cut: Cut) -> String {
    sweep(mat, &[a, b], side, cut, |_| [w, d])
}
/// A round body along `dir`: how far along and the radius there.
fn turned_along(mat: &str, at: Point, dir: Point, profile: &[Flat], sides: usize) -> String {
    let t = unit(dir);
    let side = if t[2].abs() > 0.8 {
        [1., 0., 0.]
    } else {
        [0., 0., 1.]
    };
    let u = unit(cross(side, t));
    let v = cross(t, u);
    let ring = |[h, r]: &Flat| {
        Cut::Round(sides)
            .ring(2. * r, 2. * r)
            .into_iter()
            .map(|[p, q]| go(go(go(at, *h, t), p, u), q, v))
            .collect()
    };
    let rings: Vec<_> = profile.iter().map(ring).collect();
    loft(mat, &rings)
}
/// Level sections above each other: width, depth and height.
fn stack(mat: &str, [x, y]: Flat, cut: Cut, rows: &[[f64; 3]]) -> String {
    let ring = |[w, d, z]: &[f64; 3]| {
        cut.ring(*w, *d)
            .into_iter()
            .map(|[a, b]| [x + a, y + b, *z])
            .collect()
    };
    let rings: Vec<_> = rows.iter().map(ring).collect();
    loft(mat, &rings)
}
/// A leaning leg with level ends. Rows hold the way up from 0 to 1, then
/// width and depth.
fn leg(mat: &str, foot: Point, head: Point, cut: Cut, rows: &[[f64; 3]]) -> String {
    let ring = |[t, w, d]: &[f64; 3]| {
        let p = go(foot, *t, less(head, foot));
        cut.ring(*w, *d)
            .into_iter()
            .map(|[a, b]| [p[0] + a, p[1] + b, p[2]])
            .collect()
    };
    let rings: Vec<_> = rows.iter().map(ring).collect();
    loft(mat, &rings)
}
/// A block with chamfered edges. The coarse one keeps only those on top.
fn slab(q: Quality, mat: &str, a: Point, b: Point, cut: f64) -> String {
    let [x, y] = [0, 1].map(|i| 0.5 * (a[i] + b[i]));
    let [w, d, h] = [0, 1, 2].map(|i| b[i] - a[i]);
    let c = cut.min(0.3 * w.min(d).min(h));
    let full = [w, d, b[2] - c];
    let top = [w - 2. * c, d - 2. * c, b[2]];
    match q {
        _ if c < 1e-4 => block(mat, a, b),
        Quality::Blockout => block(mat, a, b),
        Quality::Standard => stack(mat, [x, y], Cut::Square, &[[w, d, a[2]], full, top]),
        Quality::Hero => {
            let foot = [w - 2. * c, d - 2. * c, a[2]];
            let rows = [foot, [w, d, a[2] + c], full, top];
            stack(mat, [x, y], Cut::Soft(c), &rows)
        }
    }
}
/// A board with this outline between two depths, bevelled in front. The first
/// half of the outline runs up one side, the second half down the other.
fn panel(
    mat: &str,
    line: &[Flat],
    [back, front]: Flat,
    bevel: f64,
    place: &dyn Fn(f64, f64, f64) -> Point,
) -> String {
    let ring = |line: &[Flat], d: f64| line.iter().map(|[u, v]| place(*u, *v, d)).collect();
    let mut rings = vec![ring(line, back)];
    if bevel > 0. {
        let k = (front - back).signum();
        rings.push(ring(line, front - k * bevel));
        rings.push(ring(&inset(line, bevel), front));
    } else {
        rings.push(ring(line, front));
    }
    capped(mat, &rings, "strip")
}
/// Both sides of a symmetric outline from half widths and heights.
fn mirrored(half: &[Flat]) -> Vec<Flat> {
    let left = half.iter().rev().map(|[w, z]| [-w, *z]);
    half.iter().copied().chain(left).collect()
}
/// A board with a hole, whose corners lie in the directions `keep`. Both
/// outlines are seen from the point `mid`.
fn holed(
    mat: &str,
    line: &[Flat],
    mid: Flat,
    (hole, keep): (&dyn Fn(f64) -> f64, &[f64]),
    n: usize,
    [back, front]: Flat,
    place: &dyn Fn(f64, f64, f64) -> Point,
) -> String {
    // Corners of the outline and of the hole, with even steps between them.
    let corners = line
        .iter()
        .map(|p| libm::atan2(p[1] - mid[1], p[0] - mid[0]));
    let mut fixed: Vec<f64> = keep.iter().copied().chain(corners).collect();
    fixed.sort_by(f64::total_cmp);
    fixed.dedup_by(|a, b| *a - *b < 5e-3);
    let mut angles = vec![];
    for (i, a) in fixed.iter().enumerate() {
        let next = fixed.get(i + 1).copied().unwrap_or(fixed[0] + TAU);
        let k = ((next - a) * n as f64 / TAU).round().max(1.) as usize;
        angles.extend((0..k).map(|j| mix(*a, next, j as f64 / k as f64)));
    }
    let reach = |s: f64, c: f64| {
        (0..line.len())
            .filter_map(|i| {
                let ([a, b], [e, f]) = (line[i], line[(i + 1) % line.len()]);
                let (p, q) = ([a - mid[0], b - mid[1]], [e - a, f - b]);
                let k = c * q[1] - s * q[0];
                let t = (p[0] * q[1] - p[1] * q[0]) / k;
                let u = (p[0] * s - p[1] * c) / k;
                (k.abs() > 1e-9 && t > 0. && (-1e-6..=1. + 1e-6).contains(&u)).then_some(t)
            })
            .fold(f64::MAX, f64::min)
    };
    let rings: Vec<Vec<_>> = angles
        .iter()
        .map(|a| {
            let (s, c) = libm::sincos(*a);
            let at = |r: f64, d: f64| place(mid[0] + r * c, mid[1] + r * s, d);
            let (r, h) = (reach(s, c), hole(*a));
            vec![at(r, back), at(r, front), at(h, front), at(h, back)]
        })
        .collect();
    capped(mat, &rings, "closed")
}
/// How far a pointed arch reaches from its middle in a direction: half the
/// width, then the depth below and the height above that point.
fn lancet(a: f64, [w, low, high]: [f64; 3]) -> f64 {
    let (s, c) = libm::sincos(a);
    let c = c.abs().max(1e-6);
    if s < 0. {
        return (w / c).min(low / -s);
    }
    // Two circles around points on the opposite sides.
    let r = (w * w + high * high) / (2. * w);
    let m = r - w;
    -m * c + (r * r - m * m * s * s).sqrt()
}
/// Directions of its corners.
fn lancet_corners([w, low, _]: [f64; 3]) -> [f64; 3] {
    let a = libm::atan2(-low, w);
    [FRAC_PI_2, a, -PI - a]
}
/// `n` copies of every shape at equal distances.
fn again(s: &str, n: usize, by: Point) -> String {
    s.lines()
        .map(|l| format!("{l} repeat={n} by={}\n", show(by)))
        .collect()
}
/// A nail with a domed head.
fn nail(q: Quality, mat: &str, at: Point, dir: Point, r: f64) -> String {
    let rows = [[-0.4 * r, r], [0.25 * r, r], [0.65 * r, 0.35 * r]];
    turned_along(mat, at, dir, &rows, q.pick(4, 5, 8))
}
/// Planks along X with narrow gaps, `n` across, in two shades by turns.
fn planks(q: Quality, mats: [&str; 2], a: Point, b: Point, n: usize, [gap, cut]: Flat) -> String {
    let n = q.pick(1, n, n);
    let step = (b[1] - a[1] + gap) / n as f64;
    (0..n)
        .map(|i| {
            let y = a[1] + i as f64 * step;
            slab(
                q,
                mats[i % 2],
                [a[0], y, a[2]],
                [b[0], y + step - gap, b[2]],
                cut,
            )
        })
        .collect()
}

// Materials.

/// The wood of this style with another grain and shade: `role` starts with
/// the name of the thing.
fn wood(g: &mut Good, role: &str, base: &str, axis: &str, shade: f64) -> String {
    let look = LOOKS.iter().find(|l| l.style == g.style).unwrap();
    let text = look.materials.iter().find(|m| m.0 == base).unwrap().1;
    let mut text = text.replace("[0,0,1]", axis);
    // A plain line begins with its colour.
    let plain = (!text.starts_with('{')).then_some(0);
    if let Some(i) = text.find("\"color\":\"").map(|i| i + 9).or(plain) {
        let old = u32::from_str_radix(&text[i..i + 6], 16).unwrap_or(0);
        let part = |k: u32| ((old >> k & 255) as f64 * shade).min(255.) as u32;
        let new = format!("{:02x}{:02x}{:02x}", part(16), part(8), part(0));
        text.replace_range(i..i + 6, &new);
        text = text.replace("\"bump\"", "\"seed\":7,\"bump\"");
    }
    g.own(role, &text)
}
/// A material of this style for round shapes, without visible facets.
fn smooth(g: &mut Good, role: &str, base: &str) -> String {
    let look = LOOKS.iter().find(|l| l.style == g.style).unwrap();
    let text = look.materials.iter().find(|m| m.0 == base).unwrap().1;
    let text = if text.starts_with('{') {
        text.replace("\"smooth\":30", "\"smooth\":64")
    } else {
        let words = text.split(' ').filter(|w| !w.starts_with("smooth="));
        words.collect::<Vec<_>>().join(" ") + " smooth=64"
    };
    g.own(role, &text)
}
/// Cloth with a fine weave.
fn cloth(g: &mut Good, role: &str, color: &str) -> String {
    if matches!(g.style, "timber" | "elven" | "nordic") {
        return g.own(role, &format!("{color} detail=weave rough=.93 smooth=62"));
    }
    if matches!(g.style, "stone" | "castle") {
        return g.own(role, &format!("{color} detail=weave smooth=62"));
    }
    g.own(
        role,
        &format!("{color} detail=fabric frequency=42 contrast=.26 bump=.16 rough=.93 smooth=62"),
    )
}

/// Cloth of single threads.
fn weave(g: &mut Good, role: &str, color: &str) -> String {
    g.own(role, &format!("{color} detail=weave smooth=62"))
}
/// Fine strands along Y: the look of combed hair.
pub(super) const HAIR: &str =
    "detail=metal metal=0 frequency=7 contrast=1 bump=1.5 rough=.95 smooth=80 axis=y tint=5a4632";
/// Fur whose hair lies along the bed.
fn fur(g: &mut Good, role: &str, color: &str) -> String {
    if g.style == "nordic" {
        return g.own(role, &format!("{color} {HAIR}"));
    }
    let text = concat!(
        "{\"color\":\"COLOR\",\"roughness\":0.95,\"smooth\":70,\"detail\":{\"pattern\":\"bark\",",
        "\"scale\":60,\"contrast\":0.32,\"bump\":0.3,\"axis\":[0,1,0],\"grain\":0.5}}"
    );
    g.own(role, &text.replace("COLOR", color))
}

// Bedding.

/// The upper side of a mattress: half its width, its height and how round
/// its long edges are.
#[derive(Clone, Copy)]
struct Couch {
    half: f64,
    top: f64,
    soft: f64,
}
impl Couch {
    /// Where the edge begins, and where the cloth hangs down.
    fn edge(&self) -> Flat {
        let flat = self.half - self.soft;
        [flat, flat + FRAC_PI_2 * self.soft]
    }
    /// A point of the section and the way out of it, `s` along the cloth from
    /// the middle.
    fn at(&self, s: f64) -> [Flat; 2] {
        let ([flat, hang], a, k) = (self.edge(), s.abs(), s.signum());
        let low = self.top - self.soft;
        if a <= flat {
            [[s, self.top], [0., 1.]]
        } else if a <= hang {
            let (sin, cos) = libm::sincos((a - flat) / self.soft);
            let p = [k * (flat + self.soft * sin), low + self.soft * cos];
            [p, [k * sin, cos]]
        } else {
            [[k * self.half, low - (a - hang)], [k, 0.]]
        }
    }
}
/// Cloth over a mattress as one closed body.
struct Cover<'a> {
    couch: Couch,
    /// Both ends along the bed.
    y: Flat,
    /// Both ends across it in this row, as lengths along the cloth.
    span: &'a dyn Fn(f64) -> Flat,
    /// Height of the outer side above the mattress.
    out: &'a dyn Fn(f64, f64) -> f64,
    thick: f64,
    /// How round both ends are.
    round: Flat,
    /// How deep the cloth sinks behind the footboard.
    sink: &'a dyn Fn(f64) -> f64,
    n: [usize; 2],
}
impl Cover<'_> {
    fn draw(&self, mat: &str) -> String {
        let [nx, ny] = self.n;
        let [a, b] = self.y;
        // The outermost rows are low and even, so that a face fits below them.
        let [r, t] = self.round.map(|r| r.max(1e-3));
        let mut rows: Vec<Flat> = vec![[a, 0.3]];
        if r > 0.002 {
            rows.push([a + 0.25 * r, 0.75]);
        }
        rows.extend((0..=ny).map(|i| [mix(a + r, b - t, i as f64 / ny as f64), 1.]));
        if t > 0.002 {
            rows.push([b - 0.25 * t, 0.75]);
        }
        rows.push([b, 0.3]);
        let [flat, hang] = self.couch.edge();
        let place = |s: f64, y: f64, d: f64| {
            let [p, n] = self.couch.at(s);
            let z = p[1].min(self.couch.top - (self.sink)(y));
            [p[0] + d * n[0], y, z + d * n[1]]
        };
        let share = |i: usize| i as f64 / nx as f64;
        // The cloth needs its points only where it bends. Both outer rows on
        // every side stay.
        let surface: Vec<Vec<_>> = rows
            .iter()
            .map(|&[y, k]| {
                let [s, e] = (self.span)(y);
                let line = (0..=nx).map(|i| mix(s, e, share(i)));
                line.map(|s| Vec3::from_array(place(s, y, k * (self.out)(s, y))))
                    .collect()
            })
            .collect();
        let [mut kept, mut columns] = super::super::slim::grid(&surface);
        for (list, last) in [(&mut kept, rows.len() - 1), (&mut columns, nx)] {
            list.extend([1, last - 1]);
            list.sort_unstable();
            list.dedup();
        }
        let rows: Vec<_> = kept.into_iter().map(|j| rows[j]).collect();
        // Below the cloth a few points are enough, except where it hangs.
        let [s, e] = rows.iter().fold([f64::MIN, f64::MAX], |[a, b], row| {
            let [s, e] = (self.span)(row[0]);
            [a.max(s), b.min(e)]
        });
        let hangs = |i: &usize| *i == 0 || *i == nx || mix(s, e, share(*i)).abs() > hang + 0.012;
        let (left, right): (Vec<_>, Vec<_>) = columns
            .iter()
            .copied()
            .filter(hangs)
            .partition(|i| 2 * i < nx);
        let keys = [-hang, -flat, flat, hang];
        let keys: Vec<_> = keys
            .into_iter()
            .filter(|k| s + 0.012 < *k && *k < e - 0.012)
            .collect();
        let nx = columns.len() - 1;
        let (mut points, mut faces) = (vec![], vec![]);
        let mut width = 0;
        let mut first = vec![];
        for (j, &[y, k]) in rows.iter().enumerate() {
            let [s, e] = (self.span)(y);
            let at = |i: usize| mix(s, e, share(i));
            let outer: Vec<_> = columns.iter().map(|i| at(*i)).collect();
            let mut inner: Vec<_> = left.iter().map(|i| at(*i)).collect();
            inner.extend(&keys);
            inner.extend(right.iter().map(|i| at(*i)));
            let end = j == 0 || j + 1 == rows.len();
            points.extend(outer.iter().enumerate().map(|(i, &s)| {
                let k = if i == 0 || i == nx { 0.75 * k } else { k };
                let even = if end {
                    1. - ease((s.abs() - flat) / (hang - flat))
                } else {
                    0.
                };
                place(s, y, k * mix((self.out)(s, y), self.thick, even))
            }));
            points.extend(inner.iter().map(|&s| {
                let hem = s.abs() > hang + 1e-6;
                let d = k * 0.7 * (self.out)(s, y) - self.thick;
                place(s, y, if hem { d.max(0.) } else { 0. })
            }));
            width = nx + 1 + inner.len();
            if j == 0 {
                first = outer;
                first.extend(inner);
            } else if j + 1 == rows.len() {
                // Both ends are closed between the outer and the inner line.
                let mut last = outer;
                last.extend(inner);
                close(&mut faces, &first, nx + 1, 0, false);
                close(&mut faces, &last, nx + 1, j * width, true);
            }
        }
        for j in 0..rows.len() - 1 {
            let at = |i: usize, up: usize| (j + up) * width + i;
            let mut quad = |a: usize, b: usize, c: usize, d: usize| {
                faces.extend([[a, b, c], [a, c, d]]);
            };
            for i in 0..nx {
                quad(at(i, 0), at(i + 1, 0), at(i + 1, 1), at(i, 1));
            }
            for i in nx + 1..width - 1 {
                quad(at(i, 0), at(i, 1), at(i + 1, 1), at(i + 1, 0));
            }
            let (i, k) = (nx + 1, width - 1);
            quad(at(0, 0), at(0, 1), at(i, 1), at(i, 0));
            quad(at(nx, 1), at(nx, 0), at(k, 0), at(k, 1));
        }
        mesh(mat, &points, &faces)
    }
}
/// Triangles between the first `n` points of a row and the rest of it.
fn close(faces: &mut Vec<[usize; 3]>, s: &[f64], n: usize, from: usize, head: bool) {
    let (mut i, mut k) = (0, n);
    while i + 1 < n || k + 1 < s.len() {
        let outer = k + 1 == s.len() || (i + 1 < n && s[i + 1] <= s[k + 1]);
        let mut f = if outer {
            i += 1;
            [i, i - 1, k]
        } else {
            k += 1;
            [i, k - 1, k]
        };
        if head {
            f.swap(1, 2);
        }
        faces.push(f.map(|v| from + v));
    }
}
/// A closed surface. Whole tenths of a millimetre keep the line short.
fn mesh(mat: &str, points: &[Point], faces: &[[usize; 3]]) -> String {
    let points: Vec<_> = points
        .iter()
        .map(|p| {
            let [x, y, z] = p.map(|x| (x * 1e4).round() as i64);
            format!("[{x},{y},{z}]")
        })
        .collect();
    let faces: Vec<_> = faces
        .iter()
        .map(|[a, b, c]| format!("[{a},{b},{c}]"))
        .collect();
    format!(
        "  part {mat} {{\"shape\":{{\"mesh\":{{\"vertices\":[{}],\"triangles\":[{}]}}}},\"ops\":[{{\"scale\":[0.0001,0.0001,0.0001]}}]}}\n",
        points.join(","),
        faces.join(",")
    )
}

/// A left and a right post with a rail between them, all one part. The rail
/// runs from section `rail` to the next one. Collision boxes are found by
/// joining parts, so the posts stay with what they carry between them.
fn pair(mat: &str, posts: [Vec<Vec<Point>>; 2], rail: usize) -> String {
    let (mut points, mut faces) = (vec![], vec![]);
    let mut ends = vec![];
    for (side, rings) in posts.into_iter().enumerate() {
        let (from, n, last) = (points.len(), rings[0].len(), rings.len() - 1);
        for i in 0..last {
            for j in 0..n {
                let [a, b] = [j, (j + 1) % n].map(|j| from + i * n + j);
                if i == rail && j == n / 4 + side * n / 2 {
                    ends.push([a, b, b + n, a + n]);
                } else {
                    faces.extend([[a, b, b + n], [a, b + n, a + n]]);
                }
            }
        }
        for j in 1..n - 1 {
            let top = from + last * n;
            faces.push([from, from + j + 1, from + j]);
            faces.push([top, top + j, top + j + 1]);
        }
        points.extend(rings.into_iter().flatten());
    }
    // The openings face each other, so front and rear are swapped.
    let [l, r] = [ends[0], ends[1]];
    let r = [r[1], r[0], r[3], r[2]];
    for k in 0..4 {
        let m = (k + 1) % 4;
        faces.extend([[l[k], l[m], r[m]], [l[k], r[m], r[k]]]);
    }
    mesh(mat, &points, &faces)
}

/// One crease: its middle, direction, half length, half width, height and
/// how much it bends.
struct Crease {
    at: Flat,
    dir: Flat,
    long: f64,
    wide: f64,
    high: f64,
    bend: f64,
}
/// The uneven surface of a blanket that somebody has spread by hand.
struct Folds {
    creases: Vec<Crease>,
    /// Depth and distance of the folds along the hanging sides.
    wave: Flat,
    shift: [f64; 4],
    quilt: f64,
    couch: Couch,
    reach: f64,
}
impl Folds {
    fn at(&self, s: f64, y: f64) -> f64 {
        let mut h = 0.;
        for c in &self.creases {
            let (p, q) = (s - c.at[0], y - c.at[1]);
            let u = (p * c.dir[0] + q * c.dir[1]) / c.long;
            if u.abs() < 1. {
                let v = (q * c.dir[0] - p * c.dir[1] + c.bend * u * u) / c.wide;
                h += c.high * hill(u) * (hill(0.8 * v) - 0.3 * hill(0.7 * (v - 1.5)));
            }
        }
        let [depth, step] = self.wave;
        if depth > 0. {
            // Folds hang from the edge, deeper towards the hem.
            let edge = self.couch.edge()[1];
            let k = ((s.abs() - edge + 0.1) / (self.reach - edge + 0.1)).clamp(0., 1.);
            let side = if s < 0. { self.shift[0] } else { self.shift[1] };
            let t = y / step + side;
            let t = t + 0.21 * libm::sin(TAU * (0.37 * t + self.shift[2]));
            let f = 0.5 + 0.5 * libm::sin(TAU * t + 0.8 * k * s.signum());
            h += depth * k * libm::sqrt(k) * f * libm::sqrt(f);
        }
        if self.quilt > 0. {
            let k = libm::sin(PI * y / self.quilt).abs();
            h += 0.11 * self.quilt * libm::sqrt(k);
        }
        // Air below the cloth.
        let [a, b, ..] = self.shift;
        h + 0.003 * (2. + libm::sin(5.3 * s + 7. * a) + libm::sin(6.1 * y + 7. * b))
    }
}

/// A long body with rounded edges between two ends, such as a mattress.
fn cushioned(q: Quality, mat: &str, half: f64, [low, top]: Flat, r: f64, [a, b]: Flat) -> String {
    let n = q.pick(1, 3, 5);
    let ring = |y: f64, k: f64| -> Vec<Point> {
        let [w, h] = [half - k * r, 0.5 * (top - low) - k * r];
        let mid = 0.5 * (top + low);
        let r = ((1. - 0.6 * k) * r).min(0.95 * h);
        let corners = [[1., -1.], [1., 1.], [-1., 1.], [-1., -1.]];
        let mut ring = vec![];
        for (i, [sx, sz]) in corners.into_iter().enumerate() {
            for j in 0..=n {
                let turn = FRAC_PI_2 * (i as f64 - 1. + j as f64 / n as f64);
                let (s, c) = libm::sincos(turn);
                ring.push([sx * (w - r) + r * c, y, mid + sz * (h - r) + r * s]);
            }
        }
        ring
    };
    let rows = [
        [a, 0.9],
        [a + 0.25 * r, 0.35],
        [a + r, 0.],
        [b - r, 0.],
        [b - 0.25 * r, 0.35],
        [b, 0.9],
    ];
    let few = [rows[0], rows[2], rows[3], rows[5]];
    let rows: &[_] = if q == Quality::Blockout { &few } else { &rows };
    let rings: Vec<_> = rows.iter().map(|[y, k]| ring(*y, *k)).collect();
    loft(mat, &rings)
}

/// What lies on a bed. Heights are absolute, lengths in metres.
#[derive(Default)]
struct Bedding {
    /// Mattress: half its width, both ends, lower and upper side.
    half: f64,
    y: Flat,
    z: Flat,
    soft: f64,
    /// Half the width at which the blanket hangs down.
    over: f64,
    /// Where the blanket starts and where it is folded back.
    foot: f64,
    fold: f64,
    /// It disappears behind a footboard, or lies around the foot end.
    tucked: bool,
    wrapped: bool,
    /// How far it hangs below the edge.
    drop: f64,
    thick: f64,
    wave: Flat,
    /// Number and height of the creases.
    creases: (usize, f64),
    /// Width of the part that is folded back.
    back: f64,
    /// Colours along the blanket: a share of its length and a material. One
    /// alone would be too long for a line of the script.
    bands: Vec<(f64, String)>,
    lining: String,
    sheet: String,
    /// Half the width of a board below the mattress, and its material.
    base: Option<(f64, String)>,
    /// Distance of quilted seams, and how far the hem is torn.
    quilt: f64,
    ragged: f64,
    /// Pelts on top: both ends along the bed and the material.
    pelts: Vec<(Flat, String)>,
}
impl Bedding {
    fn couch(&self) -> Couch {
        Couch {
            half: self.over,
            top: self.z[1],
            soft: self.soft + 0.5 * (self.over - self.half),
        }
    }
    fn folds(&self, g: &mut Good) -> Folds {
        let couch = self.couch();
        let reach = couch.edge()[1] + self.drop;
        let (n, high) = self.creases;
        let n = g.q.pick(0, 2 * n / 3, n);
        let least = g.q.pick(1., 0.055, 0.026);
        let rng = &mut g.rng;
        let creases = (0..n)
            .map(|i| {
                // Most run from the edge towards the middle of the bed.
                let side = if i % 2 == 0 { 1. } else { -1. };
                let turn = rng.between(-0.75, 0.75) + if i % 5 == 4 { FRAC_PI_2 } else { 0. };
                let (sin, cos) = libm::sincos(turn);
                let f = (i as f64 + rng.unit()) / n as f64;
                Crease {
                    at: [
                        side * rng.between(0.05, 0.85) * self.half,
                        mix(self.foot, self.fold, f),
                    ],
                    dir: [cos, sin],
                    long: rng.between(0.16, 0.4),
                    wide: rng.between(least, 1.9 * least),
                    high: high * rng.between(0.5, 1.),
                    bend: rng.between(-0.08, 0.08),
                }
            })
            .collect();
        Folds {
            creases,
            wave: if g.q == Quality::Blockout {
                [0., 1.]
            } else {
                self.wave
            },
            shift: std::array::from_fn(|_| rng.unit()),
            quilt: self.quilt,
            couch,
            reach,
        }
    }
    /// The covers as plain bodies.
    fn plain(&self) -> String {
        let hem = self.z[1] - self.couch().soft - self.drop;
        let body = |mat: &str, grow: f64, up: f64, y: Flat| {
            let z = [hem - grow, self.z[1] + up];
            cushioned(Quality::Blockout, mat, self.over + grow, z, self.soft, y)
        };
        let t = self.thick;
        // The widest band gives the colour.
        let (mut main, mut most, mut from) = (&self.lining, 0., 0.);
        for (to, mat) in &self.bands {
            if to - from > most {
                (main, most) = (mat, to - from);
            }
            from = *to;
        }
        let mut s = body(main, 0., t, [self.foot, self.fold]);
        if self.back > 0. {
            s += &body(
                &self.lining,
                0.01,
                2.2 * t,
                [self.fold - self.back, self.fold + t],
            );
        }
        for (y, mat) in &self.pelts {
            s += &body(mat, 0.02, 2.2 * t + 0.02, *y);
        }
        s
    }
    /// Mattress, blanket and the part of it that is folded back.
    fn draw(&self, g: &mut Good) -> String {
        let q = g.q;
        let folds = self.folds(g);
        let couch = folds.couch;
        let r = self.soft;
        let around = |mat: &str, grow: f64, y: Flat| {
            cushioned(
                q,
                mat,
                self.half + grow,
                [self.z[0], self.z[1] + grow],
                r,
                y,
            )
        };
        let mut s = around(&self.sheet, 0., self.y);
        if let Some((w, mat)) = &self.base {
            let ([a, b], z) = (self.y, self.z[0]);
            s += &block(mat, [-w, a - 0.02, z - 0.02], [*w, b + 0.02, z + 0.004]);
        }
        if q == Quality::Blockout {
            return s + &self.plain();
        }
        if self.wrapped || self.tucked {
            // The blanket also covers the end of the mattress.
            let k = if self.wrapped { 0.8 } else { 0.5 };
            let y = [self.y[0] - k * self.thick, self.foot + 0.13];
            s += &around(&self.bands[0].1, k * self.thick, y);
        }
        // The hem is not quite straight.
        let sway = 0.05 * self.drop;
        let shift = folds.shift;
        let reach = |y: f64, more: f64| {
            let r = folds.reach + more;
            // Teeth of different length along a torn hem.
            let torn = |k: f64| {
                let t = 9.3 * y + k;
                let tooth = 1. - (2. * (t - t.floor()) - 1.).abs();
                self.ragged * tooth * (0.65 + 0.35 * libm::sin(5.1 * t.floor() + k))
            };
            [
                -r - sway * libm::sin(9. * y + 6. * shift[0]) - torn(shift[2]),
                r + sway * libm::sin(8. * y + 6. * shift[1]) + torn(shift[3] + 3.),
            ]
        };
        let sink = |y: f64| {
            if self.tucked {
                let k = 1. - ((y - self.foot) / 0.12).clamp(0., 1.);
                0.8 * couch.soft * k * k
            } else {
                0.
            }
        };
        let main = |s: f64, y: f64| self.thick + folds.at(s, y).max(-0.4 * self.thick);
        let long = self.fold - self.foot;
        let across = q.pick(1, 22, 50);
        let mut from = 0.;
        for (i, (to, mat)) in self.bands.iter().enumerate() {
            let last = i + 1 == self.bands.len();
            let y = [self.foot + from * long, self.foot + to * long];
            s += &Cover {
                couch,
                y,
                span: &|y| reach(y, 0.),
                out: &main,
                thick: self.thick,
                round: [
                    if i == 0 { 0.8 * self.thick } else { 0. },
                    if last { 0.8 * self.thick } else { 0. },
                ],
                sink: &sink,
                n: [across, count(y[1] - y[0], q.pick(1., 0.092, 0.041))],
            }
            .draw(mat);
            from = *to;
        }
        if self.back > 0. {
            // The second layer follows the first one with a soft swing.
            let y = [self.fold - self.back, self.fold + 0.7 * self.thick];
            let puff = |s: f64, y: f64| {
                let t = 11. * s + 5. * shift[2];
                0.004 * (1. + libm::sin(t + 9. * y)) + 0.8 * folds.at(s, y.min(self.fold)).max(0.)
            };
            s += &Cover {
                couch,
                y,
                span: &|y| reach(y, 0.012),
                out: &|s, y| 1.9 * self.thick + puff(s, y),
                thick: 1.1 * self.thick,
                round: [0.35 * self.thick, 1.1 * self.thick],
                sink: &|_| 0.,
                n: [across, count(self.back, q.pick(1., 0.092, 0.041))],
            }
            .draw(&self.lining);
        }
        let level = |s: f64, y: f64| {
            let turned = self.back > 0. && y > self.fold - self.back - 0.03;
            let k = if turned { 2.2 } else { 1. };
            k * self.thick + folds.at(s, y.max(self.foot)).max(0.)
        };
        for (y, mat) in &self.pelts {
            s += &self.pelt(g, mat, *y, &reach, &level);
        }
        s
    }
    /// A pelt: thick leather below overlapping rows of pointed locks.
    fn pelt(
        &self,
        g: &mut Good,
        mat: &str,
        [a, b]: Flat,
        reach: &dyn Fn(f64, f64) -> Flat,
        level: &dyn Fn(f64, f64) -> f64,
    ) -> String {
        let q = g.q;
        let couch = self.couch();
        let pile = 0.024;
        // Combed fur is one soft body, only its hem ends in locks.
        let soft = g.style == "nordic" && q != Quality::Blockout;
        let tuft = |s: f64, y: f64| {
            if soft {
                0.004 * (libm::sin(31. * s + 9. * y) + libm::sin(23. * y - 17. * s))
            } else {
                0.
            }
        };
        let [wide, long] = if soft { [0.1, 0.09] } else { [0.13, 0.15] };
        let mut s = Cover {
            couch,
            y: [a, b],
            span: &|y| reach(y, 0.03),
            out: &|s, y| level(s, y) + pile + tuft(s, y),
            thick: pile,
            round: [0.6 * pile, pile],
            sink: &|_| 0.,
            n: [
                q.pick(1, if soft { 22 } else { 14 }, 32),
                count(b - a, q.pick(1., if soft { 0.09 } else { 0.16 }, 0.06)),
            ],
        }
        .draw(mat);
        let size = q.pick([1., 1.], [long, wide], [0.07, 0.046]);
        let size = if soft { [size[0], 0.5 * size[1]] } else { size };
        let b = if soft { a + size[0] } else { b };
        let place = |s: f64, y: f64, d: f64| {
            let [p, n] = couch.at(s);
            [p[0] + d * n[0], y, p[1] + d * n[1]]
        };
        let rows = count(b - a, size[0]);
        let step = (b - a) / rows as f64;
        for i in 0..rows {
            let y = b - 0.35 * pile - i as f64 * step;
            let [from, to] = reach(y, 0.034);
            let n = 2 * count(to - from, size[1]);
            let shift = if i % 2 == 0 { 0.25 } else { -0.25 };
            let points: Vec<_> = (0..=n)
                .flat_map(|j| {
                    let inner = j > 1 && j + 1 < n;
                    let t = j as f64
                        + if inner {
                            shift + g.rng.between(-0.2, 0.2)
                        } else {
                            0.
                        };
                    let s = mix(from, to, t / n as f64);
                    // Every second point is the tip of a lock.
                    let long = step
                        * if j % 2 == 1 {
                            g.rng.between(1.9, 2.8)
                        } else {
                            1.1
                        };
                    let tip = s + if inner {
                        g.rng.between(-0.007, 0.007)
                    } else {
                        0.
                    };
                    // Straight locks, since hair bridges the creases below it.
                    let near = |y: f64| {
                        let [a, b, c] = [-0.03, 0., 0.03].map(|d| level(s + d, y));
                        0.3 * a + 0.4 * b + 0.3 * c
                    };
                    let ends = [near(y), near(y - 2. * step)];
                    // The underside is even and rises, so that every row lies
                    // on the next ones.
                    let up = |t: f64, d: f64, s: f64| {
                        let k = t * long / step;
                        let ground = mix(ends[0], ends[1], 0.5 * k) + pile;
                        place(s, y - t * long, ground + 0.006 * k - 0.012 + d)
                    };
                    [
                        up(0., 0., s),
                        up(0.35, 0.012, s),
                        up(1., 0., tip),
                        up(0.35, -0.005, s),
                    ]
                })
                .collect();
            // Both sides share their diagonals, so that they never cross.
            let e = 4 * n;
            let mut faces = vec![[0, 2, 1], [0, 3, 2], [e, e + 1, e + 2], [e, e + 2, e + 3]];
            for a in (0..e).step_by(4) {
                let b = a + 4;
                faces.extend([[a, a + 1, b + 1], [a, b + 1, b]]);
                faces.extend([[a + 1, a + 2, b + 2], [a + 1, b + 2, b + 1]]);
                faces.extend([[a, b + 3, a + 3], [a, b, b + 3]]);
                faces.extend([[a + 3, b + 2, a + 2], [a + 3, b + 3, b + 2]]);
            }
            s += &mesh(mat, &points, &faces);
        }
        s
    }
}
fn count(length: f64, step: f64) -> usize {
    (length / step).ceil().max(1.) as usize
}

/// A pillow: middle of its lower side, width, depth and height.
struct Pillow {
    at: Point,
    size: Point,
    /// How far it is raised towards the headboard, in degrees.
    tilt: f64,
    yaw: f64,
    /// The hollow a head has left.
    dent: f64,
    /// How far the edges are drawn in between the corners.
    waist: f64,
}
impl Pillow {
    fn draw(&self, q: Quality, mat: &str, seam: Option<&str>) -> String {
        let [w, d, h] = self.size;
        let [nx, ny] = q.pick([4, 4], [10, 6], [24, 16]);
        let (ts, tc) = libm::sincos(self.tilt.to_radians());
        let (ys, yc) = libm::sincos(self.yaw.to_radians());
        let place = |x: f64, y: f64, z: f64| {
            let (y, z) = (y * tc - z * ts, y * ts + z * tc + 0.5 * d * ts);
            let p = [x * yc - y * ys, x * ys + y * yc, z];
            go(self.at, 1., p)
        };
        let edge = |p: f64, q: f64| p * (1. - self.waist * (1. - q * q));
        let flat = |p: f64, q: f64| [0.5 * w * edge(p, q), 0.5 * d * edge(q, p)];
        let high = |p: f64, r: f64| {
            // Full in the middle, thin at the seam and pinched at the corners.
            let k = ((1. - p.powi(4)).max(0.) * (1. - r.powi(4)).max(0.)).sqrt();
            let m = p.abs().max(r.abs());
            let turn = libm::atan2(r, p);
            let pull = m.powi(3) * (1. - m) * libm::sin(17. * turn + 2. * libm::sin(3. * turn));
            let head = hill(1.1 * p) * hill(1.25 * (r + 0.1));
            k * (1. - self.dent * head) + if q == Quality::Hero { 0.42 * pull } else { 0. }
        };
        let step = |i: usize, n: usize| libm::sin(FRAC_PI_2 * (2. * i as f64 / n as f64 - 1.));
        let rim = 0.0025;
        let rings: Vec<Vec<_>> = (0..=nx)
            .map(|i| {
                let p = step(i, nx);
                let side = |j: usize, up: f64, rim: f64| {
                    let r = step(j, ny);
                    let [x, y] = flat(p, r);
                    place(x, y, 0.3 * h + up * h * high(p, r).max(0.) + rim)
                };
                let upper = (0..=ny).map(|j| side(j, 0.7, rim));
                let lower = (0..=ny).rev().map(|j| side(j, -0.3, -rim));
                upper.chain(lower).collect()
            })
            .collect();
        // It lies on what is below it.
        let low = rings.iter().flatten().fold(f64::MAX, |z, p| z.min(p[2]));
        let down = |rings: Vec<Vec<Point>>| -> Vec<Vec<Point>> {
            let by = [0., 0., self.at[2] - low];
            let ring = |r: Vec<Point>| r.into_iter().map(|p| go(p, 1., by)).collect();
            rings.into_iter().map(ring).collect()
        };
        let mut s = capped(mat, &down(rings), "strip");
        if let Some(seam) = seam.filter(|_| q == Quality::Hero) {
            let n = 14;
            let sides = [[1., 0.], [0., 1.], [-1., 0.], [0., -1.]];
            let rings: Vec<Vec<_>> = (0..4 * n)
                .map(|i| {
                    let t = 2. * (i % n) as f64 / n as f64 - 1.;
                    let [a, b] = sides[i / n];
                    let [x, y] = flat(a - t * b, b + t * a);
                    let r = 0.006;
                    let l = (x * x + y * y).sqrt();
                    [[1., 0.], [0., 1.], [-1., 0.], [0., -1.]]
                        .map(|[u, v]| {
                            place(x * (1. + u * r / l), y * (1. + u * r / l), 0.3 * h + v * r)
                        })
                        .to_vec()
                })
                .collect();
            s += &capped(seam, &down(rings), "closed");
        }
        s
    }
}

// Plain country furniture: thick boards on leaning legs, held by battens.

fn roles<const N: usize>(g: &Good, names: [&str; N]) -> [String; N] {
    names.map(|n| g.mat(n))
}
/// A stick between two points, thicker in the middle.
fn rung(q: Quality, mat: &str, a: Point, b: Point, r: f64) -> String {
    let d = less(b, a);
    let l = dot(d, d).sqrt();
    let rows = [[0., 0.72 * r], [0.3 * l, r], [0.7 * l, r], [l, 0.72 * r]];
    let rows = if q == Quality::Blockout {
        &[[0., r], [l, r]][..]
    } else {
        &rows
    };
    turned_along(mat, a, d, rows, q.pick(4, 6, 10))
}
/// Detail for simple pieces that cost little even at their best.
fn rich(q: Quality) -> Quality {
    match q {
        Quality::Standard => Quality::Hero,
        q => q,
    }
}
/// Four leaning legs from the lathe with rungs between them. `head` and `foot`
/// lie on +X +Y.
fn staked(
    q: Quality,
    mat: &str,
    [head, foot]: [Point; 2],
    r: f64,
    rungs: Option<f64>,
    sides: usize,
) -> String {
    // Rings and hollows, as shares of the way up and of `r`.
    let turned = [
        [0., 1.2],
        [0.025, 1.45],
        [0.075, 1.6],
        [0.1, 1.15],
        [0.125, 1.6],
        [0.15, 1.6],
        [0.175, 1.15],
        [0.3, 1.6],
        [0.46, 2.2],
        [0.58, 2.3],
        [0.66, 1.75],
        [0.685, 2.25],
        [0.72, 2.25],
        [0.745, 1.65],
        [0.78, 2.],
        [1., 1.6],
    ];
    let plain = [[0., 1.7], [0.6, 2.], [1., 1.4]];
    let (rows, cut): (&[Flat], _) = if q == Quality::Blockout {
        (&plain, Cut::Square)
    } else {
        (&turned, Cut::Round(sides))
    };
    let rows: Vec<_> = rows.iter().map(|[t, w]| [*t, w * r, w * r]).collect();
    let side = |p: Point, x: f64, y: f64| [x * p[0], y * p[1], p[2]];
    let mut s = String::new();
    for x in [-1., 1.] {
        for y in [-1., 1.] {
            s += &leg(mat, side(foot, x, y), side(head, x, y), cut, &rows);
        }
    }
    if let Some(t) = rungs {
        let p = go(foot, t, less(head, foot));
        for x in [-1., 1.] {
            s += &rung(q, mat, side(p, x, -1.), side(p, x, 1.), 0.6 * r);
        }
        s += &rung(q, mat, [-p[0], 0., p[2]], [p[0], 0., p[2]], 0.65 * r);
    }
    s
}
/// A heart seen from its middle, `r` is half its width.
fn heart(a: f64, r: f64) -> f64 {
    let (s, c) = libm::sincos(a);
    let c = c.abs();
    if s < 0. {
        1.25 * r / (1.25 * c - s)
    } else {
        let (m, k) = (0.46 * r, 0.54 * r);
        m * c + (k * k - m * m * s * s).max(0.).sqrt()
    }
}
fn stone_long(g: &mut Good, kind: &str) -> String {
    let [w, d, h] = g.size;
    let q = rich(g.q);
    let bench = kind == "Bench";
    let board = g.mat("Board");
    let upright = smooth(g, &format!("{kind}Turned"), "Wood");
    let cross = wood(g, &format!("{kind}Cross"), "Wood", "[0,1,0]", 0.86);
    let other = wood(g, &format!("{kind}Board"), "Board", "[1,0,0]", 0.84);
    let [a, b] = [0.5 * w, 0.5 * d];
    let t = if bench { 0.055 } else { 0.06 };
    let z = h - t;
    let mut s = if bench {
        let c = 0.008;
        let rows = [
            [w - 0.03, d - 0.03, z],
            [w, d, z + 0.02],
            [w, d, h - c],
            [w - 2. * c, d - 2. * c, h],
        ];
        stack(
            &board,
            [0., 0.],
            q.pick(Cut::Square, Cut::Soft(0.05), Cut::Soft(0.05)),
            &rows,
        )
    } else {
        planks(
            q,
            [&board, &other],
            [-a, -b, z],
            [a, b, h],
            4,
            [0.006, 0.008],
        )
    };
    // Battens with sloping sides hold the boards and the legs.
    let x = if bench { 0.55 } else { 0.62 };
    let y = b - if bench { 0.03 } else { 0.06 };
    let under = z - if bench { 0.045 } else { 0.055 };
    for x in [-x, x] {
        let rows = [[0.1, 2. * y - 0.05, under], [0.13, 2. * y, z + 0.003]];
        s += &stack(&cross, [x, 0.], Cut::Square, &rows);
    }
    let (head, foot, r) = if bench {
        ([x, 0.105, under + 0.02], [x + 0.13, 0.165, 0.], 0.025)
    } else {
        ([x, 0.27, under + 0.02], [x + 0.17, 0.385, 0.], 0.036)
    };
    let rungs = (q != Quality::Blockout).then_some(if bench { 0.4 } else { 0.27 });
    s += &staked(q, &upright, [head, foot], r, rungs, 14);
    if q != Quality::Blockout {
        // The heads of the legs come through the top, held by wedges.
        let frame = g.mat("Frame");
        let y = head[1] - if bench { 0.02 } else { 0.03 };
        for x in [-head[0], head[0]] {
            for y in [-y, y] {
                let at = [x, y, h - 0.012];
                s += &turned_along(
                    &upright,
                    at,
                    [0., 0., 1.],
                    &[[0., 0.85 * r], [0.0145, 0.85 * r], [0.017, 0.7 * r]],
                    14,
                );
                s += &block(
                    &frame,
                    [x - 0.7 * r, y - 0.0025, h],
                    [x + 0.7 * r, y + 0.0025, h + 0.006],
                );
            }
        }
    }
    s
}
fn stone_chair(g: &mut Good) -> String {
    let q = g.q;
    let [upright, frame] = roles(g, ["Wood", "Frame"]);
    let turned = smooth(g, "ChairTurned", "Wood");
    let cross = wood(g, "ChairCross", "Wood", "[0,1,0]", 0.86);
    let seat = mirrored(&[[0.2, -0.275], [0.25, -0.22], [0.215, 0.13], [0.18, 0.165]]);
    let mut s = panel(&cross, &seat, [0.41, 0.45], 0.008, &|x, y, z| [x, y, z]);
    for x in [-0.14, 0.14] {
        let rows = [[0.05, 0.3, 0.375], [0.07, 0.34, 0.413]];
        s += &stack(&upright, [x, -0.055], Cut::Square, &rows);
    }
    let shift = " at=0,-0.045,0\n";
    let legs = staked(
        q,
        &turned,
        [[0.14, 0.13, 0.39], [0.215, 0.21, 0.]],
        0.021,
        Some(0.36),
        8,
    );
    s += &legs.replace('\n', shift);
    // The back stands in the seat, where a peg holds it from below.
    let place = |x: f64, z: f64, d: f64| [x, 0.115 + 0.21 * (z - 0.45) - d, z];
    let line = mirrored(&[
        [0.055, 0.34],
        [0.075, 0.45],
        [0.09, 0.56],
        [0.14, 0.66],
        [0.215, 0.75],
        [0.235, 0.85],
        [0.205, 0.94],
        [0.15, 0.975],
        [0.115, 1.03],
        [0.05, 1.05],
    ]);
    s += &if q == Quality::Blockout {
        panel(&upright, &line, [-0.028, 0.], 0., &place)
    } else {
        let n = q.pick(0, 26, 44);
        holed(
            &upright,
            &line,
            [0., 0.86],
            (&|a| heart(a, 0.055), &[FRAC_PI_2, -FRAC_PI_2]),
            n,
            [-0.028, 0.],
            &place,
        )
    };
    if q != Quality::Blockout {
        s += &rung(
            q,
            &frame,
            [-0.09, 0.105, 0.385],
            [0.09, 0.105, 0.385],
            0.013,
        );
    }
    s
}
fn stone_bed(g: &mut Good) -> String {
    let q = g.q;
    let fine = q != Quality::Blockout;
    let [upright, board, frame] = roles(g, ["Wood", "Board", "Frame"]);
    let along = wood(g, "BedCross", "Wood", "[0,1,0]", 0.9);
    let mut s = String::new();
    for (y, high) in [(-1.012, 0.6), (1.012, 0.93)] {
        for x in [-0.51, 0.51] {
            let c = 0.012;
            let rows = [
                [0.06, 0.06, 0.],
                [0.076, 0.076, 0.03],
                [0.076, 0.076, high - 0.02],
                [0.05, 0.05, high],
            ];
            s += &stack(
                &upright,
                [x, y],
                q.pick(Cut::Square, Cut::Soft(c), Cut::Soft(c)),
                &rows,
            );
        }
        // Upright boards below a soft curve.
        let top = |x: f64| high - 0.05 + 0.12 * libm::sqrt((1. - 3.6 * x * x).max(0.));
        let n = q.pick(1, 5, 5);
        let step = 0.956 / n as f64;
        for i in 0..n {
            let [a, b] = [0., 1.].map(|k| -0.478 + (i as f64 + k) * step);
            let b = b - 0.005;
            let mid = 0.5 * (a + b);
            let line = [[b, 0.27], [b, top(b)], [mid, top(mid) + 0.004], [mid, 0.27]];
            let left = [[mid, 0.27], [mid, top(mid) + 0.004], [a, top(a)], [a, 0.27]];
            let lines = if n == 1 {
                vec![[[b, 0.27], [b, top(b)], [a, top(a)], [a, 0.27]]]
            } else {
                vec![line, left]
            };
            for line in lines {
                s += &panel(&upright, &line, [y - 0.014, y + 0.014], 0., &|x, z, d| {
                    [x, d, z]
                });
            }
        }
        let k = (0.03_f64).copysign(-y);
        let [a, b] = [y, y + k];
        s += &slab(
            q,
            &board,
            [-0.48, a.min(b), 0.24],
            [0.48, a.max(b), 0.36],
            0.008,
        );
    }
    for x in [-0.505, 0.505] {
        s += &slab(
            q,
            &along,
            [x - 0.018, -0.98, 0.25],
            [x + 0.018, 0.98, 0.42],
            0.007,
        );
        if fine {
            for y in [-1.012, 1.012] {
                let out = 0.041_f64.copysign(x);
                let at = [
                    x + 0.005_f64.copysign(x) + out - 0.004_f64.copysign(x),
                    y,
                    0.33,
                ];
                s += &nail(q, &frame, at, [out, 0., 0.], 0.011);
            }
        }
    }
    let wool = cloth(g, "BedBlanket", "66714f");
    let pale = cloth(g, "BedStripe", "cdbf9d");
    let sheet = cloth(g, "BedSheet", "d8cdb4");
    let stripes = [
        (0.09, &wool),
        (0.13, &pale),
        (0.16, &wool),
        (0.2, &pale),
        (1., &wool),
    ];
    s += &Bedding {
        half: 0.47,
        y: [-0.985, 0.985],
        z: [0.34, 0.52],
        soft: 0.06,
        over: 0.53,
        foot: -0.965,
        fold: 0.44,
        tucked: true,
        drop: 0.17,
        thick: 0.02,
        wave: [0.034, 0.21],
        creases: (16, 0.017),
        back: 0.2,
        bands: stripes.map(|(f, m)| (f, m.clone())).to_vec(),
        lining: pale.clone(),
        sheet: sheet.clone(),
        base: Some((0.49, board.clone())),
        ..Default::default()
    }
    .draw(g);
    s += &Pillow {
        at: [0.01, 0.73, 0.515],
        size: [0.72, 0.44, 0.17],
        tilt: 9.,
        yaw: 2.,
        dent: 0.22,
        waist: 0.07,
    }
    .draw(q, &sheet, Some(&pale));
    s
}

// More shapes for several styles.

/// A board on legs: two mirrored halves around an opening below. Rows hold a
/// height, then how far the inner and the outer edge are from the middle.
fn gate(
    mat: &str,
    rows: &[[f64; 3]],
    depth: Flat,
    place: &dyn Fn(f64, f64, f64) -> Point,
) -> String {
    [-1., 1.]
        .map(|k| {
            let inner = rows.iter().rev().map(|[z, a, _]| [k * a, *z]);
            let line: Vec<_> = rows
                .iter()
                .map(|[z, _, b]| [k * b, *z])
                .chain(inner)
                .collect();
            panel(mat, &line, depth, 0., place)
        })
        .concat()
}
/// Half the width of a pointed arch above its springing.
fn point_arch(z: f64, half: f64, spring: f64, rise: f64) -> f64 {
    if z <= spring {
        return half;
    }
    let r = (half * half + rise * rise) / (2. * half);
    let z = (z - spring).min(rise);
    ((r * r - z * z).max(0.).sqrt() - r + half).max(0.)
}
/// A rail along U with an uneven lower edge: points of that edge, the top
/// and both faces.
fn apron(
    mat: &str,
    line: &[Flat],
    top: f64,
    [back, front]: Flat,
    place: &dyn Fn(f64, f64, f64) -> Point,
) -> String {
    let rings: Vec<_> = line
        .iter()
        .map(|[u, z]| {
            vec![
                place(*u, *z, back),
                place(*u, top, back),
                place(*u, top, front),
                place(*u, *z, front),
            ]
        })
        .collect();
    loft(mat, &rings)
}
/// A band around a rectangle with cut corners. The section holds how far a
/// point stands out and its height.
fn rim(mat: &str, [a, b]: Flat, corner: f64, section: &[Flat]) -> String {
    let line = if corner > 0. {
        Cut::Soft(corner).ring(2. * a, 2. * b)
    } else {
        Cut::Square.ring(2. * a, 2. * b)
    };
    let lines: Vec<_> = section.iter().map(|[off, _]| inset(&line, -off)).collect();
    let rings: Vec<Vec<_>> = (0..line.len())
        .map(|i| {
            let at = |(l, [_, z]): (&Vec<Flat>, &Flat)| [l[i][0], l[i][1], *z];
            lines.iter().zip(section).map(at).collect()
        })
        .collect();
    capped(mat, &rings, "closed")
}
/// A line whose corners are bent with this radius.
fn bent(line: &[Point], r: f64, n: usize) -> Vec<Point> {
    let mut out = vec![line[0]];
    for i in 1..line.len() - 1 {
        let (p, a, b) = (
            line[i],
            less(line[i - 1], line[i]),
            less(line[i + 1], line[i]),
        );
        let near = |v: Point| r.min(0.48 * dot(v, v).sqrt());
        let (a, b) = (go(p, near(a), unit(a)), go(p, near(b), unit(b)));
        out.extend((0..=n).map(|j| {
            let t = j as f64 / n as f64;
            let u = 1. - t;
            std::array::from_fn(|k| u * u * a[k] + 2. * u * t * p[k] + t * t * b[k])
        }));
    }
    out.push(line[line.len() - 1]);
    out
}
fn tube(q: Quality, mat: &str, line: &[Point], r: f64) -> String {
    let (a, b) = (line[0], line[line.len() - 1]);
    let d = unit(less(b, a));
    let side = if d[0].abs() > 0.7 {
        [0., 1., 0.]
    } else {
        [1., 0., 0.]
    };
    let n = q.pick(4, 6, 10);
    sweep(mat, line, side, Cut::Round(n), |_| [2. * r, 2. * r])
}
/// A column with flutes, whose ends lie below its rings.
fn fluted(q: Quality, mat: &str, [x, y]: Flat, z: Flat, r: f64, n: usize) -> String {
    let shape: &[Flat] = q.pick(
        &[[0., 1.]],
        &[[0., 1.], [0.5, 0.86]],
        &[[0., 1.], [0.16, 1.], [0.42, 0.87], [0.74, 0.87]],
    );
    let n = q.pick(8, n.min(10), n);
    let ring = |z: f64, k: f64, flat: bool| -> Vec<Point> {
        (0..n)
            .flat_map(|i| shape.iter().map(move |[t, r]| (i as f64 + t, *r)))
            .map(|(t, f)| {
                let (s, c) = libm::sincos(TAU * t / n as f64);
                let r = k * r * if flat { 1. } else { f };
                [x + r * c, y + r * s, z]
            })
            .collect()
    };
    let [a, b] = z;
    let e = 0.3 * r;
    let rings = [
        ring(a, 0.84, true),
        ring(a + e, 1., false),
        ring(b - e, 0.93, false),
        ring(b, 0.8, true),
    ];
    loft(mat, &rings)
}
/// A round hoop of a moulding around an upright axis.
fn collar(q: Quality, mat: &str, at: Point, r: f64, h: f64) -> String {
    let rows = [
        [0., 0.9 * r],
        [0.25 * h, 1.1 * r],
        [0.75 * h, 1.1 * r],
        [h, 0.9 * r],
    ];
    turned_along(mat, at, [0., 0., 1.], &rows, q.pick(6, 8, 16))
}
/// A ball on a short neck, `h` high in all.
fn finial(q: Quality, mat: &str, at: Point, dir: Point, r: f64, h: f64) -> String {
    let n = q.pick(1, 3, 6);
    let mut rows = vec![
        [-0.3 * r, 0.75 * r],
        [0.12 * h, 0.75 * r],
        [0.2 * h, 0.4 * r],
    ];
    let c = h - r;
    rows.extend((1..=n).map(|i| {
        let (s, k) = libm::sincos(PI * (0.08 + 0.92 * i as f64 / (n + 1) as f64));
        [c - r * k, r * s]
    }));
    rows.push([h, 0.12 * r]);
    turned_along(mat, at, dir, &rows, q.pick(5, 6, 12))
}
/// A round cushion for the neck along X.
fn bolster(q: Quality, mat: &str, at: Point, half: f64, r: f64) -> String {
    let mut rows = vec![[0., 0.2 * r], [0.12 * r, 0.62 * r], [0.4 * r, 0.93 * r]];
    if q == Quality::Hero {
        // Gathered towards both ends, slack in the middle.
        rows.extend((1..=9).map(|i| {
            let t = i as f64 / 10.;
            [
                mix(0.6 * r, half, t),
                r * (1. - 0.05 * libm::sin(2.3 * PI * t)),
            ]
        }));
    }
    rows.push([half, 0.97 * r]);
    let other: Vec<_> = rows
        .iter()
        .rev()
        .skip(1)
        .map(|[x, r]| [2. * half - x, *r])
        .collect();
    rows.extend(other);
    let at = [at[0] - half, at[1], at[2]];
    turned_along(mat, at, [1., 0., 0.], &rows, q.pick(6, 12, 24))
}
/// Boards beside each other in an upright plane, with a free upper edge.
fn staves(
    q: Quality,
    mat: &str,
    [a, b]: Flat,
    low: f64,
    n: usize,
    y: Flat,
    top: &dyn Fn(f64) -> f64,
) -> String {
    let n = q.pick(1, n, n);
    let step = (b - a) / n as f64;
    let mut s = String::new();
    for i in 0..n {
        let [a, b] = [i, i + 1].map(|k| a + k as f64 * step);
        let b = b - 0.005;
        let m = q.pick(6, 2, 4);
        let line: Vec<_> = (0..=m).map(|j| mix(a, b, j as f64 / m as f64)).collect();
        let rings: Vec<_> = line
            .iter()
            .map(|x| {
                vec![
                    [*x, y[0], low],
                    [*x, y[1], low],
                    [*x, y[1], top(*x)],
                    [*x, y[0], top(*x)],
                ]
            })
            .collect();
        s += &loft(mat, &rings);
    }
    s
}

// Heavy oak with pointed arches, wedges and iron.

/// Iron plates around the corner of a top.
fn irons(q: Quality, mat: &str, [w, d]: Flat, z: Flat, long: f64) -> String {
    let [a, b] = [0.5 * w, 0.5 * d];
    let t = 0.005;
    let mut s = String::new();
    for (x, y) in [(1., 1.), (1., -1.), (-1., 1.), (-1., -1.)] {
        let p = |u: f64, v: f64| [x * u, y * v];
        let plate = |p: Flat, q: Flat| {
            block(
                mat,
                [p[0].min(q[0]), p[1].min(q[1]), z[0]],
                [p[0].max(q[0]), p[1].max(q[1]), z[1]],
            )
        };
        s += &plate(p(a - 0.004, b - long), p(a + t, b + t));
        s += &plate(p(a - long, b - 0.004), p(a - 0.004, b + t));
        if q == Quality::Hero {
            let mid = 0.5 * (z[0] + z[1]);
            for k in [0.3, 0.78] {
                let [u, v] = p(a + t, b - k * long);
                s += &nail(q, mat, [u, v, mid], [x, 0., 0.], 0.008);
                let [u, v] = p(a - k * long, b + t);
                s += &nail(q, mat, [u, v, mid], [0., y, 0.], 0.008);
            }
        }
    }
    s
}
fn castle_long(g: &mut Good, kind: &str) -> String {
    let [w, d, h] = g.size;
    let q = rich(g.q);
    let fine = q != Quality::Blockout;
    let bench = kind == "Bench";
    let [upright, board, frame, iron] = roles(g, ["Wood", "Board", "Frame", "Metal"]);
    let cross = wood(g, &format!("{kind}Cross"), "Wood", "[0,1,0]", 0.9);
    let other = wood(g, &format!("{kind}Board"), "Board", "[1,0,0]", 0.84);
    let [a, b] = [0.5 * w, 0.5 * d];
    let t = if bench { 0.06 } else { 0.075 };
    let z = h - t;
    // Boards between two cleats, whose corners are bound in iron.
    let c = if bench { 0.07 } else { 0.1 };
    let mut s = planks(
        q,
        [&board, &other],
        [c - a, -b, z],
        [a - c, b, h],
        if bench { 2 } else { 3 },
        [0.006, 0.009],
    );
    for x in [-a, a - c + 0.0015] {
        s += &slab(q, &cross, [x, -b, z], [x + c - 0.0015, b, h], 0.009);
    }
    if fine {
        s += &irons(
            q,
            &iron,
            [w, d],
            [z + 0.012, h - 0.014],
            if bench { 0.09 } else { 0.13 },
        );
    }
    // Ends with a pointed arch on spread feet.
    let x = if bench { 0.52 } else { 0.58 };
    let k = if bench { 0.4 / 0.82 } else { 1. };
    let top = z - if bench { 0.03 } else { 0.06 };
    let (half, spring, rise) = (0.215 * k, 0.24 * top, 0.44 * top);
    let edge = [
        [0., 0.38],
        [0.06, 0.38],
        [0.12, 0.31],
        [0.24, 0.275],
        [0.4, 0.262],
        [0.52, 0.27],
        [0.6, 0.285],
        [0.68, 0.31],
        [0.8, 0.345],
        [0.93, 0.36],
        [1., 0.36],
    ];
    let edge = edge.map(|[z, w]| {
        let z = z * top;
        [z, point_arch(z, half, spring, rise), w * k]
    });
    let coarse = [0, 3, 4, 7, 10].map(|i| edge[i]);
    let rows: &[_] = if fine { &edge } else { &coarse };
    let deep = if bench { 0.028 } else { 0.042 };
    for x in [-x, x] {
        s += &gate(&upright, rows, [x - deep, x + deep], &|y, z, x| [x, y, z]);
        s += &slab(
            q,
            &cross,
            [x - 1.35 * deep, -0.41 * d, top - 0.004],
            [x + 1.35 * deep, 0.41 * d, z + 0.004],
            0.01,
        );
        if fine {
            for y in [-1., 1.] {
                // Iron shoes.
                let [u, v] = [0.3 * k, 0.385 * k];
                let y = [y * u, y * v];
                let lo = [x - deep - 0.005, y[0].min(y[1]), 0.012];
                s += &block(
                    &iron,
                    lo,
                    [x + deep + 0.005, y[0].max(y[1]), 0.05 * top / 0.6 + 0.01],
                );
            }
        }
    }
    // One beam runs through both ends and is held by wedges.
    let [low, high] = [0.75 * top, 0.93 * top];
    let r = if bench { 0.018 } else { 0.028 };
    let out = x + deep + if bench { 0.075 } else { 0.11 };
    s += &slab(q, &board, [-out, -r, low], [out, r, high], 0.007);
    if fine {
        let mid = 0.5 * (low + high);
        let tall = if bench { 0.054 } else { 0.075 };
        for k in [-1., 1.] {
            let x = k * (x + deep + 0.018);
            let rows = [[0.026, 0.9 * r, mid - tall], [0.034, 0.9 * r, mid + tall]];
            s += &stack(&frame, [x, 0.], Cut::Square, &rows);
        }
        for k in [-1., 1.] {
            let x = k * 0.6 * x;
            let e = 0.005;
            let band = [[x - 0.02, -r - e, low - e], [x + 0.02, r + e, high + e]];
            s += &block(&iron, band[0], band[1]);
            for side in [-1., 1.] {
                s += &nail(q, &iron, [x, side * (r + e), mid], [0., side, 0.], 0.009);
            }
        }
    }
    s
}
/// A post with chamfered edges and a pointed end.
fn post(q: Quality, mat: &str, at: Flat, w: f64, [low, high]: Flat, tip: f64) -> String {
    let c = 0.16 * w;
    let mut rows = vec![[w, w, low], [w, w, high - tip]];
    if tip > 0. {
        rows.push([0.25 * w, 0.25 * w, high]);
    }
    stack(
        mat,
        at,
        q.pick(Cut::Square, Cut::Soft(c), Cut::Soft(c)),
        &rows,
    )
}
fn castle_chair(g: &mut Good) -> String {
    let q = g.q;
    let fine = q != Quality::Blockout;
    let [upright, board, frame, iron] = roles(g, ["Wood", "Board", "Frame", "Metal"]);
    let cross = wood(g, "ChairCross", "Wood", "[0,1,0]", 0.9);
    let red = cloth(g, "ChairVelvet", "7d1f22");
    let (x, y) = (0.222, 0.247);
    let w = 0.055;
    let mut s = String::new();
    for x in [-x, x] {
        s += &post(q, &upright, [x, -y], w, [0., 0.43], 0.);
        s += &post(q, &upright, [x, y], w, [0., 1.02], 0.);
        s += &stack(
            &iron,
            [x, y],
            Cut::Square,
            &[
                [0.062, 0.062, 0.995],
                [0.062, 0.062, 1.018],
                [0.012, 0.012, 1.05],
            ],
        );
        // Rails between the front and the back.
        for z in [[0.1, 0.145], [0.345, 0.425]] {
            s += &slab(
                q,
                &cross,
                [x - 0.015, -y, z[0]],
                [x + 0.015, y, z[1]],
                0.006,
            );
        }
    }
    // The front opens in a pointed arch.
    let n = q.pick(4, 10, 20);
    let line: Vec<_> = (0..=n)
        .map(|i| {
            let u = 2. * i as f64 / n as f64 - 1.;
            [u * 0.2, 0.285 + 0.095 * (1. - libm::pow(u.abs(), 1.7))]
        })
        .collect();
    for y in [-y, y] {
        s += &apron(&board, &line, 0.425, [y - 0.014, y + 0.014], &|x, z, y| {
            [x, y, z]
        });
    }
    s += &slab(
        q,
        &board,
        [-0.25, -0.275, 0.418],
        [0.25, 0.225, 0.442],
        0.006,
    );
    s += &Pillow {
        at: [0., -0.025, 0.437],
        size: [0.42, 0.42, 0.045],
        tilt: 0.,
        yaw: 0.,
        dent: 0.1,
        waist: 0.02,
    }
    .draw(q, &red, None);
    // The back: a pointed frame around velvet.
    let line = mirrored(&[[0.2, 0.52], [0.2, 0.93], [0.11, 0.955], [0.004, 1.02]]);
    let place = |x: f64, z: f64, d: f64| [x, y + d, z];
    if fine {
        let arch = |a: f64, k: f64| lancet(a, [0.135 + k, 0.135 + k, 0.215 + k]);
        let mid = [0., 0.71];
        let n = q.pick(0, 18, 36);
        s += &holed(
            &board,
            &line,
            mid,
            (&|a| arch(a, 0.), &lancet_corners([0.135, 0.135, 0.215])),
            n,
            [0.018, -0.022],
            &place,
        );
        let pad: Vec<_> = [-0.012, -0.03]
            .iter()
            .enumerate()
            .map(|(i, y)| {
                (0..n)
                    .map(|k| {
                        let a = TAU * (k as f64 + 0.5) / n as f64;
                        let (s, c) = libm::sincos(a);
                        let r = arch(a, 0.004 - 0.03 * i as f64);
                        place(r * c, mid[1] + r * s, *y + 0.012)
                    })
                    .collect()
            })
            .collect();
        s += &loft(&red, &pad);
        s += &block(&frame, [-0.19, y + 0.01, 0.53], [0.19, y + 0.022, 0.94]);
        {
            for i in 0..16 {
                let a = TAU * (i as f64 + 0.5) / 16.;
                let (sin, cos) = libm::sincos(a);
                let r = arch(a, 0.013);
                s += &nail(
                    q,
                    &iron,
                    [r * cos, y - 0.022, mid[1] + r * sin],
                    [0., -1., 0.],
                    0.006,
                );
            }
        }
        for x in [-x, x] {
            // Straps where the seat meets the posts.
            for y in [-y, y] {
                let e = 0.5 * w + 0.004;
                s += &block(&iron, [x - e, y - e, 0.375], [x + e, y + e, 0.4]);
            }
        }
    } else {
        s += &panel(&board, &line, [0.018, -0.022], 0., &place);
    }
    s
}
fn castle_bed(g: &mut Good) -> String {
    let q = g.q;
    let fine = q != Quality::Blockout;
    let [upright, board, frame, iron] = roles(g, ["Wood", "Board", "Frame", "Metal"]);
    let along = wood(g, "BedCross", "Wood", "[0,1,0]", 0.92);
    let mut s = String::new();
    let (x, y) = (0.505, 1.005);
    let w = 0.09;
    for (y, high, low) in [(-y, 0.68, 0.24), (y, 0.96, 0.3)] {
        for x in [-x, x] {
            s += &post(q, &upright, [x, y], w, [0., high], 0.);
            let k = high;
            let rows = [
                [0.104, 0.104, k - 0.012],
                [0.104, 0.104, k + 0.012],
                [0.02, 0.02, k + 0.04],
            ];
            s += &stack(&iron, [x, y], Cut::Square, &rows);
            if fine {
                s += &stack(
                    &iron,
                    [x, y],
                    Cut::Square,
                    &[[0.098, 0.098, 0.25], [0.098, 0.098, 0.29]],
                );
            }
        }
        // Three arches between two rails, with a crest above the pillow.
        let top = high - 0.09;
        s += &slab(
            q,
            &board,
            [-x, y - 0.03, low],
            [x, y + 0.03, low + 0.07],
            0.008,
        );
        s += &slab(
            q,
            &board,
            [-x, y - 0.03, top],
            [x, y + 0.03, top + 0.065],
            0.008,
        );
        s += &block(
            &frame,
            [-0.47, y - 0.008, low + 0.02],
            [0.47, y + 0.008, top + 0.03],
        );
        if fine {
            let tall = top - low - 0.07;
            let n = q.pick(0, 16, 32);
            for i in [-1., 0., 1.] {
                let mid = [i * 0.306, low + 0.07 + 0.5 * tall];
                let (a, b) = (0.153, 0.5 * tall + 0.006);
                let line =
                    [[a, -b], [a, b], [-a, b], [-a, -b]].map(|[u, v]| [mid[0] + u, mid[1] + v]);
                let size = [0.108, 0.36 * tall, 0.41 * tall];
                let hole = |a: f64| lancet(a, size);
                s += &holed(
                    &board,
                    &line,
                    mid,
                    (&hole, &lancet_corners(size)),
                    n,
                    [y + 0.022, y - 0.022],
                    &|x, z, y| [x, y, z],
                );
            }
        }
    }
    let line = mirrored(&[[0.34, 0.925], [0.2, 0.945], [0.09, 0.965], [0.004, 1.]]);
    s += &panel(&board, &line, [y + 0.022, y - 0.022], 0., &|x, z, y| {
        [x, y, z]
    });
    for x in [-x, x] {
        s += &slab(
            q,
            &along,
            [x - 0.022, -y, 0.26],
            [x + 0.022, y, 0.43],
            0.008,
        );
    }
    let velvet = cloth(g, "BedBlanket", "7d1f22");
    let gold = cloth(g, "BedStripe", "b78a3e");
    let sheet = cloth(g, "BedSheet", "ddd3bd");
    let bands = [(0.1, &velvet), (0.15, &gold), (1., &velvet)];
    s += &Bedding {
        half: 0.46,
        y: [-0.97, 0.97],
        z: [0.36, 0.55],
        soft: 0.06,
        over: 0.52,
        foot: -0.945,
        fold: 0.4,
        tucked: true,
        drop: 0.2,
        thick: 0.022,
        wave: [0.036, 0.19],
        creases: (18, 0.02),
        back: 0.2,
        bands: bands.map(|(f, m)| (f, m.clone())).to_vec(),
        lining: gold.clone(),
        sheet: sheet.clone(),
        base: Some((0.49, board.clone())),
        ..Default::default()
    }
    .draw(g);
    s += &Pillow {
        at: [-0.01, 0.73, 0.545],
        size: [0.76, 0.44, 0.18],
        tilt: 16.,
        yaw: -2.,
        dent: 0.18,
        waist: 0.07,
    }
    .draw(q, &sheet, None);
    s + &Pillow {
        at: [0.04, 0.56, 0.6],
        size: [0.42, 0.28, 0.13],
        tilt: 38.,
        yaw: 6.,
        dent: 0.08,
        waist: 0.08,
    }
    .draw(q, &velvet, Some(&gold))
}

// Marble slabs with a moulded edge on fluted columns, held by bronze.

/// A marble slab with a moulded edge, wider at the top.
fn moulded(q: Quality, mat: &str, at: Flat, [w, d]: Flat, [low, high]: Flat, out: f64) -> String {
    let t = high - low;
    let row = |k: f64, f: f64| [w - 2. * k * out, d - 2. * k * out, low + f * t];
    let rows = [
        row(1., 0.),
        row(1., 0.16),
        row(0.72, 0.22),
        row(0.6, 0.42),
        row(0.3, 0.56),
        row(0.08, 0.6),
        row(0., 0.66),
        row(0., 0.93),
        row(0.06, 1.),
    ];
    let bare = [rows[0], rows[6], rows[8]];
    let few = [rows[0], rows[3], rows[6], rows[7], rows[8]];
    let rows: &[_] = q.pick(&bare, &few, &rows);
    let c = 0.4 * out;
    stack(
        mat,
        at,
        q.pick(Cut::Square, Cut::Square, Cut::Soft(c)),
        rows,
    )
}
/// A fluted column between bronze rings.
fn colonette(q: Quality, [marble, bronze]: [&str; 2], at: Flat, z: Flat, r: f64) -> String {
    let [x, y] = at;
    let [a, b] = z;
    let e = 0.42 * r;
    let mut s = fluted(q, marble, at, [a + 0.5 * e, b - 0.5 * e], r, 12);
    s += &collar(q, bronze, [x, y, a], 1.13 * r, e);
    if q != Quality::Blockout {
        s += &collar(q, bronze, [x, y, a + e - 0.001], r, 0.55 * e);
        s += &collar(q, bronze, [x, y, b - 1.5 * e], 0.92 * r, 0.5 * e);
    }
    // The capital opens like a bowl.
    let rows = [
        [b - 1.05 * e, 0.88 * r],
        [b - 0.6 * e, 1.02 * r],
        [b - 0.2 * e, 1.3 * r],
        [b, 1.36 * r],
    ];
    s + &turned_along(bronze, [x, y, 0.], [0., 0., 1.], &rows, q.pick(6, 10, 20))
}
fn temple_long(g: &mut Good, kind: &str) -> String {
    let [w, d, h] = g.size;
    let q = g.q;
    let bench = kind == "Bench";
    let [marble, bronze] = roles(g, ["Frame", "Metal"]);
    let t = if bench { 0.055 } else { 0.07 };
    let z = h - t;
    let k = if bench { 0.46 } else { 1. };
    let mut s = moulded(
        q,
        &marble,
        [0., 0.],
        [w, d],
        [z, h],
        if bench { 0.03 } else { 0.045 },
    );
    let x = if bench { 0.55 } else { 0.58 };
    let (r, y) = (if bench { 0.034 } else { 0.056 }, 0.235 * k);
    let [plinth, head] = if bench { [0.045, 0.04] } else { [0.075, 0.065] };
    for x in [-x, x] {
        let size = [if bench { 0.13 } else { 0.21 }, 0.7 * k + 0.02];
        let foot = [
            [size[0], size[1], 0.],
            [size[0], size[1], 0.58 * plinth],
            [size[0] - 0.03, size[1] - 0.03, 0.78 * plinth],
            [size[0] - 0.03, size[1] - 0.03, plinth],
        ];
        s += &stack(&marble, [x, 0.], Cut::Square, &foot);
        for y in [-y, y] {
            s += &colonette(q, [&marble, &bronze], [x, y], [plinth - 0.001, z - head], r);
        }
        let head = [
            [2.9 * r, 0.62 * k, z - head - 0.001],
            [size[0] - 0.02, 0.68 * k, z - 0.35 * head],
            [size[0] + 0.01, 0.72 * k, z - 0.3 * head],
            [size[0] + 0.01, 0.72 * k, z + 0.003],
        ];
        s += &stack(&marble, [x, 0.], Cut::Square, &head);
    }
    if q != Quality::Blockout {
        // A rod ties both supports, with a rosette in the middle.
        let z = if bench { 0.13 } else { 0.21 };
        let r = if bench { 0.008 } else { 0.012 };
        for y in [-y, y] {
            s += &rung(q, &bronze, [-x, y, z], [x, y, z], r);
        }
        let l = 2. * y;
        let rows = [
            [-0.5 * l, 0.7 * r],
            [-0.05 * l, 0.8 * r],
            [-1.2 * r, 2.4 * r],
            [1.2 * r, 2.4 * r],
            [0.05 * l, 0.8 * r],
            [0.5 * l, 0.7 * r],
        ];
        s += &turned_along(&bronze, [0., 0., z], [0., 1., 0.], &rows, q.pick(4, 8, 14));
    }
    s
}
fn temple_chair(g: &mut Good) -> String {
    let q = g.q;
    let fine = q != Quality::Blockout;
    let [marble, bronze] = roles(g, ["Frame", "Metal"]);
    let purple = cloth(g, "ChairVelvet", "6d2f4e");
    let mut s = moulded(
        q,
        &marble,
        [0., -0.045],
        [0.47, 0.43],
        [0.385, 0.432],
        0.022,
    );
    s += &Pillow {
        at: [0., -0.045, 0.427],
        size: [0.42, 0.38, 0.055],
        tilt: 0.,
        yaw: 0.,
        dent: 0.1,
        waist: 0.015,
    }
    .draw(q, &purple, Some(&bronze));
    // Legs like sabres, and stiles that follow the back of a person.
    let n = q.pick(1, 2, 4);
    let cut = q.pick(Cut::Square, Cut::Soft(0.009), Cut::Round(10));
    for k in [-1., 1.] {
        let front = [
            [0.185, -0.19, 0.4],
            [0.188, -0.2, 0.25],
            [0.202, -0.23, 0.1],
            [0.225, -0.256, 0.008],
        ];
        let rear = [
            [0.185, 0.11, 0.4],
            [0.188, 0.135, 0.25],
            [0.202, 0.19, 0.1],
            [0.22, 0.255, 0.009],
        ];
        for line in [front, rear] {
            let line = flow(&line.map(|[x, y, z]| [k * x, y, z]), n);
            s += &sweep(&bronze, &line, [0., 1., 0.], cut, |t| {
                [mix(0.046, 0.026, t), mix(0.042, 0.026, t)]
            });
        }
        let back = [
            [0.19, 0.145, 0.4],
            [0.196, 0.165, 0.55],
            [0.205, 0.178, 0.75],
            [0.212, 0.2, 0.95],
        ];
        let line = flow(&back.map(|[x, y, z]| [k * x, y, z]), n);
        s += &sweep(&bronze, &line, [1., 0., 0.], cut, |t| {
            [mix(0.036, 0.024, t), mix(0.03, 0.022, t)]
        });
        if fine {
            for [x, y] in [[0.186, -0.195], [0.186, 0.12]] {
                s += &collar(q, &bronze, [k * x, y, 0.335], 0.025, 0.02);
            }
        }
    }
    // The tablet is curved to the front at both ends.
    let m = q.pick(4, 8, 16);
    let place = |x: f64, z: f64, d: f64| {
        let k = x / 0.25;
        [x, 0.262 - 0.075 * k * k + d + 0.05 * (z - 0.95), z]
    };
    let across = |z: Flat, d: Flat, wide: f64| -> Vec<Vec<Point>> {
        (0..=m)
            .map(|i| {
                let x = wide * (2. * i as f64 / m as f64 - 1.);
                vec![
                    place(x, z[0], d[0]),
                    place(x, z[0], d[1]),
                    place(x, z[1], d[1]),
                    place(x, z[1], d[0]),
                ]
            })
            .collect()
    };
    s += &loft(&marble, &across([0.86, 1.05], [-0.024, 0.], 0.25));
    if fine {
        for z in [[0.873, 0.885], [1.022, 1.034]] {
            s += &loft(&bronze, &across(z, [-0.03, 0.004], 0.252));
        }
        // A lyre holds the middle.
        for k in [-1., 1.] {
            let line = [
                [0.022, 0.16, 0.42],
                [0.085, 0.175, 0.55],
                [0.03, 0.2, 0.69],
                [0.055, 0.232, 0.8],
                [0.095, 0.243, 0.865],
            ];
            let line = flow(&line.map(|[x, y, z]| [k * x, y, z]), q.pick(1, 2, 5));
            s += &sweep(&bronze, &line, [1., 0., 0.], cut, |t| {
                [mix(0.02, 0.013, t), mix(0.018, 0.013, t)]
            });
        }
        for z in [[0.55, 0.173, 0.08], [0.8, 0.23, 0.055]] {
            let [z, y, x] = z;
            s += &rung(q, &bronze, [-x, y, z], [x, y, z], 0.008);
        }
        for x in [-0.018, 0., 0.018] {
            s += &rung(
                q.pick(Quality::Blockout, Quality::Blockout, Quality::Standard),
                &bronze,
                [x, 0.173, 0.55],
                [x, 0.23, 0.8],
                0.0035,
            );
        }
    }
    s
}
fn temple_bed(g: &mut Good) -> String {
    let q = g.q;
    let fine = q != Quality::Blockout;
    let [board, marble, bronze] = roles(g, ["Board", "Frame", "Metal"]);
    let along = wood(g, "BedCross", "Wood", "[0,1,0]", 0.92);
    let (x, y) = (0.49, 0.99);
    let mut s = String::new();
    for (y, high) in [(-y, 0.6), (y, 0.74)] {
        for x in [-x, x] {
            let foot = [
                [0.115, 0.115, 0.],
                [0.115, 0.115, 0.03],
                [0.095, 0.095, 0.045],
                [0.095, 0.095, 0.055],
            ];
            s += &stack(&marble, [x, y], Cut::Square, &foot);
            s += &colonette(q, [&marble, &bronze], [x, y], [0.054, high], 0.04);
        }
    }
    // Foot end: a marble rail with bronze balls. Head end: a small temple front.
    s += &moulded(q, &marble, [0., -y], [1.1, 0.12], [0.599, 0.64], 0.014);
    s += &moulded(q, &marble, [0., y], [1.1, 0.12], [0.739, 0.8], 0.014);
    let line = [
        [0.53, 0.797],
        [0.53, 0.815],
        [0.002, 0.94],
        [-0.002, 0.94],
        [-0.53, 0.815],
        [-0.53, 0.797],
    ];
    s += &panel(&marble, &line, [y + 0.03, y - 0.03], 0., &|x, z, y| {
        [x, y, z]
    });
    for k in [-1., 1.] {
        s += &finial(q, &bronze, [k * x, -y, 0.638], [0., 0., 1.], 0.026, 0.062);
        // Raking cornice above the gable.
        let (a, b) = ([k * 0.545, y, 0.812], [0., y, 0.945]);
        s += &bar(&marble, a, b, [0., 1., 0.], [0.11, 0.024], Cut::Square);
    }
    s += &finial(q, &bronze, [0., y, 0.95], [0., 0., 1.], 0.021, 0.05);
    s += &slab(
        q,
        &board,
        [-0.48, y - 0.014, 0.28],
        [0.48, y + 0.014, 0.742],
        0.004,
    );
    s += &slab(
        q,
        &board,
        [-0.48, -y - 0.014, 0.28],
        [0.48, -y + 0.014, 0.602],
        0.004,
    );
    if fine {
        // Bronze shields with rays.
        for (at, r) in [
            ([0., y - 0.032, 0.858], 0.04),
            ([0., -y - 0.014, 0.46], 0.1),
        ] {
            let rows = [
                [-0.004, r],
                [0.006, r],
                [0.008, 0.8 * r],
                [0.003, 0.74 * r],
                [0.005, 0.4 * r],
                [0.018, 0.12 * r],
            ];
            s += &turned_along(&bronze, at, [0., -1., 0.], &rows, q.pick(8, 12, 28));
        }
        for z in [0.35, 0.57] {
            s += &block(
                &bronze,
                [-0.45, -y - 0.018, z],
                [0.45, -y - 0.01, z + 0.012],
            );
        }
        let z = 0.66;
        s += &block(&bronze, [-0.45, y - 0.018, z], [0.45, y - 0.01, z + 0.012]);
    }
    for x in [-x, x] {
        s += &slab(
            q,
            &along,
            [x - 0.022, -y, 0.29],
            [x + 0.022, y, 0.42],
            0.006,
        );
        for z in [0.305, 0.393] {
            let out = 0.0245_f64.copysign(x);
            let [a, b] = [x + 0.8 * out, x + out];
            s += &block(
                &bronze,
                [a.min(b), -y + 0.04, z],
                [a.max(b), y - 0.04, z + 0.01],
            );
        }
    }
    let purple = cloth(g, "BedBlanket", "6d2f4e");
    let gold = cloth(g, "BedStripe", "c79a4a");
    let sheet = cloth(g, "BedSheet", "ece5d6");
    let bands = [
        (0.07, &purple),
        (0.1, &gold),
        (0.13, &purple),
        (0.19, &gold),
        (1., &purple),
    ];
    s += &Bedding {
        half: 0.46,
        y: [-0.955, 0.955],
        z: [0.34, 0.52],
        soft: 0.06,
        over: 0.525,
        foot: -0.93,
        fold: 0.38,
        tucked: true,
        drop: 0.12,
        thick: 0.016,
        wave: [0.03, 0.12],
        creases: (22, 0.02),
        back: 0.17,
        bands: bands.map(|(f, m)| (f, m.clone())).to_vec(),
        lining: sheet.clone(),
        sheet: sheet.clone(),
        base: Some((0.49, board.clone())),
        ..Default::default()
    }
    .draw(g);
    s += &bolster(q, &purple, [0., 0.83, 0.625], 0.43, 0.115);
    for k in [-1., 1.] {
        s += &nail(q, &gold, [k * 0.428, 0.83, 0.625], [k, 0., 0.], 0.03);
    }
    s + &Pillow {
        at: [0.02, 0.63, 0.515],
        size: [0.66, 0.4, 0.15],
        tilt: 24.,
        yaw: -3.,
        dent: 0.16,
        waist: 0.07,
    }
    .draw(q, &sheet, Some(&gold))
}

// Bent steel tube with worn planks.

fn industrial_long(g: &mut Good, kind: &str) -> String {
    let [w, d, h] = g.size;
    let q = g.q;
    let fine = q != Quality::Blockout;
    let bench = kind == "Bench";
    let [board, metal] = roles(g, ["Board", "Metal"]);
    let steel = smooth(g, &format!("{kind}Tube"), "Frame");
    let other = wood(g, &format!("{kind}Board"), "Board", "[1,0,0]", 0.84);
    let [a, b] = [0.5 * w, 0.5 * d];
    let t = if bench { 0.035 } else { 0.042 };
    let z = h - t;
    let mut s = planks(
        q,
        [&board, &other],
        [0.006 - a, -b, z],
        [a - 0.006, b, h],
        if bench { 2 } else { 5 },
        [0.007, 0.005],
    );
    let r = if bench { 0.015 } else { 0.021 };
    // A frame of square tube below the planks, closed by angles at the ends.
    let y = b - if bench { 0.05 } else { 0.09 };
    let e = 1.6 * r;
    for y in [-y, y] {
        s += &slab(
            q,
            &steel,
            [-a + 0.03, y - 0.5 * e, z - e],
            [a - 0.03, y + 0.5 * e, z + 0.001],
            0.004,
        );
    }
    for k in [-1., 1.] {
        let [u, v] = [k * a, k * (a - 0.006)];
        s += &block(&steel, [u.min(v), -b, z - 0.006], [u.max(v), b, h - 0.003]);
        if fine {
            for i in 0..q.pick(0, 3, 5) {
                let y = (i as f64 / q.pick(1., 2., 4.) - 0.5) * 0.84 * d;
                s += &nail(q, &metal, [u, y, h - 0.5 * t], [k, 0., 0.], 0.009);
            }
        }
    }
    // Loops as legs. They stand on the floor along their whole length.
    let x = if bench { 0.58 } else { 0.66 };
    let top = z - e;
    for k in [-1., 1.] {
        let x = k * x;
        let out = k * if bench { 0.06 } else { 0.1 };
        let half = b - 0.02;
        let line = [
            [x, y - 0.02, top],
            [x + out, half, r],
            [x + out, -half, r],
            [x, 0.02 - y, top],
        ];
        s += &tube(q, &steel, &bent(&line, 5. * r, q.pick(1, 3, 7)), r);
        s += &slab(
            q,
            &steel,
            [x - 2. * r, -y - e, top - 0.004],
            [x + 2. * r, y + e, top + 0.006],
            0.,
        );
        if fine {
            for y in [-y, y] {
                for i in [-1.3, 1.3] {
                    s += &nail(
                        q,
                        &metal,
                        [x + i * r, y + 0.7 * e * y.signum(), top - 0.004],
                        [0., 0., -1.],
                        0.007,
                    );
                }
            }
            // A brace from the floor to the middle.
            let far = x - k * if bench { 0.3 } else { 0.4 };
            let line = [
                [x + out, 0., r],
                [x + 0.6 * out, 0., 2.5 * r],
                [far, 0., top + 0.2 * r],
            ];
            s += &tube(q, &steel, &bent(&line, 0.04, q.pick(1, 2, 4)), 0.7 * r);
            let at = [x + out, 0., r];
            let rows = [[-1.7 * r, 1.3 * r], [1.7 * r, 1.3 * r]];
            s += &turned_along(&metal, at, [0., 1., 0.], &rows, q.pick(4, 6, 12));
        }
    }
    s + &block(
        &steel,
        [-x, -1.1 * r, top + 0.02 * r],
        [x, 1.1 * r, top + 1.4 * r],
    )
}
fn industrial_chair(g: &mut Good) -> String {
    let q = g.q;
    let fine = q != Quality::Blockout;
    let [board, metal] = roles(g, ["Board", "Metal"]);
    let steel = smooth(g, "ChairTube", "Frame");
    let r = 0.0125;
    let n = q.pick(1, 3, 6);
    // The sides of the seat are bent into the front legs and hold the back,
    // a tube of its own, so that seat and back get a collision box each.
    let side = |k: f64| {
        [
            [k * 0.215, -0.25, 0.],
            [k * 0.205, -0.235, 0.418],
            [k * 0.2, 0.15, 0.405],
            [k * 0.19, 0.255, 1.037],
        ]
    };
    let mut s = String::new();
    let mut back = vec![];
    for k in [-1., 1.] {
        let [a, b, c, d] = side(k);
        // The joint lies a little above the bend.
        let at = |t: f64| [mix(c[0], d[0], t), mix(c[1], d[1], t), mix(c[2], d[2], t)];
        s += &tube(q, &steel, &bent(&[a, b, c, at(0.14)], 0.06, n), r);
        if fine {
            let rows = [
                [0., 0.013],
                [0.003, 0.0155],
                [0.032, 0.0155],
                [0.035, 0.013],
            ];
            let up = unit(less(d, c));
            s += &turned_along(&metal, at(0.11), up, &rows, q.pick(4, 6, 10));
        }
        back.extend(if k < 0. { [at(0.13), d] } else { [d, at(0.13)] });
    }
    s += &tube(q, &steel, &bent(&back, 0.06, n), 0.98 * r);
    let rear = [
        [-0.225, 0.262, 0.],
        [-0.204, 0.05, 0.4],
        [0.204, 0.05, 0.4],
        [0.225, 0.262, 0.],
    ];
    s += &tube(q, &steel, &bent(&rear, 0.04, n), r);
    if fine {
        for (y, x, z) in [(-0.241, 0.209, 0.2), (0.181, 0.21, 0.155)] {
            s += &rung(q, &steel, [-x, y, z], [x, y, z], 0.009);
        }
        for k in [-1., 1.] {
            for [x, y, dy] in [[0.215, -0.25, 0.], [0.225, 0.262, 0.]] {
                let rows = [[0., 0.018], [0.03, 0.018], [0.036, 0.012]];
                s += &turned_along(
                    &metal,
                    [k * x, y + dy, 0.],
                    [0., 0., 1.],
                    &rows,
                    q.pick(4, 6, 10),
                );
            }
        }
    }
    // Planks across the seat, slightly sunk in the middle.
    let m = q.pick(1, 1, 5);
    for i in 0..4 {
        let y = -0.24 + 0.101 * i as f64;
        let z = q.pick(0.419, 0.43, 0.43) - 0.034 * (y + 0.24);
        let rings: Vec<_> = (0..=m)
            .map(|j| {
                let u = 2. * j as f64 / m as f64 - 1.;
                let low = if m > 1 { 0.006 * (1. - u * u) } else { 0. };
                let (z, x) = (z - low, 0.225 * u);
                Cut::Soft(0.005)
                    .ring(0.094, 0.022)
                    .into_iter()
                    .map(|[a, b]| [x, y + 0.047 + a, z + 0.008 + b])
                    .collect()
            })
            .collect();
        s += &loft(&board, &rings);
        if fine {
            for x in [-0.204, 0.204] {
                s += &nail(q, &metal, [x, y + 0.047, z + 0.019], [0., 0., 1.], 0.008);
            }
        }
    }
    // Two bent boards for the back.
    let m = q.pick(2, 4, 8);
    for [low, high] in [[0.69, 0.79], [0.85, 0.98]] {
        let front = |z: f64| 0.15 + 0.105 * (z - 0.405) / 0.632 - r;
        let rings: Vec<_> = (0..=m)
            .map(|j| {
                let u = 2. * j as f64 / m as f64 - 1.;
                let deep = 0.022 * (1. - u * u);
                let mid = 0.5 * (low + high);
                Cut::Soft(0.005)
                    .ring(0.016, high - low)
                    .into_iter()
                    .map(|[a, b]| [0.222 * u, front(mid + b) - 0.004 + deep + a, mid + b])
                    .collect()
            })
            .collect();
        s += &loft(&board, &rings);
        if fine {
            for x in [-0.193, 0.193] {
                for z in [low + 0.025, high - 0.025] {
                    s += &nail(q, &metal, [x, front(z) - 0.007, z], [0., -1., 0.], 0.008);
                }
            }
        }
    }
    s
}
fn industrial_bed(g: &mut Good) -> String {
    let q = g.q;
    let fine = q != Quality::Blockout;
    let [metal] = roles(g, ["Metal"]);
    let steel = smooth(g, "BedTube", "Frame");
    let mut s = String::new();
    let (x, y) = (0.525, 1.028);
    let r = 0.02;
    for (y, high, bars) in [(-y, 0.7, 5), (y, 0.982, 7)] {
        let line = [[-x, y, 0.], [-x, y, high], [x, y, high], [x, y, 0.]];
        s += &tube(q, &steel, &bent(&line, 0.16, q.pick(2, 5, 12)), r);
        for (z, r) in [(0.33, 0.014), (high - 0.17, 0.012)] {
            s += &tube(q, &steel, &[[-x, y, z], [x, y, z]], r);
        }
        if !fine {
            continue;
        }
        for i in 0..bars {
            let u = (i as f64 + 1.) / (bars + 1) as f64 * 2. - 1.;
            let x = u * x;
            // Those beside the middle end at the arch.
            let up = if u.abs() < 0.6 { high } else { high - 0.17 };
            s += &tube(
                q.pick(Quality::Blockout, Quality::Blockout, Quality::Standard),
                &steel,
                &[[x, y, 0.33], [x, y, up]],
                0.007,
            );
            let rows = [
                [-0.016, 0.009],
                [-0.01, 0.016],
                [0.01, 0.016],
                [0.016, 0.009],
            ];
            s += &turned_along(
                &metal,
                [x, y, high - 0.17],
                [0., 0., 1.],
                &rows,
                q.pick(4, 6, 10),
            );
        }
        for x in [-x, x] {
            for z in [0.33, high - 0.17] {
                s += &collar(q, &metal, [x, y, z - 0.026], 0.025, 0.052);
            }
            let rows = [[0., 0.028], [0.035, 0.028], [0.045, 0.02]];
            s += &turned_along(&metal, [x, y, 0.], [0., 0., 1.], &rows, q.pick(4, 8, 14));
        }
    }
    for k in [-1_f64, 1.] {
        // Rails of angle steel, hooked to the ends.
        let x = k * 0.51;
        let [a, b] = [x, x - k * 0.006];
        s += &block(&steel, [a.min(b), -y, 0.29], [a.max(b), y, 0.365]);
        let b = x - k * 0.05;
        s += &block(
            &steel,
            [a.min(b), -y + 0.02, 0.289],
            [a.max(b), y - 0.02, 0.297],
        );
        if fine {
            for y in [-0.96, 0.96] {
                for z in [0.31, 0.345] {
                    s += &nail(q, &metal, [x, y, z], [k, 0., 0.], 0.009);
                }
            }
        }
    }
    for i in 0..q.pick(1, 7, 11) {
        let y = -0.9 + 1.8 * i as f64 / q.pick(1., 6., 10.);
        s += &block(&metal, [-0.49, y - 0.02, 0.296], [0.49, y + 0.02, 0.302]);
    }
    let wool = cloth(g, "BedBlanket", "5c6148");
    let dark = cloth(g, "BedStripe", "2f3328");
    let sheet = cloth(g, "BedSheet", "d9d7cd");
    let bands = [
        (0.8, &wool),
        (0.83, &dark),
        (0.86, &wool),
        (0.89, &dark),
        (1., &wool),
    ];
    s += &Bedding {
        half: 0.475,
        y: [-1., 1.],
        z: [0.3, 0.48],
        soft: 0.045,
        over: 0.482,
        foot: -0.96,
        fold: 0.42,
        wrapped: true,
        drop: 0.11,
        thick: 0.013,
        wave: [0.006, 0.3],
        creases: (14, 0.013),
        back: 0.16,
        bands: bands.map(|(f, m)| (f, m.clone())).to_vec(),
        lining: sheet.clone(),
        sheet: sheet.clone(),
        ..Default::default()
    }
    .draw(g);
    s + &Pillow {
        at: [0., 0.75, 0.475],
        size: [0.66, 0.42, 0.14],
        tilt: 6.,
        yaw: 1.5,
        dent: 0.26,
        waist: 0.06,
    }
    .draw(q, &sheet, Some(&dark))
}

// Carpentry: square posts with braces, tenons that show and wooden pegs.

/// A diagonal brace between a post and a beam, `at` is their inner corner.
fn brace(q: Quality, mat: &str, at: Point, dir: Point, long: f64, w: f64) -> String {
    let e = 0.35 * w;
    let a = go([at[0], at[1], at[2] - long], -e, dir);
    let b = go([at[0], at[1], at[2] + e], long, dir);
    let side = cross(dir, [0., 0., 1.]);
    let cut = q.pick(Cut::Square, Cut::Square, Cut::Soft(0.006));
    if q == Quality::Hero {
        // Hewn from a grown curve.
        let mid = go(go(a, 0.5, less(b, a)), 0.09 * long, [-dir[0], -dir[1], 1.]);
        return sweep(mat, &flow(&[a, mid, b], 3), side, cut, |_| [w, w]);
    }
    bar(mat, a, b, side, [w, w], cut)
}
fn timber_long(g: &mut Good, kind: &str) -> String {
    let [w, d, h] = g.size;
    let q = g.q;
    let fine = q != Quality::Blockout;
    let bench = kind == "Bench";
    let [upright, board, frame] = roles(g, ["Wood", "Board", "Frame"]);
    let across = wood(g, &format!("{kind}Cross"), "Wood", "[0,1,0]", 0.92);
    let other = wood(g, &format!("{kind}Board"), "Board", "[1,0,0]", 0.84);
    let [a, b] = [0.5 * w, 0.5 * d];
    let t = if bench { 0.045 } else { 0.05 };
    let z = h - t;
    let c = if bench { 0.075 } else { 0.11 };
    let mut s = planks(
        q,
        [&board, &other],
        [c - a, -b, z],
        [a - c, b, h],
        if bench { 2 } else { 5 },
        [0.005, 0.005],
    );
    for x in [-a, a - c + 0.0015] {
        s += &slab(q, &across, [x, -b, z], [x + c - 0.0015, b, h], 0.006);
    }
    let (x, y, e) = if bench {
        (0.62, 0.115, 0.07)
    } else {
        (0.74, 0.325, 0.095)
    };
    let rail = if bench { 0.07 } else { 0.1 };
    let r = if bench { 0.02 } else { 0.026 };
    let low = z - rail;
    let cut = q.pick(Cut::Square, Cut::Soft(0.1 * e), Cut::Soft(0.1 * e));
    let peg = if bench { 0.007 } else { 0.01 };
    let long = if bench { 0.13 } else { 0.19 };
    for u in [-1., 1.] {
        for v in [-1., 1.] {
            let (x, y) = (u * x, v * y);
            s += &stack(
                &upright,
                [x, y],
                cut,
                &[[0.94 * e, 0.94 * e, 0.], [e, e, 0.015], [e, e, z + 0.002]],
            );
            s += &brace(
                q,
                &frame,
                [x - u * 0.5 * e, y, low],
                [-u, 0., 0.],
                long,
                0.46 * e,
            );
            if !bench {
                s += &brace(
                    q,
                    &frame,
                    [x, y - v * 0.5 * e, low - 0.075],
                    [0., -v, 0.],
                    0.13,
                    0.46 * e,
                );
            }
            if fine {
                for (dx, dz) in [(-0.18, 0.3), (0.18, 0.7)] {
                    let at = [x + dx * e, y + v * 0.5 * e, low + dz * rail];
                    s += &nail(q, &frame, at, [0., v, 0.], peg);
                }
            }
        }
        // Tenons pass through the posts and show on the other side.
        let v = u * y;
        let out = x + 0.5 * e + if bench { 0.022 } else { 0.03 };
        s += &slab(
            q,
            &board,
            [-out, v - r, low],
            [out, v + r, z + 0.001],
            0.004,
        );
        let (u, out) = (u * x, y + 0.5 * e + if bench { 0.018 } else { 0.03 });
        let drop = if bench { 0.03 } else { 0.075 };
        s += &slab(
            q,
            &across,
            [u - r, -out, low - drop],
            [u + r, out, z - 1.1 * drop],
            0.004,
        );
        if fine {
            let foot = if bench { 0.09 } else { 0.12 };
            s += &slab(
                q,
                &across,
                [u - r, 0.5 * e - y - 0.03, foot],
                [u + r, y - 0.5 * e + 0.03, foot + 0.8 * rail],
                0.004,
            );
        }
    }
    if fine {
        // The long stretcher is locked with a wedge outside of each end.
        let foot = if bench { 0.1 } else { 0.135 };
        let out = x + r + if bench { 0.05 } else { 0.075 };
        let high = foot + 0.55 * rail;
        s += &slab(
            q,
            &board,
            [-out, -0.75 * r, foot],
            [out, 0.75 * r, high],
            0.004,
        );
        for u in [-1., 1.] {
            let mid = 0.5 * (foot + high);
            let l = 0.6 * rail;
            let rows = [[0.018, 1.0 * r, mid - l], [0.026, 1.0 * r, mid + l]];
            s += &stack(&frame, [u * (x + r + 0.012), 0.], Cut::Square, &rows);
        }
    }
    s
}
fn timber_chair(g: &mut Good) -> String {
    let q = g.q;
    let fine = q != Quality::Blockout;
    let [upright, board, frame] = roles(g, ["Wood", "Board", "Frame"]);
    let across = wood(g, "ChairCross", "Wood", "[0,1,0]", 0.92);
    let (x, y, e) = (0.213, 0.235, 0.05);
    let cut = q.pick(Cut::Square, Cut::Soft(0.006), Cut::Soft(0.006));
    // The rear posts lean back above the seat.
    let lean = |z: f64| 0.2 + 0.05 * ((z - 0.45) / 0.6).max(0.);
    let post = |u: f64| -> Vec<Vec<Point>> {
        [
            (0., 0.94),
            (0.012, 1.),
            (0.353, 1.),
            (0.422, 1.),
            (0.45, 1.),
            (1.02, 0.86),
            (1.05, 0.4),
        ]
        .iter()
        .map(|&(z, k)| {
            let ring = cut.ring(k * e, k * e);
            ring.into_iter()
                .map(|[a, b]| [u * x + a, lean(z) + b, z])
                .collect()
        })
        .collect()
    };
    let mut s = pair(&upright, [post(-1.), post(1.)], 2);
    for u in [-1., 1.] {
        let rows = [[0.94 * e, 0.94 * e, 0.], [e, e, 0.012], [e, e, 0.432]];
        s += &stack(&upright, [u * x, -y], cut, &rows);
        // Side rails with tenons through the front posts.
        s += &slab(
            q,
            &across,
            [u * x - 0.014, -0.275, 0.345],
            [u * x + 0.014, 0.24, 0.41],
            0.004,
        );
        s += &slab(
            q,
            &across,
            [u * x - 0.012, -0.23, 0.13],
            [u * x + 0.012, 0.2, 0.17],
            0.004,
        );
        s += &brace(
            q,
            &frame,
            [u * (x - 0.025), -y, 0.355],
            [-u, 0., 0.],
            0.085,
            0.024,
        );
        if fine {
            for z in [0.38, 0.415] {
                s += &nail(
                    q,
                    &frame,
                    [u * (x - 0.005), -y - 0.025, z - 0.01],
                    [0., -1., 0.],
                    0.006,
                );
            }
        }
    }
    for (y, z) in [
        (-y, [0.355, 0.42]),
        (0.2, [0.355, 0.42]),
        (0.2, [0.2, 0.24]),
    ] {
        s += &slab(
            q,
            &board,
            [-0.246, y - 0.013, z[0]],
            [0.246, y + 0.013, z[1]],
            0.004,
        );
    }
    s += &slab(q, &board, [-0.2, -0.022, 0.135], [0.2, 0.006, 0.165], 0.004);
    let n = q.pick(1, 4, 4);
    let step = 0.44 / n as f64;
    for i in 0..n {
        let x = -0.219 + i as f64 * step;
        let front = if i == 0 || i + 1 == n { -0.262 } else { -0.272 };
        s += &slab(
            q,
            &across,
            [x, front, 0.42],
            [x + step - 0.005, 0.17, 0.45],
            0.006,
        );
    }
    // Three rungs with a curved upper edge.
    let m = q.pick(2, 6, 12);
    for (z, h) in [(0.57, 0.065), (0.72, 0.075), (0.88, 0.095)] {
        let rings: Vec<_> = (0..=m)
            .map(|i| {
                let u = 2. * i as f64 / m as f64 - 1.;
                let k = 1. - u * u;
                let top = z + h * (0.62 + 0.38 * k);
                let y = |z: f64, d: f64| lean(z) + 0.014 * k + d;
                let x = 0.2 * u;
                vec![
                    [x, y(z, -0.008), z + 0.012 * k],
                    [x, y(z, 0.008), z + 0.012 * k],
                    [x, y(top, 0.008), top],
                    [x, y(top, -0.008), top],
                ]
            })
            .collect();
        s += &loft(&board, &rings);
        if fine {
            for u in [-1., 1.] {
                let z = z + 0.4 * h;
                s += &nail(
                    q,
                    &frame,
                    [u * x, lean(z) - 0.0245, z],
                    [0., -1., 0.],
                    0.006,
                );
            }
        }
    }
    s
}
fn timber_bed(g: &mut Good) -> String {
    let q = g.q;
    let fine = q != Quality::Blockout;
    let [upright, board, frame] = roles(g, ["Wood", "Board", "Frame"]);
    let along = wood(g, "BedCross", "Wood", "[0,1,0]", 0.95);
    let (x, y, e) = (0.5, 0.995, 0.085);
    let cut = q.pick(Cut::Square, Cut::Soft(0.009), Cut::Soft(0.009));
    let mut s = String::new();
    for (y, high) in [(-y, 0.62), (y, 0.76)] {
        let head = y > 0.;
        let posts = [-1., 1.].map(|u| {
            let tip = if head { high } else { high + 0.03 };
            let k = if head { e } else { 0.5 * e };
            let rows = [
                [0.94 * e, 0.94 * e, 0.],
                [e, e, 0.015],
                [e, e, 0.268],
                [e, e, 0.342],
                [e, e, high],
                [k, k, tip + 0.001],
            ];
            rows.map(|[w, d, z]| {
                let ring = cut.ring(w, d).into_iter();
                ring.map(|[a, b]| [u * x + a, y + b, z]).collect()
            })
            .to_vec()
        });
        s += &pair(&upright, posts, 2);
        let low = 0.27;
        let top = high - if head { 0.06 } else { 0.085 };
        for z in [low, top] {
            s += &slab(
                q,
                &board,
                [-0.55, y - 0.022, z],
                [0.55, y + 0.022, z + 0.07],
                0.005,
            );
        }
        // Boards behind the timbers.
        s += &staves(
            q,
            &upright,
            [-0.462, 0.462],
            low + 0.03,
            7,
            [y - 0.004, y + 0.012],
            &|_| top + 0.02,
        );
        if fine {
            for k in [-1., 1.] {
                let [a, b] = [0.462 * k, 0.03 * k];
                let z = [low + 0.055, top + 0.012];
                let front = y - 0.012;
                for (i, (from, to)) in [(a, b), (b, a)].into_iter().enumerate() {
                    let y = front + 0.004 * i as f64;
                    s += &bar(
                        &frame,
                        [from, y, z[0]],
                        [to, y, z[1]],
                        [0., 1., 0.],
                        [0.02, 0.042],
                        Cut::Square,
                    );
                }
                for z in [low + 0.035, top + 0.035] {
                    s += &nail(q, &frame, [k * x, y - 0.0425, z], [0., -1., 0.], 0.011);
                }
            }
            s += &slab(
                q,
                &upright,
                [-0.028, y - 0.026, low + 0.05],
                [0.028, y + 0.014, top + 0.02],
                0.004,
            );
        }
    }
    // The head end carries a small gable.
    let (a, b) = (0.77, 0.965);
    for k in [-1., 1.] {
        let (p, r) = ([k * 0.55, y, a], [0., y, b]);
        s += &bar(&upright, p, r, [0., 1., 0.], [0.078, 0.06], cut);
        if fine {
            s += &bar(
                &frame,
                [k * 0.03, y, 0.775],
                [k * 0.2, y, 0.89],
                [0., 1., 0.],
                [0.036, 0.032],
                Cut::Square,
            );
        }
    }
    s += &slab(
        q,
        &upright,
        [-0.03, y - 0.028, 0.76],
        [0.03, y + 0.028, 0.965],
        0.005,
    );
    for u in [-1., 1.] {
        let x = u * x;
        s += &slab(
            q,
            &along,
            [x - 0.022, -1.048, 0.29],
            [x + 0.022, 1.048, 0.43],
            0.006,
        );
        for v in [-1., 1.] {
            s += &brace(
                q,
                &frame,
                [x, v * (y - 0.5 * e), 0.3],
                [0., -v, 0.],
                0.14,
                0.04,
            );
            if fine {
                for z in [0.33, 0.39] {
                    s += &nail(q, &frame, [x + u * 0.5 * e, v * y, z], [u, 0., 0.], 0.011);
                }
            }
        }
    }
    let text = |color: &str, other: &str| {
        format!(
            "{{\"color\":\"{color}\",\"roughness\":0.93,\"smooth\":62,\"projection\":\"xy\",\"texture\":{{\"pattern\":\"checker\",\"other\":\"{other}\",\"scale\":[4,4],\"size\":64}},\"detail\":{{\"pattern\":\"fabric\",\"scale\":42,\"contrast\":0.3,\"bump\":0.16}}}}"
        )
    };
    let quilt = g.own("BedBlanket", &text("a8553a", "d9bd8e"));
    let lining = cloth(g, "BedStripe", "8c4632");
    let sheet = cloth(g, "BedSheet", "e2d8c2");
    s += &Bedding {
        half: 0.455,
        y: [-0.965, 0.965],
        z: [0.34, 0.54],
        soft: 0.07,
        over: 0.515,
        foot: -0.935,
        fold: 0.42,
        tucked: true,
        drop: 0.14,
        thick: 0.03,
        wave: [0.024, 0.25],
        creases: (14, 0.02),
        back: 0.2,
        bands: vec![(0.18, lining.clone()), (1., quilt)],
        lining,
        sheet: sheet.clone(),
        base: Some((0.49, along.clone())),
        ..Default::default()
    }
    .draw(g);
    s + &Pillow {
        at: [0.02, 0.72, 0.535],
        size: [0.74, 0.46, 0.19],
        tilt: 12.,
        yaw: -3.,
        dent: 0.2,
        waist: 0.07,
    }
    .draw(q, &sheet, None)
}

// Grown wood: stems that part into roots and branches, and leaves.

/// A free round stem, whose thickness changes from one end to the other.
fn stem(q: Quality, mat: &str, line: &[Point], [a, b, c]: [f64; 3], steps: usize) -> String {
    let line = flow(line, q.pick(1, 2, steps));
    let n = line.len() - 1;
    let line: Vec<_> = line
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let t = 2. * i as f64 / n as f64;
            let r = if t < 1. {
                mix(a, b, ease(t))
            } else {
                mix(b, c, ease(t - 1.))
            };
            format!("{},{}", show(*p), neat(r))
        })
        .collect();
    format!(
        "  tube {mat} {} steps=1 sides={}\n",
        line.join(" "),
        q.pick(4, 6, 8)
    )
}
/// A point of the stem that `stem` draws, `t` runs from 0 to 1.
fn on_stem(q: Quality, line: &[Point], steps: usize, t: f64) -> Point {
    let line = flow(line, q.pick(1, 2, steps));
    line[(t * (line.len() - 1) as f64).round() as usize]
}
/// A top like a leaf: strips of wood between thin golden veins.
fn leaf_top(q: Quality, [wood, gold]: [&str; 2], [w, d]: Flat, [low, high]: Flat) -> String {
    let edge = |x: f64| {
        let k = (1. - libm::pow((2. * x / w).abs().min(1.), 3.1)).max(0.);
        (0.5 * d * libm::pow(k, 0.72)).max(0.012)
    };
    // Along the midrib from -1 to 1, then from the midrib to the edge.
    let place = |u: f64, t: f64, side: f64, z: f64| {
        let x = 0.5 * w * (0.998 * u + 0.17 * libm::pow(t, 1.5) * (1. - u * u));
        [x, side * mix(0.0035, edge(x), t), z]
    };
    let [strips, columns, rows] = q.pick([1, 6, 1], [6, 2, 4], [9, 3, 8]);
    let gap = 0.0032 / (0.5 * w);
    let mut s = String::new();
    for side in [-1., 1.] {
        for i in 0..strips {
            let at = |k: usize| 2. * k as f64 / strips as f64 - 1.;
            let [a, b] = [
                at(i) + if i > 0 { gap } else { 0. },
                at(i + 1) - if i + 1 < strips { gap } else { 0. },
            ];
            let rings: Vec<Vec<_>> = (0..=rows)
                .map(|j| {
                    let t = j as f64 / rows as f64;
                    let u = |k: usize| mix(a, b, k as f64 / columns as f64);
                    let lower = (0..=columns)
                        .map(|k| place(u(k), if j == rows { 0.97 } else { t }, side, low));
                    let upper = (0..=columns).rev().map(|k| place(u(k), t, side, high));
                    lower.chain(upper).collect()
                })
                .collect();
            s += &capped(wood, &rings, "strip");
        }
    }
    let m = q.pick(6, 10, 24);
    let half: Vec<_> = (0..=m)
        .map(|i| {
            let x = 0.5 * w * 0.985 * libm::sin(FRAC_PI_2 * (2. * i as f64 / m as f64 - 1.));
            [x, (edge(x) - 0.012).max(0.003)]
        })
        .collect();
    let lower = half.iter().rev().map(|[x, y]| [*x, -y]);
    let line: Vec<_> = half.iter().copied().chain(lower).collect();
    let mid = mix(low, high, 0.35);
    s += &panel(gold, &line, [mid, high - 0.001], 0., &|x, y, z| [x, y, z]);
    // A thinner layer below makes the edge look light.
    let under: Vec<_> = line.iter().map(|[x, y]| [0.93 * x, 0.86 * y]).collect();
    s + &panel(
        wood,
        &under,
        [low + 0.004, low - 0.018],
        0.009,
        &|x, y, z| [x, y, z],
    )
}
/// A folded leaf from its stalk to its tip, which bends towards `normal`.
fn leaf(q: Quality, mat: &str, a: Point, b: Point, normal: Point, width: f64) -> String {
    let n = q.pick(2, 2, 6);
    let d = less(b, a);
    let l = dot(d, d).sqrt();
    let across = unit(cross(normal, d));
    let up = unit(cross(d, across));
    let rings: Vec<_> = (0..=n)
        .map(|i| {
            let t = i as f64 / n as f64;
            // Widest below the middle, then a long tip.
            let w = width * (0.1 + 3.1 * t * (1. - t) * (1.25 - 0.8 * t));
            let p = go(go(a, t, d), 0.35 * l * t * (1. - t) - 0.1 * l * t * t, up);
            let half = 0.5 * w;
            vec![
                go(go(p, -half, across), 0.32 * half, up),
                go(p, -0.12 * half - 0.0012, up),
                go(go(p, half, across), 0.32 * half, up),
                go(p, 0.12 * half + 0.0012, up),
            ]
        })
        .collect();
    loft(mat, &rings)
}
/// Stems that rise from roots, wind around each other and part again.
fn grown(q: Quality, mats: [&str; 2], x: f64, h: f64, [root, crown]: [Flat; 2], r: f64) -> String {
    let [wood, green] = mats;
    let mut s = String::new();
    let n = 4;
    for i in 0..n {
        let turn = TAU * (i as f64 + 0.5) / n as f64;
        let at = |a: f64, [w, d]: Flat, z: f64| {
            let (sin, cos) = libm::sincos(turn + a);
            [x + w * cos * 1.414, d * sin * 1.414, z * h]
        };
        let near = |k: f64| [k * r, k * r];
        let half = |[a, b]: Flat, k: f64| [k * a, k * b];
        let line = [
            [at(0., root, 0.)[0], at(0., root, 0.)[1], 0.55 * r],
            at(0.1, half(root, 0.62), 0.05),
            at(0.5, near(1.), 0.24),
            at(1.2, near(0.62), 0.45),
            at(1.75, near(0.9), 0.62),
            at(1.55, half(crown, 0.62), 0.86),
            at(FRAC_PI_2, crown, 1.),
        ];
        s += &stem(q, wood, &line, [0.6 * r, 1.05 * r, 0.62 * r], 5);
        if q != Quality::Blockout {
            // A leaf where the branches part.
            let a = at(1.9, near(1.15), 0.6);
            let (sin, cos) = libm::sincos(turn + 1.9);
            let b = go(a, 3.4 * r, [0.55 * cos, 0.55 * sin, 0.85]);
            s += &leaf(q, green, a, b, [cos, sin, -0.4], 1.6 * r);
        }
    }
    s
}
/// An upholstered pad with this outline.
fn pad(q: Quality, mat: &str, line: &[Flat], z: f64, h: f64) -> String {
    let full = [
        (0.004, 0.),
        (0., 0.3 * h),
        (0.004, 0.68 * h),
        (0.014, 0.9 * h),
        (0.04, h),
    ];
    let few = [full[0], full[2], full[4]];
    let rows: &[_] = if q == Quality::Hero { &full } else { &few };
    let rings: Vec<_> = rows
        .iter()
        .map(|(d, up)| {
            inset(line, *d)
                .iter()
                .map(|[x, y]| [*x, *y, z + up])
                .collect()
        })
        .collect();
    capped(mat, &rings, "strip")
}
fn elven_long(g: &mut Good, kind: &str) -> String {
    let [w, d, h] = g.size;
    let q = g.q;
    let bench = kind == "Bench";
    let [board, gold] = roles(g, ["Board", "Metal"]);
    let upright = smooth(g, &format!("{kind}Stem"), "Wood");
    let green = g.own(
        &format!("{kind}Leaf"),
        "7d9469 detail=foliage frequency=9 contrast=.3 bump=.05 rough=.6 smooth=60",
    );
    let t = if bench { 0.03 } else { 0.034 };
    let mut s = leaf_top(q, [&board, &gold], [w, d], [h - t, h]);
    let (x, root, crown, r) = if bench {
        (0.42, [0.13, 0.12], [0.17, 0.1], 0.015)
    } else {
        (0.46, [0.17, 0.24], [0.24, 0.24], 0.026)
    };
    for k in [-1., 1.] {
        s += &grown(
            q,
            [&upright, &green],
            k * x,
            h - t - 0.012,
            [root, crown],
            r,
        );
    }
    // One long tendril joins both.
    let z = 0.3 * h;
    let line = [
        [-x, 0., 0.44 * h],
        [-0.5 * x, 0.3 * r, z],
        [0., 0., 0.86 * z],
        [0.5 * x, -0.3 * r, z],
        [x, 0., 0.44 * h],
    ];
    s + &stem(q, &upright, &line, [0.6 * r, 0.42 * r, 0.6 * r], 6)
}
/// Leaves that grow out of a stem in the plane of a back: the way along the
/// stem, then where their tips are from there.
fn sprigs(q: Quality, mat: &str, vein: (&[Point], usize), leaves: &[[f64; 3]], y: f64) -> String {
    let one = |[t, x, z]: &[f64; 3]| {
        let a = on_stem(q, vein.0, vein.1, *t);
        let b = go(a, 1., [*x, y, *z]);
        leaf(q, mat, a, b, [0., -1., 0.1], 0.042)
    };
    leaves.iter().map(one).collect()
}
fn elven_chair(g: &mut Good) -> String {
    let q = g.q;
    let fine = q != Quality::Blockout;
    let [board, gold] = roles(g, ["Board", "Metal"]);
    let upright = smooth(g, "ChairStem", "Wood");
    let sage = cloth(g, "ChairVelvet", "6f8f86");
    let green = g.own(
        "ChairLeaf",
        "7d9469 detail=foliage frequency=9 contrast=.3 bump=.05 rough=.6 smooth=60",
    );
    let mut half = vec![
        [0.09, -0.268],
        [0.17, -0.25],
        [0.222, -0.18],
        [0.236, -0.07],
        [0.218, 0.05],
        [0.17, 0.145],
        [0.1, 0.18],
    ];
    if !fine {
        half = vec![half[0], half[2], half[4], half[6]];
    }
    let seat = mirrored(&half);
    let mut s = panel(&board, &seat, [0.402, 0.428], 0.006, &|x, y, z| [x, y, z]);
    let small: Vec<_> = inset(&seat, 0.022);
    s += &pad(q, &sage, &small, 0.424, 0.034);
    for k in [-1., 1.] {
        let m = |line: &[Point]| {
            line.iter()
                .map(|[x, y, z]| [k * x, *y, *z])
                .collect::<Vec<_>>()
        };
        let front = m(&[
            [0.14, -0.17, 0.4],
            [0.2, -0.225, 0.33],
            [0.196, -0.222, 0.2],
            [0.168, -0.2, 0.08],
            [0.21, -0.25, 0.009],
        ]);
        s += &stem(q, &upright, &front, [0.013, 0.019, 0.01], 5);
        // One stem from the floor to the tip of the back.
        let rear = m(&[
            [0.205, 0.262, 0.009],
            [0.172, 0.2, 0.12],
            [0.178, 0.158, 0.3],
            [0.198, 0.168, 0.45],
            [0.236, 0.195, 0.66],
            [0.205, 0.225, 0.84],
            [0.09, 0.248, 0.97],
            [-0.012, 0.262, 1.035],
        ]);
        s += &stem(q, &upright, &rear, [0.011, 0.02, 0.009], 5);
        if !fine {
            continue;
        }
        let ring = m(&[
            [0.2, -0.225, 0.33],
            [0.214, -0.05, 0.375],
            [0.186, 0.158, 0.35],
        ]);
        s += &stem(q, &upright, &ring, [0.01, 0.012, 0.01], 5);
        // Veins between the midrib and the frame.
        for ([y, z], [x, v, u], leaves) in [
            ([0.17, 0.5], [0.226, 0.182, 0.62], &[[0.5, 0.045, 0.1]][..]),
            ([0.182, 0.61], [0.224, 0.208, 0.74], &[]),
            ([0.198, 0.72], [0.186, 0.23, 0.86], &[[0.5, 0.04, 0.095]]),
            ([0.216, 0.82], [0.115, 0.244, 0.94], &[]),
        ] {
            let mid = [0.45 * x, 0.5 * (y + v) + 0.006, z + 0.3 * (u - z)];
            let vein = m(&[[0., y, z], mid, [x, v, u]]);
            s += &stem(q, &upright, &vein, [0.007, 0.0065, 0.006], 4);
            for [t, dx, dz] in leaves {
                s += &sprigs(q, &green, (&vein, 4), &[[*t, k * dx, *dz]], -0.006);
            }
        }
    }
    let rib = [
        [0., 0.15, 0.4],
        [0., 0.178, 0.56],
        [0., 0.21, 0.78],
        [0., 0.257, 1.025],
    ];
    s += &stem(q, &upright, &rib, [0.011, 0.01, 0.007], 4);
    s += &finial(q, &gold, [0., 0.258, 1.015], [0., 0., 1.], 0.012, 0.035);
    s
}
fn elven_bed(g: &mut Good) -> String {
    let q = g.q;
    let fine = q != Quality::Blockout;
    let [board, gold] = roles(g, ["Board", "Metal"]);
    let upright = smooth(g, "BedStem", "Wood");
    let green = g.own(
        "BedLeaf",
        "7d9469 detail=foliage frequency=9 contrast=.3 bump=.05 rough=.6 smooth=60",
    );
    let mut s = String::new();
    // A flat hull with pointed ends carries the mattress.
    let m = q.pick(3, 6, 12);
    let half: Vec<_> = (0..=m)
        .map(|i| {
            let k = 2. * i as f64 / m as f64 - 1.;
            [0.52 - 0.2 * libm::pow(k.abs(), 5.), 0.99 * k]
        })
        .collect();
    let hull = mirrored(&half);
    let level = |d: f64, z: f64| inset(&hull, d).iter().map(|[x, y]| [*x, *y, z]).collect();
    let rings = [
        level(0.07, 0.27),
        level(0.012, 0.3),
        level(0., 0.33),
        level(0.012, 0.336),
    ];
    s += &capped(&board, &rings, "strip");
    for k in [-1., 1.] {
        let m = |line: &[Point]| {
            line.iter()
                .map(|[x, y, z]| [k * x, *y, *z])
                .collect::<Vec<_>>()
        };
        // The rail rises to both ends like the edge of a boat.
        let rail = m(&[
            [0.37, -1.016, 0.53],
            [0.455, -0.97, 0.43],
            [0.515, -0.6, 0.345],
            [0.525, 0., 0.325],
            [0.518, 0.6, 0.365],
            [0.505, 0.93, 0.5],
            [0.516, 0.985, 0.66],
        ]);
        s += &stem(q, &upright, &rail, [0.007, 0.028, 0.007], 5);
        for (y, v) in [(-0.86, -0.97), (0.86, 0.97)] {
            let leg = m(&[
                [0.5, 0.6 * y, 0.33],
                [0.485, y, 0.25],
                [0.44, 0.985 * y, 0.12],
                [0.49, v, 0.014],
            ]);
            s += &stem(q, &upright, &leg, [0.016, 0.028, 0.014], 5);
        }
        // Head and foot end in pointed arches.
        let head = m(&[
            [0.44, 0.97, 0.2],
            [0.49, 0.985, 0.42],
            [0.525, 0.995, 0.62],
            [0.44, 1.005, 0.79],
            [0.2, 1.01, 0.91],
            [-0.03, 1.02, 0.975],
        ]);
        s += &stem(q, &upright, &head, [0.024, 0.026, 0.013], 6);
        let foot = m(&[
            [0.42, -0.98, 0.2],
            [0.47, -1., 0.36],
            [0.46, -1.01, 0.48],
            [0.24, -1.02, 0.575],
            [-0.03, -1.03, 0.63],
        ]);
        s += &stem(q, &upright, &foot, [0.02, 0.022, 0.012], 6);
        if !fine {
            continue;
        }
        let inner = m(&[
            [0.12, 0.985, 0.3],
            [0.33, 0.99, 0.52],
            [0.41, 1., 0.68],
            [0.25, 1.005, 0.82],
            [0.03, 1.015, 0.955],
        ]);
        s += &stem(q, &upright, &inner, [0.014, 0.013, 0.009], 6);
        for ([x, z], [u, v]) in [
            ([0., 0.56], [0.36, 0.76]),
            ([0., 0.66], [0.25, 0.86]),
            ([0., 0.76], [0.13, 0.925]),
        ] {
            let mid = [0.55 * u, 1., mix(z, v, 0.36)];
            let vein = m(&[[x, 0.995, z], mid, [u, 1.005, v]]);
            s += &stem(q, &upright, &vein, [0.01, 0.009, 0.006], 5);
            let leaves = [[0.5, 0.055, 0.08], [0.8, 0.055, 0.07], [0.7, 0.055, -0.05]];
            let leaves = leaves.map(|[t, x, z]| [t, k * x, z]);
            s += &sprigs(q, &green, (&vein, 5), &leaves, -0.012);
        }
        for ([x, z], [u, v]) in [([0., 0.36], [0.4, 0.49]), ([0., 0.45], [0.22, 0.575])] {
            let mid = [0.55 * u, -1.01, mix(z, v, 0.3)];
            let vein = m(&[[x, -1.0, z], mid, [u, -1.012, v]]);
            s += &stem(q, &upright, &vein, [0.01, 0.009, 0.006], 5);
            s += &sprigs(q, &green, (&vein, 5), &[[0.6, k * 0.055, 0.06]], -0.014);
        }
    }
    let trunk = [
        [0., 0.975, 0.28],
        [0., 0.99, 0.5],
        [0., 1., 0.75],
        [0., 1.015, 0.96],
    ];
    s += &stem(q, &upright, &trunk, [0.022, 0.017, 0.009], 4);
    let trunk = [[0., -0.98, 0.28], [0., -1., 0.42], [0., -1.03, 0.62]];
    s += &stem(q, &upright, &trunk, [0.018, 0.014, 0.009], 4);
    s += &finial(q, &gold, [0., 1.018, 0.95], [0., 0., 1.], 0.017, 0.05);
    s += &finial(q, &gold, [0., -1.028, 0.605], [0., 0., 1.], 0.015, 0.045);
    let sage = cloth(g, "BedBlanket", "6f8f86");
    let gilt = cloth(g, "BedStripe", "cdb97c");
    let sheet = cloth(g, "BedSheet", "e6e8dc");
    let bands = [(0.03, &gilt), (0.09, &sage), (0.11, &gilt), (1., &sage)];
    s += &Bedding {
        half: 0.45,
        y: [-0.95, 0.955],
        z: [0.32, 0.49],
        soft: 0.065,
        over: 0.545,
        foot: -0.9,
        fold: 0.36,
        drop: 0.13,
        thick: 0.015,
        wave: [0.032, 0.13],
        creases: (24, 0.019),
        back: 0.18,
        bands: bands.map(|(f, m)| (f, m.clone())).to_vec(),
        lining: gilt.clone(),
        sheet: sheet.clone(),
        ..Default::default()
    }
    .draw(g);
    s += &Pillow {
        at: [0., 0.74, 0.485],
        size: [0.7, 0.4, 0.16],
        tilt: 20.,
        yaw: 0.,
        dent: 0.16,
        waist: 0.1,
    }
    .draw(q, &sheet, Some(&gilt));
    s + &Pillow {
        at: [0.03, 0.55, 0.51],
        size: [0.44, 0.27, 0.11],
        tilt: 34.,
        yaw: -5.,
        dent: 0.08,
        waist: 0.14,
    }
    .draw(q, &sage, Some(&gilt))
}

// Stepped stone, dark wood in riveted bronze and square ornaments.

/// Stone in steps with chamfered corners. Rows hold how far a step stands
/// back and its share of the height.
fn stepped(
    q: Quality,
    mat: &str,
    at: Flat,
    [w, d]: Flat,
    z: Flat,
    c: f64,
    rows: &[Flat],
) -> String {
    let rows: Vec<_> = rows
        .iter()
        .map(|[k, t]| [w - 2. * k, d - 2. * k, mix(z[0], z[1], *t)])
        .collect();
    stack(
        mat,
        at,
        q.pick(Cut::Square, Cut::Soft(c), Cut::Soft(c)),
        &rows,
    )
}
/// Planks along X that form a rectangle with cut corners.
fn cut_top(
    q: Quality,
    mats: [&str; 2],
    [a, b, c]: [f64; 3],
    z: Flat,
    n: usize,
    [gap, cut]: Flat,
) -> String {
    let n = q.pick(1, n, n);
    let step = (2. * b + gap) / n as f64;
    let wide = |y: f64| a - (y.abs() - b + c).max(0.);
    (0..n)
        .map(|i| {
            let low = i as f64 * step - b;
            let high = low + step - gap;
            let breaks = [c - b, b - c]
                .into_iter()
                .filter(|y| low + 1e-3 < *y && *y < high - 1e-3);
            let ys = std::iter::once(low).chain(breaks).chain([high]);
            let half: Vec<_> = ys.map(|y| [wide(y), y]).collect();
            panel(mats[i % 2], &mirrored(&half), z, cut, &|x, y, z| [x, y, z])
        })
        .collect()
}
/// Rivets at equal distances around a rectangle with cut corners.
fn rivets(q: Quality, mat: &str, [a, b, c]: [f64; 3], z: f64, step: f64, r: f64) -> String {
    let step = q.pick(9., 2. * step, step);
    let mut s = String::new();
    for k in [-1., 1.] {
        for (long, side) in [(a - c, 0), (b - c, 1)] {
            let long = long - 0.02;
            let n = (2. * long / step).round() as usize;
            for i in 0..=n {
                let u = if n == 0 {
                    0.
                } else {
                    mix(-long, long, i as f64 / n as f64)
                };
                let (at, dir) = if side == 0 {
                    ([u, k * b, z], [0., k, 0.])
                } else {
                    ([k * a, u, z], [k, 0., 0.])
                };
                if q != Quality::Blockout {
                    s += &nail(q, mat, at, dir, r);
                }
            }
        }
    }
    s
}
/// A square on its corner, `w` and `h` are half its width and height.
fn lozenge(
    mat: &str,
    [u, v]: Flat,
    [w, h]: Flat,
    depth: Flat,
    bevel: f64,
    place: &dyn Fn(f64, f64, f64) -> Point,
) -> String {
    let e = 0.03 * w + 0.6 * bevel;
    let line = mirrored(&[[e, -h], [w, 0.], [e, h]]);
    panel(mat, &line, depth, bevel, &|a, b, d| place(u + a, v + b, d))
}
/// A pedestal in steps with a bronze band and lozenges on its sides.
fn pedestal(q: Quality, [stone, bronze]: [&str; 2], at: Flat, [w, d]: Flat, h: f64) -> String {
    let k = h.min(0.6) / 0.6;
    let steps = [
        [0., 0.],
        [0., 0.1],
        [0.022, 0.14],
        [0.022, 0.2],
        [0.05, 0.25],
        [0.066, 0.31],
        [0.066, 0.7],
        [0.05, 0.75],
        [0.05, 0.81],
        [0.012, 0.88],
        [0.012, 1.],
    ];
    let few = [0, 1, 3, 5, 6, 8, 9, 10].map(|i| steps[i]);
    let bare = [0, 1, 5, 6, 9, 10].map(|i| steps[i]);
    let rows = q.pick(&bare[..], &few[..], &steps[..]);
    let rows: Vec<_> = rows.iter().map(|[a, t]| [k * a, *t]).collect();
    let c = 0.05 * k;
    let mut s = stepped(q, stone, at, [w, d], [0., h], c, &rows);
    if q == Quality::Blockout {
        return s;
    }
    let [a, b] = [0.5 * w - 0.066 * k, 0.5 * d - 0.066 * k];
    let mid = 0.505 * h;
    let e = 0.03 * k;
    let band = rim(
        bronze,
        [a, b],
        c,
        &[
            [-0.01, mid - e],
            [0.006, mid - e],
            [0.006, mid + e],
            [-0.01, mid + e],
        ],
    );
    s += &moved(&band, [at[0], at[1], 0.]);
    for k in [-1., 1.] {
        let r = 0.17 * h.min(0.5);
        let size = [r, 1.15 * r];
        for (mat, f, out) in [(bronze, 1., 0.013), (stone, 0.62, 0.019)] {
            let size = size.map(|x| f * x);
            let bevel = 0.004;
            s += &lozenge(mat, [at[1], mid], size, [0., out], bevel, &|u, v, o| {
                [at[0] + k * (a + o), u, v]
            });
            s += &lozenge(mat, [at[0], mid], size, [0., out], bevel, &|u, v, o| {
                [u, at[1] + k * (b + o), v]
            });
        }
    }
    s
}
/// A slab on the left or right side, `side` is -1 or 1.
fn plank(q: Quality, mat: &str, side: f64, x: Flat, y: Flat, z: Flat, cut: f64) -> String {
    let [a, b] = if side < 0. { [-x[1], -x[0]] } else { x };
    slab(q, mat, [a, y[0], z[0]], [b, y[1], z[1]], cut)
}
/// The same shapes at another place.
fn moved(s: &str, by: Point) -> String {
    s.lines()
        .map(|l| format!("{l} at={}\n", show(by)))
        .collect()
}
fn dwarven_long(g: &mut Good, kind: &str) -> String {
    let [w, d, h] = g.size;
    let q = g.q;
    let bench = kind == "Bench";
    let [board, stone, bronze] = roles(g, ["Board", "Frame", "Metal"]);
    let other = wood(g, &format!("{kind}Board"), "Board", "[1,0,0]", 1.28);
    let [a, b] = [0.5 * w, 0.5 * d];
    let c = if bench { 0.045 } else { 0.09 };
    let t = if bench { 0.06 } else { 0.08 };
    let z = h - t;
    let n = if bench { 2 } else { 3 };
    let mut s = cut_top(
        q,
        [&board, &other],
        [a - 0.02, b - 0.02, c],
        [z, h],
        n,
        [0.007, 0.007],
    );
    let high = h - 0.004;
    let band = [
        [-0.03, z - 0.01],
        [-0.004, z - 0.01],
        [0., z - 0.004],
        [0., high - 0.006],
        [-0.006, high],
        [-0.03, high],
    ];
    let few = [band[0], band[1], band[3], band[4], band[5]];
    s += &rim(&bronze, [a, b], c, q.pick(&few, &few, &band));
    s += &rivets(
        q,
        &bronze,
        [a, b, c],
        z + 0.45 * t,
        if bench { 0.13 } else { 0.15 },
        0.011,
    );
    let (x, size) = if bench {
        (0.5, [0.25, 0.33])
    } else {
        (0.54, [0.36, 0.66])
    };
    for x in [-x, x] {
        s += &pedestal(q, [&stone, &bronze], [x, 0.], size, z + 0.004);
    }
    // A low beam of stone joins both.
    let (r, low, top) = if bench {
        (0.04, 0.05, 0.13)
    } else {
        (0.075, 0.1, 0.23)
    };
    let end = x - 0.3 * size[0];
    s += &slab(q, &stone, [-end, -r, low], [end, r, top], 0.018);
    let e = 0.007;
    for x in [-0.32, 0.32].map(|k| k * end) {
        let k = 0.3 * r + 0.008;
        s += &slab(
            q,
            &bronze,
            [x - k, -r - e, low - e],
            [x + k, r + e, top + e],
            0.003,
        );
    }
    s
}
/// A chevron on the front of a back.
fn chevron(mat: &str, [w, low, high]: [f64; 3], y: f64, size: Flat) -> String {
    let line = [[-w, y, low], [0., y, high], [w, y, low]];
    sweep(mat, &line, [0., 1., 0.], Cut::Square, |_| size)
}
fn dwarven_chair(g: &mut Good) -> String {
    let q = g.q;
    let fine = q != Quality::Blockout;
    let [upright, stone, bronze] = roles(g, ["Wood", "Frame", "Metal"]);
    let violet = weave(g, "ChairVelvet", "5a4468");
    let y = -0.035;
    let mut s = pedestal(q, [&stone, &bronze], [0., y], [0.46, 0.47], 0.365);
    let [a, b, c] = [0.25, 0.24, 0.035];
    let half = [
        [a - 0.012 - c, 0.012 - b],
        [a - 0.012, 0.012 + c - b],
        [a - 0.012, b - 0.012],
    ];
    s += &panel(
        &upright,
        &mirrored(&half),
        [0.36, 0.425],
        0.006,
        &|x, v, z| [x, v + y, z],
    );
    let band = [[-0.03, 0.362], [0., 0.362], [0., 0.418], [-0.03, 0.418]];
    s += &moved(&rim(&bronze, [a, b], c, &band), [0., y, 0.]);
    s += &rivets(q, &bronze, [a, b, c], 0.39, 0.09, 0.009)
        .lines()
        .map(|l| format!("{l} at=0,{y},0\n"))
        .collect::<String>();
    let line = mirrored(&[
        [0.17, -0.25],
        [0.205, -0.215],
        [0.205, 0.105],
        [0.155, 0.15],
    ]);
    s += &pad(q, &violet, &line, 0.42, 0.036);
    // The back rises in steps from the floor.
    let half = [
        [0.215, 0.],
        [0.215, 0.79],
        [0.17, 0.835],
        [0.17, 0.895],
        [0.118, 0.945],
        [0.118, 0.99],
        [0.06, 1.045],
    ];
    let line = mirrored(&half);
    let place = |x: f64, z: f64, y: f64| [x, y, z];
    s += &panel(&bronze, &line, [0.258, 0.196], 0.006, &place);
    let inner = inset(&line, 0.022);
    s += &panel(&upright, &inner, [0.27, 0.184], 0.006, &place);
    if fine {
        for z in [0.53, 0.6, 0.67] {
            s += &chevron(&bronze, [0.165, z, z + 0.075], 0.184, [0.018, 0.02]);
        }
        for (mat, r, out) in [(&bronze, 0.075, 0.017), (&stone, 0.047, 0.026)] {
            let depth = [0.19, 0.19 - out];
            s += &lozenge(mat, [0., 0.865], [r, 1.2 * r], depth, 0.005, &place);
        }
    }
    s
}
fn dwarven_bed(g: &mut Good) -> String {
    let q = g.q;
    let fine = q != Quality::Blockout;
    let [board, stone, bronze, glow] = roles(g, ["Board", "Frame", "Metal", "Glow"]);
    let along = wood(g, "BedCross", "Wood", "[0,1,0]", 1.);
    let steps = [
        [0., 0.],
        [0., 0.4],
        [0.026, 0.55],
        [0.026, 0.86],
        [0.045, 1.],
    ];
    let mut s = stepped(q, &stone, [0., 0.], [1.1, 2.06], [0., 0.2], 0.07, &steps);
    // A box of dark boards with a bronze band around its foot.
    for k in [-1., 1.] {
        s += &plank(q, &along, k, [0.44, 0.5], [-1., 1.], [0.19, 0.4], 0.01);
        s += &plank(
            q,
            &bronze,
            k,
            [0.49, 0.508],
            [-0.99, 0.99],
            [0.21, 0.252],
            0.004,
        );
        if fine {
            let n = q.pick(0, 7, 13);
            let one = nail(q, &bronze, [k * 0.508, -0.84, 0.231], [k, 0., 0.], 0.012);
            s += &again(&one, n, [0., 1.68 / (n - 1) as f64, 0.]);
        }
    }
    let place = |x: f64, z: f64, y: f64| [x, y, z];
    let head = [
        [0.55, 0.],
        [0.55, 0.66],
        [0.49, 0.72],
        [0.49, 0.78],
        [0.38, 0.86],
        [0.38, 0.905],
        [0.24, 0.96],
        [0.18, 1.],
    ];
    let foot = [
        [0.55, 0.],
        [0.55, 0.48],
        [0.49, 0.54],
        [0.36, 0.556],
        [0.3, 0.6],
    ];
    for (half, y, k) in [
        (&head[..], [1.05, 0.95], 1.),
        (&foot[..], [-0.95, -1.05], -1.),
    ] {
        let line = mirrored(half);
        s += &panel(&stone, &line, y, 0.014, &place);
        if k < 0. {
            s += &panel(&stone, &line, [y[1] + 0.03, y[0]], 0.014, &place);
        }
        // Bronze and wood lie on the side that is seen.
        let front = y[1];
        let raised = |d: f64| inset(&line, d);
        let low = |mut l: Vec<Flat>| {
            let n = l.len();
            for i in [0, n - 1] {
                l[i][1] = if k > 0. { 0.3 } else { 0.1 };
            }
            l
        };
        s += &panel(
            &bronze,
            &low(raised(0.052)),
            [front + 0.02, front - 0.007],
            0.003,
            &place,
        );
        s += &panel(
            &board,
            &low(raised(0.074)),
            [front + 0.02, front - 0.014],
            0.004,
            &place,
        );
        let v = if k > 0. { 0.79 } else { 0.31 };
        let r = if k > 0. { 0.1 } else { 0.125 };
        let looks = [
            (&bronze, 1., 0.026),
            (&stone, 0.74, 0.033),
            (&glow, 0.42, 0.041),
        ];
        for (mat, f, out) in looks {
            let depth = [front, front - out];
            s += &lozenge(mat, [0., v], [f * r, 1.15 * f * r], depth, 0.006, &place);
        }
        if fine {
            for side in [-1., 1.] {
                for i in 0..2 {
                    let x = side * (0.2 + 0.075 * i as f64);
                    let line = [
                        [x, front - 0.014, v - 0.08],
                        [x + side * 0.062, front - 0.014, v - 0.012],
                        [x, front - 0.014, v + 0.056],
                    ];
                    s += &sweep(&bronze, &line, [0., 1., 0.], Cut::Square, |_| [0.016, 0.02]);
                }
            }
        }
    }
    let violet = weave(g, "BedBlanket", "5a4468");
    let ochre = weave(g, "BedStripe", "a8783c");
    let sheet = weave(g, "BedSheet", "cfc4ae");
    let pelt = g.own(
        "BedPelt",
        // Soft tufts instead of the long furrows of bark.
        "6a4c34 detail=moss frequency=40 contrast=.5 bump=.45 rough=.97 smooth=70",
    );
    let bands = [(0.12, &violet), (0.2, &ochre), (1., &violet)];
    s += &Bedding {
        half: 0.445,
        y: [-0.955, 0.96],
        z: [0.3, 0.5],
        soft: 0.065,
        over: 0.516,
        foot: -0.945,
        fold: 0.38,
        tucked: true,
        drop: 0.13,
        thick: 0.02,
        wave: [0.03, 0.17],
        creases: (18, 0.02),
        bands: bands.map(|(f, m)| (f, m.clone())).to_vec(),
        lining: ochre.clone(),
        sheet: sheet.clone(),
        pelts: vec![([0.03, 0.45], pelt)],
        base: Some((0.45, board.clone())),
        ..Default::default()
    }
    .draw(g);
    s += &bolster(q, &violet, [0., 0.85, 0.585], 0.42, 0.09);
    if fine {
        for k in [-1., 1.] {
            s += &nail(q, &bronze, [k * 0.42, 0.85, 0.585], [k, 0., 0.], 0.024);
        }
    }
    s + &Pillow {
        at: [0., 0.64, 0.495],
        size: [0.7, 0.4, 0.17],
        tilt: 22.,
        yaw: 2.,
        dent: 0.16,
        waist: 0.07,
    }
    .draw(q, &sheet, None)
}

// Cedar with pale inlaid lines, arcades, lattices and brass.

/// A flat piece with any convex outline and a bevel around its upper side.
fn tile(q: Quality, mat: &str, line: &[Flat], [low, high]: Flat, cut: f64) -> String {
    let ring = |d: f64, z: f64| -> Vec<Point> {
        inset(line, d).iter().map(|[x, y]| [*x, *y, z]).collect()
    };
    let mut rings = vec![ring(0., low)];
    if cut > 0. && q != Quality::Blockout {
        rings.push(ring(0., high - cut));
        rings.push(ring(cut, high));
    } else {
        rings.push(ring(0., high));
    }
    loft(mat, &rings)
}
/// Eight sides, brass at the foot and below the head.
fn octagonal(q: Quality, [wood, brass]: [&str; 2], at: Flat, w: f64, [low, high]: Flat) -> String {
    let h = high - low;
    let cut = |w: f64| Cut::Soft(0.29 * w);
    let row = |k: f64, z: f64| [k * w, k * w, low + z];
    let mut s = stack(
        wood,
        at,
        cut(w),
        &[row(0.9, 0.02), row(1.04, 0.4 * h), row(0.88, h)],
    );
    let shoe = [row(1.34, 0.), row(1.34, 0.4 * w), row(0.9, 0.85 * w)];
    s += &stack(brass, at, cut(w), &shoe);
    if q != Quality::Blockout {
        for z in [0.6 * h, 0.6 * h + 0.42 * w]
            .into_iter()
            .take(q.pick(0, 1, 2))
        {
            let rows = [
                row(0.96, z),
                row(1.2, z + 0.07 * w),
                row(1.2, z + 0.15 * w),
                row(0.96, z + 0.22 * w),
            ];
            s += &stack(brass, at, cut(w), &rows);
        }
    }
    s
}
/// A rail whose lower edge forms `n` pointed arches with small lobes.
/// Heights: springing, crown and upper edge.
fn arcade(
    q: Quality,
    mat: &str,
    [a, b]: Flat,
    n: usize,
    [spring, crown, top]: [f64; 3],
    depth: Flat,
    place: &dyn Fn(f64, f64, f64) -> Point,
) -> String {
    let step = (b - a) / n as f64;
    let half = 0.5 * step - 0.018;
    let rise = crown - spring;
    let m = q.pick(4, 6, 16);
    let mut line = vec![[a, spring]];
    for i in 0..n {
        let mid = a + (i as f64 + 0.5) * step;
        for j in 0..=m {
            let u = libm::sin(FRAC_PI_2 * (2. * j as f64 / m as f64 - 1.));
            let round = libm::pow(1. - libm::pow(u.abs(), 1.5), 0.62);
            let lobe = 1. - 0.13 * libm::sin(3.5 * PI * u).powi(2) * f64::from(q == Quality::Hero);
            line.push([mid + half * u, spring + rise * round * lobe]);
        }
        line.push([a + (i + 1) as f64 * step, spring]);
    }
    apron(mat, &line, top, depth, place)
}
/// Diagonal bars that fill an opening seen from `mid`.
fn lattice(
    q: Quality,
    mat: &str,
    mid: Flat,
    open: &dyn Fn(f64) -> f64,
    [step, slope]: Flat,
    y: f64,
    r: f64,
) -> String {
    let inside = |p: Flat| {
        let l = (p[0] * p[0] + p[1] * p[1]).sqrt();
        l < 1e-6 || l < open(libm::atan2(p[1], p[0])) + 0.01
    };
    let step = step * q.pick(2., 1.5, 1.);
    let mut s = String::new();
    for (side, y) in [(1., y - 0.4 * r), (-1., y + 0.4 * r)] {
        for i in -12..=12 {
            let from = (i as f64 + 0.5) * step;
            let at = |t: f64| [side * (from + t), slope * t];
            let ts: Vec<_> = (-120..=120)
                .map(|k| 0.004 * k as f64)
                .filter(|t| inside(at(*t)))
                .collect();
            let (Some(a), Some(b)) = (ts.first(), ts.last()) else {
                continue;
            };
            if b - a > 0.02 {
                let p = |t: f64| [mid[0] + at(t)[0], y, mid[1] + at(t)[1]];
                s += &bar(mat, p(*a), p(*b), [0., 1., 0.], [r, r], Cut::Square);
            }
        }
    }
    s
}
/// Cedar diamonds and triangles above a pale plate, which shows between them.
fn inlaid(
    q: Quality,
    [dark, light, pale, brass]: [&str; 4],
    [a, b]: Flat,
    [low, h]: Flat,
    n: [i32; 2],
) -> String {
    let c = 0.03;
    let ring = |d: f64| Cut::Soft(c).ring(2. * (a - d), 2. * (b - d));
    let mut s = tile(q, pale, &ring(0.012), [low + 0.002, h - 0.0012], 0.);
    let section = [
        [-0.03, low],
        [0., low],
        [0., h - 0.008],
        [-0.005, h - 0.003],
        [-0.03, h - 0.003],
    ];
    s += &rim(brass, [a, b], c, &section);
    let edge = 0.13 * b + 0.022;
    let z = [h - 0.012, h];
    // A border with mitred corners.
    let (o, i) = (0.0075, edge);
    for k in [-1., 1.] {
        let (u, v) = (a - o, b - o);
        let (p, r) = (a - i, b - i);
        let turn = |line: [Flat; 4]| line.map(|[x, y]| [k * x, k * y]);
        let g = 0.0025;
        let long = [
            [c - u, -v],
            [u - c, -v],
            [p - g, g - r - g],
            [g - p, g - r - g],
        ];
        s += &tile(q, light, &turn(long), z, 0.);
        let short = [[u, c - v], [u, v - c], [p, r - g], [p, g - r]];
        s += &tile(q, light, &turn(short), z, 0.);
    }
    let [a, b] = [a - i - 0.007, b - i - 0.007];
    let size = [a / n[0] as f64, b / n[1] as f64];
    let inner = |p: Flat| p[0].abs() < a + 1e-6 && p[1].abs() < b + 1e-6;
    for i in -n[0]..=n[0] {
        for j in -n[1]..=n[1] {
            // The plate itself forms every other diamond.
            if (i + j) % 2 != 0 || (j == 0 && i % 4 == 0) {
                continue;
            }
            let mid = [i as f64 * size[0], j as f64 * size[1]];
            let all = [[1., 0.], [0., 1.], [-1., 0.], [0., -1.]]
                .map(|[u, v]| [mid[0] + u * size[0], mid[1] + v * size[1]]);
            let mut line: Vec<Flat> = all.iter().copied().filter(|p| inner(*p)).collect();
            if line.len() == 2 {
                // A quarter in a corner, counter-clockwise around its middle.
                let turn = |p: Flat, q: Flat| p[0] * q[1] - p[1] * q[0];
                let [p, q] = [line[0], line[1]].map(|p| [p[0] - mid[0], p[1] - mid[1]]);
                if turn(p, q) < 0. {
                    line.swap(0, 1);
                }
                line.insert(0, mid);
            }
            let mat = if j.abs() == n[1] || i.abs() == n[0] {
                dark
            } else {
                light
            };
            s += &tile(q, mat, &inset(&line, 0.0022), z, 0.);
        }
    }
    s
}
fn desert_long(g: &mut Good, kind: &str) -> String {
    let [w, d, h] = g.size;
    let q = g.q;
    let bench = kind == "Bench";
    let [upright, board, pale, brass] = roles(g, ["Wood", "Board", "Frame", "Metal"]);
    let light = wood(g, &format!("{kind}Board"), "Board", "[1,0,0]", 1.45);
    let cross = wood(g, &format!("{kind}Cross"), "Wood", "[0,1,0]", 1.);
    let [a, b] = [0.5 * w, 0.5 * d];
    let z = h - if bench { 0.03 } else { 0.036 };
    let mut s = if q == Quality::Blockout {
        tile(q, &light, &Cut::Soft(0.03).ring(w, d), [z, h], 0.)
    } else {
        inlaid(
            q,
            [&board, &light, &pale, &brass],
            [a, b],
            [z, h],
            if bench { [16, 2] } else { [10, 2] },
        )
    };
    let r = if bench { 0.046 } else { 0.064 };
    let (x, y) = (a - 1.35 * r, b - if bench { 0.055 } else { 0.095 });
    for x in [-x, x] {
        for y in [-y, y] {
            s += &octagonal(q, [&upright, &brass], [x, y], r, [0., z + 0.004]);
        }
    }
    let e = if bench { 0.011 } else { 0.014 };
    let deep = if bench { [0.085, 0.022] } else { [0.155, 0.05] };
    let heights = [z - deep[0], z - deep[1], z + 0.004];
    for k in [-1., 1.] {
        let depth = [k * y - e, k * y + e];
        s += &arcade(q, &board, [-x, x], 3, heights, depth, &|x, z, y| [x, y, z]);
        let depth = [k * x - e, k * x + e];
        s += &arcade(q, &cross, [-y, y], 1, heights, depth, &|y, z, x| [x, y, z]);
        if q != Quality::Blockout {
            // A brass line below the top, and a knob above every pillar.
            let front = k * (y + e);
            let line = [
                [-x, front - 0.004, z - 0.017],
                [x, front + 0.004, z - 0.009],
            ];
            s += &block(&brass, line[0], line[1]);
            for i in [-1., 1.] {
                let at = [i * x / 3., front, z - deep[0] + 0.03];
                s += &nail(q, &brass, at, [0., k, 0.], 0.013);
            }
        }
    }
    s
}
/// An opening of seven round lobes: half its width and half its height.
fn foils(a: f64, [w, h]: Flat) -> f64 {
    let (s, c) = libm::sincos(a);
    let oval = 1. / ((c / w).powi(2) + (s / h).powi(2)).sqrt();
    oval * (0.8 + 0.2 * libm::cos(3.5 * (a - FRAC_PI_2)).abs().sqrt())
}
/// Directions of the points between its lobes.
fn foil_corners() -> [f64; 7] {
    std::array::from_fn(|i| {
        let a = FRAC_PI_2 + PI * (i as f64 + 0.5) / 3.5;
        if a > PI { a - TAU } else { a }
    })
}
fn desert_chair(g: &mut Good) -> String {
    let q = g.q;
    let fine = q != Quality::Blockout;
    let [upright, board, pale, brass] = roles(g, ["Wood", "Board", "Frame", "Metal"]);
    let cross = wood(g, "ChairCross", "Wood", "[0,1,0]", 1.);
    let red = cloth(g, "ChairVelvet", "a5352c");
    let gold = cloth(g, "ChairStripe", "c99a4a");
    let (x, y) = (0.208, 0.225);
    let w = 0.048;
    let mut s = String::new();
    for x in [-x, x] {
        s += &octagonal(q, [&upright, &brass], [x, -y], w, [0., 0.4]);
        s += &octagonal(q, [&upright, &brass], [x, y], w, [0., 0.86]);
        s += &finial(q, &brass, [x, y, 0.857], [0., 0., 1.], 0.021, 0.07);
    }
    let heights = [0.29, 0.365, 0.4];
    let e = 0.011;
    for k in [-1., 1.] {
        s += &arcade(
            q,
            &board,
            [-x, x],
            1,
            heights,
            [k * y - e, k * y + e],
            &|x, z, y| [x, y, z],
        );
        s += &arcade(
            q,
            &cross,
            [-y, y],
            1,
            heights,
            [k * x - e, k * x + e],
            &|y, z, x| [x, y, z],
        );
    }
    s += &tile(
        q,
        &board,
        &Cut::Soft(0.03).ring(0.47, 0.51),
        [0.39, 0.412],
        0.005,
    );
    s += &Pillow {
        at: [0., -0.02, 0.405],
        size: [0.42, 0.42, 0.055],
        tilt: 0.,
        yaw: 0.,
        dent: 0.12,
        waist: 0.03,
    }
    .draw(q, &red, Some(&gold));
    // The back ends in an ogee around a lattice.
    let half = [
        [0.195, 0.52],
        [0.195, 0.8],
        [0.18, 0.86],
        [0.14, 0.91],
        [0.08, 0.945],
        [0.035, 0.975],
        [0.012, 1.01],
    ];
    let line = mirrored(&half);
    let place = |x: f64, z: f64, d: f64| [x, y + d, z];
    let (mid, size) = ([0., 0.735], [0.15, 0.185]);
    if fine {
        let n = q.pick(0, 10, 42);
        s += &holed(
            &board,
            &line,
            mid,
            (&|a| foils(a, size), &foil_corners()),
            n,
            [0.013, -0.013],
            &place,
        );
        s += &lattice(q, &pale, mid, &|a| foils(a, size), [0.052, 1.25], y, 0.0085);
        s += &block(&brass, [-0.19, y - 0.017, 0.535], [0.19, y + 0.017, 0.545]);
    } else {
        s += &panel(&board, &line, [0.013, -0.013], 0., &place);
    }
    s + &finial(q, &brass, [0., y, 1.], [0., 0., 1.], 0.014, 0.05)
}
/// A tassel that hangs from a knot.
fn tassel(q: Quality, mat: &str, at: Point, h: f64) -> String {
    let r = 0.2 * h;
    let rows = [
        [-0.1 * h, 0.4 * r],
        [0.06 * h, 0.95 * r],
        [0.2 * h, 0.9 * r],
        [0.3 * h, 0.55 * r],
        [0.5 * h, 0.9 * r],
        [h, 1.15 * r],
    ];
    turned_along(mat, at, [0., 0., -1.], &rows, q.pick(4, 6, 10))
}
fn desert_bed(g: &mut Good) -> String {
    let q = g.q;
    let fine = q != Quality::Blockout;
    let [upright, board, pale, brass] = roles(g, ["Wood", "Board", "Frame", "Metal"]);
    let along = wood(g, "BedCross", "Wood", "[0,1,0]", 1.);
    let (x, y) = (0.5, 1.);
    // A pale plinth and a dark core behind the arcades.
    let mut s = tile(
        q,
        &pale,
        &Cut::Soft(0.05).ring(1.09, 2.09),
        [0., 0.045],
        0.01,
    );
    s += &block(&upright, [-0.46, -0.96, 0.04], [0.46, 0.96, 0.335]);
    let heights = [0.14, 0.265, 0.345];
    for k in [-1., 1.] {
        let depth = [k * x - 0.016, k * x + 0.016];
        s += &arcade(q, &along, [-y, y], 6, heights, depth, &|y, z, x| [x, y, z]);
        let n = q.pick(1, 5, 5);
        let one = turned_along(
            &pale,
            [k * x, -y * 4. / 6., 0.04],
            [0., 0., 1.],
            &[
                [0., 0.022],
                [0.02, 0.022],
                [0.03, 0.014],
                [0.085, 0.013],
                [0.095, 0.022],
                [0.108, 0.024],
            ],
            q.pick(4, 5, 10),
        );
        s += &again(&one, n, [0., y / 3., 0.]);
        s += &plank(
            q,
            &brass,
            k,
            [x + 0.012, x + 0.021],
            [-y, y],
            [0.312, 0.324],
            0.,
        );
        for (v, high) in [(-y, 0.5), (y, 0.76)] {
            s += &octagonal(q, [&upright, &brass], [k * x, v], 0.07, [0.04, high]);
            s += &finial(
                q,
                &brass,
                [k * x, v, high - 0.003],
                [0., 0., 1.],
                0.031,
                0.1,
            );
        }
    }
    // Head: three openings with lattices below an ogee.
    let place = |x: f64, z: f64, d: f64| [x, y + d, z];
    let top = [
        [0.48, 0.7],
        [0.42, 0.755],
        [0.3, 0.805],
        [0.165, 0.86],
        [0.07, 0.91],
        [0.012, 0.975],
    ];
    if fine {
        let n = q.pick(0, 10, 42);
        let size = [0.135, 0.19];
        let mid = [0., 0.665];
        let mut line = vec![[-0.165, 0.33], [0.165, 0.33]];
        line.extend(&top[3..]);
        line.extend(top[3..].iter().rev().map(|[x, z]| [-x, *z]));
        let open = |a: f64| foils(a, size);
        s += &holed(
            &board,
            &line,
            mid,
            (&open, &foil_corners()),
            n,
            [0.017, -0.017],
            &place,
        );
        s += &lattice(q, &pale, mid, &open, [0.056, 1.25], y, 0.009);
        let small = [0.125, 0.15];
        let open = |a: f64| foils(a, small);
        for k in [-1., 1.] {
            let mid = [k * 0.32, 0.61];
            let line = [[0.165, 0.33], [0.48, 0.33], top[0], top[1], top[2], top[3]];
            let mut line = line.map(|[x, z]| [k * x, z]);
            if k < 0. {
                line.reverse();
            }
            s += &holed(
                &board,
                &line,
                mid,
                (&open, &foil_corners()),
                n,
                [0.017, -0.017],
                &place,
            );
            s += &lattice(q, &pale, mid, &open, [0.056, 1.25], y, 0.009);
        }
    } else {
        let mut half = vec![[0.48, 0.33]];
        half.extend(top);
        s += &panel(&board, &mirrored(&half), [0.017, -0.017], 0., &place);
    }
    s += &finial(q, &brass, [0., y, 0.955], [0., 0., 1.], 0.018, 0.06);
    // Foot: a low board with brass diamonds.
    s += &slab(
        q,
        &board,
        [-x, -y - 0.017, 0.33],
        [x, 0.017 - y, 0.47],
        0.006,
    );
    if fine {
        let front = -y - 0.017;
        let one = lozenge(
            &brass,
            [-0.36, 0.4],
            [0.042, 0.042],
            [front, front - 0.006],
            0.003,
            &|x, z, y| [x, y, z],
        );
        s += &again(&one, 7, [0.12, 0., 0.]);
    }
    let red = cloth(g, "BedBlanket", "a5352c");
    let ochre = cloth(g, "BedStripe", "c99a4a");
    let teal = cloth(g, "BedTeal", "2f6b6a");
    let sheet = cloth(g, "BedSheet", "ece0c8");
    let bands = [
        (0.08, &red),
        (0.115, &ochre),
        (0.17, &teal),
        (0.205, &ochre),
        (0.62, &red),
        (0.65, &sheet),
        (0.71, &teal),
        (0.74, &sheet),
        (1., &red),
    ];
    let few = [
        (0.1, &red),
        (0.18, &teal),
        (0.63, &red),
        (0.73, &ochre),
        (1., &red),
    ];
    let bands = if q == Quality::Hero { &bands[..] } else { &few };
    s += &Bedding {
        half: 0.455,
        y: [-0.97, 0.965],
        z: [0.33, 0.51],
        soft: 0.065,
        over: 0.535,
        foot: -0.96,
        fold: 0.38,
        tucked: true,
        drop: 0.13,
        thick: 0.017,
        wave: [0.036, 0.15],
        creases: (20, 0.019),
        back: 0.17,
        bands: bands.iter().map(|(f, m)| (*f, (*m).clone())).collect(),
        lining: ochre.clone(),
        sheet: sheet.clone(),
        ..Default::default()
    }
    .draw(g);
    s += &bolster(q, &teal, [0., 0.855, 0.59], 0.4, 0.085);
    for k in [-1., 1.] {
        s += &nail(q, &ochre, [k * 0.4, 0.855, 0.59], [k, 0., 0.], 0.024);
        s += &tassel(q, &ochre, [k * 0.415, 0.855, 0.585], 0.085);
    }
    for (mat, seam, at, size, tilt, yaw) in [
        (
            &sheet,
            &ochre,
            [-0.06, 0.65, 0.505],
            [0.66, 0.38, 0.16],
            24.,
            3.,
        ),
        (
            &red,
            &ochre,
            [0.1, 0.5, 0.545],
            [0.36, 0.34, 0.14],
            42.,
            -9.,
        ),
    ] {
        s += &Pillow {
            at,
            size,
            tilt,
            yaw,
            dent: 0.12,
            waist: 0.1,
        }
        .draw(q, mat, Some(seam));
    }
    s
}

// White shells with dark joints and thin strips of light.

/// Level sections with cut corners. Rows hold how far one stands back and its
/// height.
fn shell(mat: &str, at: Flat, [w, d, c]: [f64; 3], rows: &[Flat]) -> String {
    let rows: Vec<_> = rows
        .iter()
        .map(|[k, z]| [w - 2. * k, d - 2. * k, *z])
        .collect();
    stack(mat, at, Cut::Soft(c), &rows)
}
fn station_long(g: &mut Good, kind: &str) -> String {
    let [w, d, h] = g.size;
    let q = g.q;
    let fine = q != Quality::Blockout;
    let bench = kind == "Bench";
    let [white, grey, dark, metal, glow] = roles(g, ["Wood", "Board", "Frame", "Metal", "Glow"]);
    let [a, b] = [0.5 * w, 0.5 * d];
    let c = if bench { 0.07 } else { 0.15 };
    let k = if bench { 0.7 } else { 1. };
    let z = h - 0.036 * k;
    let mut s = String::new();
    // Three plates above a dark tray.
    let x = 0.44 * a;
    let e = 0.004;
    let plate = |mat: &str, line: &[Flat]| {
        let ring = |d: f64, z: f64| -> Vec<Point> {
            inset(line, d).iter().map(|[x, y]| [*x, *y, z]).collect()
        };
        let full = [
            ring(0.02 * k, z - 0.006 * k),
            ring(0., z + 0.008 * k),
            ring(0., h - 0.005),
            ring(0.005, h),
        ];
        let few = [full[0].clone(), full[1].clone(), full[3].clone()];
        loft(mat, if q == Quality::Hero { &full } else { &few })
    };
    for side in [-1., 1.] {
        let line = [
            [x, -b],
            [a - c, -b],
            [a, c - b],
            [a, b - c],
            [a - c, b],
            [x, b],
        ];
        s += &plate(&white, &line.map(|[x, y]| [side * x, side * y]));
    }
    let x = x - 2. * e;
    s += &plate(&grey, &[[-x, -b], [x, -b], [x, b], [-x, b]]);
    let size = [w - 0.07 * k, d - 0.07 * k, 0.9 * c];
    s += &shell(
        &dark,
        [0., 0.],
        size,
        &[
            [0.03 * k, z - 0.045 * k],
            [0., z - 0.03 * k],
            [0., h - 0.008],
        ],
    );
    let half = [0.5 * size[0], 0.5 * size[1]];
    let strip = [
        [-0.01, z - 0.024 * k],
        [0.004, z - 0.024 * k],
        [0.004, z - 0.012 * k],
        [-0.01, z - 0.012 * k],
    ];
    s += &rim(&glow, half, 0.9 * c, &strip);
    // Wedges lean towards each other.
    let [long, deep] = if bench { [0.15, 0.3] } else { [0.24, 0.56] };
    let top = z - 0.05 * k;
    let foot = |side: f64| [side * 0.7 * a, 0., 0.02];
    let head = |side: f64| [side * 0.5 * a, 0., top];
    for side in [-1., 1.] {
        let rows = [
            [0., long, deep],
            [0.1, long, deep],
            [0.92, 0.62 * long, 0.86 * deep],
            [1., 0.5 * long, 0.8 * deep],
        ];
        s += &leg(&white, foot(side), head(side), Cut::Soft(0.05 * k), &rows);
        s += &shell(
            &dark,
            [side * 0.7 * a, 0.],
            [long + 0.03, deep + 0.03, 0.06 * k],
            &[[0., 0.], [0., 0.014], [0.014, 0.026]],
        );
        s += &shell(
            &dark,
            [side * 0.5 * a, 0.],
            [0.8 * long, 0.92 * deep, 0.04 * k],
            &[[0.02, top - 0.02], [0., top], [0., z - 0.035 * k]],
        );
        if fine {
            // A dark channel with a light runs down the outer face.
            let face = |t: f64, out: f64| {
                let p = go(foot(side), t, less(head(side), foot(side)));
                let half = 0.5 * mix(long, 0.62 * long, (t - 0.1) / 0.82);
                [p[0] + side * (half + out), 0., p[2]]
            };
            let [from, to] = [face(0.13, 0.), face(0.9, 0.)];
            s += &bar(
                &dark,
                from,
                to,
                [0., 1., 0.],
                [0.26 * deep, 0.01],
                Cut::Square,
            );
            let [from, to] = [face(0.2, 0.004), face(0.84, 0.004)];
            s += &bar(&glow, from, to, [0., 1., 0.], [0.014, 0.008], Cut::Square);
            for y in [-0.36 * deep, 0.36 * deep] {
                let mut at = face(0.05, 0.);
                at[1] = y;
                s += &nail(q, &metal, at, [side, 0., 0.], 0.009);
            }
        }
    }
    let r = 0.05 * k;
    s + &slab(
        q,
        &dark,
        [-0.5 * a, -r, z - 0.085 * k],
        [0.5 * a, r, z - 0.036 * k],
        0.008,
    )
}
fn station_chair(g: &mut Good) -> String {
    let q = g.q;
    let fine = q != Quality::Blockout;
    let [dark, metal, glow] = roles(g, ["Frame", "Metal", "Glow"]);
    let white = smooth(g, "ChairShell", "Wood");
    let blue = cloth(g, "ChairVelvet", "4d6170");
    // Two shells, one for the seat and one from there to the head.
    let line = [
        [0., -0.262, 0.385],
        [0., -0.235, 0.418],
        [0., -0.05, 0.415],
        [0., 0.1, 0.405],
        [0., 0.18, 0.45],
        [0., 0.205, 0.6],
        [0., 0.232, 0.82],
        [0., 0.255, 1.04],
    ];
    let steps = q.pick(1, 2, 4);
    let line = flow(&line, steps);
    let n = (line.len() - 1) as f64;
    let wide = |t: f64| {
        let front = mix(0.36, 0.48, ease(t / 0.16));
        let head = mix(1., 0.62, ease((t - 0.86) / 0.14));
        front * head * (1. - 0.16 * ease((t - 0.5) / 0.35))
    };
    let mut s = String::new();
    let bend = 4 * steps;
    for (from, to) in [(0, bend), (bend, line.len() - 1)] {
        let mut part = line[from..=to].to_vec();
        // A narrow gap remains at the bend.
        let (i, j) = if from == 0 { (to, to - 1) } else { (0, 1) };
        let step = less(part[j], part[i]);
        part[i] = go(part[i], 0.004, unit(step));
        let at = |t: f64| wide(mix(from as f64, to as f64, t) / n);
        s += &sweep(&white, &part, [1., 0., 0.], Cut::Soft(0.012), |t| {
            [at(t), 0.034]
        });
        if !fine {
            continue;
        }
        let last = (to - from) as f64;
        for k in [-1., 1.] {
            let edge: Vec<_> = part
                .iter()
                .enumerate()
                .map(|(i, p)| [k * 0.5 * at(i as f64 / last), p[1], p[2]])
                .collect();
            s += &sweep(&glow, &edge, [1., 0., 0.], Cut::Square, |_| [0.007, 0.009]);
        }
    }
    // A dark core holds them together.
    let near = |i: usize| go(line[bend], 0.4, less(line[i], line[bend]));
    let core = [near(bend - 1), line[bend], near(bend + 1)];
    s += &sweep(&dark, &core, [1., 0., 0.], Cut::Square, |_| {
        [0.93 * wide(bend as f64 / n), 0.02]
    });
    let seat = mirrored(&[[0.13, -0.225], [0.185, -0.19], [0.195, 0.06], [0.16, 0.12]]);
    s += &pad(q, &blue, &seat, 0.42, 0.04);
    // Two pads on the back, apart from each other.
    for (from, to, w) in [
        ([0.185, 0.53], [0.208, 0.79], 0.31),
        ([0.212, 0.82], [0.228, 0.95], 0.25),
    ] {
        let at = |t: f64| [0., mix(from[0], to[0], t), mix(from[1], to[1], t)];
        let rows: &[Flat] = q.pick(
            &[[0., 1.], [1., 1.]],
            &[[0., 0.75], [0.12, 1.], [0.88, 1.], [1., 0.75]],
            &[
                [0., 0.6],
                [0.04, 0.85],
                [0.12, 1.],
                [0.5, 1.04],
                [0.88, 1.],
                [0.96, 0.85],
                [1., 0.6],
            ],
        );
        let points: Vec<_> = rows.iter().map(|[t, _]| at(*t)).collect();
        let last = rows.len() - 1;
        let size = |t: f64| rows[(t * last as f64).round() as usize][1];
        s += &sweep(&blue, &points, [1., 0., 0.], Cut::Soft(0.018), |t| {
            [w * (0.75 + 0.25 * size(t)), 0.05 * size(t)]
        });
    }
    s += &shell(
        &dark,
        [0., 0.02],
        [0.3, 0.3, 0.08],
        &[[0.09, 0.345], [0., 0.375], [0., 0.408]],
    );
    let rows = [[0.03, 0.05], [0.06, 0.05], [0.075, 0.034], [0.35, 0.034]];
    s += &turned_along(
        &metal,
        [0., 0.02, 0.],
        [0., 0., 1.],
        &rows,
        q.pick(6, 8, 16),
    );
    let foot = [[0., 0.], [0., 0.014], [0.05, 0.034], [0.15, 0.052]];
    s += &shell(&white, [0., 0.], [0.44, 0.46, 0.12], &foot);
    if fine {
        s += &turned_along(
            &dark,
            [0., 0.02, 0.],
            [0., 0., 1.],
            &[[0.045, 0.062], [0.062, 0.056]],
            q.pick(6, 8, 16),
        );
    }
    s
}
fn station_bed(g: &mut Good) -> String {
    let q = g.q;
    let fine = q != Quality::Blockout;
    let [white, grey, dark, metal, glow] = roles(g, ["Wood", "Board", "Frame", "Metal", "Glow"]);
    let blue = cloth(g, "BedBlanket", "4d6170");
    let pale = cloth(g, "BedStripe", "b9c3c8");
    let sheet = cloth(g, "BedSheet", "e9ebea");
    // A white hull floats above a dark plinth with a strip of light.
    let mut s = shell(
        &dark,
        [0., 0.],
        [0.94, 1.94, 0.12],
        &[[0., 0.], [0., 0.095]],
    );
    let strip = [
        [-0.01, 0.062],
        [0.005, 0.062],
        [0.005, 0.076],
        [-0.01, 0.076],
    ];
    s += &rim(&glow, [0.47, 0.97], 0.12, &strip);
    let hull = [
        [0.07, 0.088],
        [0.012, 0.15],
        [0., 0.17],
        [0., 0.315],
        [0.012, 0.33],
    ];
    s += &shell(&white, [0., 0.], [1.1, 2.1, 0.17], &hull);
    s += &shell(
        &dark,
        [0., 0.],
        [1.02, 2.02, 0.15],
        &[[0., 0.32], [0., 0.342]],
    );
    if fine {
        // Joints between the parts of the hull.
        for k in [-1., 1.] {
            for y in [-0.35, 0.35] {
                let x = k * 0.545;
                s += &block(
                    &dark,
                    [x - 0.0075, y - 0.004, 0.172],
                    [x + 0.0075, y + 0.004, 0.316],
                );
            }
            s += &plank(
                q,
                &grey,
                k,
                [0.54, 0.556],
                [-0.22, 0.22],
                [0.215, 0.275],
                0.004,
            );
            s += &plank(
                q,
                &glow,
                k,
                [0.55, 0.559],
                [-0.16, 0.04],
                [0.241, 0.249],
                0.,
            );
        }
    }
    // The head ends in a console with cushions and a reading light.
    let place = |x: f64, z: f64, y: f64| [x, y, z];
    let half = [
        [0.53, 0.3],
        [0.53, 0.8],
        [0.44, 0.93],
        [0.3, 0.98],
        [0.2, 0.99],
    ];
    let line = mirrored(&half);
    s += &panel(&white, &line, [1.05, 0.945], 0.012, &place);
    s += &panel(&dark, &inset(&line, 0.045), [0.96, 0.94], 0.003, &place);
    if fine {
        let light = [[0.34, 0.898], [0.33, 0.91]];
        s += &panel(&glow, &mirrored(&light), [0.95, 0.932], 0., &place);
        for x in [-0.29, 0., 0.29] {
            let r = 0.138;
            let rows = [
                [0.96, 0.02, 0.],
                [0.925, 0., 0.],
                [0.912, 0.012, 0.],
                [0.905, 0.04, 0.],
            ];
            let rings: Vec<_> = rows
                .iter()
                .map(|[y, d, _]| {
                    Cut::Soft(0.03)
                        .ring(2. * (r - d), 0.4 - 2. * d)
                        .into_iter()
                        .map(|[u, v]| [x + u, *y, 0.665 + v])
                        .collect()
                })
                .collect();
            s += &loft(&blue, &rings);
        }
    }
    // Low walls shelter the head.
    for k in [-1., 1.] {
        let line = [
            [0.98, 0.3],
            [0.98, 0.76],
            [0.8, 0.72],
            [0.62, 0.56],
            [0.5, 0.42],
            [0.44, 0.3],
        ];
        let mut line = line.to_vec();
        if k > 0. {
            line.reverse();
        }
        let x = [k * 0.49, k * 0.548];
        let ring = |d: f64, x: f64| -> Vec<Point> {
            inset(&line, d).iter().map(|[y, z]| [x, *y, *z]).collect()
        };
        let rings = [ring(0., x[0]), ring(0., x[1] - k * 0.01), ring(0.01, x[1])];
        s += &loft(&white, &rings);
        if fine {
            let edge = [
                [k * 0.553, 0.93, 0.6],
                [k * 0.553, 0.78, 0.565],
                [k * 0.553, 0.67, 0.46],
            ];
            s += &sweep(&glow, &edge, [1., 0., 0.], Cut::Square, |_| [0.014, 0.012]);
        }
    }
    // A lip holds the mattress at the foot.
    let line = [[0.44, 0.3], [0.44, 0.43], [0.4, 0.465]];
    s += &panel(&white, &mirrored(&line), [-0.975, -1.03], 0.01, &place);
    if fine {
        for x in [-0.34, 0.34] {
            s += &nail(q, &metal, [x, -1.03, 0.39], [0., -1., 0.], 0.014);
        }
        s += &block(&glow, [-0.2, -1.034, 0.386], [0.2, -1.02, 0.394]);
    }
    let bands = [(0.1, &blue), (0.14, &pale), (1., &blue)];
    s += &Bedding {
        half: 0.455,
        y: [-0.965, 0.935],
        z: [0.335, 0.5],
        soft: 0.065,
        over: 0.505,
        foot: -0.955,
        fold: 0.34,
        tucked: true,
        drop: 0.05,
        thick: 0.02,
        wave: [0.006, 0.21],
        creases: (8, 0.012),
        back: 0.2,
        bands: bands.map(|(f, m)| (f, m.clone())).to_vec(),
        lining: pale.clone(),
        sheet: sheet.clone(),
        quilt: 0.145,
        ..Default::default()
    }
    .draw(g);
    s + &Pillow {
        at: [0.01, 0.68, 0.495],
        size: [0.66, 0.4, 0.16],
        tilt: 18.,
        yaw: 3.,
        dent: 0.16,
        waist: 0.05,
    }
    .draw(q, &sheet, Some(&blue))
}

// Thick planks, posts with collars, braided ribbons and heads of beasts.

/// Values between rows that hold the way from 0 to 1 and two sizes.
fn along(rows: &[[f64; 3]], t: f64) -> Flat {
    let i = rows
        .iter()
        .skip(1)
        .position(|r| t <= r[0])
        .unwrap_or(rows.len() - 2);
    let ([a, b, c], [d, e, f]) = (rows[i], rows[i + 1]);
    let k = ease((t - a) / (d - a));
    [mix(b, e, k), mix(c, f, k)]
}
/// The carved head of a beast. It looks along `dir`, `l` is its length.
fn beast(q: Quality, [wood, eye]: [&str; 2], at: Point, dir: Point, up: Point, l: f64) -> String {
    let side = cross(up, dir);
    let p = |u: f64, v: f64, w: f64| go(go(go(at, l * u, dir), l * v, up), l * w, side);
    let steps = q.pick(1, 1, 3);
    let part = |line: &[Flat], rows: &[[f64; 3]]| {
        let line: Vec<_> = line.iter().map(|[u, v]| p(*u, *v, 0.)).collect();
        let cut = q.pick(Cut::Square, Cut::Soft(0.09 * l), Cut::Soft(0.09 * l));
        sweep(wood, &flow(&line, steps), side, cut, |t| {
            along(rows, t).map(|x| x * l)
        })
    };
    // Neck, brow and a snout that curls up.
    let skull = [
        [-0.62, -0.1],
        [-0.3, 0.02],
        [0., 0.2],
        [0.3, 0.2],
        [0.6, 0.1],
        [0.84, 0.1],
        [0.97, 0.25],
    ];
    let sizes = [
        [0., 0.3, 0.42],
        [0.2, 0.3, 0.38],
        [0.38, 0.4, 0.42],
        [0.56, 0.32, 0.27],
        [0.8, 0.27, 0.2],
        [0.92, 0.24, 0.17],
        [1., 0.12, 0.08],
    ];
    let mut s = part(&skull, &sizes);
    let jaw = [[-0.08, 0.06], [0.2, -0.1], [0.5, -0.16], [0.76, -0.09]];
    s += &part(
        &jaw,
        &[[0., 0.28, 0.22], [0.5, 0.26, 0.15], [1., 0.12, 0.06]],
    );
    if q == Quality::Blockout {
        return s;
    }
    for k in [-1., 1.] {
        let ear = [
            p(0.02, 0.32, k * 0.12),
            p(-0.2, 0.46, k * 0.15),
            p(-0.44, 0.48, k * 0.13),
        ];
        let cut = Cut::Soft(0.02 * l);
        s += &sweep(wood, &ear, side, cut, |t| {
            [mix(0.13, 0.03, t) * l, mix(0.16, 0.03, t) * l]
        });
        s += &nail(
            q,
            eye,
            p(0.16, 0.27, k * 0.165),
            go([0.; 3], k, side),
            0.055 * l,
        );
        if q == Quality::Hero {
            // Fangs between the jaws.
            let fang = [p(0.6, 0.06, k * 0.08), p(0.61, -0.09, k * 0.08)];
            let rows = [[0., 0.035 * l], [0.14 * l, 0.008 * l]];
            s += &turned_along(eye, fang[0], less(fang[1], fang[0]), &rows, 5);
        }
    }
    s
}
/// Two ribbons that cross above and below each other from `a` to `b`. Size
/// holds half the height, the length of a loop, then width and thickness.
fn braid(
    q: Quality,
    mat: &str,
    [a, b]: Flat,
    v: f64,
    [high, loops, w, t]: [f64; 4],
    side: Point,
    place: &dyn Fn(f64, f64, f64) -> Point,
) -> String {
    if q == Quality::Blockout {
        return String::new();
    }
    let turns = ((b - a) / loops).round().max(1.);
    let n = turns as usize * q.pick(0, 4, 8);
    [1., -1.]
        .map(|k| {
            let line: Vec<_> = (0..=n)
                .map(|i| {
                    let u = i as f64 / n as f64;
                    let (sin, cos) = libm::sincos(TAU * turns * u);
                    place(mix(a, b, u), v + k * high * sin, 0.35 * t * k * cos)
                })
                .collect();
            sweep(mat, &line, side, Cut::Square, |_| [t, w])
        })
        .concat()
}
/// A carved post with a collar at `ring`, a share of its height.
fn carved(q: Quality, mat: &str, at: Flat, w: f64, [low, high]: Flat, ring: f64) -> String {
    let h = high - low;
    let z = |t: f64| low + t * h;
    let e = 0.35 * w;
    let mid = z(ring);
    let full = [
        [w, z(0.)],
        [w, z(0.) + 0.8 * w],
        [0.74 * w, z(0.) + 1.15 * w],
        [0.84 * w, mid - 1.4 * e],
        [1.06 * w, mid - e],
        [1.06 * w, mid - 0.2 * e],
        [0.86 * w, mid],
        [1.06 * w, mid + 0.2 * e],
        [1.06 * w, mid + e],
        [0.8 * w, mid + 1.5 * e],
        [0.8 * w, high],
    ];
    let few = [0, 1, 2, 3, 4, 8, 9, 10].map(|i| full[i]);
    let bare = [full[0], full[10]];
    let rows = q.pick(&bare[..], &few[..], &full[..]);
    let rows: Vec<_> = rows.iter().map(|[w, z]| [*w, *w, *z]).collect();
    stack(
        mat,
        at,
        q.pick(Cut::Square, Cut::Soft(0.2 * w), Cut::Soft(0.2 * w)),
        &rows,
    )
}
fn nordic_long(g: &mut Good, kind: &str) -> String {
    let [w, d, h] = g.size;
    let q = g.q;
    let bench = kind == "Bench";
    let [upright, board, dark, iron] = roles(g, ["Wood", "Board", "Frame", "Metal"]);
    let light = wood(g, &format!("{kind}Board"), "Board", "[1,0,0]", 0.86);
    let cross = wood(g, &format!("{kind}Cross"), "Wood", "[0,1,0]", 0.9);
    let head = smooth(g, &format!("{kind}Beast"), "Frame");
    let [a, b] = [0.5 * w - if bench { 0.09 } else { 0.12 }, 0.5 * d];
    let t = if bench { 0.045 } else { 0.06 };
    let z = h - t;
    let n = if bench { 2 } else { 4 };
    let mut s = planks(
        q,
        [&board, &light],
        [-a, -b, z],
        [a, b, h],
        n,
        [0.006, 0.01],
    );
    // Battens hold the planks together.
    if !bench {
        for x in [-0.3, 0.3] {
            s += &slab(
                q,
                &cross,
                [x - 0.045, 0.05 - b, z - 0.03],
                [x + 0.045, b - 0.05, z + 0.003],
                0.006,
            );
        }
    }
    // Beams below the top end in heads.
    let (l, y, high) = if bench {
        (0.13, 0.12, 0.05)
    } else {
        (0.19, 0.3, 0.085)
    };
    let deep = if bench { 0.045 } else { 0.066 };
    let mid = z - 0.5 * high + 0.003;
    let x = 0.5 * w - 0.93 * l;
    for y in [-y, y] {
        let end = x - 0.5 * l;
        s += &slab(
            q,
            &light,
            [-end, y - 0.5 * deep, mid - 0.5 * high],
            [end, y + 0.5 * deep, mid + 0.5 * high],
            0.007,
        );
        for k in [-1., 1.] {
            s += &beast(
                q,
                [&head, &iron],
                [k * x, y, mid - 0.08 * l],
                [k, 0., 0.],
                [0., 0., 1.],
                l,
            );
        }
    }
    let (u, r) = if bench { (0.5, 0.058) } else { (0.56, 0.094) };
    let top = mid - 0.5 * high + 0.004;
    for x in [-u, u] {
        for y in [-y, y] {
            s += &carved(q, &upright, [x, y], r, [0., top], 0.62);
        }
        let e = 0.26 * r;
        let y = y + 0.8 * r;
        s += &slab(
            q,
            &cross,
            [x - e, -y, 0.2 * h],
            [x + e, y, 0.2 * h + 0.8 * r],
            0.005,
        );
    }
    // A braided board joins both ends and is held by pegs.
    let (e, low, high) = if bench {
        (0.012, 0.24 * h, 0.44 * h)
    } else {
        (0.017, 0.215 * h, 0.4 * h)
    };
    let end = u + 1.3 * r;
    s += &slab(q, &board, [-end, -e, low], [end, e, high], 0.006);
    let v = 0.5 * (low + high);
    let size = if bench {
        [0.026, 0.16, 0.014, 0.006]
    } else {
        [0.036, 0.2, 0.02, 0.008]
    };
    for k in [-1., 1.] {
        let long = [0.35 * r - u, u - 0.35 * r];
        s += &braid(q, &dark, long, v, size, [0., 1., 0.], &|x, z, d| {
            [x, k * (e + 0.3 * size[3]) + d, z]
        });
        if q != Quality::Blockout {
            let x = k * (u + 0.62 * r);
            s += &rung(
                q,
                &dark,
                [x, 0., low - 0.02],
                [x, 0., high + 0.025],
                0.1 * r,
            );
        }
    }
    s
}
/// A small pelt on a seat with a jagged edge.
fn hide(g: &mut Good, mat: &str, [w, d]: Flat, z: f64) -> String {
    let n = g.q.pick(8, 26, 44);
    let rows = [
        [0.86, 0.],
        [1., 0.004],
        [0.93, 0.021],
        [0.72, 0.032],
        [0.35, 0.029],
    ];
    let teeth: Vec<_> = (0..n)
        .map(|i| {
            // The hair of the north is longer.
            let long = if g.style == "nordic" { 0.07 } else { 0. };
            if i % 2 == 0 {
                g.rng.between(0.98, 1.05) + long
            } else {
                g.rng.between(0.88, 0.94) - 0.5 * long
            }
        })
        .collect();
    let rings: Vec<Vec<_>> = rows
        .iter()
        .enumerate()
        .map(|(j, [r, up])| {
            (0..n)
                .map(|i| {
                    let (s, c) = libm::sincos(TAU * i as f64 / n as f64);
                    // Between an ellipse and a rectangle.
                    let k = libm::pow(libm::pow(c.abs(), 3.4) + libm::pow(s.abs(), 3.4), -1. / 3.4);
                    let k = k * r * if j == 1 { teeth[i] } else { 1. };
                    [0.5 * w * k * c, 0.5 * d * k * s, z + up]
                })
                .collect()
        })
        .collect();
    loft(mat, &rings)
}
fn nordic_chair(g: &mut Good) -> String {
    let q = g.q;
    let [upright, board, dark, iron] = roles(g, ["Wood", "Board", "Frame", "Metal"]);
    let light = wood(g, "ChairBoard", "Board", "[1,0,0]", 0.86);
    let cross = wood(g, "ChairCross", "Wood", "[0,1,0]", 0.9);
    let head = smooth(g, "ChairBeast", "Frame");
    let pelt = fur(g, "ChairPelt", "9a8468");
    let (x, y) = (0.195, 0.22);
    let mut s = String::new();
    for x in [-x, x] {
        s += &carved(q, &upright, [x, -y], 0.06, [0., 0.42], 0.62);
        s += &carved(q, &upright, [x, y], 0.06, [0., 0.94], 0.5);
        s += &slab(
            q,
            &cross,
            [x - 0.014, -y, 0.12],
            [x + 0.014, y, 0.165],
            0.004,
        );
        s += &slab(
            q,
            &cross,
            [x - 0.016, -y, 0.345],
            [x + 0.016, y, 0.415],
            0.005,
        );
    }
    s += &slab(
        q,
        &board,
        [-x, -y - 0.014, 0.345],
        [x, 0.014 - y, 0.415],
        0.005,
    );
    s += &slab(
        q,
        &board,
        [-x, y - 0.014, 0.345],
        [x, y + 0.014, 0.415],
        0.005,
    );
    s += &slab(q, &board, [-x, -0.014, 0.125], [x, 0.014, 0.16], 0.004);
    s += &planks(
        q,
        [&board, &light],
        [-0.235, -0.27, 0.41],
        [0.235, 0.19, 0.436],
        3,
        [0.005, 0.006],
    );
    s += &hide(g, &pelt, [0.43, 0.41], 0.434)
        .lines()
        .map(|l| format!("{l} at=0,-0.045,0\n"))
        .collect::<String>();
    // A braid of dark wood on the back.
    s += &slab(
        q,
        &light,
        [-x, y - 0.012, 0.55],
        [x, y + 0.012, 0.88],
        0.005,
    );
    for k in [-1., 1.] {
        let face = y + k * 0.013;
        for v in [0.635, 0.795] {
            s += &braid(
                q,
                &dark,
                [-0.16, 0.16],
                v,
                [0.044, 0.16, 0.017, 0.008],
                [0., 1., 0.],
                &|x, z, d| [x, face + d, z],
            );
        }
    }
    // The upper rail is a beast with two heads.
    let l = 0.135;
    let line = [
        [-0.17, y, 0.945],
        [-0.09, y, 0.925],
        [0., y, 0.92],
        [0.09, y, 0.925],
        [0.17, y, 0.945],
    ];
    s += &sweep(
        &head,
        &line,
        [0., 1., 0.],
        q.pick(Cut::Square, Cut::Soft(0.012), Cut::Soft(0.012)),
        |_| [0.044, 0.058],
    );
    for k in [-1., 1.] {
        s += &beast(
            q,
            [&head, &iron],
            [k * 0.13, y, 0.958],
            [k * 0.985, 0., 0.17],
            [-k * 0.17, 0., 0.985],
            l,
        );
    }
    s
}
fn nordic_bed(g: &mut Good) -> String {
    let q = g.q;
    let fine = q != Quality::Blockout;
    let [upright, board, dark, iron] = roles(g, ["Wood", "Board", "Frame", "Metal"]);
    let light = wood(g, "BedBoard", "Board", "[1,0,0]", 0.86);
    let rail = wood(g, "BedCross", "Wood", "[0,1,0]", 0.9);
    let head = smooth(g, "BedBeast", "Frame");
    let (x, y) = (0.5, 0.985);
    let mut s = String::new();
    for k in [-1., 1.] {
        s += &carved(q, &upright, [k * x, -y], 0.095, [0., 0.58], 0.8);
        s += &carved(q, &upright, [k * x, y], 0.095, [0., 0.66], 0.8);
        for v in [-y, y] {
            let high = if v < 0. { 0.58 } else { 0.66 };
            let rows = [
                [0.1, 0.1, high - 0.004],
                [0.1, 0.1, high + 0.014],
                [0.03, 0.03, high + 0.045],
            ];
            s += &stack(
                &dark,
                [k * x, v],
                q.pick(Cut::Square, Cut::Soft(0.02), Cut::Soft(0.02)),
                &rows,
            );
        }
        s += &plank(q, &rail, k, [0.475, 0.515], [-y, y], [0.2, 0.42], 0.009);
        s += &braid(
            q,
            &dark,
            [-0.88, 0.88],
            0.29,
            [0.05, 0.22, 0.02, 0.009],
            [1., 0., 0.],
            &|y, z, d| [k * 0.517 + d, y, z],
        );
        // Two boards cross above the pillow and end in heads.
        let v = y + k * 0.021;
        let line = [[-k * 0.53, v, 0.47], [k * 0.09, v, 0.83]];
        s += &bar(
            &light,
            line[0],
            line[1],
            [0., 1., 0.],
            [0.036, 0.1],
            q.pick(Cut::Square, Cut::Soft(0.01), Cut::Soft(0.01)),
        );
        let dir = unit([k * 0.62, 0., 0.36]);
        let up = [-dir[2] * k, 0., dir[0] * k];
        s += &beast(q, [&head, &iron], [k * 0.21, v, 0.875], dir, up, 0.24);
    }
    if fine {
        s += &nail(q, &iron, [0., y - 0.04, 0.778], [0., -1., 0.], 0.02);
    }
    s += &staves(
        q,
        &upright,
        [-0.47, 0.475],
        0.24,
        7,
        [y - 0.012, y + 0.012],
        &|x| 0.775 - 0.58 * x.abs(),
    );
    // Foot: planks below a rail with a braid.
    s += &staves(
        q,
        &upright,
        [-0.47, 0.475],
        0.2,
        7,
        [-y - 0.014, 0.014 - y],
        &|_| 0.42,
    );
    s += &slab(
        q,
        &board,
        [-x, -y - 0.024, 0.39],
        [x, 0.024 - y, 0.53],
        0.01,
    );
    s += &braid(
        q,
        &dark,
        [-0.42, 0.42],
        0.46,
        [0.038, 0.17, 0.018, 0.009],
        [0., 1., 0.],
        &|x, z, d| [x, d - y - 0.026, z],
    );
    let blue = cloth(g, "BedBlanket", "3b5262");
    let cream = cloth(g, "BedStripe", "cdbf9f");
    let sheet = cloth(g, "BedSheet", "d8cdb6");
    let pelt = fur(g, "BedPelt", "9a8468");
    let bands = [
        (0.72, &blue),
        (0.75, &cream),
        (0.79, &blue),
        (0.82, &cream),
        (1., &blue),
    ];
    s += &Bedding {
        half: 0.445,
        y: [-0.955, 0.955],
        z: [0.3, 0.49],
        soft: 0.065,
        over: 0.52,
        foot: -0.945,
        fold: 0.42,
        tucked: true,
        drop: 0.15,
        thick: 0.022,
        wave: [0.028, 0.18],
        creases: (18, 0.02),
        back: 0.16,
        bands: bands.map(|(f, m)| (f, m.clone())).to_vec(),
        lining: cream.clone(),
        sheet: sheet.clone(),
        pelts: vec![([-0.82, -0.17], pelt)],
        base: Some((0.48, board.clone())),
        ..Default::default()
    }
    .draw(g);
    s + &Pillow {
        at: [0., 0.7, 0.485],
        size: [0.74, 0.42, 0.18],
        tilt: 20.,
        yaw: -3.,
        dent: 0.18,
        waist: 0.07,
    }
    .draw(q, &sheet, None)
}

// Broken basalt with cold embers in the cracks, claws, ribs and thorns.

/// Corners of a broken slab as shares of its size, and the pieces they form.
const CRACKS: [Flat; 15] = [
    [-1., -0.42],
    [-0.88, -0.96],
    [-0.33, -0.92],
    [0.14, -1.],
    [0.69, -0.94],
    [0.97, -0.62],
    [1., 0.34],
    [0.83, 0.95],
    [0.22, 0.92],
    [-0.28, 1.],
    [-0.78, 0.94],
    [-0.98, 0.52],
    [-0.47, 0.05],
    [0.1, -0.14],
    [0.56, 0.08],
];
const PIECES: [&[usize]; 7] = [
    &[0, 1, 2, 12, 11],
    &[11, 12, 9, 10],
    &[2, 3, 13, 12],
    &[12, 13, 8, 9],
    &[3, 4, 14, 13],
    &[4, 5, 6, 14],
    &[13, 14, 6, 7, 8],
];
/// A flat top of broken plates, whose cracks glow from below.
fn cracked(
    q: Quality,
    [rock, dark, glow]: [&str; 3],
    [w, d]: Flat,
    [low, high]: Flat,
    gap: f64,
) -> String {
    let at = |i: usize| [0.5 * w * CRACKS[i][0], 0.5 * d * CRACKS[i][1]];
    let line: Vec<_> = (0..12).map(at).collect();
    if q == Quality::Blockout {
        return tile(q, rock, &line, [low, high], 0.);
    }
    let t = high - low;
    // Every plate is a little larger than its crack is deep.
    let mut s = String::new();
    for piece in PIECES {
        let line: Vec<_> = piece.iter().map(|i| at(*i)).collect();
        let ring = |d: f64, z: f64| -> Vec<Point> {
            inset(&line, gap + d)
                .iter()
                .map(|[x, y]| [*x, *y, z])
                .collect()
        };
        let c = 0.13 * t;
        let rings = [
            ring(0.25 * t, low + 0.16 * t),
            ring(0., low + 0.5 * t),
            ring(0., high - c),
            ring(c, high),
        ];
        s += &loft(rock, &rings);
    }
    let ring = |d: f64, z: f64| inset(&line, d).iter().map(|[x, y]| [*x, *y, z]).collect();
    s += &capped(
        glow,
        &[ring(0.45 * t, low + 0.3 * t), ring(0.45 * t, low + 0.6 * t)],
        "fan",
    );
    s + &capped(
        dark,
        &[ring(0.95 * t, low), ring(0.6 * t, low + 0.4 * t)],
        "fan",
    )
}
/// A splinter of rock from its foot to its tip.
fn shard(q: Quality, mat: &str, a: Point, b: Point, [w, d]: Flat, turn: f64) -> String {
    let line = [
        [-0.5, -0.1],
        [-0.16, -0.5],
        [0.34, -0.42],
        [0.5, 0.12],
        [0.1, 0.5],
        [-0.36, 0.38],
    ];
    let (s, c) = libm::sincos(turn);
    let rows: &[Flat] = q.pick(
        &[[0., 0.9], [0.66, 1.], [1., 0.04]],
        &[[0., 0.86], [0.7, 1.], [1., 0.04]],
        &[[0., 0.8], [0.4, 0.96], [0.72, 1.], [0.9, 0.5], [1., 0.03]],
    );
    let rings: Vec<Vec<_>> = rows
        .iter()
        .map(|[t, k]| {
            let p = go(a, *t, less(b, a));
            line.iter()
                .map(|[u, v]| {
                    // The tip lies off the middle.
                    let lean = 0.22 * (1. - k) * t;
                    let [u, v] = [u * k + lean, v * k];
                    let [u, v] = [u * c - v * s, u * s + v * c];
                    [p[0] + w * u, p[1] + d * v, p[2]]
                })
                .collect()
        })
        .collect();
    loft(mat, &rings)
}
/// A thorn that grows out of a bone.
fn thorn(q: Quality, mat: &str, at: Point, dir: Point, r: f64, l: f64) -> String {
    let rows = [[-0.6 * r, r], [0.35 * l, 0.55 * r], [l, 0.06 * r]];
    turned_along(mat, at, dir, &rows, q.pick(4, 5, 7))
}
/// The bones of a back along X.
fn spine(q: Quality, mat: &str, [a, b]: Flat, z: f64, r: f64) -> String {
    let n = ((b - a) / (2.4 * r)).round();
    let step = (b - a) / n;
    let mut rows = vec![[0., 0.5 * r]];
    if q == Quality::Blockout {
        rows.push([b - a, 0.5 * r]);
        return turned_along(mat, [a, 0., z], [1., 0., 0.], &rows, 5);
    }
    let mut s = String::new();
    for i in 0..n as usize {
        let x = i as f64 * step;
        rows.extend([
            [x + 0.14 * step, r],
            [x + 0.5 * step, 0.7 * r],
            [x + 0.86 * step, r],
        ]);
        rows.push([x + step, 0.5 * r]);
        if q == Quality::Hero {
            let at = [a + x + 0.5 * step, 0., z + 0.55 * r];
            s += &thorn(q, mat, at, [0.35, 0., 1.], 0.32 * r, 1.25 * r);
        }
    }
    s + &turned_along(mat, [a, 0., z], [1., 0., 0.], &rows, q.pick(5, 5, 9))
}
fn underworld_long(g: &mut Good, kind: &str) -> String {
    let [w, d, h] = g.size;
    let q = g.q;
    let bench = kind == "Bench";
    let [dark, rock, glow] = roles(g, ["Wood", "Board", "Glow"]);
    let bone = smooth(g, &format!("{kind}Bone"), "Frame");
    let t = if bench { 0.06 } else { 0.085 };
    let gap = if bench { 0.0055 } else { 0.009 };
    let mut s = cracked(q, [&rock, &dark, &glow], [w, d], [h - t, h], gap);
    // Pairs of claws grow out of a spine and carry the top.
    let (r, b) = if bench {
        (0.021, 0.5 * d - 0.045)
    } else {
        (0.036, 0.5 * d - 0.09)
    };
    let top = h - 0.7 * t;
    let low = 0.24 * h;
    let ribs = if bench { [0.36, 0.56] } else { [0.4, 0.64] };
    s += &spine(
        q,
        &bone,
        [-ribs[1] - 2. * r, ribs[1] + 2. * r],
        low,
        1.15 * r,
    );
    for x in ribs {
        for kx in [-1., 1.] {
            for ky in [-1., 1.] {
                let p = |u: f64, v: f64, z: f64| [kx * (x + u), ky * v, z];
                let line = [
                    p(0.05 * h, 0.94 * b, 0.35 * r),
                    p(0.01, 0.62 * b, 0.075 * h),
                    p(0., 0.1 * b, low),
                    p(0., 0.42 * b, 0.47 * h),
                    p(0.01, 0.86 * b, 0.7 * h),
                    p(0.05 * h, b, top),
                ];
                s += &stem(q, &bone, &line, [0.3 * r, 1.12 * r, 0.62 * r], 5);
                if q != Quality::Blockout {
                    if !bench || q == Quality::Hero {
                        let at = p(0., 0.5 * b, 0.5 * h);
                        s += &thorn(q, &bone, at, [0., -0.5 * ky, 1.], 0.45 * r, 2.4 * r);
                    }
                    let at = p(0.01, 0.83 * b, 0.68 * h);
                    s += &thorn(q, &bone, at, [0.3 * kx, ky, -0.25], 0.42 * r, 1.9 * r);
                }
            }
        }
    }
    s
}
fn underworld_chair(g: &mut Good) -> String {
    let q = g.q;
    let fine = q != Quality::Blockout;
    let [dark, rock, glow] = roles(g, ["Wood", "Board", "Glow"]);
    let bone = smooth(g, "ChairBone", "Frame");
    let red = weave(g, "ChairVelvet", "6b1c2e");
    let mut s = moved(
        &cracked(q, [&rock, &dark, &glow], [0.49, 0.47], [0.375, 0.43], 0.004),
        [0., -0.035, 0.],
    );
    s += &moved(&hide(g, &red, [0.38, 0.35], 0.428), [0., -0.05, 0.]);
    for k in [-1., 1.] {
        let m = |line: &[Point]| {
            line.iter()
                .map(|[x, y, z]| [k * x, *y, *z])
                .collect::<Vec<_>>()
        };
        let front = m(&[
            [0.15, -0.16, 0.39],
            [0.215, -0.225, 0.31],
            [0.19, -0.2, 0.13],
            [0.23, -0.26, 0.007],
        ]);
        s += &stem(q, &bone, &front, [0.02, 0.026, 0.006], 5);
        let rear = m(&[
            [0.15, 0.13, 0.39],
            [0.2, 0.19, 0.3],
            [0.175, 0.175, 0.13],
            [0.21, 0.25, 0.007],
        ]);
        s += &stem(q, &bone, &rear, [0.02, 0.026, 0.006], 5);
        // Ribs reach around from the back.
        let arm = m(&[
            [0.15, 0.2, 0.42],
            [0.225, 0.21, 0.53],
            [0.25, 0.16, 0.65],
            [0.225, 0.065, 0.72],
        ]);
        s += &stem(q, &bone, &arm, [0.024, 0.02, 0.003], 5);
        if fine {
            s += &thorn(
                q,
                &bone,
                [k * 0.206, -0.217, 0.27],
                [k * 0.4, -1., 0.35],
                0.011,
                0.045,
            );
            s += &thorn(
                q,
                &bone,
                [k * 0.249, 0.165, 0.642],
                [k * 0.3, 0.5, 1.],
                0.01,
                0.045,
            );
        }
    }
    let shards = [
        ([-0.155, 0.8], 0.105, 0.3),
        ([-0.08, 0.93], 0.11, -0.2),
        ([0.005, 1.05], 0.125, 0.15),
        ([0.09, 0.9], 0.105, -0.35),
        ([0.16, 0.77], 0.1, 0.2),
    ];
    for (i, ([x, z], w, turn)) in shards.into_iter().enumerate() {
        let y = 0.215 + if i % 2 == 0 { 0.012 } else { -0.012 };
        let foot = [0.82 * x, y - 0.015, 0.36];
        let mat = if i % 2 == 0 { &rock } else { &dark };
        s += &shard(q, mat, foot, [1.12 * x, y + 0.03, z], [w, 0.062], turn);
    }
    if fine {
        // Embers in the gaps between the shards.
        let half = [[0.13, 0.44], [0.145, 0.66], [0.07, 0.82], [0.01, 0.86]];
        s += &panel(&glow, &mirrored(&half), [0.224, 0.214], 0., &|x, z, y| {
            [x, y + 0.03 * (z - 0.44), z]
        });
    }
    s
}
fn underworld_bed(g: &mut Good) -> String {
    let q = g.q;
    let fine = q != Quality::Blockout;
    let [dark, rock, glow] = roles(g, ["Wood", "Board", "Glow"]);
    let bone = smooth(g, "BedBone", "Frame");
    // A broken slab with embers below its edge.
    let at = |k: f64| -> Vec<Flat> {
        // The corners of the top turned by a quarter.
        (0..12)
            .map(|i| [-k * 0.5 * CRACKS[i][1], k * CRACKS[i][0]])
            .collect()
    };
    let mut s = tile(q, &rock, &at(1.), [0.25, 0.345], 0.02);
    s += &tile(q, &glow, &at(0.955), [0.225, 0.3], 0.);
    s += &tile(q, &dark, &at(0.97), [0.13, 0.232], 0.);
    for k in [-1., 1.] {
        for (i, y) in [-0.72, -0.28, 0.16, 0.6].into_iter().enumerate() {
            // Ribs rise from the floor, higher towards the head.
            let up = 0.06 * i as f64;
            let line = [
                [k * 0.42, y - 0.05, 0.01],
                [k * 0.46, y - 0.02, 0.1],
                [k * 0.5, y, 0.27],
                [k * 0.55, y + 0.03, 0.42 + 0.5 * up],
                [k * 0.53, y + 0.07, 0.54 + up],
                [k * 0.45, y + 0.1, 0.59 + up],
            ];
            s += &stem(q, &bone, &line, [0.022, 0.03, 0.003], 5);
            if fine {
                let at = [k * 0.55, y + 0.03, 0.42 + 0.5 * up];
                s += &thorn(q, &bone, at, [k, 0.2, 0.55], 0.012, 0.055);
            }
        }
    }
    // Splinters form the head and, lower, the foot.
    let head = [
        [-0.45, 0.66, 0.2],
        [-0.31, 0.8, 0.19],
        [-0.16, 0.9, 0.19],
        [-0.01, 1., 0.2],
        [0.14, 0.87, 0.18],
        [0.29, 0.78, 0.19],
        [0.44, 0.63, 0.2],
    ];
    for (i, [x, z, w]) in head.into_iter().enumerate() {
        let y = 0.985 + if i % 2 == 0 { 0.018 } else { -0.018 };
        let mat = if i % 2 == 0 { &rock } else { &dark };
        let turn = 0.3 * libm::sin(2.6 * i as f64);
        s += &shard(
            q,
            mat,
            [0.97 * x, y - 0.01, 0.],
            [1.06 * x, y + 0.02, z],
            [w, 0.09],
            turn,
        );
    }
    let foot = [
        [-0.38, 0.5, 0.25],
        [-0.2, 0.56, 0.23],
        [-0.01, 0.6, 0.23],
        [0.18, 0.53, 0.23],
        [0.37, 0.49, 0.25],
    ];
    for (i, [x, z, w]) in foot.into_iter().enumerate() {
        let y = -1. + if i % 2 == 0 { -0.012 } else { 0.012 };
        let mat = if i % 2 == 0 { &rock } else { &dark };
        s += &shard(
            q,
            mat,
            [x, y, 0.],
            [1.05 * x, y - 0.015, z],
            [w, 0.075],
            0.25 * libm::sin(3.1 * i as f64),
        );
    }
    if fine {
        let half = [[0.43, 0.36], [0.42, 0.53], [0.2, 0.71], [0.02, 0.79]];
        s += &panel(&glow, &mirrored(&half), [0.992, 0.978], 0., &|x, z, y| {
            [x, y, z]
        });
    }
    let red = weave(g, "BedBlanket", "6b1c2e");
    let black = weave(g, "BedStripe", "2d1a26");
    let sheet = weave(g, "BedSheet", "77707c");
    let bands = [(0.08, &black), (0.86, &red), (1., &black)];
    s += &Bedding {
        half: 0.44,
        y: [-0.95, 0.95],
        z: [0.33, 0.5],
        soft: 0.065,
        over: 0.5,
        foot: -0.945,
        fold: 0.36,
        tucked: true,
        drop: 0.1,
        thick: 0.015,
        wave: [0.02, 0.13],
        creases: (24, 0.021),
        back: 0.16,
        bands: bands.map(|(f, m)| (f, m.clone())).to_vec(),
        lining: black.clone(),
        sheet: sheet.clone(),
        ragged: 0.075,
        ..Default::default()
    }
    .draw(g);
    s + &Pillow {
        at: [0., 0.7, 0.495],
        size: [0.68, 0.4, 0.16],
        tilt: 22.,
        yaw: 4.,
        dent: 0.2,
        waist: 0.1,
    }
    .draw(q, &sheet, Some(&black))
}
