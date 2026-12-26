//! Compact collision of a ground with splits. A height map says the same as
//! triangles with a tenth of the numbers, so only squares beside an
//! opening keep their triangles.
use super::net::{PARTS, Surface};
use theo_geom::Vec3;

/// Most metres between a height map and the drawn ground.
const SLACK: f64 = 0.008;
/// One more shape is worth this many numbers, a triangle has nine.
const SHAPE: usize = 400;
const TRIANGLE: usize = 9;

/// Heights of a rectangle. Its places count in parts of a cell.
#[derive(Clone, Debug)]
pub(crate) struct Map {
    /// First column, first row and size along both, rows from the south.
    pub at: [usize; 4],
    /// Parts between two heights.
    pub gap: usize,
    /// In metres, rows from the north.
    pub heights: Vec<f64>,
}
impl Map {
    /// Heights in a row and in a column.
    pub fn size(&self) -> [usize; 2] {
        [self.at[2] / self.gap + 1, self.at[3] / self.gap + 1]
    }
    /// Middle in cells of the tile.
    pub fn middle(&self) -> [f64; 2] {
        let [x, y, w, h] = self.at.map(|v| v as f64 / f64::from(PARTS));
        [x + 0.5 * w, y + 0.5 * h]
    }
    /// Distance of two heights, for cells of this side.
    pub fn step(&self, cell: f64) -> f64 {
        cell * self.gap as f64 / f64::from(PARTS)
    }
}
#[derive(Clone, Debug, Default)]
pub(crate) struct Solid {
    pub maps: Vec<Map>,
    /// Corners of the triangles of all other places.
    pub faces: Vec<Vec3>,
}

const CELL: usize = PARTS as usize;

/// A shape for a rectangle: a map with the gap of its heights, or triangles.
type Leaf = ([usize; 4], Option<usize>);
/// The numbers in some shapes and these shapes.
type Plan = (usize, Vec<Leaf>);

/// The mesh in a square. X and Y count in parts of a cell from its corner.
struct Block {
    size: usize,
    faces: Vec<[Vec3; 3]>,
}
impl Block {
    fn height(&self, x: f64, y: f64) -> f64 {
        let mut best = (f64::NEG_INFINITY, 0.);
        for [a, b, c] in &self.faces {
            let (e, f) = (*b - *a, *c - *a);
            let whole = e.x * f.y - e.y * f.x;
            let (u, v) = (x - a.x, y - a.y);
            let s = (u * f.y - v * f.x) / whole;
            let t = (e.x * v - e.y * u) / whole;
            let inside = s.min(t).min(1. - s - t);
            if inside > best.0 {
                best = (inside, a.z + s * e.z + t * f.z);
            }
            if inside >= 0. {
                break;
            }
        }
        best.1
    }
    fn whole(&self) -> bool {
        let twice = |f: &[Vec3; 3]| (f[1] - f[0]).truncate().perp_dot((f[2] - f[0]).truncate());
        let sum: f64 = self.faces.iter().map(twice).sum();
        sum > 2. * (self.size * self.size) as f64 - 0.5
    }
    /// Whether a map with this gap stays close to the mesh. Both are flat
    /// between their corners and the crossings of their edges.
    fn fits(&self, gap: usize) -> bool {
        let parts = self.size / gap;
        let n = parts + 1;
        let size = gap as f64;
        let map: Vec<_> = (0..n * n)
            .map(|k| self.height((k % n) as f64 * size, (k / n) as f64 * size))
            .collect();
        let close = |x: f64, y: f64, z: f64| {
            let [i, j] = [x, y].map(|v| ((v / size) as usize).min(parts - 1));
            let (u, v) = (x / size - i as f64, y / size - j as f64);
            let at = |a: usize, b: usize| map[(j + b) * n + i + a];
            // Engines cut a square like Theo, from its corner in the south-west.
            let h = if u >= v {
                at(0, 0) + u * (at(1, 0) - at(0, 0)) + v * (at(1, 1) - at(1, 0))
            } else {
                at(0, 0) + v * (at(0, 1) - at(0, 0)) + u * (at(1, 1) - at(0, 1))
            };
            (h - z).abs() <= SLACK
        };
        // Quarters and middles of the squares.
        let between = |m: usize| {
            (0..m * m * parts * parts).all(|k| {
                let [x, y] = [k % (m * parts), k / (m * parts)];
                let [x, y] = [x, y].map(|v| (v as f64 + 0.5) * size / m as f64);
                close(x, y, self.height(x, y))
            })
        };
        let corners = self.faces.iter().flatten();
        corners.clone().all(|p| close(p.x, p.y, p.z)) && between(1) && between(2)
    }
    /// The widest gap that fits.
    fn gap(&self) -> Option<usize> {
        let all = (0..).map(|p| self.size >> p).take_while(|g| *g > 1);
        all.take(5).find(|g| self.fits(*g))
    }
    fn quarter(&self, x: usize, y: usize) -> Self {
        let size = self.size / 2;
        let from = Vec3::new((x * size) as f64, (y * size) as f64, 0.);
        let mine = |f: &&[Vec3; 3]| {
            let m = (f[0] + f[1] + f[2]) / 3. / size as f64;
            (m.x as usize, m.y as usize) == (x, y)
        };
        let faces = self.faces.iter().filter(mine);
        Self {
            size,
            faces: faces.map(|f| f.map(|p| p - from)).collect(),
        }
    }
    /// Shapes for a square with an opening somewhere, first the whole pieces.
    fn plan(&self, [x, y]: [usize; 2]) -> Plan {
        if self.faces.is_empty() {
            return (0, vec![]);
        }
        let at = [x, y, self.size, self.size];
        let mut best = (self.faces.len() * TRIANGLE, vec![(at, None)]);
        if self.whole() {
            if let Some(gap) = self.gap() {
                let cost = SHAPE + (self.size / gap + 1).pow(2);
                if cost < best.0 {
                    best = (cost, vec![(at, Some(gap))]);
                }
            }
        }
        let half = self.size / 2;
        let fine = |f: &[Vec3; 3]| {
            let k = (0..3).map(|i| f[i].distance(f[(i + 1) % 3]));
            k.fold(0., f64::max) < 1.5 * half as f64
        };
        if best.0 > 2 * SHAPE && half >= 4 && self.faces.iter().any(fine) {
            let mut sum: Plan = (0, vec![]);
            for (i, j) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let (n, more) = self.quarter(i, j).plan([x + i * half, y + j * half]);
                sum.0 += n;
                sum.1.extend(more);
            }
            if sum.0 < best.0 {
                best = sum;
            }
        }
        best
    }
}

struct Cells {
    side: usize,
    /// Each with the gap of a map that fits, none beside an opening.
    list: Vec<(Block, Option<usize>)>,
}
impl Cells {
    /// The cheapest shapes for a rectangle of cells.
    fn plan(&self, [x, y, w, h]: [usize; 4]) -> Plan {
        let cells = || (0..w * h).map(|k| &self.list[(y + k / w) * self.side + x + k % w]);
        let at = [x, y, w, h].map(|v| v * CELL);
        let gaps = cells().map(|c| c.1).reduce(|a, b| Some(a?.min(b?)));
        if w * h == 1 && gaps == Some(None) {
            return self.list[y * self.side + x].0.plan([at[0], at[1]]);
        }
        let faces: usize = cells().map(|c| c.0.faces.len()).sum();
        let mut best = (faces * TRIANGLE, vec![(at, None)]);
        if let Some(gap) = gaps.flatten() {
            let cost = SHAPE + (at[2] / gap + 1) * (at[3] / gap + 1);
            if cost < best.0 {
                best = (cost, vec![(at, Some(gap))]);
            }
            if gap == CELL {
                return best;
            }
        }
        if w * h > 1 {
            let halves = if w >= h {
                [[x, y, w / 2, h], [x + w / 2, y, w - w / 2, h]]
            } else {
                [[x, y, w, h / 2], [x, y + h / 2, w, h - h / 2]]
            };
            let [a, b] = halves.map(|r| self.plan(r));
            if a.0 + b.0 < best.0 {
                best = (a.0 + b.0, [a.1, b.1].concat());
            }
        }
        best
    }
    fn map(&self, at: [usize; 4], gap: usize) -> Map {
        let [x, y, w, h] = at;
        let mut heights = Vec::with_capacity((w / gap + 1) * (h / gap + 1));
        for r in (y..=y + h).rev().step_by(gap) {
            for c in (x..=x + w).step_by(gap) {
                let [i, j] = [c.min(x + w - 1) / CELL, r.min(y + h - 1) / CELL];
                let block = &self.list[j * self.side + i].0;
                let [u, v] = [c - i * CELL, r - j * CELL].map(|v| v as f64);
                heights.push(block.height(u, v));
            }
        }
        Map { at, gap, heights }
    }
}

impl Solid {
    /// `step` is the side of a cell, `first` the first one of the tile.
    pub(super) fn new(s: &Surface, side: usize, step: f64, first: [i32; 2]) -> Self {
        let block = |_| Block {
            size: CELL,
            faces: vec![],
        };
        let mut list: Vec<_> = (0..side * side).map(block).collect();
        let unit = CELL as f64 / step;
        for (k, f) in &s.open {
            let from = [first[0] + (k % side) as i32, first[1] + (k / side) as i32];
            let from = from.map(|v| f64::from(v) * step);
            list[*k].faces.push(f.map(|i| {
                let p = s.points[i as usize];
                let [x, y] = [p.x - from[0], p.y - from[1]].map(|v| (v * unit).round());
                Vec3::new(x, y, p.z)
            }));
        }
        let gap = |(k, b): (usize, Block)| {
            let even = (!s.odd[k]).then_some(CELL);
            let gap = even.or_else(|| b.whole().then(|| b.gap()).flatten());
            (b, gap)
        };
        let list = list.into_iter().enumerate().map(gap).collect();
        let cells = Cells { side, list };
        let mut new = Self::default();
        let mut loose = vec![];
        for (at, gap) in cells.plan([0, 0, side, side]).1 {
            match gap {
                Some(gap) => new.maps.push(cells.map(at, gap)),
                None => loose.push(at.map(|v| v as f64 / unit)),
            }
        }
        let from = first.map(|v| f64::from(v) * step);
        for (_, f) in &s.open {
            let f = f.map(|i| s.points[i as usize]);
            let m = (f[0] + f[1] + f[2]) / 3.;
            let [x, y] = [m.x - from[0], m.y - from[1]];
            let inside = |r: &[f64; 4]| {
                (0. ..r[2]).contains(&(x - r[0])) && (0. ..r[3]).contains(&(y - r[1]))
            };
            if loose.iter().any(inside) {
                new.faces.extend(f);
            }
        }
        new
    }
    pub fn count(&self) -> usize {
        self.maps.len() + usize::from(!self.faces.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::super::net::Patches;
    use super::super::plots::tests::terrain;
    use super::*;

    /// Height of the shapes, None in an opening.
    fn height(s: &Solid, side: usize, x: f64, y: f64) -> Option<f64> {
        for m in &s.maps {
            let [i, j, w, h] = m.at.map(|v| v as f64 / CELL as f64);
            if !(i..i + w).contains(&x) || !(j..j + h).contains(&y) {
                continue;
            }
            let n = (CELL / m.gap) as f64;
            let (u, v) = ((x - i) * n, (y - j) * n);
            let (a, b) = (u as usize, v as usize);
            let [wide, high] = m.size();
            let at = |c: usize, r: usize| m.heights[(high - 1 - b - r) * wide + a + c];
            let (u, v) = (u.fract(), v.fract());
            return Some(if u >= v {
                at(0, 0) + u * (at(1, 0) - at(0, 0)) + v * (at(1, 1) - at(1, 0))
            } else {
                at(0, 0) + v * (at(0, 1) - at(0, 0)) + u * (at(1, 1) - at(0, 1))
            });
        }
        let step = 32. / side as f64;
        s.faces.chunks_exact(3).find_map(|f| {
            let (e, g) = (f[1] - f[0], f[2] - f[0]);
            let d = Vec3::new(x, y, 0.) * step - f[0];
            let whole = e.x * g.y - e.y * g.x;
            let (s, t) = (
                (d.x * g.y - d.y * g.x) / whole,
                (e.x * d.y - e.y * d.x) / whole,
            );
            (s >= 0. && t >= 0. && s + t <= 1.).then_some(f[0].z + s * e.z + t * g.z)
        })
    }
    #[test]
    fn shapes_agree_with_the_mesh_in_far_fewer_numbers() {
        for cells in [8, 12, 20] {
            let t = terrain(cells);
            let Some(p) = Patches::new(&t, 7) else {
                panic!()
            };
            let open = Surface::new(&t, 7, true);
            let all: usize = p.solid.maps.iter().map(|m| m.heights.len()).sum();
            let small = all + 3 * p.solid.faces.len();
            assert!(
                small * 2 < 9 * open.faces.len(),
                "{small} {}",
                open.faces.len()
            );
            assert!(!p.solid.faces.is_empty() && p.solid.count() < 60);
            let step = 32. / cells as f64;
            let mut holes = 0;
            for k in 0..20_000 {
                let x = (k as f64 * 0.754_877_666).fract() * cells as f64;
                let y = (k as f64 * 0.569_840_291).fract() * cells as f64;
                let i = [x, y].map(|v| v as i32);
                let real = t.mesh_height(7, i, [x.fract(), y.fract()]);
                match height(&p.solid, cells, x, y) {
                    Some(h) => assert!((h - real).abs() < 0.01, "{x} {y} {h} {real}"),
                    None => {
                        holes += 1;
                        // The opening and the squares that it touches.
                        let near = t.plots.holes().any(|h| {
                            let c = h
                                .iter()
                                .fold([0.; 2], |s, p| [s[0] + p[0] / 4., s[1] + p[1] / 4.]);
                            (c[0] - x * step).hypot(c[1] - y * step) < 8.
                        });
                        assert!(near, "{x} {y}");
                    }
                }
            }
            assert!(holes > 5);
        }
    }
}
