//! Partition a closed surface by oriented dominant projection. Split on
//! source seams. A fold test prevents remote pieces of a chart from landing
//! on one another even if all its individual Jacobians are positive.
use super::{Error, Geometry, Result, Surface, Vec3};
use std::collections::{BTreeMap, BTreeSet};

pub(super) type P = [f64; 2];
pub(super) type Tri = [P; 3];
pub(super) fn cross(a: P, b: P, c: P) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}
fn direction(n: Vec3) -> usize {
    let a = n.abs();
    let axis = if a.x >= a.y.max(a.z) {
        0
    } else if a.y >= a.z {
        1
    } else {
        2
    };
    2 * axis + usize::from(n[axis] < 0.)
}
fn project(p: Vec3, d: usize) -> P {
    [p[(d / 2 + 1) % 3], p[(d / 2 + 2) % 3]]
}
fn bbox(t: Tri) -> [P; 2] {
    let mut bounds = [t[0], t[0]];
    for p in &t[1..] {
        for (i, c) in p.iter().enumerate() {
            bounds[0][i] = bounds[0][i].min(*c);
            bounds[1][i] = bounds[1][i].max(*c);
        }
    }
    bounds
}
fn separate(a: Tri, b: Tri) -> bool {
    let sign = cross(a[0], a[1], a[2]).signum();
    (0..3).any(|i| {
        b.iter().all(|&p| {
            p == a[i] || p == a[(i + 1) % 3] || sign * cross(a[i], a[(i + 1) % 3], p) <= 0.
        })
    })
}
pub(super) fn overlaps(order: &[usize], triangle: impl Fn(usize) -> Tri, work: &mut usize) -> bool {
    let mut items = order
        .iter()
        .map(|&f| {
            let t = triangle(f);
            (bbox(t), t)
        })
        .collect::<Vec<_>>();
    items.sort_by(|a, b| a.0[0][0].total_cmp(&b.0[0][0]));
    for (i, &([lo, hi], a)) in items.iter().enumerate() {
        for &([l, h], b) in &items[i + 1..] {
            if l[0] >= hi[0] {
                break;
            }
            if *work == 0 {
                return true;
            }
            *work -= 1;
            if l[1] >= hi[1] || h[1] <= lo[1] {
                continue;
            }
            if !separate(a, b) && !separate(b, a) {
                return true;
            }
        }
    }
    false
}

fn root(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

pub(super) struct Chart {
    pub faces: Vec<usize>,
    axis: usize,
    lo: P,
    pub extent: P,
    pub flip: bool,
    pub origin: [usize; 2],
    pub size: [usize; 2],
}
impl Chart {
    pub fn valid_sign(&self, d: f64) -> bool {
        (d < 0.) == ((self.axis % 2 == 1) ^ self.flip)
    }
    fn new(g: &Geometry, faces: Vec<usize>, axis: usize) -> Self {
        let mut lo = [f64::INFINITY; 2];
        let mut hi = [f64::NEG_INFINITY; 2];
        for &f in &faces {
            for p in g.triangle(f as u32) {
                let a = project(p, axis);
                for i in 0..2 {
                    lo[i] = lo[i].min(a[i]);
                    hi[i] = hi[i].max(a[i]);
                }
            }
        }
        let mut extent = [hi[0] - lo[0], hi[1] - lo[1]];
        let flip = extent[1] > extent[0];
        if flip {
            lo.swap(0, 1);
            extent.swap(0, 1);
        }
        Self {
            faces,
            axis,
            lo,
            extent,
            flip,
            size: [0; 2],
            origin: [0; 2],
        }
    }
    pub fn map(&self, p: Vec3, pad: usize, side: usize) -> [f32; 2] {
        let mut v = project(p, self.axis);
        if self.flip {
            v.swap(0, 1);
        }
        std::array::from_fn(|i| {
            let x = ((v[i] - self.lo[i]) / self.extent[i]).clamp(0., 1.);
            (((self.origin[i] + pad) as f64 + 0.5 + x * (self.size[i] - 2 * pad - 1) as f64)
                / side as f64) as f32
        })
    }
    pub fn bitangent_axis(&self) -> Vec3 {
        [Vec3::X, Vec3::Y, Vec3::Z][(self.axis / 2 + if self.flip { 1 } else { 2 }) % 3]
    }
}

pub(super) fn collect(g: &Geometry, surface: &Surface, store: &[bool]) -> Vec<Chart> {
    let mut parent = (0..g.faces.len()).collect::<Vec<_>>();
    let mut edges = Vec::new();
    for (f, face) in g.faces.iter().enumerate() {
        if !store[face.part as usize] {
            continue;
        }
        for k in 0..3 {
            let a = face.indices[k];
            let b = face.indices[(k + 1) % 3];
            edges.push((a.min(b), a.max(b), f, k));
        }
    }
    edges.sort_unstable();
    for pair in edges.chunks_exact(2) {
        let (_, _, a, i) = pair[0];
        let (_, _, b, j) = pair[1];
        if direction(g.normals[a]) != direction(g.normals[b]) {
            continue;
        }
        let matches = |x: usize, y: usize| surface.corners[a][x].uv == surface.corners[b][y].uv;
        if !matches(i, (j + 1) % 3) || !matches((i + 1) % 3, j) {
            continue;
        }
        let x = root(&mut parent, a);
        let y = root(&mut parent, b);
        parent[x.max(y)] = x.min(y);
    }
    drop(edges);
    let mut islands: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (f, face) in g.faces.iter().enumerate() {
        if store[face.part as usize] {
            islands.entry(root(&mut parent, f)).or_default().push(f);
        }
    }
    let mut charts = vec![];
    let mut work = 8_000_000;
    for (_, faces) in islands {
        let axis = direction(g.normals[faces[0]]);
        let tri = |f: usize| g.triangle(f as u32).map(|p| project(p, axis));
        if faces.len() > 1 && overlaps(&faces, tri, &mut work) {
            charts.extend(faces.into_iter().map(|f| Chart::new(g, vec![f], axis)));
        } else {
            charts.push(Chart::new(g, faces, axis));
        }
    }
    charts.sort_by(|a, b| {
        b.extent[1]
            .total_cmp(&a.extent[1])
            .then_with(|| b.extent[0].total_cmp(&a.extent[0]))
            .then_with(|| a.faces[0].cmp(&b.faces[0]))
    });
    charts
}

fn trial(charts: &mut [Chart], side: usize, pad: usize, density: f64) -> bool {
    // Best fitting shelf, longest-first within each height.
    let mut used = 0;
    let mut shelves = BTreeSet::<(usize, usize)>::new();
    for chart in charts {
        let [w, h] = chart
            .extent
            .map(|d| 2 * pad + 1 + (density * d).ceil().max(2.) as usize);
        if w > side || h > side {
            return false;
        }
        if let Some(&(left, y)) = shelves.range((w, 0)..).next() {
            chart.origin = [side - left, y];
            shelves.remove(&(left, y));
            shelves.insert((left - w, y));
        } else {
            if used + h > side {
                return false;
            }
            chart.origin = [0, used];
            shelves.insert((side - w, used));
            used += h;
        }
        chart.size = [w, h];
    }
    true
}

pub(super) fn pack(charts: &mut [Chart], side: usize, pad: usize) -> Result<()> {
    if !trial(charts, side, pad, 0.) {
        return Err(Error::invalid(
            "atlas.size",
            format!(
                "{} islands need more space with {pad} px padding. Increase --atlas or reduce the input",
                charts.len()
            ),
        ));
    }
    let max = charts.iter().map(|c| c.extent[0]).fold(0., f64::max);
    let (mut lo, mut hi) = (0., side as f64 / max);
    for _ in 0..20 {
        let density = (lo + hi) * 0.5;
        if trial(charts, side, pad, density) {
            lo = density;
        } else {
            hi = density;
        }
    }
    if !trial(charts, side, pad, lo) {
        return Err(Error::invalid("atlas.size", "unstable packing"));
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_edges_are_allowed_but_interior_crossings_and_containment_fail() {
        let a = [[0., 0.], [1., 0.], [0., 1.]];
        let b = [[1., 1.], [0., 1.], [1., 0.]];
        let c = [[0.2, 0.2], [0.2, 0.4], [0.4, 0.2]];
        let d = [[-0.5, 0.5], [1.5, 0.2], [2., 0.7]];
        let e = [[1., 0.], [2., 0.], [2., 1.]];
        for (t, want) in [(a, true), (b, false), (c, true), (d, true), (e, false)] {
            assert_eq!(overlaps(&[0, 1], |i| [a, t][i], &mut 12), want);
        }
    }
}
