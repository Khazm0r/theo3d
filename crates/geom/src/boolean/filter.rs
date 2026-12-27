//! Signs of determinants in plain f64 with a bound for everything that was
//! rounded on the way. Zero means unsure, then the integers decide. Most
//! questions of a cut are far from a tie and never need them.
use crate::Vec3;

const EPS: f64 = f64::EPSILON;

/// A place that differs from the exact one by at most `off` along each axis,
/// apart from the rounding of its coordinates.
#[derive(Clone, Copy)]
pub(super) struct Near {
    pub at: Vec3,
    pub off: Vec3,
}
impl From<Vec3> for Near {
    fn from(at: Vec3) -> Self {
        Self {
            at,
            off: Vec3::ZERO,
        }
    }
}

/// A value and how far it is from the exact one at most.
#[derive(Clone, Copy)]
struct Rough(f64, f64);
impl Rough {
    /// The way from `a` to `b` along one axis. Both may be rounded.
    fn way(a: f64, b: f64, off: f64) -> Self {
        Self(b - a, 4. * EPS * (a.abs() + b.abs()) + off)
    }
    fn times(self, o: Self) -> Self {
        let v = self.0 * o.0;
        let lost = (self.0.abs() + self.1) * o.1 + self.1 * o.0.abs();
        Self(v, lost + EPS * (v.abs() + lost))
    }
    fn plus(self, o: Self, sign: f64) -> Self {
        let v = self.0 + sign * o.0;
        Self(v, (self.1 + o.1) * (1. + 4. * EPS) + EPS * v.abs())
    }
    /// Tiny values may have lost their digits below the range of f64. An
    /// overflow never passes the comparison.
    fn sign(self) -> i8 {
        if self.0.abs() > 2. * self.1 + 1e-200 && self.0.is_finite() {
            if self.0 > 0. { 1 } else { -1 }
        } else {
            0
        }
    }
}

/// On which side of the line from `a` to `b` a place lies, seen along axis `k`.
pub(super) fn turn(a: Vec3, b: Vec3, p: Near, k: usize) -> i8 {
    let (i, j) = ((k + 1) % 3, (k + 2) % 3);
    let way = |k: usize| Rough::way(a[k], b[k], 0.);
    let to = |k: usize| Rough::way(a[k], p.at[k], p.off[k]);
    way(i).times(to(j)).plus(way(j).times(to(i)), -1.).sign()
}

/// On which side of the plane of a triangle a place lies.
pub(super) fn above([a, b, c]: [Vec3; 3], p: Near) -> i8 {
    let u = |k: usize| Rough::way(a[k], b[k], 0.);
    let v = |k: usize| Rough::way(a[k], c[k], 0.);
    let part = |k: usize| {
        let (i, j) = ((k + 1) % 3, (k + 2) % 3);
        let n = u(i).times(v(j)).plus(u(j).times(v(i)), -1.);
        n.times(Rough::way(a[k], p.at[k], p.off[k]))
    };
    part(0).plus(part(1), 1.).plus(part(2), 1.).sign()
}

#[cfg(test)]
mod tests {
    use super::super::exact::{Line, Plane, Point, sign};
    use super::*;

    #[test]
    fn a_sure_sign_is_the_exact_one() {
        let mut state = 5u32;
        let mut rnd = || {
            state = state.wrapping_mul(0x915f_77f5).wrapping_add(0x3c6e_f35f);
            f64::from(state >> 8) / f64::from(1u32 << 24) - 0.5
        };
        let (mut sure, mut unsure) = (0, 0);
        for n in 0..6000 {
            let size = [1., 1e-3, 1e-60, 1e-110, 1e80, 1e155][n % 6];
            let from = [0., 700., 1e6][n / 6 % 3];
            let mut place = || (Vec3::new(rnd(), rnd(), rnd()) + Vec3::splat(from)) * size;
            let [a, b, c, mut p] = [place(), place(), place(), place()];
            let (s, t) = (rnd(), rnd());
            // Many lie on the plane or on a side, as well as f64 can say.
            match n / 18 % 4 {
                0 => p = a + (b - a) * s + (c - a) * t,
                1 => p = a + (b - a) * s,
                2 => p = a + (b - a) * s + (c - a) * 1e-13 * t,
                _ => {}
            }
            let exact = [a, b, c, p].map(Point::from_vec);
            let [u, v, w, q] = &exact;
            let mut check = |rough: i8, exact: i8| {
                assert!(rough == 0 || rough == exact, "{a} {b} {c} {p}");
                *if rough == 0 { &mut unsure } else { &mut sure } += 1;
            };
            check(
                above([a, b, c], p.into()),
                sign(&Plane::through([u, v, w]).eval(q)),
            );
            // The same for a point that f64 cannot hold.
            let near = Near {
                at: a / 3. + b / 3. + p / 3.,
                off: 8. * EPS * (a.abs() + b.abs() + p.abs()) + Vec3::splat(f64::MIN_POSITIVE),
            };
            let middle = Point::center([u, v, q]);
            check(
                above([a, b, c], near),
                sign(&Plane::through([u, v, w]).eval(&middle)),
            );
            for k in 0..3 {
                check(
                    turn(a, b, p.into(), k),
                    sign(&Line::through(u, v, k).eval(q)),
                );
                check(
                    turn(a, c, near, k),
                    sign(&Line::through(u, w, k).eval(&middle)),
                );
            }
        }
        assert!(sure > 20_000 && unsure > 2_000, "{sure} {unsure}");
    }
}
