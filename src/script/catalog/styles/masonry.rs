//! Shared parts for the outside of stone buildings: walls drawn as seen from
//! outdoors, roofs that close against higher neighbours, chimneys.
use super::openings::Drawn;
use super::*;

pub(super) type P2 = [f64; 2];

/// Lines drawn like a wall of a room, X to the right and -Y towards the
/// viewer, in the frame of a hook for the outside. They start at `x0` of a
/// span `l` long, and Y = 0 comes to lie `out` metres before the wall.
pub(super) fn outwards(text: &str, l: f64, x0: f64, out: f64) -> String {
    moved(text, false, &|[x, y, z]| [l - x0 - x, out - y, z])
}
/// Lines with every point moved. `swap` turns boxes by a quarter.
fn moved(text: &str, swap: bool, to: &dyn Fn([f64; 3]) -> [f64; 3]) -> String {
    let turn = |p: &str| -> Option<String> {
        let v: Vec<f64> = p.split(',').map_while(|v| v.parse().ok()).collect();
        (v.len() >= 3).then(|| {
            let mut s = show(to([v[0], v[1], v[2]]));
            for more in &v[3..] {
                s += &format!(",{more}");
            }
            s
        })
    };
    let mut s = String::new();
    for line in text.lines() {
        let kind = line.split_ascii_whitespace().next().unwrap_or("");
        // Sizes follow the only point of these.
        let one = ["box", "orb"].contains(&kind);
        let mut points = usize::from(kind == "spray");
        let one = one || kind == "spray";
        for (i, word) in line.split_ascii_whitespace().enumerate() {
            s += if i == 0 { "  " } else { " " };
            if let Some(p) = word.strip_prefix("at=").and_then(&turn) {
                s += "at=";
                s += &p;
                continue;
            }
            let done = one && points > 0 || word.contains('=');
            let parts: Option<Vec<_>> = word.split('|').map(turn).collect();
            match parts.filter(|_| i > 1 && !done) {
                Some(p) => {
                    points += 1;
                    s += &p.join("|");
                }
                None if one && swap && i == 3 => {
                    let mut size: Vec<_> = word.split(',').collect();
                    size.swap(0, 1);
                    s += &size.join(",");
                }
                None => s += word,
            }
        }
        s.push('\n');
    }
    s
}
/// The view from outside mirrors where an opening lies.
pub(super) fn seen(l: f64, hole: Option<Hole>) -> Option<Hole> {
    hole.map(|o| Hole {
        mid: l - o.mid,
        ..o
    })
}

/// `range` without the parts that `taken` covers.
pub(super) fn left(range: P2, taken: impl Iterator<Item = P2>) -> Vec<P2> {
    let mut all = vec![range];
    for [a, b] in taken {
        all = all
            .into_iter()
            .flat_map(|[c, d]| [[c, d.min(a)], [c.max(b), d]])
            .filter(|[c, d]| d - c > 0.05)
            .collect();
    }
    all
}

/// A plane over the ground: x, y and constant.
pub(super) type Plane = [f64; 3];
pub(super) fn level(p: Plane, [x, y]: P2) -> f64 {
    p[0] * x + p[1] * y + p[2]
}
fn clip(poly: &[P2], keep: impl Fn(P2) -> f64) -> Vec<P2> {
    let mut out: Vec<P2> = vec![];
    for (i, a) in poly.iter().enumerate() {
        let b = poly[(i + 1) % poly.len()];
        // A corner on the line is no crossing, or rounding adds flat corners.
        let exact = |v: f64| if v.abs() < 1e-9 { 0. } else { v };
        let (p, q) = (exact(keep(*a)), exact(keep(b)));
        if p >= 0. {
            out.push(*a);
        }
        if p * q < 0. {
            let t = p / (p - q);
            out.push([a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]);
        }
    }
    // Text has four decimals.
    out.dedup_by(|a, b| (a[0] - b[0]).hypot(a[1] - b[1]) < 5e-4);
    while out.len() > 2 && {
        let (a, b) = (out[0], out[out.len() - 1]);
        (a[0] - b[0]).hypot(a[1] - b[1]) < 5e-4
    } {
        out.pop();
    }
    out
}
fn area(poly: &[P2]) -> f64 {
    let n = poly.len();
    let sum: f64 = (0..n)
        .map(|i| {
            let ([a, b], [c, d]) = (poly[i], poly[(i + 1) % n]);
            a * d - b * c
        })
        .sum();
    0.5 * sum.abs()
}

/// A roof over a rectangle. Every side either carries a slope or ends upright.
pub(super) struct Roof {
    /// x0, x1, y0, y1 where the slopes meet `base`.
    pub rect: [f64; 4],
    pub base: f64,
    pub pitch: f64,
    /// Front, right, back and left as in a hall: the roof slopes to this side.
    pub slopes: [bool; 4],
    /// How far the roof reaches over each side.
    pub over: [f64; 4],
}
impl Roof {
    fn plane(&self, side: usize) -> Plane {
        let ([a, b, c, d], k) = (self.rect, self.pitch);
        match side {
            0 => [0., k, self.base - k * c],
            1 => [-k, 0., self.base + k * b],
            2 => [0., -k, self.base + k * d],
            _ => [k, 0., self.base - k * a],
        }
    }
    fn planes(&self) -> Vec<(usize, Plane)> {
        (0..4)
            .filter(|s| self.slopes[*s])
            .map(|s| (s, self.plane(s)))
            .collect()
    }
    /// Lower side of the roof over a point.
    pub fn at(&self, p: P2) -> f64 {
        let all = self.planes();
        all.iter()
            .map(|(_, q)| level(*q, p))
            .fold(f64::INFINITY, f64::min)
    }
    /// The surface of each slope from above.
    pub fn faces(&self) -> Vec<(Plane, Vec<P2>)> {
        let ([a, b, c, d], [e, f, g, h]) = (self.rect, self.over);
        let whole = [
            [a - h, c - e],
            [b + f, c - e],
            [b + f, d + g],
            [a - h, d + g],
        ];
        let all = self.planes();
        all.iter()
            .map(|(s, p)| {
                let mut poly = whole.to_vec();
                for (_, q) in all.iter().filter(|(t, _)| t != s) {
                    poly = clip(&poly, |at| level(*q, at) - level(*p, at) + 1e-9);
                }
                (*p, poly)
            })
            .filter(|(_, poly)| poly.len() > 2 && area(poly) > 1e-3)
            .collect()
    }
    /// The highest line or point.
    pub fn ridge(&self) -> Vec<[f64; 3]> {
        let mut top: Vec<[f64; 3]> = vec![];
        let faces = self.faces();
        for ([x, y], z) in faces
            .iter()
            .flat_map(|(p, poly)| poly.iter().map(|at| (*at, level(*p, *at))))
        {
            let high = top.first().map_or(f64::MIN, |t| t[2]);
            if z > high + 1e-4 {
                top.clear();
            }
            if z > high - 1e-4 && !top.iter().any(|t| (t[0] - x).hypot(t[1] - y) < 1e-3) {
                top.push([x, y, z]);
            }
        }
        top
    }
    pub fn top(&self) -> f64 {
        self.ridge().first().map_or(self.base, |p| p[2])
    }
    /// Rows of tiles with a shadow line below each, on boards.
    pub fn tiles(&self, tile: &str, board: &str, row: f64, lift: f64) -> String {
        let mut s = String::new();
        let steep = (1. + self.pitch * self.pitch).sqrt();
        let step = row / steep;
        let ring = |poly: &[P2], z: &dyn Fn(P2) -> f64| -> Vec<[f64; 3]> {
            poly.iter().map(|p| [p[0], p[1], z(*p)]).collect()
        };
        for (p, poly) in self.faces() {
            // Horizontal way up the slope.
            let up = |at: P2| (level(p, at) - self.base) / self.pitch;
            let ends = poly
                .iter()
                .map(|at| up(*at))
                .fold((f64::MAX, f64::MIN), |a, v| (a.0.min(v), a.1.max(v)));
            s += &loft(
                board,
                &[
                    ring(&poly, &|at| level(p, at) + 0.004),
                    ring(&poly, &|at| level(p, at) + 0.06),
                ],
            );
            let n = ((ends.1 - ends.0) / step).ceil().clamp(1., 80.);
            let step = (ends.1 - ends.0) / n;
            for i in 0..n as usize {
                let [a, b] = [i, i + 1].map(|i| ends.0 + step * i as f64);
                let strip = clip(&clip(&poly, |at| up(at) - a), |at| b - up(at));
                if strip.len() < 3 || area(&strip) < 2e-3 {
                    continue;
                }
                let high = |at: P2| level(p, at) + 0.075 + lift * (b - up(at)) / step;
                s += &loft(
                    tile,
                    &[ring(&strip, &|at| level(p, at) + 0.05), ring(&strip, &high)],
                );
            }
        }
        s
    }
    /// Round caps on the ridge and the hips.
    pub fn caps(&self, mat: &str, r: f64) -> String {
        let all = self.faces();
        let mut s = String::new();
        for (i, (p, poly)) in all.iter().enumerate() {
            for (k, a) in poly.iter().enumerate() {
                let b = poly[(k + 1) % poly.len()];
                let meets = |q: &Plane| {
                    [*a, b]
                        .iter()
                        .all(|at| (level(*p, *at) - level(*q, *at)).abs() < 1e-5)
                };
                if all[i + 1..].iter().any(|(q, _)| meets(q)) {
                    let at = |[x, y]: P2| show([x, y, level(*p, [x, y]) + 0.07]);
                    let r = neat(r);
                    s += &format!(
                        "  tube {mat} {},{r} {},{r} steps=1 sides=8\n",
                        at(*a),
                        at(b)
                    );
                }
            }
        }
        s
    }
    /// The outline of an upright side from `low` up to the roof, along X or Y.
    pub fn upright(&self, side: usize, low: f64) -> Vec<P2> {
        let [a, b, c, d] = self.rect;
        let (from, to) = if side % 2 == 0 { (a, b) } else { (c, d) };
        let at = |v: f64| match side {
            0 => [v, c],
            1 => [b, v],
            2 => [v, d],
            _ => [a, v],
        };
        let mut marks = vec![from, to];
        let all = self.planes();
        for (i, (_, p)) in all.iter().enumerate() {
            for (_, q) in &all[i + 1..] {
                let gap = |v: f64| level(*p, at(v)) - level(*q, at(v));
                let (g, h) = (gap(from), gap(to));
                if g * h < 0. {
                    marks.push(from + (to - from) * g / (g - h));
                }
            }
        }
        marks.sort_by(f64::total_cmp);
        let mut line = vec![[from, low], [to, low]];
        for v in marks.into_iter().rev() {
            let z = self.at(at(v)) + 0.03;
            if z > low + 1e-3 {
                line.push([v, z]);
            }
        }
        // Points between two others on one line would give flat faces.
        let mut i = 0;
        while line.len() > 3 && i < line.len() {
            let n = line.len();
            let [p, q, r] = [line[(i + n - 1) % n], line[i], line[(i + 1) % n]];
            if area(&[p, q, r]) < 1e-4 {
                line.remove(i);
            } else {
                i += 1;
            }
        }
        line
    }
}

/// Field stones between `z[0]` and `z[1]`, as seen from the front: X from 0 to
/// `l`, the faces near Y = 0, the mortar at `relief`. Rows run on from one
/// piece of wall to the next. They stay where every one of `edges` is positive,
/// as a plane over X and Z.
pub(super) struct Rubble<'a> {
    pub mats: &'a [&'a str],
    pub row: f64,
    pub long: f64,
    pub relief: f64,
}
impl Kit<'_> {
    pub(super) fn rubble(
        &mut self,
        c: &Rubble<'_>,
        l: f64,
        z: P2,
        hole: Option<(Hole, f64)>,
        edges: &[Plane],
    ) -> String {
        let n = ((z[1] - z[0]) / c.row).round().clamp(1., 80.) as usize;
        let step = (z[1] - z[0]) / n as f64;
        let across = (l / c.long).round().clamp(1., 80.) as usize;
        let block = l / across as f64;
        let line = |k: usize, x: f64| {
            let calm = (x.min(l - x) / 0.4).clamp(0., 1.);
            let wave = libm::sin(2.3 * k as f64 + 4.1 * x) + libm::sin(1.7 * k as f64 - 2.6 * x);
            let bend = if k == 0 || k == n {
                0.
            } else {
                0.11 * step * wave * calm
            };
            z[0] + step * k as f64 + bend
        };
        let gap = 0.5 * (0.07 * step).clamp(0.012, 0.03);
        let deep = c.relief + 0.012;
        let mut s = String::new();
        for k in 0..n {
            let odd = k % 2 == 1;
            let mut cuts = vec![0.];
            let first = if odd { 0.5 } else { 1. };
            for i in 0..across {
                let x = (i as f64 + first) * block;
                if x < l - 0.2 * block {
                    cuts.push(x + self.rng.between(-0.24, 0.24) * block);
                }
            }
            cuts.push(l);
            // The opening takes its widest reach within the row.
            let gate = hole.and_then(|(o, off)| {
                let reach = (0..=4)
                    .map(|i| o.reach(z[0] + step * (k as f64 + i as f64 / 4.), off))
                    .fold(0., f64::max);
                (reach > 0.).then_some([o.mid - reach, o.mid + reach])
            });
            for (i, w) in cuts.windows(2).enumerate() {
                // Both halves of a stone that runs on look the same.
                let ends = [odd && i == 0, odd && i + 2 == cuts.len()];
                let shared = ends[0] || ends[1];
                let pick = self.rng.unit();
                let mat = if shared {
                    c.mats[(k / 2) % c.mats.len()]
                } else {
                    c.mats[(pick * c.mats.len() as f64) as usize % c.mats.len()]
                };
                let front = c.relief * self.rng.between(0., 0.5);
                let front = if shared { 0.25 * c.relief } else { front };
                let parts = match gate {
                    Some([a, b]) if a < w[1] && w[0] < b => {
                        vec![([w[0], a], [ends[0], false]), ([b, w[1]], [false, ends[1]])]
                    }
                    _ => vec![([w[0], w[1]], ends)],
                };
                for ([a, b], flush) in parts {
                    if b - a < 0.09 {
                        continue;
                    }
                    let (p, q) = (
                        if flush[0] { a } else { a + gap },
                        if flush[1] { b } else { b - gap },
                    );
                    let tall = line(k + 1, 0.5 * (a + b)) - line(k, 0.5 * (a + b));
                    let cut = 0.22 * (q - p).min(tall);
                    let at = |x: f64, t: f64| {
                        let (u, v) = (line(k, x) + gap, line(k + 1, x) - gap);
                        [x, u + t * (v - u)]
                    };
                    // Blunt corners, but none where the stone runs on.
                    let t = 0.24;
                    let mut poly = if flush[0] {
                        vec![at(p, 0.)]
                    } else {
                        vec![at(p, t), at(p + cut, 0.)]
                    };
                    poly.extend(if flush[1] {
                        vec![at(q, 0.), at(q, 1.)]
                    } else {
                        vec![at(q - cut, 0.), at(q, t), at(q, 1. - t), at(q - cut, 1.)]
                    });
                    poly.extend(if flush[0] {
                        vec![at(p, 1.)]
                    } else {
                        vec![at(p + cut, 1.), at(p, 1. - t)]
                    });
                    for e in edges {
                        poly = clip(&poly, |at| level(*e, at));
                    }
                    poly.dedup_by(|a, b| (a[0] - b[0]).hypot(a[1] - b[1]) < 0.012);
                    let ends = |i: usize| {
                        let all = poly.iter().map(|p| p[i]);
                        all.fold([f64::MAX, f64::MIN], |r, v| [r[0].min(v), r[1].max(v)])
                    };
                    let [[x0, x1], [z0, z1]] = [ends(0), ends(1)];
                    if poly.len() < 3
                        || x1 - x0 < 0.08
                        || z1 - z0 < 0.08
                        || area(&poly) < 0.3 * (x1 - x0) * (z1 - z0)
                    {
                        continue;
                    }
                    let ring = |y: f64, inset: f64| -> Vec<[f64; 3]> {
                        let e = inset.min(0.3 * (x1 - x0)).min(0.3 * (z1 - z0));
                        let to = |v: f64, [a, b]: P2, [c, d]: P2| c + (v - a) / (b - a) * (d - c);
                        let xs = [
                            if flush[0] { x0 } else { x0 + e },
                            if flush[1] { x1 } else { x1 - e },
                        ];
                        poly.iter()
                            .map(|[x, z]| {
                                [to(*x, [x0, x1], xs), y, to(*z, [z0, z1], [z0 + e, z1 - e])]
                            })
                            .collect()
                    };
                    let inset = 0.45 * c.relief.min(0.2 * step);
                    let hero = self.q == Quality::Hero;
                    let mut rings = vec![ring(deep, 0.)];
                    if hero {
                        rings.push(ring(front + 0.35 * (deep - front), 0.25 * inset));
                    }
                    rings.push(ring(front, inset));
                    s += &loft(mat, &rings);
                }
            }
        }
        s
    }
    /// Dressed stones that clasp an outer corner, long and short by turns.
    /// The walls lie towards -X and -Y.
    pub(super) fn quoins(&mut self, mat: &str, z: P2, tall: f64, long: f64, out: f64) -> Drawn {
        let n = ((z[1] - z[0]) / tall).round().clamp(1., 60.) as usize;
        let step = (z[1] - z[0]) / n as f64;
        let mut s = String::new();
        for k in 0..n {
            let [a, b] = if k % 2 == 0 { [1., 0.62] } else { [0.62, 1.] };
            let p = out * self.rng.between(0.85, 1.1);
            let low = z[0] + step * k as f64 + if k == 0 { 0. } else { 0.012 };
            let high = z[0] + step * (k + 1) as f64;
            // Slightly rounded edges catch the light.
            let c = (0.12 * step).min(0.05);
            let d = 0.1;
            let main = |z: f64, i: f64| {
                let (x, e) = (-a * long + i, p - i);
                vec![
                    [x, -d, z],
                    [e, -d, z],
                    [e, e - c, z],
                    [e - c, e, z],
                    [x, e, z],
                ]
            };
            let wing = |z: f64, i: f64| {
                let (y, e) = (-b * long + i, p - i);
                vec![[-d, y, z], [e, y, z], [e, -d, z], [-d, -d, z]]
            };
            let steps = [(low, c), (low + c, 0.), (high - c, 0.), (high, c)];
            s += &loft(mat, &steps.map(|(z, i)| main(z, i)));
            s += &loft(mat, &steps.map(|(z, i)| wing(z, i)));
        }
        Drawn {
            solid: String::new(),
            trim: s,
        }
    }
    /// A stack of dressed stones with a cap and pots, from `low` to `high`.
    pub(super) fn chimney(&self, mats: [&str; 3], [x, y]: P2, z: P2, size: P2) -> String {
        let [wall, trim, pot] = mats;
        let [a, b] = size.map(|v| 0.5 * v);
        let ring = |z: f64, g: f64| {
            block(
                trim,
                [x - a - g, y - b - g, z],
                [x + a + g, y + b + g, z + 0.12],
            )
        };
        let mut s = block(wall, [x - a, y - b, z[0]], [x + a, y + b, z[1]]);
        s += &ring(z[1] - 0.45, 0.05);
        s += &ring(z[1] - 0.06, 0.11);
        s += &ring(z[1] + 0.055, 0.06);
        let n = if a.max(b) > 0.4 { 2 } else { 1 };
        for i in 0..n {
            let k = (i as f64 + 0.5) / n as f64 - 0.5;
            let at = if a > b {
                [x + 2. * a * k, y, z[1] + 0.17]
            } else {
                [x, y + 2. * b * k, z[1] + 0.17]
            };
            let r = 0.62 * a.min(b).min(0.24);
            s += &lathe(
                pot,
                at,
                &[
                    [0.02, 0.],
                    [r, 0.],
                    [0.8 * r, 0.3],
                    [0.95 * r, 0.32],
                    [0.95 * r, 0.38],
                    [0.02, 0.38],
                ],
                self.q.pick(8, 12, 18),
            );
        }
        s
    }
}

/// Outer walls of a hall by side, seen from above: metres along a wall as in
/// the plan of the building, then outwards.
pub(super) struct Sides {
    /// Inner half of the depth, where X of a side wall starts.
    pub half: f64,
    pub out: f64,
    /// Walls at the near and the far end.
    pub caps: P2,
}
impl Sides {
    pub fn rect(&self) -> [f64; 4] {
        let [a, b] = self.caps.map(|c| self.half + c);
        [-self.out, self.out, -a, b]
    }
    pub fn range(&self, side: usize) -> P2 {
        let l = 2. * self.half;
        match side {
            1 => [-self.caps[1], l + self.caps[0]],
            3 => [-self.caps[0], l + self.caps[1]],
            _ => [0., 2. * self.out],
        }
    }
    pub fn at(&self, side: usize, s: f64, y: f64, z: f64) -> [f64; 3] {
        let [a, b, c, d] = self.rect();
        match side {
            0 => [b - s, c - y, z],
            1 => [b + y, self.half - s, z],
            2 => [a + s, d + y, z],
            _ => [a - y, s - self.half, z],
        }
    }
    pub fn block(&self, mat: &str, side: usize, s: P2, y: P2, z: P2) -> String {
        let [p, q] = [0, 1].map(|i| self.at(side, s[i], y[i], z[i]));
        let ends = |f: fn(f64, f64) -> f64| std::array::from_fn(|i| f(p[i], q[i]));
        block(mat, ends(f64::min), ends(f64::max))
    }
    /// A closed outline of Y and Z, drawn along the wall.
    pub fn bar(&self, mat: &str, side: usize, s: P2, outline: &[P2]) -> String {
        let ring = |s: f64| {
            outline
                .iter()
                .map(|[y, z]| self.at(side, s, *y, *z))
                .collect()
        };
        loft(mat, &[ring(s[0]), ring(s[1])])
    }
    /// Lines drawn as seen from outside, beginning at `from` on the right.
    pub fn lay(&self, text: &str, side: usize, [from, to]: P2, out: f64) -> String {
        let l = to - from;
        let place = |[x, y, z]: [f64; 3]| self.at(side, from + l - x, out - y, z);
        moved(text, side % 2 == 1, &place)
    }
    /// The part of a wall that a rectangle reaches, if it stands there.
    pub fn touch(&self, side: usize, [a, b, c, d]: [f64; 4]) -> Option<P2> {
        let [e, f, g, h] = self.rect();
        let (gap, range) = match side {
            0 => (c - g, [f - b, f - a]),
            1 => (f - b, [self.half - d, self.half - c]),
            2 => (h - d, [a - e, b - e]),
            _ => (a - e, [c + self.half, d + self.half]),
        };
        (gap < 0.3).then_some(range)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slopes_cover_the_whole_roof_once() {
        for bits in 0..16 {
            let slopes = std::array::from_fn(|i| bits >> i & 1 == 1);
            if !slopes.contains(&true) {
                continue;
            }
            let roof = Roof {
                rect: [-3., 4., -5., 6.],
                base: 3.,
                pitch: 0.9,
                slopes,
                over: [0.3, 0.2, 0., 0.4],
            };
            let faces = roof.faces();
            let sum: f64 = faces.iter().map(|(_, poly)| area(poly).abs()).sum();
            assert!((sum - 7.6 * 11.3).abs() < 1e-3, "{slopes:?} {sum}");
            for (plane, poly) in &faces {
                for p in poly {
                    assert!((level(*plane, *p) - roof.at(*p)).abs() < 1e-6);
                }
            }
        }
    }
}
