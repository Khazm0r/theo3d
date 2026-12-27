//! Exact triangle intersections. Nonparallel planes yield at most a segment.
//! For coincident planes clip in the dominant 2-D projection. Every contact,
//! including an isolated point on a shared edge, reaches both face patches.
use super::{
    Result, construction,
    exact::{Line, Plane, Point, Pool, Tri, sign},
    filter,
    triangulate::Cuts,
};
use num_bigint::BigInt;
use std::cell::OnceCell;

pub(super) struct Face {
    pub tri: Tri,
    plane: OnceCell<Plane>,
    pub cuts: Cuts,
}

impl Face {
    pub fn new(tri: Tri) -> Self {
        Self {
            tri,
            plane: OnceCell::new(),
            cuts: Cuts::default(),
        }
    }
    pub fn plane(&self, pool: &Pool) -> &Plane {
        self.plane
            .get_or_init(|| Plane::through(pool.tri(self.tri)))
    }
    /// Whether another face surely lies on one side of the plane of this one.
    fn misses(&self, other: &Self, pool: &Pool) -> bool {
        let own = pool.place(self.tri);
        let [a, b, c] = pool.place(other.tri).map(|p| filter::above(own, p.into()));
        a != 0 && a == b && b == c
    }

    pub fn contains(&self, p: &Point, pool: &Pool) -> bool {
        let plane = self.plane(pool);
        let k = plane.axis;
        let orientation = plane.facing(k);
        (0..3).all(|i| {
            let line = pool.line(self.tri[i], self.tri[(i + 1) % 3], k);
            sign(&line.eval(p)) * orientation >= 0
        })
    }

    /// Whether a line through the plane of this face surely leaves it out: it
    /// passes its sides on different hands.
    fn beside(&self, [a, b]: [u32; 2], pool: &Pool) -> bool {
        let hand = |i: usize| {
            let [a, b, u, v] =
                [a, b, self.tri[i], self.tri[(i + 1) % 3]].map(|i| pool.positions()[i as usize]);
            filter::above([a, b, u], v.into())
        };
        let hands = [hand(0), hand(1), hand(2)];
        hands.contains(&1) && hands.contains(&-1)
    }

    fn sides(&self, other: &Self, pool: &Pool) -> [BigInt; 3] {
        let plane = other.plane(pool);
        pool.tri(self.tri).map(|p| plane.eval(p))
    }

    fn segment_hits(
        &self,
        other: &Self,
        sides: &[BigInt; 3],
        pool: &mut Pool,
        out: &mut Vec<u32>,
    ) -> Result<()> {
        for i in 0..3 {
            let j = (i + 1) % 3;
            let (a, b) = (self.tri[i], self.tri[j]);
            let (sa, sb) = (&sides[i], &sides[j]);
            if sign(sa) == 0 && other.contains(pool.get(a), pool) {
                out.push(a);
            } else if sign(sa) * sign(sb) < 0 && !other.beside([a, b], pool) {
                let p = Point::crossing(pool.get(a), pool.get(b), sa, sb);
                if other.contains(&p, pool) {
                    out.push(pool.insert(p)?);
                }
            }
        }
        Ok(())
    }

    fn coplanar(&self, other: &Self, pool: &mut Pool) -> Result<Vec<u32>> {
        let plane = other.plane(pool);
        let k = plane.axis;
        let dir = plane.facing(k);
        let mut polygon = pool.tri(self.tri).map(Point::clone).to_vec();
        for i in 0..3 {
            let line = pool.line(other.tri[i], other.tri[(i + 1) % 3], k);
            polygon = clip(&polygon, &line, dir);
            if polygon.is_empty() {
                break;
            }
        }
        let mut out = vec![];
        for p in polygon {
            let id = pool.insert(p)?;
            if !out.contains(&id) {
                out.push(id);
            }
        }
        Ok(out)
    }
}

fn clip(polygon: &[Point], line: &Line, dir: i8) -> Vec<Point> {
    let mut out = vec![];
    for (a, b) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
        let (sa, sb) = (line.eval(a), line.eval(b));
        if sign(&sa) * dir >= 0 {
            out.push(a.clone());
        }
        if sign(&sa) * sign(&sb) < 0 {
            out.push(Point::crossing(a, b, &sa, &sb));
        }
    }
    out
}

fn separate(side: &[BigInt; 3]) -> bool {
    let s = sign(&side[0]);
    s != 0 && sign(&side[1]) == s && sign(&side[2]) == s
}

/// Return 0 for no contact, 1 for a point, 2 for a segment, 3 for area.
pub(super) fn intersect(a: &mut Face, b: &mut Face, pool: &mut Pool) -> Result<u8> {
    if a.misses(b, pool) || b.misses(a, pool) {
        return Ok(0);
    }
    let ab = a.sides(b, pool);
    if separate(&ab) {
        return Ok(0);
    }
    let polygon = if ab.iter().all(|x| sign(x) == 0) {
        a.coplanar(b, pool)?
    } else {
        let ba = b.sides(a, pool);
        if separate(&ba) {
            return Ok(0);
        }
        let mut hits = vec![];
        a.segment_hits(b, &ab, pool, &mut hits)?;
        b.segment_hits(a, &ba, pool, &mut hits)?;
        hits.sort_unstable();
        hits.dedup();
        if hits.len() > 2 {
            return Err(construction("non-collinear triangle intersection"));
        }
        hits
    };
    if polygon.is_empty() {
        return Ok(0);
    }
    a.cuts.record(&polygon)?;
    b.cuts.record(&polygon)?;
    let dim = if polygon.len() < 3 {
        polygon.len() as u8
    } else {
        let line = pool.line(polygon[0], polygon[1], a.plane(pool).axis);
        if polygon[2..]
            .iter()
            .any(|&p| sign(&line.eval(pool.get(p))) != 0)
        {
            3
        } else {
            2
        }
    };
    Ok(dim)
}
