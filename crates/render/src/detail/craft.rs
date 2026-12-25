//! Patterns of worked materials, with joints, grain and veins. The same code
//! for Vulkan and Godot is in craft.glsl. Change both, a test compares them.
use super::{Field, FinishPattern, lattice};
use crate::{Vec3, sample::mix as hash};

/// One sample of a pattern. `value` shades, `tint` mixes in the second
/// colour, `gloss` adds roughness and `fill` tells where dirt collects.
#[derive(Clone, Copy)]
pub(super) struct Craft {
    pub slope: Vec3,
    pub value: f64,
    pub tint: f64,
    pub gloss: f64,
    pub fill: f64,
}

impl FinishPattern {
    /// Patterns that follow the model instead of the world.
    pub fn worked(self) -> bool {
        self as u32 >= Self::Wood as u32
    }
    /// Every body of these is a piece of its own.
    pub fn pieces(self) -> bool {
        use FinishPattern::*;
        matches!(self, Wood | Hewn | Marble | Granite | Metal)
    }
    /// Good starting values: cells per metre, bump, contrast, variation,
    /// roughness and metalness.
    pub fn defaults(self) -> [f64; 6] {
        use FinishPattern::*;
        match self {
            Wood => [4., 0.4, 0.55, 0.16, 0.66, 0.],
            Planks => [7., 0.45, 0.55, 0.16, 0.68, 0.],
            Tiles => [3., 0.5, 0.4, 0.1, 0.3, 0.],
            Blocks => [1.4, 0.8, 0.45, 0.08, 0.86, 0.],
            Hewn => [3., 0.7, 0.42, 0.1, 0.84, 0.],
            Plaster => [1.6, 0.6, 0.3, 0.06, 0.9, 0.],
            Marble => [1.4, 0.3, 0.6, 0.05, 0.26, 0.],
            Granite => [7., 0.5, 0.5, 0.1, 0.34, 0.],
            Concrete => [1.4, 0.6, 0.34, 0.12, 0.8, 0.],
            Metal => [3., 0.5, 0.36, 0.22, 0.4, 0.9],
            Weave => [160., 0.5, 0.5, 0.05, 0.92, 0.],
            Plain => [2., 0.4, 0.14, 0.1, 0.7, 0.],
            _ => [4., 0.04, 0.25, 0.2, 0.75, 0.],
        }
    }
    /// The second colour as a share of the first, if a material names none.
    pub fn second(self) -> [f64; 3] {
        use FinishPattern::*;
        match self {
            Wood => [0.46, 0.36, 0.28],
            Planks => [0.4, 0.32, 0.26],
            Tiles => [0.42, 0.4, 0.38],
            Blocks => [0.62, 0.59, 0.54],
            Hewn => [0.78, 0.66, 0.54],
            Plaster => [0.72, 0.62, 0.5],
            Marble => [0.24, 0.25, 0.27],
            Granite => [0.95, 0.62, 0.5],
            Concrete => [0.66, 0.63, 0.58],
            Metal => [0.7, 0.68, 0.66],
            Weave => [0.62, 0.6, 0.58],
            _ => [0.8, 0.78, 0.74],
        }
    }
}

fn v3(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}
fn field(f: f64, grad: Vec3) -> Field {
    Field { f, grad }
}
fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
fn fract(x: f64) -> f64 {
    x - x.floor()
}
fn unit(x: f64) -> f64 {
    x.clamp(0., 1.)
}
pub(super) fn fld(p: Vec3, s: Vec3, seed: u32) -> Field {
    let v = lattice(p * s, seed);
    field(v.f, v.grad * s)
}
pub(super) fn oct(p: Vec3, s: f64, seed: u32) -> Field {
    // Turned against the axes, or level walls would show the cells as squares.
    const A: Vec3 = Vec3::new(0.36, 0.48, -0.8);
    const B: Vec3 = Vec3::new(-0.8, 0.6, 0.);
    const C: Vec3 = Vec3::new(0.48, 0.64, 0.6);
    let v = lattice(v3(A.dot(p), B.dot(p), C.dot(p)) * s, seed);
    field(v.f, (A * v.grad.x + B * v.grad.y + C * v.grad.z) * s)
}
fn mul(a: Field, b: Field) -> Field {
    field(a.f * b.f, a.grad * b.f + b.grad * a.f)
}
fn soft(v: Field, a: f64, b: f64) -> Field {
    let t = unit((v.f - a) / (b - a));
    field(
        t * t * (3. - 2. * t),
        v.grad * (6. * t * (1. - t) / (b - a)),
    )
}
pub(super) fn line(v: Field, a: f64, b: f64) -> Field {
    (soft(v, a, b) * -1.).shift(1.)
}
pub(super) fn dice(q: Vec3, seed: u32) -> f64 {
    let [x, y, z] = q.to_array().map(|v| v as i64 as u32);
    let key =
        x.wrapping_mul(0x9e3779b1) ^ y.wrapping_mul(0x85ebca77) ^ z.wrapping_mul(0xc2b2ae3d) ^ seed;
    hash(key) as f64 / 4294967296.
}
pub(super) fn side(n: Vec3) -> usize {
    let a = n.abs();
    if a.x >= a.y && a.x > a.z {
        0
    } else if a.y > a.z {
        1
    } else {
        2
    }
}
pub(super) fn flat_on(p: Vec3, k: usize) -> Vec3 {
    match k {
        0 => v3(p.y, p.z, p.x),
        1 => v3(p.x, p.z, p.y),
        _ => p,
    }
}
pub(super) fn back_on(g: Vec3, k: usize) -> Vec3 {
    match k {
        0 => v3(g.z, g.x, g.y),
        1 => v3(g.x, g.z, g.y),
        _ => g,
    }
}
fn seam(x: f64, along: Vec3) -> Field {
    let f = fract(x);
    field(
        0.5 - (f - 0.5).abs(),
        along * if f >= 0.5 { -1. } else { 1. },
    )
}
fn both(a: Field, b: Field) -> Field {
    a + b + mul(a, b) * -1.
}
fn own(p: Vec3, body: f64) -> Vec3 {
    p + v3(37., 53., 29.) * body
}

fn wood(p: Vec3, end: f64, seed: u32, body: f64) -> Craft {
    let s = |i: u32| seed.wrapping_add(991 * i);
    let slow = v3(0.9, 0.9, 0.2);
    let bend = fld(p, slow, seed) * 0.24;
    let lean = fld(p, slow, s(1)) * 0.24;
    let x = field(p.x + fract(body * 7.13) * 1.7 - 0.85, Vec3::X) + bend;
    let y = field(p.y + fract(body * 13.71) * 1.7 - 0.85, Vec3::Y) + lean;
    let r = (x.f * x.f + y.f * y.f + 0.0004).sqrt();
    let radius = field(r, (x.grad * x.f + y.grad * y.f) / r);
    // A branch grows straight out of the middle. Boards cut across it.
    let shift = p.z + 41. * body;
    let k = (shift / 3.1).floor();
    let a = dice(v3(k, 1., 5.), seed);
    let turn = std::f64::consts::TAU * dice(v3(k, 2., 5.), seed);
    let has = if dice(v3(k, 3., 5.), seed) <= 0.6 {
        1.
    } else {
        0.
    };
    let (sin, cos) = libm::sincos(turn);
    let up = field(shift - (k + 0.3 + 0.4 * a) * 3.1, Vec3::Z);
    let off = x * sin + y * -cos;
    let out = x * cos + y * sin;
    let d2 = mul(off, off) + mul(up, up) * 0.7;
    let gate = soft(out, 0., 0.2) * has;
    let bell = |k: f64| {
        let e = libm::exp(-k * d2.f);
        mul(field(e, d2.grad * (-k * e)), gate)
    };
    let (swell, knot) = (bell(14.), bell(95.));
    let warp = fld(p, v3(2.3, 2.3, 0.33), s(2));
    let ring = ((radius * 17. + warp * 0.85 + swell * 2.6) * std::f64::consts::TAU).wave();
    let late = soft(ring, -0.35, 1.);
    let strand = fld(p, v3(21., 21., 0.8), s(3));
    let fine = fld(p, v3(68., 68., 1.9), s(4));
    let pore = soft(fld(p, v3(43., 43., 2.6), s(5)), 0.3, 0.75);
    let e = end.powi(4);
    let h = strand * 0.011 + fine * 0.0045 + swell * 0.05 + late * -0.008 + pore * -0.009;
    let value = 0.26 - 0.44 * late.f * (0.7 + 0.5 * warp.f) + 0.4 * strand.f + 0.36 * fine.f
        - 0.55 * pore.f
        - 1.1 * knot.f
        + 0.34 * bend.f
        + 0.5 * (fract(body * 29.3) - 0.5)
        - 0.3 * e;
    Craft {
        slope: h.grad,
        value,
        tint: unit(0.62 * late.f + 1.3 * knot.f + 0.22 * strand.f + 0.25 * e),
        gloss: 0.1 * e,
        fill: 0.,
    }
}
fn planks(p: Vec3, n: Vec3, seed: u32) -> Craft {
    let k = side(n);
    let q = flat_on(p, k);
    let row = q.x.floor();
    let reach = 13.;
    let at = q.y / reach + dice(v3(row, k as f64, 7.), seed);
    let id = dice(v3(row, at.floor(), k as f64), seed ^ 0x51a3);
    let w = wood(v3(q.x, q.z, q.y) * 0.57, 0., seed, id);
    let across = seam(q.x, Vec3::X);
    let ends = seam(at, Vec3::Y / reach) * reach;
    let gap = both(line(across, 0.012, 0.05), line(ends, 0.01, 0.04));
    // Two nails hold each end.
    let u = ((q.x - row - 0.5).abs() - 0.27).abs();
    let dist = (u * u + (ends.f - 0.2).powi(2) + 1e-6).sqrt();
    let nail = line(field(dist, Vec3::X), 0.024, 0.04).f;
    let mut g = v3(w.slope.x, w.slope.z, w.slope.y);
    g.x += (id - 0.5) * 0.09;
    g -= gap.grad * 0.03;
    Craft {
        slope: back_on(g, k),
        value: w.value + 0.55 * (fract(id * 57.7) - 0.5) - 1.3 * gap.f - 0.9 * nail,
        tint: w.tint.max(gap.f),
        gloss: 0.25 * gap.f,
        fill: gap.f,
    }
}
fn tiles(p: Vec3, n: Vec3, seed: u32) -> Craft {
    let k = side(n);
    let q = flat_on(p, k);
    let id = v3(q.x.floor(), q.y.floor(), k as f64);
    let gap = both(
        line(seam(q.x, Vec3::X), 0.009, 0.026),
        line(seam(q.y, Vec3::Y), 0.009, 0.026),
    );
    let glaze = oct(p, 1.9, seed);
    let fine = oct(p, 13., seed.wrapping_add(991));
    let tone = dice(id, seed ^ 0x51a3) - 0.5;
    // Hardly any tile lies perfectly level, so each has its own reflection.
    let tilt = v3(
        dice(id, seed ^ 0x77a1) - 0.5,
        dice(id, seed ^ 0x1c0d) - 0.5,
        0.,
    ) * 0.11;
    let g = tilt - gap.grad * 0.02;
    Craft {
        slope: back_on(g, k) + glaze.grad * 0.018 + fine.grad * 0.0022,
        value: (0.75 * tone + 0.28 * glaze.f + 0.2 * fine.f) * (1. - gap.f) + 0.2 * fine.f * gap.f,
        tint: gap.f,
        gloss: 0.4 * gap.f,
        fill: gap.f,
    }
}
fn hewn(at: Vec3, seed: u32, body: f64) -> Craft {
    let s = |i: u32| seed.wrapping_add(991 * i);
    let p = own(at, body);
    let broad = oct(p, 0.83, seed);
    let mid = oct(p, 2.7, s(1));
    let small = oct(p, 7.9, s(2));
    let sand = oct(p, 29., s(3));
    let grit = oct(p, 83., s(7));
    let dust = oct(p, 190., s(8));
    let dir = v3(9.7, 6.1, 11.3);
    let cut = (field(p.dot(dir), dir) + mid * 3.4 + broad * 4.).wave();
    let patch = oct(p, 1.31, s(4));
    let area = soft(patch, -0.05, 0.45);
    // Ragged hollows in patches, flakes with a sharp rim, pores and grains.
    let hollow = oct(p, 12.3, s(5)) * 0.8 + sand * 0.42 + grit * 0.24 + patch * 0.3;
    let pit = soft(hollow, 0.46, 0.82);
    let chip = soft(small + sand * 0.3 + grit * 0.12, 0.56, 0.66);
    let pore = soft(grit * -1. + dust * 0.4 + sand * 0.25, 0.5, 0.78);
    let spark = soft(grit + dust * 0.6, 0.42, 0.8).f;
    let h = broad * 0.1
        + mid * 0.05
        + small * 0.026
        + sand * 0.011
        + grit * 0.003
        + dust * 0.0009
        + pore * -0.004
        + mul(cut, area) * 0.026
        + pit * -0.012
        + chip * -0.0016;
    Craft {
        slope: h.grad,
        value: 0.3 * broad.f + 0.3 * mid.f + 0.38 * small.f + 0.56 * sand.f - 0.6 * pit.f
            + 0.52 * grit.f
            + 0.46 * dust.f
            + 0.5 * spark
            - 0.36 * pore.f
            + 0.2 * chip.f
            + 0.16 * cut.f * area.f
            + 0.8 * (fract(body * 29.3) - 0.5),
        tint: unit(0.4 + 0.9 * oct(p, 0.61, s(6)).f + 0.4 * mid.f),
        gloss: 0.1 * pit.f - 0.16 * spark,
        fill: 0.7 * pit.f,
    }
}
fn blocks(p: Vec3, n: Vec3, seed: u32) -> Craft {
    let k = side(n);
    let shake = oct(p, 4.7, seed.wrapping_add(6937)) * 0.016;
    let q = flat_on(p, k);
    let dq = flat_on(shake.grad, k);
    let y = (q.y + shake.f) * 2.;
    let row = y.floor();
    let shove = 0.5 * row.rem_euclid(2.) + 0.24 * dice(v3(row, 3., k as f64), seed);
    let u = q.x + shake.f + shove;
    let body = dice(v3(u.floor(), row, k as f64), seed ^ 0x51a3);
    let da = seam(u, Vec3::X + dq);
    let db = seam(y, Vec3::Y + dq);
    let db = field(0.5 * db.f, db.grad);
    let gap = both(line(da, 0.007, 0.028), line(db, 0.007, 0.028));
    let pillow = mul(soft(da, 0., 0.11), soft(db, 0., 0.11));
    let w = hewn(p * 1.6, seed, body);
    Craft {
        slope: back_on(pillow.grad * 0.035 - gap.grad * 0.02, k) + w.slope * (1. - 0.7 * gap.f),
        value: w.value * (1. - gap.f) + 18. * shake.f * gap.f - 0.25 * (1. - pillow.f),
        tint: mix(0.3 * w.tint, 1., gap.f),
        gloss: mix(w.gloss, 0.15, gap.f),
        fill: gap.f.max(w.fill),
    }
}
fn plaster(p: Vec3, seed: u32) -> Craft {
    let s = |i: u32| seed.wrapping_add(991 * i);
    let broad = oct(p, 1.3, seed);
    let hand = fld(p, v3(3.1, 3.1, 4.6), s(1));
    let trowel = (broad + hand * 0.45).ridge(55.);
    let grit = oct(p, 17., s(2));
    let sand = oct(p, 71., s(3));
    let h = broad * 0.026 + hand * 0.011 + trowel * 0.008 + grit * 0.003 + sand * 0.0012;
    let cloud = oct(p, 0.47, s(4)).f;
    let spot = oct(p, 2.3, s(5)).f;
    let t = unit((cloud + 0.5 * spot + 0.2 * hand.f - 0.1) / 0.65);
    Craft {
        slope: h.grad,
        value: 0.34 * cloud
            + 0.24 * broad.f
            + 0.22 * hand.f
            + 0.2 * grit.f
            + 0.3 * sand.f
            + 0.2 * trowel.f,
        tint: t * t * (3. - 2. * t),
        gloss: 0.,
        fill: 0.,
    }
}
fn marble(at: Vec3, seed: u32, body: f64) -> Craft {
    let s = |i: u32| seed.wrapping_add(991 * i);
    let p = own(at, body);
    let a = oct(p, 0.71, seed);
    let b = oct(p, 0.71, s(1)).f;
    let c = oct(p, 1.93, s(2));
    let d = oct(p, 5.3, s(3)).f;
    let q = p + v3(a.f, b, a.f - b) * 0.95 + v3(c.f, -c.f, 0.6 * c.f) * 0.3 + Vec3::splat(d * 0.05);
    let e = oct(q, 0.93, s(4));
    let f = oct(q, 2.37, s(5));
    let strong = e.ridge(170. + 1500. * unit(0.5 + b)).f * unit(0.62 + 0.8 * a.f);
    let thin = f.ridge(700.).f * unit(0.55 + 0.9 * b);
    let haze = e.ridge(5.).f;
    Craft {
        slope: a.grad * 0.012 + c.grad * 0.004,
        value: 0.2 * a.f
            + 0.16 * c.f
            + 0.1 * d
            + 0.12 * oct(p, 31., s(6)).f
            + 0.3 * (fract(body * 29.3) - 0.5),
        tint: unit(0.95 * strong + 0.55 * thin + 0.2 * haze - 0.08),
        gloss: 0.,
        fill: 0.,
    }
}
/// Share of its surroundings that a metal shows, by the direction it mirrors:
/// lit walls and sky above, a dark floor below. It takes the light that falls
/// on the metal itself, as no engine knows a room without pictures of it.
pub(crate) fn mirrored(n: Vec3, v: Vec3, rough: f64) -> f64 {
    let r = n * (2. * n.dot(v)) - v;
    let w = 0.12 + 0.5 * rough;
    let t = unit(0.5 + 0.5 * (r.z + 0.1) / w);
    t * t * (3. - 2. * t) * (0.4 + 0.24 * r.x * r.y)
}
fn granite(at: Vec3, seed: u32, body: f64) -> Craft {
    let s = |i: u32| seed.wrapping_add(991 * i);
    let p = own(at, body);
    let a = oct(p, 5.1, seed);
    let b = oct(p, 9.3, s(1));
    let c = oct(p, 17.7, s(2));
    let cloud = oct(p, 0.6, s(3)).f;
    let pale = soft(a + c * 0.35, 0.06, 0.24).f;
    let dark = soft(b + c * 0.3, 0.24, 0.4).f;
    let rose = soft(oct(p, 6.7, s(4)) + c * -0.25, 0.1, 0.26).f;
    Craft {
        slope: a.grad * 0.0016 + c.grad * 0.0007,
        value: 0.42 * pale - 0.95 * dark + 0.3 * c.f + 0.22 * cloud - 0.02
            + 0.3 * (fract(body * 29.3) - 0.5),
        tint: 0.8 * rose * (1. - dark),
        gloss: 0.12 * dark,
        fill: 0.,
    }
}
fn concrete(p: Vec3, seed: u32) -> Craft {
    let s = |i: u32| seed.wrapping_add(991 * i);
    let a = oct(p, 0.67, seed);
    let b = oct(p, 1.9, s(1));
    let c = oct(p, 6.3, s(2));
    let sand = oct(p, 52., s(3));
    let hole = soft(oct(p, 27., s(4)) + c * 0.3 + b * 0.15, 0.66, 0.86);
    let h = a * 0.02 + b * 0.012 + c * 0.004 + sand * 0.0014 + hole * -0.015;
    Craft {
        slope: h.grad,
        value: 0.4 * a.f + 0.34 * b.f + 0.26 * c.f + 0.34 * sand.f - 0.9 * hole.f,
        tint: soft(a + b * 0.55 + c * 0.2, -0.05, 0.65).f,
        gloss: -0.12 * a.f,
        fill: hole.f,
    }
}
fn metal(at: Vec3, n: Vec3, seed: u32, body: f64) -> Craft {
    let s = |i: u32| seed.wrapping_add(991 * i);
    let p = own(at, body);
    let dent = oct(p, 0.9, seed);
    let haze = oct(p, 2.6, s(1));
    let hair = fld(p, v3(47., 47., 0.6), s(2));
    let fine = fld(p, v3(118., 118., 1.7), s(3));
    let k = side(n);
    let q = flat_on(p, k);
    let mut mark = 0.;
    let mut g = Vec3::ZERO;
    for i in 0..3 {
        let (sin, cos) = libm::sincos(0.5 + 1.9 * i as f64);
        let size = 0.9 + 0.55 * i as f64;
        let x = (q.x * cos + q.y * sin) * size;
        let y = (q.y * cos - q.x * sin) * size * 2.;
        let id = v3(x.floor(), y.floor(), (i + 3 * k) as f64);
        let r = dice(id, seed ^ 0x33c5);
        let u = dice(id, seed ^ 0x6b1d);
        let fx = x - id.x;
        let bow = (u - 0.5) * 0.9 * (fx - 0.5) + (r - 0.5) * 0.45;
        let d = y - id.y - 0.5 - bow;
        if u > 0.7 {
            continue;
        }
        let len = unit(1. - (fx - 0.5).abs() * (2.4 + 4. * r));
        let l = line(field(d.abs(), Vec3::X * 2. * size), 0.003, 0.011) * len;
        mark += l.f * (0.4 + 0.6 * r);
        g += v3(-sin, cos, 0.) * (l.grad.x * d.signum() * 0.004);
    }
    Craft {
        slope: dent.grad * 0.018 + haze.grad * 0.0016 + hair.grad * 0.0007 + fine.grad * 0.0003
            - back_on(g, k),
        value: 0.24 * dent.f + 0.32 * haze.f + 0.3 * hair.f + 0.26 * fine.f + 0.75 * mark,
        tint: unit(0.35 + 0.8 * haze.f - 0.5 * dent.f) * (1. - mark.min(1.)),
        gloss: 0.,
        fill: 0.,
    }
}
fn weave(p: Vec3, n: Vec3, seed: u32) -> Craft {
    use std::f64::consts::PI;
    let s = |i: u32| seed.wrapping_add(991 * i);
    let k = side(n);
    let q = flat_on(p, k);
    let (i, j) = (q.x.floor(), q.y.floor());
    let over = (i + j).rem_euclid(2.) > 0.5;
    let (sx, cx) = libm::sincos(PI * (q.x - i));
    let (sy, cy) = libm::sincos(PI * (q.y - j));
    let (h, g) = if over {
        (
            sx * (0.7 + 0.3 * sy),
            v3(cx * (0.7 + 0.3 * sy), 0.3 * sx * cy, 0.),
        )
    } else {
        (
            sy * (0.7 + 0.3 * sx),
            v3(0.3 * sy * cx, cy * (0.7 + 0.3 * sx), 0.),
        )
    };
    let tone = if over {
        dice(v3(i, 1., k as f64), seed)
    } else {
        dice(v3(j, 2., k as f64), seed)
    } - 0.5;
    let slub = fld(q, v3(0.7, 0.05, 0.05), s(1)).f + fld(q, v3(0.05, 0.7, 0.05), s(2)).f;
    let fold = oct(q, 0.013, s(3));
    let dye = oct(q, 0.031, s(4)).f;
    Craft {
        slope: back_on(g * (0.3 * PI) + fold.grad * 4., k),
        value: 0.6 * tone + 0.8 * (h - 0.55) + 0.2 * slub + 0.3 * dye + 0.2 * fold.f,
        tint: if over { 0. } else { 1. },
        gloss: 0.,
        fill: 0.,
    }
}
fn plain(p: Vec3, seed: u32) -> Craft {
    let a = oct(p, 0.7, seed);
    let b = oct(p, 5.7, seed.wrapping_add(991));
    let c = oct(p, 43., seed.wrapping_add(1982));
    Craft {
        slope: a.grad * 0.014 + b.grad * 0.003 + c.grad * 0.0009,
        value: 0.4 * a.f + 0.3 * b.f + 0.35 * c.f,
        tint: unit(0.5 + a.f),
        gloss: 0.,
        fill: 0.,
    }
}
pub(super) fn craft(kind: FinishPattern, p: Vec3, n: Vec3, seed: u32, body: f64) -> Craft {
    use FinishPattern::*;
    match kind {
        Wood => wood(p, n.z.abs(), seed, body),
        Planks => planks(p, n, seed),
        Tiles => tiles(p, n, seed),
        Blocks => blocks(p, n, seed),
        Hewn => hewn(p, seed, body),
        Plaster => plaster(p, seed),
        Marble => marble(p, seed, body),
        Granite => granite(p, seed, body),
        Concrete => concrete(p, seed),
        Metal => metal(p, n, seed, body),
        Weave => weave(p, n, seed),
        _ => plain(p, seed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn building_blocks_have_exact_gradients() {
        let shapes: [fn(Vec3) -> Field; 5] = [
            |p| fld(p, v3(3., 1.2, 0.4), 5),
            |p| oct(p, 2.7, 6),
            |p| mul(oct(p, 1.3, 1), oct(p, 2.1, 2)),
            |p| soft(oct(p, 1.7, 3), -0.6, 0.7),
            |p| line(oct(p, 1.1, 4), -0.5, 0.8),
        ];
        for shape in shapes {
            for p in [v3(1.31, -2.43, 0.77), v3(-0.62, 0.18, 5.29)] {
                let grad = shape(p).grad;
                for (i, axis) in Vec3::AXES.into_iter().enumerate() {
                    let d = axis * 1e-5;
                    let near = (shape(p + d).f - shape(p - d).f) / 2e-5;
                    assert!((near - grad[i]).abs() < 1e-5, "{near} {}", grad[i]);
                }
            }
        }
    }

    #[test]
    fn boards_have_joints_and_ends_show_rings() {
        // A joint lies on every whole cell of the first direction.
        let up = v3(0., -1., 0.);
        let at = |x: f64| craft(FinishPattern::Planks, v3(x, 0.3, 2.4), up, 3, 0.4).fill;
        assert!(at(2.) > 0.99 && at(2.5) == 0. && at(-1.) > 0.99);
        // Along the grain wood hardly changes, across it does.
        let wood = |p| craft(FinishPattern::Wood, p, Vec3::X, 3, 0.4).value;
        let change = |d: Vec3| {
            (0..200)
                .map(|i| {
                    let p = v3(0.7, 0.2, 0.9) + d * i as f64;
                    (wood(p + d) - wood(p)).abs()
                })
                .sum::<f64>()
        };
        assert!(change(Vec3::Y * 0.01) > 3. * change(Vec3::Z * 0.01));
    }

    #[test]
    fn metal_shows_more_of_the_room_above_than_below() {
        let eye = Vec3::Y;
        for rough in [0.05, 0.4, 1.] {
            let share = |z: f64| mirrored(v3(0., 1., z).normalize(), eye, rough);
            assert!(share(0.5) > share(0.) && share(0.) > share(-0.5));
            for i in 0..200 {
                let a = f64::from(i);
                let n = v3(a.sin(), 1.02 + a.cos(), (a * 2.3).sin()).normalize();
                assert!((0. ..=0.53).contains(&mirrored(n, eye, rough)));
            }
        }
    }

    #[test]
    fn hewn_stone_has_grain_below_a_hand_width() {
        // Curvature over a small step keeps the grain and drops broad shapes.
        let value = |x: f64| craft(FinishPattern::Hewn, v3(x, 0.37, 1.13), Vec3::Y, 7, 0.4).value;
        let d = 0.006;
        let grain = (0..400)
            .map(|i| {
                let x = f64::from(i) * 0.053;
                (value(x + d) + value(x - d) - 2. * value(x)).abs()
            })
            .sum::<f64>()
            / 400.;
        println!("grain {grain}");
        assert!(grain > 0.25, "{grain}");
    }
}
