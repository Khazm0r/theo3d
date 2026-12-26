//! What lies on the ground, kept for the next revision of an open scene. Only
//! the squares below a change are drawn again, with all things that reach in.
use super::super::{Instance, Model};
use super::GroundMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicI32, AtomicU8, Ordering::Relaxed};
use theo_io::Scene;

/// Texels along one side of a square.
const SIDE: usize = 32;

/// A thing with the box of texels that it can touch.
struct Print {
    source: Arc<Scene>,
    place: [u32; 5],
    big: bool,
    texels: [[usize; 2]; 2],
}
/// Raw marks of the things and of the ground inside of closed walls.
pub(in super::super) struct Stamps {
    size: [usize; 2],
    frame: [u64; 3],
    heights: Vec<f32>,
    list: Vec<Print>,
    marks: Vec<AtomicU8>,
    inside: Vec<AtomicI32>,
}
/// Squares that have to be drawn.
pub(super) struct Fresh {
    wide: usize,
    texels: usize,
    squares: Vec<bool>,
}
impl Fresh {
    pub fn holds(&self, texel: usize) -> bool {
        let (x, y) = (texel % self.texels, texel / self.texels);
        self.squares[y / SIDE * self.wide + x / SIDE]
    }
    fn squares([[a, b], [c, d]]: [[usize; 2]; 2], wide: usize) -> impl Iterator<Item = usize> {
        let (xs, ys) = (a / SIDE..=c / SIDE, b / SIDE..=d / SIDE);
        ys.flat_map(move |y| xs.clone().map(move |x| y * wide + x))
    }
    fn meets(&self, p: &Print) -> bool {
        Self::squares(p.texels, self.wide).any(|k| self.squares[k])
    }
}

impl Print {
    fn new(map: &GroundMap, p: &Instance, m: &Model, big: bool) -> Self {
        let b = p.bounds(m.bounds).unwrap_or(m.bounds);
        let at = |v: f64, k: usize| {
            let t = (v - map.origin[k]) / map.texel;
            t.clamp(0., (map.size[k] - 1) as f64) as usize
        };
        // Some texels more than `below` and `stamp` touch.
        let more = 3. * map.texel;
        Self {
            source: m.source.clone(),
            place: [
                p.at[0].to_bits(),
                p.at[1].to_bits(),
                p.at[2].to_bits(),
                p.yaw.to_bits(),
                p.scale.to_bits(),
            ],
            big,
            texels: [
                [at(b.min.x - more, 0), at(b.min.y - more, 1)],
                [at(b.max.x + more, 0), at(b.max.y + more, 1)],
            ],
        }
    }
    /// Unchanged models of two revisions share their shape.
    fn key(&self) -> (*const Scene, [u32; 5], bool) {
        (Arc::as_ptr(&self.source), self.place, self.big)
    }
}

impl Stamps {
    /// The things that have to be drawn, by their place in `near`, and where.
    /// All of the ground without a last revision.
    pub(super) fn new<'a>(
        map: &GroundMap,
        near: impl Iterator<Item = (&'a Instance, &'a Model, bool)>,
        last: Option<&Self>,
    ) -> (Self, Fresh, Vec<bool>) {
        let [w, h] = map.size;
        let wide = w.div_ceil(SIDE);
        let mut new = Self {
            size: map.size,
            frame: [map.origin[0], map.origin[1], map.texel].map(f64::to_bits),
            heights: map.heights.clone(),
            list: near.map(|(p, m, big)| Print::new(map, p, m, big)).collect(),
            marks: vec![],
            inside: vec![],
        };
        let mut fresh = Fresh {
            wide,
            texels: w,
            squares: vec![true; wide * h.div_ceil(SIDE)],
        };
        let last = last.filter(|l| l.size == new.size && l.frame == new.frame);
        let Some(last) = last else {
            new.marks.resize_with(w * h, Default::default);
            new.inside.resize_with(w * h, Default::default);
            let all = vec![true; new.list.len()];
            return (new, fresh, all);
        };
        fresh.squares.fill(false);
        let mut count = std::collections::HashMap::<_, (i32, [[usize; 2]; 2])>::new();
        for (list, one) in [(&new.list, 1), (&last.list, -1)] {
            for p in list {
                count.entry(p.key()).or_insert((0, p.texels)).0 += one;
            }
        }
        for (_, texels) in count.into_values().filter(|c| c.0 != 0) {
            for k in Fresh::squares(texels, wide) {
                fresh.squares[k] = true;
            }
        }
        for (i, (a, b)) in map.heights.iter().zip(&last.heights).enumerate() {
            if a.to_bits() != b.to_bits() {
                fresh.squares[i / w / SIDE * wide + i % w / SIDE] = true;
            }
        }
        let keep = |i: usize| !fresh.holds(i);
        new.marks = (last.marks.iter().enumerate())
            .map(|(i, m)| AtomicU8::new(if keep(i) { m.load(Relaxed) } else { 0 }))
            .collect();
        new.inside = (last.inside.iter().enumerate())
            .map(|(i, n)| AtomicI32::new(if keep(i) { n.load(Relaxed) } else { 0 }))
            .collect();
        let draw = new.list.iter().map(|p| fresh.meets(p)).collect();
        (new, fresh, draw)
    }
    /// Sums and flags do not depend on the order of the workers.
    pub fn marks(&self) -> (&[AtomicU8], &[AtomicI32]) {
        (&self.marks, &self.inside)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_box_covers_all_squares_that_it_touches() {
        let all: Vec<_> = Fresh::squares([[30, 0], [64, 33]], 4).collect();
        assert_eq!(all, [0, 1, 2, 4, 5, 6]);
        let fresh = Fresh {
            wide: 4,
            texels: 100,
            squares: (0..8).map(|k| k == 5).collect(),
        };
        assert!(fresh.holds(32 * 100 + 63) && !fresh.holds(31 * 100 + 63));
        assert!(!fresh.holds(32 * 100 + 64));
    }
}
