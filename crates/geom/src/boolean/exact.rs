//! Canonical homogeneous points. For (x, y, z, w), w is positive, the
//! components share no divisor and the represented position is (x,y,z)/w.
//! Conversion to f64 happens only for broad-phase queries and final output.
use super::{Result, construction, filter};
use crate::{GeometryError, Quick, Solid, Vec3};
use num_bigint::{BigInt as Int, Sign};
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{Signed, ToPrimitive, Zero};
use std::cell::OnceCell;
use std::cmp::Ordering;
use std::collections::HashMap;

pub(super) const MAX_POINTS: usize = 131_072;
pub(super) type Tri = [u32; 3];

pub(super) fn sign(v: &Int) -> i8 {
    match v.sign() {
        Sign::Minus => -1,
        Sign::NoSign => 0,
        Sign::Plus => 1,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Point {
    xyz: [Int; 3],
    w: Int,
}

impl Point {
    pub fn from_vec(v: Vec3) -> Self {
        // All denominators are powers of two, so the largest is the LCM.
        let q = v
            .to_array()
            .map(|x| BigRational::from_float(x).expect("validated position"));
        let w = q.iter().map(|r| r.denom()).max().unwrap().clone();
        let xyz = q.map(|r| r.numer() << ((w.bits() - r.denom().bits()) as usize));
        Self { xyz, w }
    }

    pub fn rounded(&self) -> Result<Vec3> {
        let mut v = Vec3::ZERO;
        for i in 0..3 {
            v[i] = BigRational::new_raw(self.xyz[i].clone(), self.w.clone())
                .to_f64()
                .filter(|x| x.is_finite())
                .ok_or_else(|| construction("point outside f64 range"))?;
        }
        Ok(v)
    }

    pub fn cmp_axis(&self, other: &Point, k: usize) -> Ordering {
        (&self.xyz[k] * &other.w).cmp(&(&other.xyz[k] * &self.w))
    }

    /// Intersect a segment with a linear form evaluated on its *homogeneous*
    /// endpoints. The form may be a plane or a line in a projected plane.
    pub fn crossing(a: &Self, b: &Self, sa: &Int, sb: &Int) -> Self {
        debug_assert!(sign(sa) * sign(sb) < 0);
        let mut xyz: [Int; 3] = std::array::from_fn(|i| sa * &b.xyz[i] - sb * &a.xyz[i]);
        let mut w = sa * &b.w - sb * &a.w;
        let mut divisor = xyz.iter().fold(w.clone(), |d, x| d.gcd(x));
        if w.sign() == Sign::Minus {
            divisor = -divisor;
        }
        for x in &mut xyz {
            *x /= &divisor;
        }
        w /= divisor;
        Self { xyz, w }
    }

    /// Interior sample only, not a pooled point. Avoid rounding a sample
    /// into a neighboring patch or onto the plane of a very thin wall.
    pub fn center([a, b, c]: [&Self; 3]) -> Self {
        let factors = [&b.w * &c.w, &a.w * &c.w, &a.w * &b.w];
        Self {
            xyz: std::array::from_fn(|i| {
                &a.xyz[i] * &factors[0] + &b.xyz[i] * &factors[1] + &c.xyz[i] * &factors[2]
            }),
            w: &a.w * &factors[0] * 3,
        }
    }

    fn direction(&self, b: &Self) -> [Int; 3] {
        std::array::from_fn(|k| &b.xyz[k] * &self.w - &self.xyz[k] * &b.w)
    }
}

#[derive(PartialEq, Eq)]
pub(super) struct Plane {
    n: [Int; 3],
    d: Int,
    pub axis: usize,
}
impl Plane {
    pub fn through([a, b, c]: [&Point; 3]) -> Self {
        let u = a.direction(b);
        let v = a.direction(c);
        let mut n = cross(&u, &v);
        let mut d = -dot(&n, &a.xyz);
        for x in &mut n {
            *x *= &a.w;
        }
        let gcd = n.iter().fold(d.clone(), |g, x| g.gcd(x));
        debug_assert!(!gcd.is_zero());
        for x in &mut n {
            *x /= &gcd;
        }
        d /= gcd;
        let axis = (0..3).max_by_key(|&i| n[i].abs()).unwrap();
        Self { n, d, axis }
    }
    pub fn eval(&self, p: &Point) -> Int {
        dot(&self.n, &p.xyz) + &self.d * &p.w
    }
    pub fn facing(&self, k: usize) -> i8 {
        sign(&self.n[k])
    }
    pub fn parallel(&self, other: &Self) -> bool {
        let k = self.axis;
        (0..3).all(|i| &self.n[i] * &other.n[k] == &self.n[k] * &other.n[i])
    }
}
fn dot(a: &[Int; 3], b: &[Int; 3]) -> Int {
    &a[0] * &b[0] + &a[1] * &b[1] + &a[2] * &b[2]
}

fn cross(u: &[Int; 3], v: &[Int; 3]) -> [Int; 3] {
    std::array::from_fn(|k| {
        let (i, j) = ((k + 1) % 3, (k + 2) % 3);
        &u[i] * &v[j] - &u[j] * &v[i]
    })
}

/// When the voids consume almost all material, even correctly rounded
/// individual volumes can lose the entire difference. Accumulate signed
/// determinants of the stored f64 vertices on a common dyadic grid per
/// shell. There is only one conversion to f64 after subtracting the voids.
pub(super) fn net_volume<'a>(shells: impl Iterator<Item = (bool, &'a Solid)>) -> f64 {
    let mut total = BigRational::zero();
    for (inner, solid) in shells {
        let mesh = solid.mesh();
        let points: Vec<_> = mesh.vertices.iter().copied().map(Point::from_vec).collect();
        let bits = points.iter().map(|p| p.w.bits()).max().unwrap();
        let coords: Vec<_> = points
            .into_iter()
            .map(|p| {
                let shift = (bits - p.w.bits()) as usize;
                p.xyz.map(|x| x << shift)
            })
            .collect();
        let mut numerator = Int::zero();
        for t in &mesh.triangles {
            let [a, b, c] = t.map(|i| &coords[i as usize]);
            numerator += dot(a, &cross(b, c));
        }
        let denominator = Int::from(6) << (3 * (bits - 1)) as usize;
        let value = BigRational::new(numerator, denominator);
        if inner {
            total -= value;
        } else {
            total += value;
        }
    }
    total.to_f64().expect("finite bounded solid volumes")
}

/// Directed edge in the cyclic projection obtained by dropping axis k.
pub(super) struct Line {
    i: usize,
    j: usize,
    a: Int,
    b: Int,
    c: Int,
}
impl Line {
    pub fn through(p: &Point, q: &Point, k: usize) -> Self {
        let (i, j) = ((k + 1) % 3, (k + 2) % 3);
        Self {
            i,
            j,
            a: &p.xyz[j] * &q.w - &p.w * &q.xyz[j],
            b: &p.w * &q.xyz[i] - &p.xyz[i] * &q.w,
            c: &p.xyz[i] * &q.xyz[j] - &p.xyz[j] * &q.xyz[i],
        }
    }
    pub fn eval(&self, p: &Point) -> Int {
        &self.a * &p.xyz[self.i] + &self.b * &p.xyz[self.j] + &self.c * &p.w
    }
}

/// Both operands share a pool, so distinct construction paths for one
/// intersection always encode the same vertex index.
#[derive(Default)]
pub(super) struct Pool {
    /// Corners of the operands get their integers when somebody asks.
    points: Vec<OnceCell<Point>>,
    /// All points by their rounded position. Different ones can share it.
    ids: HashMap<[u64; 3], Vec<u32>, Quick>,
    rounded: Vec<Vec3>,
}
impl Pool {
    pub fn insert(&mut self, p: Point) -> Result<u32> {
        let at = p.rounded()?;
        self.intern(at, Some(p))
    }
    pub fn input(&mut self, v: Vec3) -> Result<u32> {
        self.intern(v, None)
    }
    /// Without a point the position itself is exact.
    fn intern(&mut self, at: Vec3, p: Option<Point>) -> Result<u32> {
        let at = at.map(|x| if x == 0. { 0. } else { x });
        let key = at.to_array().map(f64::to_bits);
        if let Some(list) = self.ids.get(&key) {
            let new = p.clone().unwrap_or_else(|| Point::from_vec(at));
            if let Some(id) = list.iter().find(|id| *self.get(**id) == new) {
                return Ok(*id);
            }
        }
        if self.points.len() >= MAX_POINTS {
            return Err(GeometryError::Limit {
                resource: "boolean points",
                limit: MAX_POINTS,
            });
        }
        let id = self.points.len() as u32;
        self.rounded.push(at);
        self.points
            .push(p.map_or_else(OnceCell::new, OnceCell::from));
        self.ids.entry(key).or_default().push(id);
        Ok(id)
    }
    pub fn get(&self, id: u32) -> &Point {
        let i = id as usize;
        self.points[i].get_or_init(|| Point::from_vec(self.rounded[i]))
    }
    pub fn place(&self, t: Tri) -> [Vec3; 3] {
        t.map(|i| self.rounded[i as usize])
    }
    /// The sign of `line(u, v, k)` at a point.
    pub fn turn(&self, u: u32, v: u32, p: u32, k: usize) -> i8 {
        let [a, b, at] = self.place([u, v, p]);
        match filter::turn(a, b, at.into(), k) {
            0 => sign(&self.line(u, v, k).eval(self.get(p))),
            side => side,
        }
    }
    pub fn positions(&self) -> &[Vec3] {
        &self.rounded
    }
    pub fn tri(&self, t: Tri) -> [&Point; 3] {
        t.map(|i| self.get(i))
    }
    pub fn line(&self, u: u32, v: u32, k: usize) -> Line {
        Line::through(self.get(u), self.get(v), k)
    }
    pub fn len(&self) -> usize {
        self.points.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn equal_rounded_positions_are_distinct_cut_keys() {
        let mut pool = Pool::default();
        let a = pool.input(Vec3::new(1., -0., 0.)).unwrap();
        let w = Int::from(1) << 60usize;
        let point = Point {
            xyz: [&w + 1, Int::zero(), Int::zero()],
            w,
        };
        let b = pool.insert(point).unwrap();
        assert_ne!(a, b);
        assert!(pool.get(a).cmp_axis(pool.get(b), 0).is_lt());
        assert_eq!(pool.positions(), &[Vec3::X, Vec3::X]);
        assert_eq!(pool.positions()[0].y.to_bits(), 0);
    }

    #[test]
    fn a_cut_through_a_corner_finds_the_corner() {
        let mut state = 9u32;
        let mut rnd = || {
            state = state.wrapping_mul(0x915f_77f5).wrapping_add(0x3c6e_f35f);
            f64::from(state) * 1e-9 - 2.1
        };
        for n in 0..2000 {
            let mut pool = Pool::default();
            let size = [1., 1e-3, 1e7, 1e-100, 1e100][n % 5];
            let v = Vec3::new(rnd(), rnd(), rnd() * f64::from(n as u32 % 2)) * size;
            let id = pool.input(v).unwrap();
            assert_eq!(pool.insert(Point::from_vec(v)).unwrap(), id);
            assert_eq!(pool.input(v).unwrap(), id);
            assert_eq!(pool.len(), 1);
        }
    }

    #[test]
    fn crossing_keys_survive_reversal_and_different_constructions() {
        for scale in [1e-50, 1. / 1024., 1., 1024., 1e24] {
            let at = |x, y, z| Point::from_vec(Vec3::new(x, y, z) * scale);
            let a = at(0., 0., 0.);
            let b = at(1., 1., 0.);
            let c = at(0., 1., 0.);
            let d = at(1., -1., 0.);
            let ab = Line::through(&a, &b, 2);
            let cd = Line::through(&c, &d, 2);
            let p = Point::crossing(&a, &b, &cd.eval(&a), &cd.eval(&b));
            let q = Point::crossing(&d, &c, &ab.eval(&d), &ab.eval(&c));
            assert_eq!(p, q);
            assert_eq!(p.rounded().unwrap().x, scale / 3.);
            assert!(ab.eval(&q).is_zero() && cd.eval(&q).is_zero());
        }
    }
}
