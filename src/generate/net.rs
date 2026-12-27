//! Finer cells where the terrain needs them, for example around buildings.
//! A cell splits into 2, 4, 8 or 16 along each side. Its coarser neighbours
//! take over the points on the common edge, so no gap opens between them.
use super::plots::{Plots, area, within};
use super::solid::Solid;
use super::terrain::Terrain;
use std::collections::{BTreeMap, BTreeSet};
use theo_geom::{Mesh, Vec3};

/// Whole steps along a cell. The middle of the finest square is one of them.
pub(super) const PARTS: i32 = 32;
/// Ground left above a cellar. It hides in the floor of the house.
const LID: f64 = 0.2;

/// Which power of two gives squares of at most `target` metres.
pub(super) fn power(step: f64, target: f64) -> u8 {
    (0..4)
        .find(|p| step / f64::from(1 << p) <= target)
        .unwrap_or(4)
}

/// Height samples per cell for grass on a ground with splits.
pub(crate) fn turf(step: f64) -> usize {
    if step > 2. { 2 } else { 1 }
}

/// Splits of a range of cells, with one more cell on each side.
pub(crate) struct Net {
    first: [i32; 2],
    side: [usize; 2],
    power: Vec<u8>,
}
/// A square of the finest grid of its cell. Points count in parts of a cell.
struct Square {
    at: [i32; 2],
    size: i32,
    /// Its outline, if a finer neighbour adds points to it.
    ring: Vec<[i32; 2]>,
}
impl Square {
    fn faces(&self) -> Vec<[[i32; 2]; 3]> {
        let ([x, y], s) = (self.at, self.size);
        if self.ring.is_empty() {
            let [a, b, c, d] = [[x, y], [x + s, y], [x + s, y + s], [x, y + s]];
            return vec![[a, b, c], [a, c, d]];
        }
        let mid = [x + s / 2, y + s / 2];
        let n = self.ring.len();
        (0..n)
            .map(|i| [mid, self.ring[i], self.ring[(i + 1) % n]])
            .collect()
    }
}
impl Net {
    /// The net of the drawn ground, or of that to `walk` on.
    pub fn new(t: &Terrain, first: [i32; 2], side: [usize; 2], walk: bool) -> Self {
        let w = side[0] + 2;
        let power = |k: usize| {
            t.power(
                first[0] + (k % w) as i32 - 1,
                first[1] + (k / w) as i32 - 1,
                walk,
            )
        };
        let power = if t.plain() {
            vec![]
        } else {
            (0..w * (side[1] + 2)).map(power).collect()
        };
        Self { first, side, power }
    }
    /// The cells of one tile.
    pub fn tile(t: &Terrain, walk: bool) -> Self {
        Self::new(t, t.tile.map(|i| i * t.cells as i32), [t.cells; 2], walk)
    }
    fn at(&self, i: i32, j: i32) -> u8 {
        if self.power.is_empty() {
            return 0;
        }
        self.power[(j + 1) as usize * (self.side[0] + 2) + (i + 1) as usize]
    }
    /// Splits of a cell and whether it differs from a plain one.
    pub fn split(&self, i: usize, j: usize) -> (u8, bool) {
        let (i, j) = (i as i32, j as i32);
        let p = self.at(i, j);
        let near = [(0, -1), (1, 0), (0, 1), (-1, 0)];
        (
            p,
            p > 0 || near.iter().any(|(a, b)| self.at(i + a, j + b) > 0),
        )
    }
    pub fn is_plain(&self) -> bool {
        self.power.iter().all(|p| *p == 0)
    }
    fn squares(&self, i: usize, j: usize) -> Vec<Square> {
        let (i, j) = (i as i32, j as i32);
        let p = self.at(i, j);
        let n = 1 << p;
        let size = PARTS / n;
        let first = [self.first[0] + i, self.first[1] + j].map(|v| v * PARTS);
        // Points per side: front, right, behind, left.
        let more = [(0, -1), (1, 0), (0, 1), (-1, 0)]
            .map(|(a, b)| 1 << self.at(i + a, j + b).saturating_sub(p));
        let mut list = Vec::with_capacity((n * n) as usize);
        for y in 0..n {
            for x in 0..n {
                let at = [first[0] + x * size, first[1] + y * size];
                let edge = [y == 0, x == n - 1, y == n - 1, x == 0];
                let count: [i32; 4] = std::array::from_fn(|k| if edge[k] { more[k] } else { 1 });
                let mut ring = vec![];
                if count.iter().any(|c| *c > 1) {
                    let corners = [[0, 0], [1, 0], [1, 1], [0, 1]];
                    for k in 0..4 {
                        let (a, b): ([i32; 2], [i32; 2]) = (corners[k], corners[(k + 1) % 4]);
                        for s in 0..count[k] {
                            ring.push([0, 1].map(|m: usize| {
                                at[m] + a[m] * size + (b[m] - a[m]) * size / count[k] * s
                            }));
                        }
                    }
                }
                list.push(Square { at, size, ring });
            }
        }
        list
    }
}

/// The surface of one tile with all its splits and openings.
pub(super) struct Surface {
    pub points: Vec<Vec3>,
    pub faces: Vec<[u32; 3]>,
    /// Cells that a height map cannot describe, and the cell of each face.
    pub odd: Vec<bool>,
    pub open: Vec<(usize, [u32; 3])>,
}
impl Surface {
    pub fn new(t: &Terrain, seed: u32, walk: bool) -> Self {
        let net = Net::tile(t, walk);
        let n = t.cells;
        let first = t.tile.map(|i| i * n as i32 * PARTS);
        let step = t.size / n as f64;
        let holes: Vec<_> = t.plots.holes().collect();
        let place = |[x, y]: [i32; 2]| {
            let [x, y] = [x, y].map(|v| f64::from(v) / f64::from(PARTS));
            Vec3::new(x * step, y * step, t.height(seed, x, y, walk))
        };
        // The even grid comes first, as in a tile without splits.
        let mut points = Vec::with_capacity((n + 1) * (n + 1));
        for y in 0..=n as i32 {
            for x in 0..=n as i32 {
                points.push(place([first[0] + x * PARTS, first[1] + y * PARTS]));
            }
        }
        let mut more = BTreeMap::new();
        let mut index = |p: [i32; 2], points: &mut Vec<Vec3>| {
            let [x, y] = [p[0] - first[0], p[1] - first[1]];
            if x % PARTS == 0 && y % PARTS == 0 {
                return (y / PARTS * (n as i32 + 1) + x / PARTS) as u32;
            }
            *more.entry(p).or_insert_with(|| {
                points.push(place(p));
                points.len() as u32 - 1
            })
        };
        let covered = |s: &Square| {
            let q = [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(a, b)| {
                [s.at[0] + a * s.size, s.at[1] + b * s.size]
                    .map(|v| f64::from(v) / f64::from(PARTS) * step)
            });
            holes.iter().any(|h| area(&within(&q, h)) > 1e-7)
        };
        let mut new = Self {
            points: vec![],
            faces: Vec::with_capacity(2 * n * n),
            odd: vec![false; n * n],
            open: vec![],
        };
        for j in 0..n {
            for i in 0..n {
                let odd = net.split(i, j).1;
                new.odd[j * n + i] = odd;
                for s in net.squares(i, j) {
                    if odd && covered(&s) {
                        continue;
                    }
                    for f in s.faces() {
                        let f = f.map(|p| index(p, &mut points));
                        new.faces.push(f);
                        new.open.push((j * n + i, f));
                    }
                }
            }
        }
        new.points = points;
        new
    }

    /// Two openings may meet in one corner. A body cannot touch itself there,
    /// so the ground on each side gets a corner of its own, 2 mm back.
    fn unpinch(&mut self) {
        let edges: BTreeSet<_> = self
            .faces
            .iter()
            .flat_map(|f| [[f[0], f[1]], [f[1], f[2]], [f[2], f[0]]])
            .collect();
        let mut rims: BTreeMap<u32, usize> = BTreeMap::new();
        for [a, _] in edges.iter().filter(|[a, b]| !edges.contains(&[*b, *a])) {
            *rims.entry(*a).or_default() += 1;
        }
        for (v, _) in rims.into_iter().filter(|r| r.1 > 1) {
            let mut around: Vec<usize> = (0..self.faces.len())
                .filter(|i| self.faces[*i].contains(&v))
                .collect();
            let mut first = true;
            while let Some(start) = around.pop() {
                // All faces that hang together by edges at this corner.
                let mut fan = vec![start];
                let mut k = 0;
                while k < fan.len() {
                    let f = self.faces[fan[k]];
                    around.retain(|i| {
                        let shared = self.faces[*i].iter().filter(|p| f.contains(p)).count();
                        if shared > 1 {
                            fan.push(*i);
                        }
                        shared < 2
                    });
                    k += 1;
                }
                let at = self.points[v as usize];
                if !std::mem::take(&mut first) {
                    let all = fan.iter().flat_map(|i| self.faces[*i]);
                    let sum = all.fold(Vec3::ZERO, |s, i| s + self.points[i as usize]);
                    let way = sum / (3 * fan.len()) as f64 - at;
                    let new = self.points.len() as u32;
                    self.points
                        .push(at + way * (0.002 / way.length().max(0.004)));
                    for i in fan {
                        for p in self.faces[i].iter_mut().filter(|p| **p == v) {
                            *p = new;
                        }
                    }
                }
            }
        }
    }
    /// An opening may cut a tile into several pieces. Each becomes a body.
    pub fn pieces(mut self) -> Vec<Self> {
        self.unpinch();
        let mut edges = BTreeMap::new();
        for (i, f) in self.faces.iter().enumerate() {
            for [a, b] in [[f[0], f[1]], [f[1], f[2]], [f[2], f[0]]] {
                edges.insert([a, b], i);
            }
        }
        let mut piece = vec![usize::MAX; self.faces.len()];
        let mut count = 0;
        for start in 0..piece.len() {
            if piece[start] != usize::MAX {
                continue;
            }
            piece[start] = count;
            let mut open = vec![start];
            while let Some(i) = open.pop() {
                let f = self.faces[i];
                for e in [[f[1], f[0]], [f[2], f[1]], [f[0], f[2]]] {
                    if let Some(&j) = edges.get(&e).filter(|j| piece[**j] == usize::MAX) {
                        piece[j] = count;
                        open.push(j);
                    }
                }
            }
            count += 1;
        }
        if count < 2 {
            return vec![self];
        }
        let one = |k: usize| {
            let faces = self.faces.iter().zip(&piece);
            Self {
                points: self.points.clone(),
                faces: faces.filter(|(_, p)| **p == k).map(|(f, _)| *f).collect(),
                odd: vec![],
                open: vec![],
            }
        };
        (0..count).map(one).collect()
    }

    /// Close the surface to a body. Above cellars it is only as thick as a
    /// floor, elsewhere it reaches down to `bottom`.
    pub fn body(self, plots: &Plots, reach: f64, bottom: f64) -> Mesh {
        let Self {
            mut points, faces, ..
        } = self;
        let mut used = vec![u32::MAX; points.len()];
        let mut kept = vec![];
        // Points inside an opening belong to no face.
        for f in &faces {
            for &i in f {
                if used[i as usize] == u32::MAX {
                    used[i as usize] = 0;
                }
            }
        }
        for (i, p) in points.iter().enumerate() {
            if used[i] == 0 {
                used[i] = kept.len() as u32;
                kept.push(*p);
            }
        }
        points = kept;
        let faces: Vec<_> = faces.iter().map(|f| f.map(|i| used[i as usize])).collect();
        let edges: BTreeSet<[u32; 2]> = faces
            .iter()
            .flat_map(|f| [[f[0], f[1]], [f[1], f[2]], [f[2], f[0]]])
            .collect();
        let rim: Vec<_> = edges
            .iter()
            .filter(|[a, b]| !edges.contains(&[*b, *a]))
            .copied()
            .collect();
        let count = points.len() as u32;
        let mut triangles = faces.clone();
        let mut wall = |[a, b]: [u32; 2], c: u32, d: u32| {
            triangles.extend([[a, c, d], [a, d, b]]);
        };
        let low = |p: Vec3| {
            let z = if plots.dug(p.x, p.y, reach) {
                p.z - LID
            } else {
                bottom
            };
            Vec3::new(p.x, p.y, z)
        };
        let below: Vec<_> = points.iter().map(|p| low(*p)).collect();
        if below.iter().any(|p| p.z > bottom) {
            for e in rim {
                wall(e, e[0] + count, e[1] + count);
            }
            triangles.extend(faces.iter().map(|f| [f[0], f[2], f[1]].map(|i| i + count)));
            points.extend(below);
        } else {
            // One fan is enough below a whole tile.
            let ends: BTreeMap<u32, u32> = (count..).zip(&rim).map(|(k, e)| (e[0], k)).collect();
            for e in &rim {
                wall(*e, ends[&e[0]], ends[&e[1]]);
            }
            let mid = count + rim.len() as u32;
            let sum = points[..count as usize].iter().fold(
                [
                    f64::INFINITY,
                    f64::NEG_INFINITY,
                    f64::INFINITY,
                    f64::NEG_INFINITY,
                ],
                |m, p| [m[0].min(p.x), m[1].max(p.x), m[2].min(p.y), m[3].max(p.y)],
            );
            points.extend(rim.iter().map(|e| below[e[0] as usize]));
            points.push(Vec3::new(
                0.5 * (sum[0] + sum[1]),
                0.5 * (sum[2] + sum[3]),
                bottom,
            ));
            triangles.extend(rim.iter().map(|e| [mid, ends[&e[1]], ends[&e[0]]]));
        }
        Mesh {
            vertices: points,
            triangles,
        }
    }
}

/// Collision of a tile that no single height map describes: maps of its even
/// cells and the triangles of all others.
#[derive(Clone, Debug)]
pub(crate) struct Patches {
    /// First column, first row and cells along both, rows from the south.
    pub maps: Vec<[usize; 4]>,
    /// Corners of triangles that look up, in metres of the world.
    pub faces: Vec<Vec3>,
    /// The same in fewer numbers, for game engines.
    pub solid: Solid,
}
impl Patches {
    pub fn new(t: &Terrain, seed: u32) -> Option<Self> {
        if Net::tile(t, true).is_plain() {
            return None;
        }
        let s = Surface::new(t, seed, true);
        let n = t.cells;
        let mut maps = vec![];
        let mut open = vec![false; n * n];
        let mut work = vec![[0, 0, n, n]];
        while let Some([x, y, w, h]) = work.pop() {
            let odd = (0..w * h)
                .filter(|k| s.odd[(y + k / w) * n + x + k % w])
                .count();
            if odd == 0 {
                maps.push([x, y, w, h]);
            } else if odd == w * h || w * h <= 144 {
                // Few large shapes are faster than many small ones.
                for k in 0..w * h {
                    open[(y + k / w) * n + x + k % w] = true;
                }
            } else if w >= h {
                let half = w / 2;
                work.extend([[x, y, half, h], [x + half, y, w - half, h]]);
            } else {
                let half = h / 2;
                work.extend([[x, y, w, half], [x, y + half, w, h - half]]);
            }
        }
        let faces = s.open.iter().filter(|(cell, _)| open[*cell]);
        let faces = faces.flat_map(|(_, f)| f.map(|i| s.points[i as usize]));
        Some(Self {
            maps,
            faces: faces.collect(),
            solid: Solid::new(&s, n, t.size / n as f64, t.tile.map(|i| i * n as i32)),
        })
    }
}

impl Terrain {
    /// Height of the mesh at a position in cells of the whole ground. Openings
    /// count as covered.
    pub fn mesh_height(&self, seed: u32, cell: [i32; 2], frac: [f64; 2]) -> f64 {
        let net = Net::new(self, cell, [1, 1], true);
        let sample = |[x, y]: [i32; 2]| {
            let [x, y] = [x, y].map(|v| f64::from(v) / f64::from(PARTS));
            self.height(seed, x, y, true)
        };
        let p = [0, 1].map(|k| (f64::from(cell[k]) + frac[k]) * f64::from(PARTS));
        for s in net.squares(0, 0) {
            let size = f64::from(s.size);
            if (0..2).any(|k| !(0.0..=size).contains(&(p[k] - f64::from(s.at[k])))) {
                continue;
            }
            for f in s.faces() {
                let q = f.map(|c| c.map(f64::from));
                let whole = area(&q);
                let a = area(&[p, q[1], q[2]]) / whole;
                let b = area(&[p, q[2], q[0]]) / whole;
                if a >= -1e-9 && b >= -1e-9 && a + b <= 1. + 1e-9 {
                    return sample(f[0]) * a + sample(f[1]) * b + sample(f[2]) * (1. - a - b);
                }
            }
        }
        self.height(seed, p[0] / f64::from(PARTS), p[1] / f64::from(PARTS), true)
    }
}

#[cfg(test)]
mod tests {
    use super::super::plots::tests::terrain;
    use super::*;

    #[test]
    fn ground_that_meets_in_a_corner_becomes_a_sound_body() {
        // Nine squares, without two that touch in one corner.
        let at = |i: u32| Vec3::new(f64::from(i % 4), f64::from(i / 4), 0.);
        let square = |i: u32| [[i, i + 1, i + 5], [i, i + 5, i + 4]];
        let s = Surface {
            points: (0..16).map(at).collect(),
            faces: [0, 1, 2, 4, 6, 8, 9].into_iter().flat_map(square).collect(),
            odd: vec![],
            open: vec![],
        };
        for part in s.pieces() {
            let body = part.body(&Plots::default(), 0., -1.);
            let mut edges = BTreeMap::new();
            for [a, b, c] in &body.triangles {
                for (p, q) in [(a, b), (b, c), (c, a)] {
                    *edges.entry((p.min(q), p.max(q))).or_insert(0) += 1;
                }
            }
            assert!(edges.values().all(|n| *n == 2));
        }
    }
    #[test]
    fn split_tiles_are_closed_and_fit_their_neighbours() {
        for cells in [8, 20, 40] {
            let t = terrain(cells);
            let s = Surface::new(&t, 7, true);
            // Only the opening is missing, and squares hidden below its rail.
            let flat = |f: &[u32; 3]| {
                let q = f.map(|i| [s.points[i as usize].x, s.points[i as usize].y]);
                area(&q)
            };
            let all: f64 = s.faces.iter().map(flat).sum();
            let tile = [[0., 0.], [32., 0.], [32., 32.], [0., 32.]];
            let hole = area(&within(&tile, &t.plots.holes().next().unwrap()));
            assert!(
                (all + hole) < 1024. + 1e-6 && all + 2. * hole > 1022.,
                "{all}"
            );
            assert!(s.faces.iter().all(|f| flat(f) > 0.));
            // Heights between the points match the mesh.
            let step = 32. / cells as f64;
            for f in s.faces.iter().step_by(7) {
                let p = f.map(|i| s.points[i as usize]);
                let m = (p[0] * 0.5 + p[1] * 0.3 + p[2] * 0.2) / step;
                let cell = [m.x, m.y].map(|v| v.floor() as i32);
                let part = [m.x.fract(), m.y.fract()];
                let h = t.mesh_height(7, cell, part);
                assert!((h - m.z * step).abs() < 1e-9);
            }
            // The same points on both sides of the border.
            let west = Terrain {
                tile: [-1, 0],
                ..t.clone()
            };
            let w = Surface::new(&west, 7, true);
            let border = |s: &Surface| {
                let line = s.points.iter().filter(|p| p.x == 0.);
                let mut line: Vec<_> = line.map(|p| [p.y, p.z].map(f64::to_bits)).collect();
                line.sort();
                line
            };
            assert_eq!(border(&s), border(&w));
            assert!(border(&s).len() > cells + usize::from(step > 1.));
            // A wrong seam or opening would leave the body open.
            for t in [t, west] {
                let s = Surface::new(&t, 7, false);
                s.body(&t.plots, 1.45 * step, -5.).validate().unwrap();
                // Fine squares along the walls need no split.
                let Some(p) = Patches::new(&t, 7) else {
                    assert!(step <= 1. && t.tile[0] < 0);
                    continue;
                };
                let maps: usize = p.maps.iter().map(|m| m[2] * m[3]).sum();
                assert!(maps < cells * cells && !p.faces.is_empty());
            }
        }
    }

    /// A river with a fall on a ground of 32 m, with fine squares or without.
    fn brook(cells: usize, fine: f64) -> Terrain {
        use super::super::basin::{Basin, Kind, Waters};
        let basin = Basin {
            grade: vec![],
            kind: Kind::River,
            at: [16., 16., 0.],
            yaw: 0.,
            size: [0.; 2],
            course: vec![[-3., 22., 5.], [2., 0., 5.], [-2., -22., 5.]],
            falls: 1,
            step: 1.1,
            depth: 0.8,
            bank: 1.75,
            drop: 0.18,
            rough: 0.5,
            waves: 0.,
            speed: 1.,
            raised: 0.,
            seed: 9,
            fine,
            even: false,
            water: "Water".into(),
        };
        Terrain {
            plots: Plots::default(),
            water: Waters(vec![basin.plan().unwrap()].into()),
            ..terrain(cells)
        }
    }

    #[test]
    fn a_shore_splits_only_coarse_ground() {
        assert!(brook(12, 0.).plain());
        assert!(brook(50, 0.67).plain());
        let t = brook(12, 0.67);
        assert!(!t.plain());
        let net = Net::tile(&t, false);
        let split = (0..144).filter(|k| net.split(k % 12, k / 12).0 > 0).count();
        assert!((30..110).contains(&split), "{split}");
        for tile in [[0, 0], [0, -1]] {
            let t = Terrain { tile, ..t.clone() };
            let s = Surface::new(&t, 7, false);
            s.body(&t.plots, 4., -5.).validate().unwrap();
        }
    }

    /// The beach of a wide sea on coarse ground is solid where it is seen.
    #[test]
    fn nobody_sinks_into_a_beach() {
        use super::super::basin::{Basin, Kind, Waters};
        let river = brook(12, 1.);
        let basin = Basin {
            kind: Kind::Sea,
            at: [200., 120., 0.],
            size: [1600., 1600.],
            course: vec![],
            falls: 0,
            step: 0.,
            depth: 6.,
            bank: 13.5,
            drop: 0.8,
            even: true,
            ..river.water.0[0].basin.clone()
        };
        let t = Terrain {
            size: 400.,
            relief: 0.,
            water: Waters(vec![basin.plan().unwrap()].into()),
            ..terrain(109)
        };
        let t = Terrain {
            plots: Plots::default(),
            ..t
        };
        let step = 400. / 109.;
        let plan = &t.water.0[0];
        let mut worst = 0_f64;
        for i in 0..2000 {
            let p = [0.5 + 0.1995 * f64::from(i), 95. + 0.031 * f64::from(i)];
            let q = plan.local(p[0], p[1]);
            let s = plan.spot(q);
            let bed = plan.bed(q, s);
            // Grass covers the end of the bed.
            let bed = if s.inside < -12. { bed.max(0.) } else { bed };
            let g = p.map(|v| v / step);
            let h = t.mesh_height(7, g.map(|v| v as i32), g.map(f64::fract));
            worst = worst.max((h - bed).abs());
        }
        assert!(worst < 0.05, "{worst}");
    }

    #[test]
    fn no_ground_shows_through_a_river() {
        let t = brook(12, 0.67);
        let plan = &t.water.0[0];
        let s = Surface::new(&t, 7, false);
        let mut seen = 0;
        for f in &s.faces {
            let p = f.map(|i| s.points[i as usize]);
            for k in [[0.34, 0.33, 0.33], [0.5, 0.5, 0.], [0.8, 0.1, 0.1]] {
                let m = p[0] * k[0] + p[1] * k[1] + p[2] * k[2];
                let q = plan.local(m.x, m.y);
                let spot = plan.spot(q);
                if spot.inside < -0.3 * spot.bank || spot.fall.abs() < 1.5 {
                    continue;
                }
                seen += 1;
                let bed = plan.bed(q, spot);
                assert!(m.z < bed, "{m:?} {bed} {}", spot.inside);
            }
        }
        assert!(seen > 200, "{seen}");
    }

    #[test]
    fn the_bank_beside_a_fall_is_a_slope() {
        let t = brook(12, 0.67);
        let plan = &t.water.0[0];
        // Ground right behind the shore, every 10 cm past the lip.
        let at = |run: f64| plan.ramp(run, -1.6);
        let lip = plan.lips[0];
        assert_eq!(at(lip), 1.1);
        assert!(at(lip + 2.1) < 0.01);
        for i in 0..20 {
            let run = lip + 0.1 * i as f64;
            let down = at(run) - at(run + 0.1);
            assert!((0. ..0.12).contains(&down), "{run} {down}");
        }
    }
}
