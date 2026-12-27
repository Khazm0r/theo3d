//! Which triangles of a building can be seen from outside: all of them are
//! drawn from many sides, and whatever owns a pixel somewhere is seen.
use std::collections::HashMap;
use theo_geom::{Quick, Vec3};

/// Groups of views that are drawn at the same time.
pub(super) const GROUPS: usize = 8;
/// Height of the eye in degrees and the number of views around the building.
const VIEWS: [(f64, usize); 4] = [(4., 12), (30., 12), (60., 6), (90., 1)];
/// Pixels along the sides of one picture.
const PICTURE: usize = 2048;

/// The whole numbers from `low`, rounded up, to `high`, rounded down.
fn span(low: f64, high: f64, end: usize) -> std::ops::Range<usize> {
    let first = low.max(0.) as usize;
    let first = first + usize::from((first as f64) < low);
    let last = if high < 0. { 0 } else { high as usize + 1 };
    first..last.min(end)
}

/// Triangles by their corners, each of which is turned only once per view.
pub(super) struct Shape {
    corners: Vec<Vec3>,
    faces: Vec<[u32; 3]>,
}
impl Shape {
    pub fn new(faces: impl Iterator<Item = [Vec3; 3]>) -> Self {
        let mut known = HashMap::<[u64; 3], u32, Quick>::default();
        let mut corners = vec![];
        let mut id = |p: Vec3| {
            let key = p.to_array().map(f64::to_bits);
            *known.entry(key).or_insert_with(|| {
                corners.push(p);
                corners.len() as u32 - 1
            })
        };
        let faces = faces.map(|f| f.map(&mut id)).collect();
        Self { corners, faces }
    }

    /// Which triangles own a pixel of `pixel` metres in a view of this group.
    pub fn seen(&self, pixel: f64, group: usize) -> Vec<bool> {
        let mut seen = vec![false; self.faces.len()];
        let mut picture = Picture::default();
        let (mut all, mut here) = (vec![], vec![]);
        let views = VIEWS
            .iter()
            .flat_map(|(rise, n)| (0..*n).map(move |k| (*rise, k, *n)));
        for (rise, k, turns) in views.skip((group + GROUPS - 1) % GROUPS).step_by(GROUPS) {
            let (s, c) = libm::sincos((k as f64 + 0.5) * std::f64::consts::TAU / turns as f64);
            let (up, flat) = libm::sincos(rise.to_radians());
            // Towards the eye, to the right and up in the picture.
            let eye = Vec3::new(c * flat, s * flat, up);
            let right = Vec3::new(-s, c, 0.);
            let top = eye.cross(right);
            let flat = |p: &Vec3| Vec3::new(p.dot(right), p.dot(top), p.dot(eye)) / pixel;
            all.clear();
            all.extend(self.corners.iter().map(flat));
            let start = [Vec3::splat(f64::INFINITY), Vec3::splat(f64::NEG_INFINITY)];
            let [lo, hi] = (all.iter()).fold(start, |[a, b], p: &Vec3| [a.min(*p), b.max(*p)]);
            let whole = [hi.x - lo.x, hi.y - lo.y].map(|v| v.max(0.) as usize + 2);
            // A long building needs more than one picture.
            let starts = |k: usize| (0..whole[k]).step_by(PICTURE);
            for (left, low) in starts(1).flat_map(|y| starts(0).map(move |x| (x, y))) {
                let start = lo + Vec3::new(left as f64, low as f64, 0.);
                here.clear();
                here.extend(all.iter().map(|p| *p - start));
                picture.clear([whole[0] - left, whole[1] - low].map(|v| v.min(PICTURE)));
                for (f, number) in self.faces.iter().zip(0..) {
                    picture.draw(f.map(|i| here[i as usize]), number);
                }
                for i in picture.owner.iter().filter(|i| **i != u32::MAX) {
                    seen[*i as usize] = true;
                }
            }
        }
        seen
    }
}

#[derive(Default)]
struct Picture {
    size: [usize; 2],
    depth: Vec<f64>,
    owner: Vec<u32>,
}
impl Picture {
    fn clear(&mut self, size: [usize; 2]) {
        self.size = size;
        self.depth.clear();
        self.depth.resize(size[0] * size[1], f64::NEG_INFINITY);
        self.owner.clear();
        self.owner.resize(size[0] * size[1], u32::MAX);
    }
    /// A triangle in this picture: to the right, up and towards the eye.
    fn draw(&mut self, q: [Vec3; 3], number: u32) {
        let [w, h] = self.size;
        let area = (q[1] - q[0]).truncate().perp_dot((q[2] - q[0]).truncate());
        // Seen from behind or from the side.
        if area <= 1e-9 {
            return;
        }
        let ends = |v: [f64; 3]| (v[0].min(v[1]).min(v[2]), v[0].max(v[1]).max(v[2]));
        // Many small ones lie between the pixels.
        let (left, right) = ends(q.map(|p| p.x));
        let all = span(left, right, w);
        if all.is_empty() {
            return;
        }
        let (low, high) = ends(q.map(|p| p.y));
        let (back, front) = ends(q.map(|p| p.z));
        // No pixel of it comes closer to the eye, however it is rounded.
        let around = 1. + (right - left) * (high - low) / area;
        let slack = 64. * f64::EPSILON * (1. + back.abs().max(front.abs())) * around;
        let front = front + slack;
        let sides = [(q[1], q[2]), (q[2], q[0]), (q[0], q[1])];
        let wide = right - left > 8.;
        for y in span(low, high, h) {
            let rows = sides.map(|(a, b)| ((b.x - a.x) * (y as f64 - a.y), b.y - a.y));
            let mut across = all.clone();
            if wide {
                // Where a row crosses the sides, with a pixel to spare.
                let (mut from, mut to) = (left, right);
                for ((c, d), (a, _)) in rows.iter().zip(sides) {
                    if d.abs() > 1e-6 {
                        let x = a.x + c / d;
                        if *d > 0. {
                            to = to.min(x + 1.);
                        } else {
                            from = from.max(x - 1.);
                        }
                    }
                }
                across = span(from, to, w);
                if across.is_empty() {
                    continue;
                }
            }
            let line = y * w;
            let depth = &mut self.depth[line..][across.clone()];
            let owner = &mut self.owner[line..][across.clone()];
            for (x, (old, owner)) in across.zip(depth.iter_mut().zip(owner)) {
                if front <= *old {
                    continue;
                }
                let side = |k: usize| rows[k].0 - rows[k].1 * (x as f64 - sides[k].0.x);
                let n = [side(0), side(1), side(2)];
                if n[0] < 0. || n[1] < 0. || n[2] < 0. {
                    continue;
                }
                let z = (n[0] * q[0].z + n[1] * q[1].z + n[2] * q[2].z) / area;
                if z > *old {
                    (*old, *owner) = (z, number);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The same question to a depth buffer that draws one after the other.
    fn plain(faces: &[[Vec3; 3]], pixel: f64, view: (f64, usize, usize)) -> Vec<bool> {
        let (rise, k, turns) = view;
        let (s, c) = libm::sincos((k as f64 + 0.5) * std::f64::consts::TAU / turns as f64);
        let (up, flat) = libm::sincos(rise.to_radians());
        let eye = Vec3::new(c * flat, s * flat, up);
        let right = Vec3::new(-s, c, 0.);
        let top = eye.cross(right);
        let flat = |p: Vec3| Vec3::new(p.dot(right), p.dot(top), p.dot(eye)) / pixel;
        let all: Vec<_> = faces.iter().map(|f| f.map(flat)).collect();
        let corners = || all.iter().flatten().copied();
        let lo = corners().reduce(|a, b| a.min(b)).unwrap();
        let hi = corners().reduce(|a, b| a.max(b)).unwrap();
        let [w, h] = [hi.x - lo.x, hi.y - lo.y].map(|v| v as usize + 2);
        let mut buffer = vec![(f64::NEG_INFINITY, usize::MAX); w * h];
        for (i, q) in all.iter().enumerate() {
            let q = q.map(|p| p - lo);
            let area = (q[1] - q[0]).truncate().perp_dot((q[2] - q[0]).truncate());
            if area <= 1e-9 {
                continue;
            }
            for (at, old) in buffer.iter_mut().enumerate() {
                let (x, y) = ((at % w) as f64, (at / w) as f64);
                let side = |a: Vec3, b: Vec3| (b.x - a.x) * (y - a.y) - (b.y - a.y) * (x - a.x);
                let n = [side(q[1], q[2]), side(q[2], q[0]), side(q[0], q[1])];
                let z = (n[0] * q[0].z + n[1] * q[1].z + n[2] * q[2].z) / area;
                if n.iter().all(|v| *v >= 0.) && z > old.0 {
                    *old = (z, i);
                }
            }
        }
        let mut seen = vec![false; faces.len()];
        let owners = buffer.iter().filter(|b| b.1 != usize::MAX);
        owners.for_each(|b| seen[b.1] = true);
        seen
    }

    #[test]
    fn shared_corners_show_the_same_faces() {
        let mut state = 7u32;
        let mut rnd = || {
            state = state.wrapping_mul(0x915f_77f5).wrapping_add(0x3c6e_f35f);
            f64::from(state >> 12) / f64::from(1u32 << 20)
        };
        // Boxes in boxes, equal faces twice, thin and tiny ones.
        let mut faces: Vec<[Vec3; 3]> = vec![];
        for _ in 0..60 {
            let at = Vec3::new(rnd(), rnd(), rnd()) * 3.;
            let size = Vec3::new(rnd(), rnd(), rnd()) * if rnd() < 0.3 { 2. } else { 0.4 };
            let p = |k: usize| {
                let on = |n: usize| f64::from((k >> n & 1) as u32);
                at + size * Vec3::new(on(0), on(1), on(2))
            };
            for [a, b, c, d] in [
                [0, 2, 3, 1],
                [4, 5, 7, 6],
                [0, 1, 5, 4],
                [2, 6, 7, 3],
                [0, 4, 6, 2],
                [1, 3, 7, 5],
            ] {
                faces.push([p(a), p(b), p(c)]);
                faces.push([p(a), p(c), p(d)]);
            }
        }
        for _ in 0..200 {
            let at = Vec3::new(rnd(), rnd(), rnd()) * 3.;
            faces.push([0; 3].map(|_| at + Vec3::new(rnd(), rnd(), rnd()) * 0.2));
        }
        faces.extend_from_within(100..160);
        let views = VIEWS
            .iter()
            .flat_map(|(rise, n)| (0..*n).map(move |k| (*rise, k, *n)));
        let mut want = vec![vec![false; faces.len()]; GROUPS];
        for (i, view) in views.enumerate() {
            let one = plain(&faces, 0.04, view);
            let all = want[(i + 1) % GROUPS].iter_mut();
            all.zip(one).for_each(|(a, b)| *a |= b);
        }
        let shape = Shape::new(faces.iter().copied());
        for (k, want) in want.iter().enumerate() {
            assert!(*want == shape.seen(0.04, k), "group {k}");
        }
        assert!(want.concat().contains(&true) && want.concat().contains(&false));
    }
}
