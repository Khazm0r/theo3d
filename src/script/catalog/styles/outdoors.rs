//! Shared parts for the outside of a building: roofs along any outline, their
//! shingles, and shapes for indoors turned to face the open. The hooks of a
//! style use them, see the top of `styles`.
use super::openings::Span;
use super::*;

/// Shapes that face -Y in front of a wall of this length, turned to face +Y.
/// `y` and `z` move them. The lines may come from `moved`, but have no `rot=`.
pub(super) fn turned(text: &str, length: f64, y: f64, z: f64) -> String {
    let numbers = |list: &str| -> [f64; 3] {
        let mut list = list.split(',').map(|n| n.parse().unwrap_or(0.));
        std::array::from_fn(|_| list.next().unwrap_or(0.))
    };
    text.lines()
        .map(|l| {
            let (l, [u, v, w]) = match l.split_once(" at=") {
                Some((l, at)) => (l, numbers(at)),
                None => (l, [0.; 3]),
            };
            let at = show([length - u, y - v, z + w]);
            // Copies go the other way too.
            let Some((shape, by)) = l.split_once(" by=") else {
                return format!("{l} rot=0,0,180 at={at}\n");
            };
            let [u, v, w] = numbers(by);
            format!("{shape} by={} rot=0,0,180 at={at}\n", show([-u, -v, w]))
        })
        .collect()
}
/// Shapes moved without a turn.
pub(super) fn moved(text: &str, by: [f64; 3]) -> String {
    let at = show(by);
    text.lines().map(|l| format!("{l} at={at}\n")).collect()
}
/// An opening seen from the other side of a wall, or moved with it.
pub(super) fn beyond(o: Hole, length: f64) -> Hole {
    Hole {
        mid: length - o.mid,
        ..o
    }
}
pub(super) fn lifted(o: Hole, z: f64) -> Hole {
    Hole {
        sill: o.sill + z,
        spring: o.spring + z,
        ..o
    }
}

/// A box between two corners, or nothing where no room is left for it.
pub(super) fn part(mat: &str, a: [f64; 3], b: [f64; 3]) -> String {
    if (0..3).any(|i| b[i] - a[i] < 0.004) {
        return String::new();
    }
    block(mat, a, b)
}

/// One slope of a roof in section: distance from the middle and height, from
/// the edge of the eaves over the wall up to the ridge.
pub(super) struct Slope {
    line: Vec<[f64; 2]>,
    /// The way along the line. It is 0 above the outer face of the wall.
    way: Vec<f64>,
}
impl Slope {
    /// `wall` counts the points before the one above the wall.
    pub fn new(line: Vec<[f64; 2]>, wall: usize) -> Self {
        let mut way = vec![0.];
        for p in line.windows(2) {
            let [x, z] = [p[1][0] - p[0][0], p[1][1] - p[0][1]];
            way.push(way[way.len() - 1] + (x * x + z * z).sqrt());
        }
        let zero = way[wall];
        way.iter_mut().for_each(|w| *w -= zero);
        Self { line, way }
    }
    /// From the edge of the eaves, below 0, to the ridge.
    pub fn ends(&self) -> [f64; 2] {
        [self.way[0], self.way[self.way.len() - 1]]
    }
    pub fn ridge(&self) -> f64 {
        self.line[self.line.len() - 1][1]
    }
    /// The bends between two places, with both of them.
    pub fn steps(&self, [a, b]: [f64; 2]) -> Vec<f64> {
        let mut list = vec![a];
        list.extend(self.way.iter().filter(|w| a + 1e-4 < **w && **w < b - 1e-4));
        list.push(b);
        list
    }
    /// The point after `s` metres, `out` metres above the surface.
    pub fn at(&self, s: f64, out: f64) -> [f64; 2] {
        let last = self.line.len() - 1;
        let i = self.way.iter().rposition(|w| *w <= s + 1e-9).unwrap_or(0);
        let i = i.min(last - 1);
        let (p, q) = (self.line[i], self.line[i + 1]);
        let l = self.way[i + 1] - self.way[i];
        let t = (s - self.way[i]) / l;
        let [dx, dz] = [(q[0] - p[0]) / l, (q[1] - p[1]) / l];
        // The ridge lies towards smaller x, so this normal looks up.
        [
            p[0] + t * (q[0] - p[0]) + out * dz,
            p[1] + t * (q[1] - p[1]) - out * dx,
        ]
    }
    /// Height of the surface at a distance from the middle.
    pub fn height(&self, x: f64) -> f64 {
        let i = self.line.windows(2).position(|p| x >= p[1][0]);
        let i = i.unwrap_or(self.line.len() - 2);
        let (p, q) = (self.line[i], self.line[i + 1]);
        p[1] + (x - p[0]) / (q[0] - p[0]) * (q[1] - p[1])
    }
    /// How far behind its wall the surface reaches this height.
    pub fn depth(&self, z: f64) -> f64 {
        let wall = self.at(0., 0.)[0];
        let i = self.line.windows(2).position(|p| z <= p[1][1]);
        let Some(i) = i else { return wall };
        let (p, q) = (self.line[i], self.line[i + 1]);
        let x = p[0] + (z - p[1]) / (q[1] - p[1]) * (q[0] - p[0]);
        (wall - x).max(0.)
    }
}
/// The wall below both slopes from `low` upwards, around the middle `mid`.
pub(super) fn below(mat: &str, slope: &Slope, mid: f64, low: f64, y: [f64; 2]) -> String {
    let ring = |x: f64, z: f64| {
        vec![
            [mid - x, y[0], z],
            [mid + x, y[0], z],
            [mid + x, y[1], z],
            [mid - x, y[1], z],
        ]
    };
    let mut rings = vec![ring(slope.at(0., 0.)[0], low)];
    for w in slope.steps([0., slope.ends()[1]]) {
        let [x, z] = slope.at(w, 0.);
        rings.push(ring(x.max(0.006), z - 0.03));
    }
    loft(mat, &rings)
}
/// Where a roof ends before and behind a bay: a share of the way up gives the
/// first and last place along the ridge.
pub(super) type Ends<'a> = &'a dyn Fn(f64) -> [f64; 2];
/// A point of a roof: along the ridge, up the slope and above the surface.
pub(super) type Place<'a> = &'a dyn Fn(f64, f64, f64) -> [f64; 3];

/// The ends of one bay of a roof with this slope. Over a free end wall it
/// hangs out by `verge`, beside a roof of `other` slope it runs into that.
pub(super) fn ends<'a>(
    s: &'a Span,
    slope: &'a Slope,
    others: &'a [Option<Slope>; 2],
    verge: f64,
) -> impl Fn(f64) -> [f64; 2] + 'a {
    let out = [0, 1].map(|k| {
        if s.reach[k] == 0. {
            0.
        } else {
            s.reach[k].min(s.thick + verge)
        }
    });
    move |w: f64| {
        let far = |k: usize| match &others[k] {
            Some(o) => {
                let z = slope.at(w, 0.)[1];
                // A little below the other surface, so that no gap is left.
                let deep = o.depth(z);
                out[k].min(s.thick) + if deep > 0. { deep + 0.12 } else { 0. }
            }
            None => out[k],
        };
        [-far(0), s.length + far(1)]
    }
}
/// Boards of even thickness below the shingles, from `s[0]` up to the ridge.
pub(super) fn sheath(
    mat: &str,
    steps: &[f64],
    [low, high]: [f64; 2],
    place: Place<'_>,
    ends: Ends<'_>,
) -> String {
    let rings: Vec<_> = steps
        .iter()
        .map(|&w| {
            let [a, b] = ends(w);
            vec![
                place(a, w, low),
                place(b, w, low),
                place(b, w, high),
                place(a, w, high),
            ]
        })
        .collect();
    loft(mat, &rings)
}
/// Rows of wooden shingles or slates.
pub(super) struct Shingles<'a> {
    pub mats: &'a [&'a str],
    /// The part of each one that stays visible, its width and thickness.
    pub tall: f64,
    pub wide: f64,
    pub thick: f64,
    /// How uneven the lower edges are, as a share of `tall`.
    pub loose: f64,
    /// The outline of a lower edge: how far it is cut back at places from 0
    /// to 1 across, as a share of `tall`. Both ends come first and last.
    pub edge: &'a [[f64; 2]],
}
/// A straight lower edge.
pub(super) const STRAIGHT: &[[f64; 2]] = &[[0., 0.], [1., 0.]];
impl Kit<'_> {
    /// Shingles on a slope over the way `[from, to]`. Whole rows fit in. The
    /// roof has to be straight along its ridge.
    pub(super) fn shingles(
        &mut self,
        c: &Shingles<'_>,
        length: f64,
        [from, to]: [f64; 2],
        place: Place<'_>,
        ends: Ends<'_>,
    ) -> String {
        let rows = ((to - from) / c.tall).round().max(1.);
        let tall = (to - from) / rows;
        let n = (length / c.wide).round().max(1.);
        let wide = length / n;
        let mut s = String::new();
        for k in 0..rows as usize {
            let low = from + k as f64 * tall;
            let high = (low + 1.35 * tall).min(to);
            let [a, b] = ends(low + 0.5 * tall);
            let shift = if k % 2 == 0 { 0. } else { 0.5 };
            let first = (a / wide - shift).floor() as i64;
            let last = (b / wide - shift).ceil() as i64;
            // The places a group further on lie a straight step away unless
            // the end of the row is slanted or a shingle is cut there.
            let [c0, c1] = ends(high);
            let level = (a - c0).abs() + (b - c1).abs() < 1e-6;
            for i in first..last {
                let whole = |i: i64| {
                    let x = (i as f64 + shift) * wide;
                    level && x > a + 0.2 * wide && x + 1.2 * wide < b
                };
                let mut copies = 1;
                if whole(i) {
                    if whole(i - GROUP) {
                        continue;
                    }
                    copies += (1..).take_while(|k| whole(i + k * GROUP)).count();
                }
                let x = |i: i64| {
                    let loose = 0.13 * wide * wave(k, i.rem_euclid(GROUP));
                    ((i as f64 + shift) * wide + loose).clamp(a, b)
                };
                let [x, y] = [x(i) + 0.004, x(i + 1) - 0.004];
                if y - x < 0.02 {
                    continue;
                }
                let mat = c.mats[(self.rng.unit() * c.mats.len() as f64) as usize % c.mats.len()];
                let edge = low - c.loose * tall * self.rng.unit();
                let thick = c.thick * self.rng.between(0.8, 1.25);
                // One that is cut narrow would end in a needle, and a long tip
                // would twist on a hollow roof.
                let mut tip = tall.min(0.45) * ((y - x) / (0.6 * wide)).min(1.);
                let most = c.edge.iter().fold(0_f64, |m, e| m.max(e[1]));
                for _ in 0..8 {
                    if most == 0.
                        || lies_flat(&|w, d| place(x, w, d), [edge, high], most * tip, thick)
                    {
                        break;
                    }
                    tip *= 0.7;
                }
                let rings: Vec<_> = c
                    .edge
                    .iter()
                    .map(|[u, cut]| {
                        let (at, edge) = (x + u * (y - x), edge + cut * tip);
                        vec![
                            place(at, edge, 0.002),
                            place(at, high, 0.002),
                            place(at, edge, thick),
                        ]
                    })
                    .collect();
                s += &loft(mat, &rings);
                if copies > 1 {
                    let [p, q] = [0., GROUP as f64 * wide].map(|d| place(x + d, low, 0.));
                    let by = std::array::from_fn(|k| q[k] - p[k]);
                    s.truncate(s.len() - 1);
                    s += &format!(" repeat={copies} by={}\n", show(by));
                }
            }
        }
        s
    }
}
/// Whether the upper side of a shingle, cut back at its sides, stays above the
/// straight underside of its tip.
fn lies_flat(
    at: &dyn Fn(f64, f64) -> [f64; 3],
    [edge, high]: [f64; 2],
    cut: f64,
    thick: f64,
) -> bool {
    let [top, tip, low, up] = [
        at(high, 0.002),
        at(edge, 0.002),
        at(edge + cut, 0.002),
        at(edge + cut, thick),
    ];
    let sub = |a: [f64; 3], b: [f64; 3]| -> [f64; 3] { std::array::from_fn(|k| a[k] - b[k]) };
    let dot = |a: [f64; 3], b: [f64; 3]| -> f64 { (0..3).map(|k| a[k] * b[k]).sum() };
    let (n, side, long) = (sub(up, low), sub(up, top), sub(tip, top));
    let t = (dot(side, side) / dot(long, long).max(1e-9)).sqrt();
    dot(side, n) - t * dot(long, n) > 0.35 * dot(n, n)
}
/// After so many shingles a row begins again, which keeps the text short.
const GROUP: i64 = 4;
/// A number from -1 to 1 for every joint of a group.
fn wave(row: usize, i: i64) -> f64 {
    libm::sin((row as f64 * 2.4 + 1.7) * i as f64)
}
