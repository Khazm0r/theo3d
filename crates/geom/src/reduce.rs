//! Progressive endpoint contractions on a closed orientable surface.
//! Candidates are deterministic. No intermediate soup is exposed as a Solid.
use crate::{GeometryError, Mesh, RepairOptions, Solid, Vec3};

mod rings;
const MAX_ROUNDS: usize = 64;
const MAX_RING: usize = 128;
const GONE: u32 = u32::MAX;

#[derive(Clone, Copy, Default)]
struct Planes {
    // Symmetric matrix coefficients of sum(weight * distance_to_plane²).
    aa: Vec3,
    cross: Vec3,
    linear: Vec3,
    offset: f64,
    weight: f64,
}
impl Planes {
    fn add(&mut self, r: Self) {
        self.aa += r.aa;
        self.cross += r.cross;
        self.linear += r.linear;
        self.offset += r.offset;
        self.weight += r.weight;
    }
    fn face(n: Vec3, origin: Vec3) -> Self {
        let w = n.length();
        let v = n / w;
        let h = -v.dot(origin);
        Self {
            aa: v * v * w,
            cross: Vec3::new(v.x * v.y, v.y * v.z, v.z * v.x) * (2. * w),
            linear: v * (2. * w * h),
            offset: w * h * h,
            weight: w,
        }
    }
    fn error(self, p: Vec3) -> f64 {
        let pairs = Vec3::new(p.x * p.y, p.y * p.z, p.z * p.x);
        ((self.aa.dot(p * p) + self.cross.dot(pairs) + self.linear.dot(p) + self.offset)
            / self.weight)
            .max(0.)
    }
}

#[derive(Clone, Copy, Debug)]
struct Step {
    from: u32,
    to: u32,
    cost: f64,
}

/// Reusable prefix plan. One accepted edge contraction removes two triangles.
/// The priority is a heuristic in square metres, not a bound on surface error.
pub struct Reduction<'a> {
    base: &'a Solid,
    steps: Vec<Step>,
    boundary: bool,
}

/// In-flight surface. Deleted triangles are tombstones, vertex coordinates never move.
/// All operations around a vertex are visited in a deterministic order.
struct Work {
    points: Vec<Vec3>,
    faces: Vec<[u32; 3]>,
    ring: Vec<Vec<u32>>,
    planes: Vec<Planes>,
    fixed: Vec<bool>,
    remaining: usize,
    protect_xy: bool,
}

impl Work {
    fn new(base: &Solid, origin: Vec3, span: f64, boundary: bool) -> Self {
        let mesh = base.mesh();
        let count = mesh.vertices.len();
        let points: Vec<_> = mesh.vertices.iter().map(|p| (*p - origin) / span).collect();
        let mut ring = vec![Vec::new(); count];
        let mut planes = vec![Planes::default(); count];
        let mut fixed = vec![false; count];
        // Preserve at least one exact support point in each coordinate direction.
        let bounds = base.metrics().bounds;
        for axis in 0..3 {
            for edge in [bounds.min[axis], bounds.max[axis]] {
                if let Some(i) = mesh.vertices.iter().position(|v| v[axis] == edge) {
                    fixed[i] = true;
                }
            }
        }
        // Terrain borders are shared by independent tiles.
        if boundary {
            for (i, p) in mesh.vertices.iter().enumerate() {
                fixed[i] |=
                    (0..2).any(|axis| p[axis] == bounds.min[axis] || p[axis] == bounds.max[axis]);
            }
        }
        for (f, &face) in mesh.triangles.iter().enumerate() {
            let [a, b, c] = face.map(|i| points[i as usize]);
            let n = (b - a).cross(c - a);
            if n.length() <= 1e-24 || !n.is_finite() {
                // Locally ill-conditioned after normalization. Pin this face.
                for i in face {
                    fixed[i as usize] = true;
                }
            } else {
                let plane = Planes::face(n, a);
                for i in face {
                    planes[i as usize].add(plane);
                }
            }
            for i in face {
                ring[i as usize].push(f as u32);
            }
        }
        Self {
            points,
            faces: mesh.triangles.clone(),
            ring,
            planes,
            fixed,
            remaining: mesh.triangles.len(),
            protect_xy: boundary,
        }
    }

    fn price(&self, a: u32, b: u32) -> f64 {
        let i = a as usize;
        let j = b as usize;
        if self.fixed[i] || self.ring[i].len() > MAX_RING || self.ring[j].len() > MAX_RING {
            return f64::INFINITY;
        }
        let d = self.points[i].distance_squared(self.points[j]);
        // A small tie breaker avoids very long edges on coplanar runs.
        self.planes[i].error(self.points[j]) + 0.00001 * d
    }
    fn neighbours(&self, v: u32, out: &mut Vec<u32>) {
        out.clear();
        // One outgoing edge per incident face in a consistently wound closed fan.
        for &f in &self.ring[v as usize] {
            let t = self.faces[f as usize];
            out.push(
                t[if t[0] == v {
                    1
                } else if t[1] == v {
                    2
                } else {
                    0
                }],
            );
        }
        out.sort_unstable();
    }
    fn legal(&self, a: u32, b: u32, left: &mut Vec<u32>, right: &mut Vec<u32>) -> bool {
        if self.remaining <= 12 || self.fixed[a as usize] {
            return false;
        }
        self.neighbours(a, left);
        self.neighbours(b, right);
        if left.len() == 3 && right.len() == 3 {
            return false;
        }
        // Link condition. An extra common neighbour would pinch a handle.
        if left
            .iter()
            .filter(|v| right.binary_search(v).is_ok())
            .take(3)
            .count()
            != 2
        {
            return false;
        }
        let mut removed = 0;
        for &id in &self.ring[a as usize] {
            let face = self.faces[id as usize];
            if face.contains(&b) {
                removed += 1;
                continue;
            }
            let [p, q, r] = face.map(|i| self.points[i as usize]);
            let [x, y, z] = face.map(|i| self.points[if i == a { b } else { i } as usize]);
            let before = (q - p).cross(r - p);
            let after = (y - x).cross(z - x);
            let after_len = after.length_squared();
            let scale = x
                .distance_squared(y)
                .max(y.distance_squared(z))
                .max(z.distance_squared(x));
            // Reject flipped, near-flat and locally severe folds.
            // A tilted face can keep its 3D normal yet fold over in XY.
            // A protected height field must remain a function of its base.
            if self.protect_xy
                && before.z != 0.
                && (before.z * after.z <= 0. || after.z.abs() <= scale * 1e-10)
            {
                return false;
            }
            if after_len <= (scale * 1e-10).powi(2)
                || before.dot(after) <= 0.2 * (before.length_squared() * after_len).sqrt()
            {
                return false;
            }
        }
        removed == 2
    }
    fn merge(&mut self, a: u32, b: u32) {
        let ia = a as usize;
        let ib = b as usize;
        for f in std::mem::take(&mut self.ring[ia]) {
            let t = &mut self.faces[f as usize];
            if t.contains(&b) {
                for v in *t {
                    if v != a {
                        self.ring[v as usize].retain(|&id| id != f);
                    }
                }
                *t = [GONE; 3];
                self.remaining -= 1;
            } else {
                for v in t {
                    if *v == a {
                        *v = b;
                    }
                }
                self.ring[ib].push(f);
            }
        }
        let extra = self.planes[ia];
        self.planes[ib].add(extra);
    }

    fn sequence(&mut self, span: f64, max_steps: usize) -> Vec<Step> {
        let mut steps = Vec::new();
        let mut edges = Vec::new();
        let mut left = Vec::new();
        let mut right = Vec::new();
        let mut touched = vec![false; self.points.len()];
        let mut high = 0f64;
        for _ in 0..MAX_ROUNDS {
            if self.remaining <= 12 || steps.len() >= max_steps {
                break;
            }
            edges.clear();
            touched.fill(false);
            for &[a, b, c] in &self.faces {
                if a == GONE {
                    continue;
                }
                for (u, v) in [(a, b), (b, c), (c, a)] {
                    // One edge per opposite pair.
                    if u >= v {
                        continue;
                    }
                    let uv = self.price(u, v);
                    let vu = self.price(v, u);
                    if uv.min(vu).is_finite() {
                        let (x, y) = if uv < vu { (u, v) } else { (v, u) };
                        // Quantizing only the scheduling cost stabilizes near-ties for translated copies.
                        edges.push(((uv.min(vu) * 1e14).round() as u64, x, y));
                    }
                }
            }
            edges.sort_unstable();
            let begin = steps.len();
            let low = edges.get(edges.len() / 10).map_or(0, |e| e.0);
            let budget = low.saturating_mul(4).max(64);
            for &(price, u, v) in &edges {
                if steps.len() > begin
                    && price > budget
                    && steps.len() - begin >= (edges.len() / 80).max(1)
                {
                    break;
                }
                if self.remaining <= 12 || steps.len() == max_steps {
                    break;
                }
                if touched[u as usize] || touched[v as usize] {
                    continue;
                }
                for (from, to) in [(u, v), (v, u)] {
                    let cost = self.price(from, to);
                    if cost.is_finite() && self.legal(from, to, &mut left, &mut right) {
                        self.merge(from, to);
                        touched[from as usize] = true;
                        touched[to as usize] = true;
                        high = high.max(cost * span * span);
                        steps.push(Step {
                            from,
                            to,
                            cost: high,
                        });
                        break;
                    }
                }
            }
            if steps.len() == begin {
                break;
            }
        }
        steps
    }
}

impl Solid {
    /// Build a progressive endpoint-collapse plan. Keeping the planar XY boundary is
    /// useful when a height field must still meet independently exported neighbours.
    pub fn reduction(&self, max_steps: usize, keep_xy_boundary: bool) -> Reduction<'_> {
        let b = self.metrics().bounds;
        let span = (b.max - b.min).max_element();
        let steps = if max_steps == 0 || self.metrics().size.triangles <= 12 {
            vec![]
        } else {
            Work::new(self, (b.min + b.max) * 0.5, span, keep_xy_boundary).sequence(span, max_steps)
        };
        Reduction {
            base: self,
            steps,
            boundary: keep_xy_boundary,
        }
    }
}
impl Reduction<'_> {
    pub fn costs(&self) -> impl ExactSizeIterator<Item = f64> + '_ {
        self.steps.iter().map(|s| s.cost)
    }
    pub fn original(&self) -> &Solid {
        self.base
    }
    /// Check the entire candidate after applying a prefix. A link-safe sequence
    /// still needs global self-intersection, metric and winding checks.
    pub fn at(&self, n: usize) -> Result<Solid, GeometryError> {
        if n > self.steps.len() {
            return Err(GeometryError::Parameter {
                field: "steps",
                rule: "beyond reduction plan",
            });
        }
        if n == 0 {
            return Ok(self.base.clone());
        }
        let src = self.base.mesh();
        let mut parent = (0..src.vertices.len() as u32).collect::<Vec<_>>();
        for s in self.steps.iter().take(n).rev() {
            parent[s.from as usize] = parent[s.to as usize];
        }
        let triangles: Vec<_> = src
            .triangles
            .iter()
            .filter_map(|t| {
                let [a, b, c] = t.map(|i| parent[i as usize]);
                (a != b && a != c && b != c).then_some([a, b, c])
            })
            .collect();
        if triangles.len() + 2 * n != src.triangles.len() {
            return Err(GeometryError::Construction {
                reason: "collapse_count",
            });
        }
        let mesh = Mesh {
            vertices: src.vertices.clone(),
            triangles,
        };
        let (solid, repair) = mesh.repair(RepairOptions {
            unused: true,
            ..Default::default()
        })?;
        if repair.unused.len() != n
            || self.base.metrics().genus != solid.metrics().genus
            || self.base.metrics().bounds != solid.metrics().bounds
        {
            return Err(GeometryError::Construction {
                reason: "lod_invariant",
            });
        }
        Ok(solid)
    }
    /// Prefer complete columns for periodic grids. Only affects the order of
    /// nearly equal candidates, never the number of requested contractions.
    pub fn column_width(&self) -> usize {
        let mesh = self.base.mesh();
        let t = mesh.triangles[0];
        let n = (t[2] as usize).saturating_sub(1);
        if !self.boundary
            && self.base.metrics().genus == 1
            && t[0..2] == [0, 1]
            && n >= 12
            && mesh.vertices.len() % n == 0
        {
            let width = mesh.vertices.len() / n;
            if (3..=4).contains(&width) {
                return width;
            }
        }
        1
    }
    /// Optionally compensate for volume lost at low resolutions. Move only
    /// free coordinates, with per-vertex trust regions. Bound the maximum
    /// correction in metres, relative to the contracted endpoints. For complete
    /// regular sweeps it is relative to the closest angular sample.
    pub fn fitted(&self, n: usize) -> Result<(Solid, f64), GeometryError> {
        let (reduced, deviation) = match (n > 0 && n <= self.steps.len() && !self.boundary)
            .then(|| rings::fit(self.base, n))
            .flatten()
        {
            Some(result) => result,
            None => (self.at(n)?, 0.),
        };
        if n == 0 || (reduced.metrics().volume / self.base.metrics().volume - 1.).abs() <= 0.01 {
            return Ok((reduced, deviation));
        }
        let mesh = reduced.mesh();
        let bounds = reduced.metrics().bounds;
        let size = bounds.max - bounds.min;
        let origin = (bounds.min + bounds.max) * 0.5;
        let scale = size.max_element();
        let center = |&v: &Vec3| (v - origin) / scale;
        let initial: Vec<Vec3> = mesh.vertices.iter().map(center).collect();
        let mut points = initial.clone();
        let mut radius = vec![0.105 * size.min_element() / scale; points.len()];
        for &[a, b, c] in &mesh.triangles {
            for (p, q) in [(a, b), (b, c), (c, a)] {
                let (p, q) = (p as usize, q as usize);
                let limit = initial[p].distance(initial[q]) * 0.22;
                radius[p] = radius[p].min(limit);
                radius[q] = radius[q].min(limit);
            }
        }
        let goal = 6. * self.base.metrics().volume / scale.powi(3);
        let mut gradient = vec![Vec3::ZERO; points.len()];
        for _ in 0..5 {
            let mut vol = 0.;
            gradient.fill(Vec3::ZERO);
            for &tri in &mesh.triangles {
                let [i, j, k] = tri.map(|v| v as usize);
                let [a, b, c] = [points[i], points[j], points[k]];
                vol += a.dot(b.cross(c));
                gradient[i] += b.cross(c);
                gradient[j] += c.cross(a);
                gradient[k] += a.cross(b);
            }
            if (vol - goal).abs() <= goal * 0.002 {
                break;
            }
            let mut norm = 0.;
            for (i, g) in gradient.iter_mut().enumerate() {
                let v = mesh.vertices[i];
                let fixed =
                    |axis: usize| v[axis] == bounds.min[axis] || v[axis] == bounds.max[axis];
                if self.boundary && (fixed(0) || fixed(1)) {
                    *g = Vec3::ZERO;
                }
                for ax in 0..3 {
                    if fixed(ax) || (self.boundary && ax < 2) {
                        g[ax] = 0.;
                    }
                }
                if points[i].distance(initial[i]) >= radius[i] * 0.99999 {
                    *g = Vec3::ZERO;
                }
                norm += g.length_squared();
            }
            if norm < 1e-30 {
                break;
            }
            for (i, p) in points.iter_mut().enumerate() {
                let step = gradient[i] * ((goal - vol) / norm);
                let delta = (*p - initial[i] + step).clamp_length_max(radius[i]);
                *p = initial[i] + delta;
            }
        }
        let mut candidate = mesh.clone();
        let mut movement = 0f64;
        for (i, v) in candidate.vertices.iter_mut().enumerate() {
            let change = (points[i] - initial[i]) * scale;
            *v = (*v + change).clamp(bounds.min, bounds.max);
            movement = movement.max(v.distance(mesh.vertices[i]));
        }
        let normal = |m: &Mesh, t: [u32; 3]| {
            let [a, b, c] = t.map(|i| m.vertices[i as usize]);
            (b - a).cross(c - a)
        };
        if movement > 0.
            && mesh
                .triangles
                .iter()
                .all(|&t| normal(mesh, t).dot(normal(&candidate, t)) > 0.)
        {
            if let Ok(fitted) = candidate.validate() {
                if fitted.metrics().bounds == bounds
                    && fitted.metrics().genus == reduced.metrics().genus
                    && (fitted.metrics().volume - self.base.metrics().volume).abs()
                        < (reduced.metrics().volume - self.base.metrics().volume).abs()
                {
                    return Ok((fitted, movement + deviation));
                }
            }
        }
        Ok((reduced, deviation))
    }
}
