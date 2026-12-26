//! Pieces of long walls, fences and hedges. A piece runs along +X from 0, its
//! outer side is -Y and the ground lies at height 0. Neighbours share their
//! courses, so that stones of one reach into the next. Every piece draws its
//! own coarser levels for the distance and its collision boxes.
use super::*;
mod fences;
mod lay;
mod masonry;
mod parts;
use lay::Lay;

/// Metres from which on the coarser levels are drawn, for a wall of one metre.
const FAR: [f64; 2] = [20., 62.];
/// Pieces after which the pattern of a ruin repeats. All waves of the noise
/// divide it.
pub(in crate::script) const PERIOD: usize = 60;

/// A box for collisions that may rise along X.
#[derive(Clone, Copy)]
pub(in crate::script) struct Hull {
    pub lo: Vec3,
    pub hi: Vec3,
    pub slope: f64,
}
/// What a piece needs besides its finest parts.
#[derive(Default)]
pub(in crate::script) struct Extra {
    pub hulls: Vec<Hull>,
    /// Distance and parts of each coarser level.
    pub far: Vec<(f64, Vec<Piece>)>,
}

/// How much of a wall has fallen, as a share of its height. The same place
/// loses more with a larger `ruin` and never less.
#[derive(Clone, Copy)]
pub(in crate::script) struct Decay {
    pub ruin: f64,
    pub seed: u32,
}
pub(in crate::script) fn hash(seed: u32, a: i64, b: i64) -> f64 {
    let mut h = seed ^ 0x9e37_79b9;
    for (v, k) in [(a, 0x8da6_b343_u32), (b, 0xd816_3841), (7, 0xcb1a_b31f)] {
        h = (h ^ (v as u32).wrapping_mul(k)).wrapping_mul(0x5bd1_e995);
        h ^= h >> 15;
    }
    f64::from(h) / 4_294_967_296.
}
impl Decay {
    /// Smooth noise along the wall in 0..1. `u` counts pieces.
    fn wave(&self, u: f64, per: f64, salt: i64) -> f64 {
        let nodes = (PERIOD as f64 * per).round() as i64;
        let p = u * per;
        let i = p.floor();
        let t = p - i;
        let t = t * t * (3. - 2. * t);
        let at = |k: i64| hash(self.seed, (i as i64 + k).rem_euclid(nodes), salt);
        at(0) + (at(1) - at(0)) * t
    }
    /// Where a wall breaks first, in 0..1 and the same for every `ruin`.
    pub fn weak(&self, u: f64) -> f64 {
        let n =
            0.7 * self.wave(u, 0.25, 1) + 0.21 * self.wave(u, 1., 2) + 0.09 * self.wave(u, 4., 3);
        // Sums of noise crowd around the middle.
        ((n - 0.5) * 1.6 + 0.5).clamp(0., 0.98)
    }
    pub fn loss(&self, u: f64) -> f64 {
        if self.ruin <= 0. {
            return 0.;
        }
        ((1.35 * self.ruin - 0.9 * (1. - self.weak(u))) / 0.6).clamp(0., 1.)
    }
}

/// Options that all parts share.
struct Work<'a> {
    kind: &'a str,
    mats: Vec<&'a str>,
    long: f64,
    thick: f64,
    high: f64,
    /// Rise along X.
    slope: f64,
    /// Offset of both ends along X for each metre of Y, for corners.
    miter: [f64; 2],
    /// Whether the wall goes on beyond its ends.
    join: [bool; 2],
    decay: Decay,
    /// Number of this piece along the wall.
    cell: f64,
    seed: u32,
    /// 0 for the finest level.
    coarse: usize,
    /// Whether this level brings the collision boxes.
    hulls: bool,
}
impl Work<'_> {
    fn at(&self, x: f64, y: f64, z: f64) -> Vec3 {
        let u = (x / self.long).clamp(0., 1.);
        let shift = y * (self.miter[0] * (1. - u) + self.miter[1] * u);
        v(x + shift, y, z + self.slope * x)
    }
    fn mat(&self, i: usize) -> &str {
        self.mats[i.min(self.mats.len() - 1)]
    }
    fn loss(&self, x: f64) -> f64 {
        self.decay.loss(self.cell + x / self.long)
    }
    /// Random numbers of one thing, whatever else is drawn.
    fn rng(&self, what: &str, i: usize) -> Rng {
        Rng(seed(
            what,
            self.seed.wrapping_add((i as u32).wrapping_mul(0x9e37_79b9)),
        ))
    }
}

/// Turn all rings if they would enclose a negative volume.
fn facing(mut rings: Vec<Vec<Vec3>>) -> Vec<Vec<Vec3>> {
    let mid = |r: &[Vec3]| r.iter().copied().sum::<Vec3>() / r.len() as f64;
    let c = mid(&rings[0]);
    let up = mid(&rings[rings.len() - 1]) - c;
    let r = &rings[0];
    let turn: Vec3 = (0..r.len())
        .map(|i| (r[i] - c).cross(r[(i + 1) % r.len()] - c))
        .sum();
    if turn.dot(up) < 0. {
        rings.iter_mut().for_each(|r| r.reverse());
    }
    rings
}

impl Builder<'_> {
    pub(super) fn barrier(&mut self, w: &mut Words<'_>) -> Result<()> {
        let part = w.next("a part such as run")?;
        let kind = w.next("a kind such as fieldstone")?;
        let mats: Vec<_> = palette(w)?.split('/').collect();
        let size = w.point()?;
        positive(size.min_element())?;
        if size.max_element() > 60. {
            return Err(error("a piece of a barrier is at most 60 m long"));
        }
        let pair = |w: &mut Words<'_>, key: &str| -> Result<[f64; 2]> {
            w.pop(key).map_or(Ok([0.; 2]), number_list::<2>)
        };
        let join = pair(w, "join")?.map(|v| v != 0.);
        let mut work = Work {
            kind,
            mats,
            long: size.x,
            thick: size.y,
            high: size.z,
            slope: w.limited("slope", 0., -2., 2.)?,
            miter: pair(w, "miter")?,
            join,
            decay: Decay {
                ruin: w.limited("ruin", 0., 0., 1.)?,
                seed: w
                    .pop("wild")
                    .map_or(Ok(1), crate::script::compile::to_seed)?,
            },
            cell: w.limited("cell", 0., 0., 1e6)?,
            seed: self.rng.0,
            coarse: 0,
            hulls: true,
        };
        // A rough draft starts with the level for the distance.
        let first = usize::from(w.flag("plain")?);
        if !self.ops.is_empty() {
            return Err(error(
                "place a barrier with put, it takes no at=, rot= or scale=",
            ));
        }
        let near = self.body.parts.len();
        for coarse in first..=FAR.len() {
            work.coarse = coarse;
            work.hulls = coarse == first;
            let from = self.body.parts.len();
            let mut args = w.clone();
            self.piece(part, &work, &mut args)?;
            if coarse == first {
                args.finish()?;
                continue;
            }
            let parts = self.body.parts.split_off(from);
            let far = &mut self.body.extra.far;
            let reach = (FAR[coarse - 1] * work.high.max(1.).sqrt()).round();
            match far.iter_mut().find(|f| f.0 == reach) {
                Some(f) => f.1.extend(parts),
                None => far.push((reach, parts)),
            }
        }
        // All of it may have fallen.
        if self.body.parts.len() == near {
            let mat = work.mat(4).to_owned();
            self.block(&mat, v(0.1, 0., -0.5), Vec3::splat(0.2), O)?;
        }
        *w = Words::default();
        Ok(())
    }
    fn piece(&mut self, part: &str, k: &Work<'_>, w: &mut Words<'_>) -> Result<()> {
        match (part, k.kind) {
            ("run", "fieldstone" | "ashlar" | "town" | "tower") => self.stones(k, w),
            ("run", "brick" | "plaster") => self.faced(k),
            ("run", "iron") => self.iron(k),
            ("run", "rails") => self.rails(k),
            ("run", "planks") => self.planks(k),
            ("run", "wattle") => self.wattle(k),
            ("run", "palisade") => self.palisade(k),
            ("run", "hedge") => self.hedge(k),
            ("corner", _) => self.corner(k, w),
            ("end", _) => self.quoins(k),
            ("pier", _) => self.pier(k),
            ("post", _) => self.stake(k),
            ("leaf", _) => self.wing(k),
            ("drum", _) => self.heart(k),
            ("heap", _) => self.heap(k),
            _ => Err(error(format!(
                "unknown barrier part {part:.24} {:.24}",
                k.kind
            ))),
        }
    }
    fn hull(&mut self, k: &Work<'_>, lo: [f64; 3], hi: [f64; 3], slope: f64) {
        if k.hulls {
            let (lo, hi) = (Vec3::from_array(lo), Vec3::from_array(hi));
            self.body.extra.hulls.push(Hull { lo, hi, slope });
        }
    }
    fn prism(&mut self, mat: &str, rings: Vec<Vec<Vec3>>) -> Result<()> {
        self.loft(mat, &facing(rings), "fan")
    }
    /// A solid below a grid of heights. `xs` and `ys` increase.
    fn filling(
        &mut self,
        k: &Work<'_>,
        mat: &str,
        [xs, ys]: [&[f64]; 2],
        low: f64,
        top: impl Fn(usize, usize) -> f64,
    ) -> Result<()> {
        let (n, m) = (xs.len(), ys.len());
        let mut points = vec![];
        for up in [false, true] {
            for (j, y) in ys.iter().enumerate() {
                for (i, x) in xs.iter().enumerate() {
                    let z = if up { top(i, j).max(low + 0.02) } else { low };
                    points.push(point(k.at(*x, *y, z)));
                }
            }
        }
        let id = |i: usize, j: usize, up: usize| (up * n * m + j * n + i) as u32;
        let mut faces = vec![];
        let mut quad = |a: u32, b: u32, c: u32, d: u32| faces.extend([[a, b, c], [a, c, d]]);
        for j in 0..m - 1 {
            for i in 0..n - 1 {
                quad(
                    id(i, j, 1),
                    id(i + 1, j, 1),
                    id(i + 1, j + 1, 1),
                    id(i, j + 1, 1),
                );
                quad(
                    id(i, j, 0),
                    id(i, j + 1, 0),
                    id(i + 1, j + 1, 0),
                    id(i + 1, j, 0),
                );
            }
        }
        for i in 0..n - 1 {
            let e = m - 1;
            quad(id(i, 0, 0), id(i + 1, 0, 0), id(i + 1, 0, 1), id(i, 0, 1));
            quad(id(i + 1, e, 0), id(i, e, 0), id(i, e, 1), id(i + 1, e, 1));
        }
        for j in 0..m - 1 {
            let e = n - 1;
            quad(id(0, j + 1, 0), id(0, j, 0), id(0, j, 1), id(0, j + 1, 1));
            quad(id(e, j, 0), id(e, j + 1, 0), id(e, j + 1, 1), id(e, j, 1));
        }
        self.solid(
            mat,
            json!({"mesh":{"vertices":points,"triangles":faces}}),
            O,
        )
    }
    /// A straight bar between two points with a rectangular section, upright
    /// ends where it is level.
    fn bar(&mut self, mat: &str, a: Vec3, b: Vec3, [wide, tall]: [f64; 2]) -> Result<()> {
        let d = (b - a).normalize();
        let side = if d.z.abs() > 0.95 {
            X
        } else {
            d.cross(Z).normalize()
        };
        let up = side.cross(d).normalize();
        let ring = |p: Vec3| {
            [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)]
                .map(|(s, t)| p + side * (0.5 * s * wide) + up * (0.5 * t * tall))
                .to_vec()
        };
        self.prism(mat, vec![ring(a), ring(b)])
    }
}
/// Even steps from `a` to `b`, both included.
fn steps(a: f64, b: f64, n: usize) -> Vec<f64> {
    (0..=n).map(|i| a + (b - a) * i as f64 / n as f64).collect()
}
