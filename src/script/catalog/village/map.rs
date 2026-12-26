//! The ground below a village: heights, water, edges and what already stands.
use super::super::plots::Land;
use super::*;

pub(super) type Flat = [f64; 2];

pub(super) fn add(a: Flat, k: f64, d: Flat) -> Flat {
    [a[0] + k * d[0], a[1] + k * d[1]]
}
pub(super) fn sub(a: Flat, b: Flat) -> Flat {
    [a[0] - b[0], a[1] - b[1]]
}
pub(super) fn dot(a: Flat, b: Flat) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
pub(super) fn far(a: Flat, b: Flat) -> f64 {
    let d = sub(a, b);
    dot(d, d).sqrt()
}
pub(super) fn left(d: Flat) -> Flat {
    [-d[1], d[0]]
}
pub(super) fn heading(a: f64) -> Flat {
    let (s, c) = libm::sincos(a);
    [c, s]
}
/// Distance of `p` from the line `a`..`b`.
pub(super) fn off_line(p: Flat, a: Flat, b: Flat) -> f64 {
    let d = sub(b, a);
    let long = dot(d, d);
    let t = if long < 1e-9 {
        0.
    } else {
        (dot(sub(p, a), d) / long).clamp(0., 1.)
    };
    far(p, add(a, t, d))
}
pub(super) fn off_lines(p: Flat, line: &[Flat]) -> f64 {
    let near = line.windows(2).map(|w| off_line(p, w[0], w[1]));
    near.fold(f64::INFINITY, f64::min)
}

/// Fewer points for the same course.
pub(super) fn simple(line: &[Flat], slack: f64) -> Vec<Flat> {
    if line.len() < 3 {
        return line.to_vec();
    }
    let (a, b) = (line[0], line[line.len() - 1]);
    let (at, most) = (line.iter().enumerate())
        .map(|(i, p)| (i, off_line(*p, a, b)))
        .fold((0, 0.), |m, c| if c.1 > m.1 { c } else { m });
    if most <= slack {
        return vec![a, b];
    }
    let mut out = simple(&line[..=at], slack);
    out.pop();
    out.extend(simple(&line[at..], slack));
    out
}

/// A turned rectangle. `dir` is its own X axis.
#[derive(Clone, Copy, Debug)]
pub(super) struct Block {
    pub mid: Flat,
    pub dir: Flat,
    pub half: Flat,
}
impl Block {
    /// `rect` is x0, x1, y0, y1 in a frame at `at` with the X axis `dir`.
    pub fn new(at: Flat, dir: Flat, [a, b, c, d]: [f64; 4]) -> Self {
        let mid = add(add(at, 0.5 * (a + b), dir), 0.5 * (c + d), left(dir));
        Self {
            mid,
            dir,
            half: [0.5 * (b - a), 0.5 * (d - c)],
        }
    }
    /// The smallest one around a closed line.
    pub fn around(line: &[Flat]) -> Option<Self> {
        let n = line.len();
        let along = |i: usize| {
            let d = sub(line[(i + 1) % n], line[i]);
            let long = far(d, [0.; 2]);
            let dir = d.map(|v| v / long);
            let reach = |axis: Flat| {
                let all = line.iter().map(|p| dot(*p, axis));
                all.fold([f64::INFINITY, f64::NEG_INFINITY], |[a, b], v| {
                    [a.min(v), b.max(v)]
                })
            };
            let ([a, b], [c, d]) = (reach(dir), reach(left(dir)));
            (long > 1e-6).then(|| Self::new([0.; 2], dir, [a, b, c, d]))
        };
        let area = |b: &Self| b.half[0] * b.half[1];
        let all = (0..n).filter_map(along);
        all.min_by(|a, b| area(a).total_cmp(&area(b)))
    }
    pub fn at(&self, x: f64, y: f64) -> Flat {
        add(add(self.mid, x, self.dir), y, left(self.dir))
    }
    pub fn corners(&self) -> [Flat; 4] {
        let [x, y] = self.half;
        [[-x, -y], [x, -y], [x, y], [-x, y]].map(|[x, y]| self.at(x, y))
    }
    pub fn yaw(&self) -> f64 {
        libm::atan2(self.dir[1], self.dir[0]).to_degrees()
    }
    pub fn wider(&self, by: f64) -> Self {
        Self {
            half: self.half.map(|v| (v + by).max(0.01)),
            ..*self
        }
    }
    /// How far a point lies outside.
    pub fn off(&self, p: Flat) -> f64 {
        let d = sub(p, self.mid);
        let x = (dot(d, self.dir).abs() - self.half[0]).max(0.);
        let y = (dot(d, left(self.dir)).abs() - self.half[1]).max(0.);
        x.hypot(y)
    }
    /// Whether both share a place.
    pub fn meets(&self, o: &Self) -> bool {
        let d = sub(o.mid, self.mid);
        let reach = |b: &Self, n: Flat| {
            b.half[0] * dot(b.dir, n).abs() + b.half[1] * dot(left(b.dir), n).abs()
        };
        [self.dir, left(self.dir), o.dir, left(o.dir)]
            .iter()
            .all(|&n| dot(d, n).abs() < reach(self, n) + reach(o, n))
    }
    /// Points inside at most `step` apart, with those on the outline.
    pub fn grid(&self, step: f64) -> Vec<Flat> {
        let n = self.half.map(|v| (2. * v / step).ceil().max(1.) as usize);
        let at = |i: usize, k: usize| self.half[k] * (2. * i as f64 / n[k] as f64 - 1.);
        let row = |j: usize| (0..=n[0]).map(move |i| (i, j));
        (0..=n[1])
            .flat_map(row)
            .map(|(i, j)| self.at(at(i, 0), at(j, 1)))
            .collect()
    }
}

/// Heights at the points of a grid.
struct Field {
    low: Flat,
    step: f64,
    n: [usize; 2],
    z: Vec<f64>,
}
impl Field {
    fn new(land: &Land, [x0, y0, x1, y1]: [f64; 4], step: f64) -> Result<Self> {
        let n = [x1 - x0, y1 - y0].map(|v| (v / step).floor().max(1.) as usize);
        let list: Vec<_> = (0..=n[1])
            .flat_map(|j| (0..=n[0]).map(move |i| (i, j)))
            .map(|(i, j)| [x0 + step * i as f64, y0 + step * j as f64])
            .collect();
        Ok(Self {
            low: [x0, y0],
            step,
            n,
            z: land.heights(&list)?,
        })
    }
    fn at(&self, p: Flat) -> f64 {
        let mut cell = [0; 2];
        let mut part = [0.; 2];
        for k in 0..2 {
            let t = ((p[k] - self.low[k]) / self.step).clamp(0., self.n[k] as f64);
            cell[k] = (t as usize).min(self.n[k] - 1);
            part[k] = t - cell[k] as f64;
        }
        let z = |i: usize, j: usize| self.z[(cell[1] + j) * (self.n[0] + 1) + cell[0] + i];
        let [u, v] = part;
        let near = z(0, 0) * (1. - u) + z(1, 0) * u;
        let away = z(0, 1) * (1. - u) + z(1, 1) * u;
        near * (1. - v) + away * v
    }
}

/// A way that already exists, with its width.
pub(super) struct Way {
    pub line: Vec<Flat>,
    pub width: f64,
}
pub(super) struct Map {
    land: Option<Land>,
    field: Option<Field>,
    /// Lowest ground for streets and houses.
    floor: Option<f64>,
    /// x0, y0, x1, y1 where a village may stand.
    pub area: [f64; 4],
    /// Mountains round off the corners.
    pub round: bool,
    pub taken: Vec<Block>,
    pub ways: Vec<Way>,
}
impl Map {
    pub fn new(land: Option<Land>, area: [f64; 4]) -> Result<Self> {
        let mut map = Self {
            floor: land.as_ref().and_then(Land::floor),
            land,
            field: None,
            area,
            round: false,
            taken: vec![],
            ways: vec![],
        };
        let step = 0.01 * (area[2] - area[0]).max(area[3] - area[1]);
        map.focus(area, step.max(4.))?;
        Ok(map)
    }
    /// Read a part of the ground with finer steps.
    pub fn focus(&mut self, area: [f64; 4], step: f64) -> Result<()> {
        let [a, b, c, d] = self.area;
        let area = [
            area[0].max(a),
            area[1].max(b),
            area[2].min(c),
            area[3].min(d),
        ];
        if let Some(land) = &self.land {
            self.field = Some(Field::new(land, area, step)?);
        }
        Ok(())
    }
    pub fn height(&self, p: Flat) -> f64 {
        let own = self.field.as_ref().map_or(0., |f| f.at(p));
        self.floor.map_or(own, |low| own.max(low))
    }
    /// Whether standing water covers the wild ground, where only streets and
    /// houses get an island.
    pub fn marsh(&self, p: Flat) -> bool {
        let own = self.field.as_ref().map_or(0., |f| f.at(p));
        self.floor.is_some_and(|low| own < low - 0.1)
    }
    pub fn within(&self, p: Flat, edge: f64) -> bool {
        let [a, b, c, d] = self.area;
        let inside = p[0] > a + edge && p[0] < c - edge && p[1] > b + edge && p[1] < d - edge;
        let part = |v: f64, half: f64| libm::pow((v.abs() / (half - edge).max(1.)).min(1.), 3.4);
        inside && (!self.round || part(p[0], c) + part(p[1], d) < 1.)
    }
    pub fn dry(&self, p: Flat, shore: f64) -> bool {
        !(self.land.as_ref()).is_some_and(|l| l.wet(p, shore))
    }
    /// Whether a street or a house may lie here.
    pub fn free(&self, p: Flat, space: f64) -> bool {
        self.within(p, space)
            && self.dry(p, space.min(5.))
            && !self.taken.iter().any(|b| b.off(p) < space)
    }
    /// Steepness and its direction upwards.
    pub fn slope(&self, p: Flat, step: f64) -> Flat {
        let d = |k: usize| {
            let mut v = [0.; 2];
            v[k] = step;
            (self.height(add(p, 1., v)) - self.height(add(p, -1., v))) / (2. * step)
        };
        [d(0), d(1)]
    }
    /// Lowest and highest ground below a block, and the mean.
    pub fn levels(&self, block: &Block) -> [f64; 3] {
        let all: Vec<_> = block.grid(3.).into_iter().map(|p| self.height(p)).collect();
        let low = all.iter().copied().fold(f64::INFINITY, f64::min);
        let high = all.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        [low, high, all.iter().sum::<f64>() / all.len() as f64]
    }
}
