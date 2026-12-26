//! Walls of stones around a rough core, brick and plaster.
use super::lay::{ASHLAR, Bond, FIELD, QUOIN, TOWN};
use super::*;

/// Stones begin this far below the ground, the core reaches deeper.
const FOOT: f64 = -0.25;
/// Parts of one model that may be single stones.
const STONES: usize = 236;
/// Height of the breastwork and of the merlons above the walk.
const BREAST: f64 = 0.95;
pub(super) const MERLON: f64 = 1.95;
/// Its thickness, and that of the shell of a tower.
const SHELL: f64 = 0.5;

/// An opening with a round arch: middle, half width, spring and radius.
#[derive(Clone, Copy)]
pub(super) struct Arch {
    mid: f64,
    half: f64,
    /// Lower edge and height of the upright sides.
    low: f64,
    pub spring: f64,
    ring: f64,
}
impl Arch {
    fn read(w: &mut Words<'_>, low: f64) -> Result<Option<Self>> {
        let Some(s) = w.pop("arch") else {
            return Ok(None);
        };
        let [mid, wide, tall] = w.unit.list(s)?;
        let half = 0.5 * wide;
        Ok(Some(Self {
            mid,
            half,
            low,
            spring: low.max(0.) + tall - half,
            ring: (0.24 * wide).clamp(0.2, 0.45),
        }))
    }
    /// Whether a point lies in the opening or its ring of stones.
    pub fn over(&self, x: f64, z: f64) -> bool {
        (x - self.mid).abs() < self.reach(z)
    }
    /// An arch falls as a whole.
    fn stands(&self, k: &Work<'_>) -> bool {
        k.loss(self.mid) <= 1. - (self.spring + self.half + self.ring) / (k.high + MERLON)
    }
    /// Half the width of the opening with its ring of stones.
    fn reach(&self, z: f64) -> f64 {
        if z < self.low {
            0.
        } else if z < self.spring {
            self.half
        } else {
            let r = self.half + self.ring;
            (r * r - (z - self.spring).powi(2)).max(0.).sqrt()
        }
    }
}
fn deep(k: &Work<'_>) -> f64 {
    -(0.5 + 0.12 * k.high).min(1.6)
}
/// Bond of a kind, with courses that leave enough parts for a high wall.
fn bond(k: &Work<'_>, larger: f64) -> Bond {
    let mut bond = match k.kind {
        "fieldstone" => {
            let c = FIELD.course.max(k.high / 9.);
            let s = c / FIELD.course;
            Bond {
                course: c,
                long: FIELD.long.map(|v| v * s),
                ..FIELD
            }
        }
        "town" | "tower" => {
            let c = TOWN.course.max(k.high / 13.);
            let s = c / TOWN.course;
            Bond {
                course: c,
                long: TOWN.long.map(|v| v * s),
                ..TOWN
            }
        }
        _ => {
            let c = ASHLAR.course.max(k.high / 8.);
            let s = c / ASHLAR.course;
            Bond {
                course: c,
                long: ASHLAR.long.map(|v| v * s),
                ..ASHLAR
            }
        }
    };
    bond.course *= larger;
    bond.long = bond.long.map(|v| v * larger);
    bond
}

impl Builder<'_> {
    pub(super) fn stones(&mut self, k: &Work<'_>, w: &mut Words<'_>) -> Result<()> {
        let tower = k.kind == "tower";
        // The walk that meets a tower, which rises above it.
        let walk = w.len("walk", k.high)?;
        let arch = Arch::read(w, if tower { walk } else { -1. })?;
        let start = (self.body.parts.len(), self.body.bytes);
        // A gate has more small stones than a plain piece, some draws too many.
        for larger in [1., 1.12, 1.25, 1.4, 1.6] {
            self.body.parts.truncate(start.0);
            self.body.bytes = start.1;
            if self.laid(k, walk, arch, larger)? {
                return Ok(());
            }
        }
        Err(error(
            "this piece of wall has too many stones, make it shorter",
        ))
    }
    /// False if the stones are too many for one piece.
    fn laid(&mut self, k: &Work<'_>, walk: f64, arch: Option<Arch>, larger: f64) -> Result<bool> {
        let town = matches!(k.kind, "town" | "tower");
        let tower = k.kind == "tower";
        let start = self.body.parts.len();
        let bond = bond(k, larger);
        let (h, half) = (k.high, 0.5 * k.thick);
        let full = if town { h + MERLON } else { h + 0.2 };
        let depth = (0.45 * k.thick).min(if town { 0.36 } else { 0.22 });
        let breast = if town { h + BREAST } else { h };
        let most = if k.kind == "fieldstone" { 12 } else { 24 };
        let lines = Lay::lines(&bond, FOOT, h, most);
        let above = if town {
            Lay::lines(&bond, h, breast, 3)
        } else {
            vec![h]
        };
        let mut outer = lines.clone();
        outer.extend(&above[1..]);
        let from = if tower {
            lines.iter().position(|z| *z >= walk - 0.3).unwrap_or(0)
        } else {
            0
        };
        let open = |x: [f64; 2], z: f64| -> Vec<[f64; 2]> {
            let Some(a) = arch else { return vec![x] };
            let r = a.reach(z);
            if r <= 0. {
                return vec![x];
            }
            vec![[x[0], x[1].min(a.mid - r)], [x[0].max(a.mid + r), x[1]]]
        };
        let mut faces = vec![];
        for (side, name, lines, from) in [(-1., "front", outer, 0), (1., "back", lines, from)] {
            let mut lay = Lay::new(k, bond, lines, from, name);
            lay.clip(open);
            lay.arch = arch.map(|a| (a, a.stands(k)));
            lay.fall(k, full);
            faces.push((side, lay));
        }
        // A foot that leans outwards carries a high wall.
        let lean = |z: f64| {
            if town && arch.is_none_or(|_| tower) {
                0.28 * (1. - z / 1.4).clamp(0., 1.)
            } else {
                0.
            }
        };
        let sky = |x: f64| {
            let x = x.clamp(0.02, k.long - 0.02);
            let all = faces.iter().map(|f| f.1.sky(x));
            all.fold(f64::INFINITY, f64::min).min(h)
        };
        let whole = k.decay.ruin <= 0.;
        if k.coarse == 2 {
            self.distant(k, &sky, arch, full, town)?;
        } else {
            for (side, lay) in &faces {
                for c in lay.cells.iter().filter(|c| c.there && !c.socket) {
                    let mut rng = k.rng(if *side < 0. { "front" } else { "back" }, c.id + 1);
                    let pick = rng.unit();
                    let mat = k.mat(if pick < 0.62 {
                        0
                    } else if pick < 0.84 {
                        1
                    } else {
                        2
                    });
                    let quad = lay.quad(c);
                    let up = lay.lines[c.k[0]] >= h - 1e-6;
                    let back = if up { half - SHELL * 0.5 } else { half - depth };
                    let z = lay.lines[c.k[0]];
                    let front = half + if *side < 0. { lean(z) } else { 0. };
                    self.dress(
                        k,
                        mat,
                        &lay.bond,
                        quad,
                        [side * back, side * front],
                        &mut rng,
                    )?;
                }
            }
            self.core(k, &sky, arch, half - if town { 0.09 } else { 0.05 }, tower)?;
            if !whole {
                self.broken(k, &sky, h, half - 0.6 * depth)?;
            }
        }
        let mut above = vec![];
        if town && k.coarse < 2 {
            above = self.battlement(k, &faces[0].1, [walk, breast], tower)?;
        } else if k.coarse < 2 {
            self.cope(k, &sky)?;
        }
        if let Some(a) = arch.filter(|_| k.coarse < 2) {
            self.vault(k, a, tower)?;
        }
        if self.body.parts.len() - start > STONES + 16 {
            return Ok(false);
        }
        self.boxes(k, &sky, arch, (town.then_some(breast), &above), tower);
        Ok(true)
    }
    /// The filling between both faces, or all of a thin wall.
    fn core(
        &mut self,
        k: &Work<'_>,
        sky: &dyn Fn(f64) -> f64,
        arch: Option<Arch>,
        half: f64,
        tower: bool,
    ) -> Result<()> {
        let whole = k.decay.ruin <= 0.;
        let low = deep(k);
        let mat = k.mat(4).to_owned();
        let half = if tower { half.min(0.16) } else { half };
        let spans = match arch {
            None => vec![[0., k.long, low]],
            Some(a) => {
                let mut all = vec![
                    [0., a.mid - a.half - 0.06, low],
                    [a.mid + a.half + 0.06, k.long, low],
                ];
                if a.low > 0. {
                    all.push([a.mid - a.half - 0.06, a.mid + a.half + 0.06, low]);
                }
                all
            }
        };
        for (i, [a, b, low]) in spans.into_iter().enumerate() {
            let cap = arch
                .filter(|_| i == 2)
                .map_or(k.high - 0.012, |a| a.low - 0.012);
            let n = if whole {
                1
            } else {
                ((b - a) / 0.22).ceil() as usize
            };
            let xs = steps(a, b, n);
            let ys = if whole {
                vec![-half, half]
            } else {
                vec![-half, 0., half]
            };
            let top = |i: usize, j: usize| {
                let x = xs[i];
                let z = sky(x)
                    .min(sky((x - 0.11).max(a)))
                    .min(sky((x + 0.11).min(b)));
                if z >= k.high - 1e-6 {
                    return cap;
                }
                let rough = hash(k.seed, (x * 1000.).round() as i64, j as i64);
                (z - 0.03 - 0.16 * rough).min(cap)
            };
            self.filling(k, &mat, [&xs, &ys], low, top)?;
        }
        let Some(a) = arch.filter(|a| a.stands(k)) else {
            return Ok(());
        };
        // Wedges between the arch and the top of the wall.
        let r = a.half + 0.05;
        let n = if k.coarse == 0 { 8 } else { 4 };
        for i in 0..n {
            let at = |i: usize| {
                let (s, c) = libm::sincos(PI * (1. - i as f64 / n as f64));
                [a.mid + r * c, a.spring + r * s]
            };
            let ([x0, z0], [x1, z1]) = (at(i), at(i + 1));
            let [t0, t1] = [x0, x1].map(|x| (sky(x) - 0.012).min(k.high - 0.012));
            if t0.min(t1) < z0.max(z1) + 0.1 {
                continue;
            }
            let ring = |y: f64| {
                [(x0, z0), (x1, z1), (x1, t1), (x0, t0)]
                    .map(|(x, z)| k.at(x, y, z))
                    .to_vec()
            };
            self.prism(&mat, vec![ring(-half), ring(half)])?;
        }
        Ok(())
    }
    /// Loose stones and moss on a broken top.
    fn broken(
        &mut self,
        k: &Work<'_>,
        sky: &dyn Fn(f64) -> f64,
        high: f64,
        half: f64,
    ) -> Result<()> {
        let n = (k.long / 0.34) as usize;
        for i in 0..n {
            let mut rng = k.rng("loose", i);
            let x = (i as f64 + rng.between(0.2, 0.8)) * k.long / n as f64;
            let r = rng.between(0.07, 0.17) * k.thick.clamp(0.7, 1.5);
            let y = rng.between(-1., 1.) * (half - r).max(0.);
            let [stone, moss] = [rng.unit(), rng.unit()];
            let turn = v(
                rng.between(-25., 25.),
                rng.between(-25., 25.),
                rng.between(0., 360.),
            );
            let z = sky(x);
            if z >= high - 1e-6 || z < 0.05 || self.body.parts.len() > STONES {
                continue;
            }
            if stone < 0.75 {
                let size = v(r * 2., r * 1.5, r * 1.2);
                let mat = k.mat(if stone < 0.4 { 0 } else { 1 }).to_owned();
                self.lump(k, &mat, k.at(x, y, z - 0.07), size, turn, &mut rng)?;
            }
            if moss < 0.4 && k.coarse == 0 {
                let mat = k.mat(5).to_owned();
                let at = k.at(x + 0.12, -0.6 * y, z - 0.05);
                self.sphere(&mat, at, v(1.6 * r, 1.2 * r, 0.09), O, 8)?;
            }
        }
        Ok(())
    }
    /// A rough block around its middle.
    pub(super) fn lump(
        &mut self,
        k: &Work<'_>,
        mat: &str,
        at: Vec3,
        size: Vec3,
        turn: Vec3,
        rng: &mut Rng,
    ) -> Result<()> {
        if k.coarse > 0 {
            return self.block(mat, at, size, turn);
        }
        let [a, b, c] = (size * 0.5).to_array();
        let cut = 0.28 * size.min_element();
        let ring = |z: f64, inset: f64, rng: &mut Rng| -> Vec<Vec3> {
            let (a, b) = (a - inset, b - inset);
            let c = cut.min(0.6 * a.min(b));
            [
                (-a + c, -b),
                (a - c, -b),
                (a, -b + c),
                (a, b - c),
                (a - c, b),
                (-a + c, b),
                (-a, b - c),
                (-a, -b + c),
            ]
            .map(|(x, y)| {
                let far = 1. + rng.between(-0.09, 0.05);
                v(x * far, y * far, z)
            })
            .to_vec()
        };
        let rings = [
            (-c, cut * 0.6),
            (-0.5 * c, 0.),
            (0.45 * c, 0.),
            (c, cut * 0.7),
        ]
        .map(|(z, i)| ring(z, i, rng))
        .to_vec();
        let data: Vec<_> = facing(rings)
            .iter()
            .map(|r| r.iter().copied().map(point).collect::<Vec<_>>())
            .collect();
        self.shape(
            mat,
            json!({"loft":{"rings":data,"caps":"fan"}}),
            at,
            turn,
            Vec3::ONE,
        )
    }
    /// The stones on top of a wall that nobody walks on.
    fn cope(&mut self, k: &Work<'_>, sky: &dyn Fn(f64) -> f64) -> Result<()> {
        let field = k.kind == "fieldstone";
        let (long, tall, over) = if field {
            (0.17, 0.24, 0.015)
        } else {
            (0.8, 0.13, 0.06)
        };
        let n = (k.long / long).round().max(1.) as usize;
        let mut rng = k.rng("cope", 0);
        let mut ends = steps(0., k.long, n);
        let wide = k.long / n as f64;
        for x in &mut ends[1..n] {
            *x += 0.28 * wide * rng.between(-1., 1.);
        }
        let mat = k.mat(3).to_owned();
        for i in 0..n {
            let mut rng = k.rng("cope", i + 1);
            let [a, b] = [ends[i], ends[i + 1]];
            let there = k.loss(0.5 * (a + b)) <= 0.
                && steps(a + 0.01, b - 0.01, 4)
                    .iter()
                    .all(|x| sky(*x) >= k.high - 1e-6);
            let up = tall * if field { rng.between(0.72, 1.15) } else { 1. };
            let lean = if field {
                rng.between(-0.045, 0.045)
            } else {
                0.
            };
            if !there {
                continue;
            }
            let half = 0.5 * k.thick + over;
            let z = k.high - 0.015;
            let gap = if field { 0.012 } else { 0.004 };
            let (a, b) = (a + gap, b - gap);
            // Seen along the wall: a slab with bevelled edges and a slight fall.
            let c = if field { 0.05 } else { 0.022 };
            let ring = |x: f64, inset: f64, lean: f64| {
                let h = half - inset;
                let line = if k.coarse > 0 {
                    vec![[-h, 0.], [h, 0.], [h, up - c], [-h, up - c]]
                } else {
                    vec![
                        [-h, 0.],
                        [h, 0.],
                        [h, up - inset - 2. * c],
                        [h - 1.6 * c, up - inset],
                        [-h + 1.6 * c, up - inset],
                        [-h, up - inset - 2. * c],
                    ]
                };
                line.iter()
                    .map(|[y, d]| k.at(x + lean * d / up, *y, z + d.max(0.)))
                    .collect::<Vec<_>>()
            };
            let rings = if k.coarse > 0 {
                vec![ring(a, 0., lean), ring(b, 0., lean)]
            } else {
                let e = 0.12 * (b - a).min(0.2);
                vec![
                    ring(a, 0.7 * e, lean),
                    ring(a + e, 0., lean),
                    ring(b - e, 0., lean),
                    ring(b, 0.7 * e, lean),
                ]
            };
            self.prism(&mat, rings)?;
        }
        Ok(())
    }
    /// Walk, breastwork and merlons of a town wall. Returns where stones stand
    /// above the walk: both ends and the top of each.
    fn battlement(
        &mut self,
        k: &Work<'_>,
        front: &Lay,
        [walk, breast]: [f64; 2],
        tower: bool,
    ) -> Result<Vec<[f64; 3]>> {
        let half = 0.5 * k.thick;
        let h = k.high;
        let inner = -half + SHELL;
        let full = h + MERLON;
        let holds = |x: f64| front.sky(x.clamp(0.02, k.long - 0.02));
        // Slabs of the walk, two rows and a curb.
        if !tower {
            let n = (k.long / 0.85).round() as usize;
            for row in 0..2 {
                let mid = 0.45 * inner + 0.55 * half;
                let y = if row == 0 {
                    [inner, mid]
                } else {
                    [mid, half + 0.05]
                };
                for i in 0..n {
                    let mut rng = k.rng("walk", 2 * i + row);
                    let step = k.long / n as f64;
                    let [a, b] = [i, i + 1].map(|i| i as f64 * step);
                    let gone = k.loss(0.5 * (a + b)) > rng.between(0., 0.03)
                        || steps(a, b, 4).iter().any(|x| holds(*x) < walk - 1e-6);
                    if gone {
                        continue;
                    }
                    let c = 0.012;
                    let up = 0.05 + rng.between(-0.004, 0.004);
                    let ring = |z: f64, inset: f64| {
                        [
                            (a + 0.005 + inset, y[0] + 0.005 + inset),
                            (b - 0.005 - inset, y[0] + 0.005 + inset),
                            (b - 0.005 - inset, y[1] - 0.005 - inset),
                            (a + 0.005 + inset, y[1] - 0.005 - inset),
                        ]
                        .map(|(x, y)| k.at(x, y, z))
                        .to_vec()
                    };
                    let mat = k.mat(if rng.unit() < 0.7 { 3 } else { 1 }).to_owned();
                    let mut rings = vec![ring(h - 0.13, 0.), ring(h + up - c, 0.)];
                    if k.coarse == 0 {
                        rings.push(ring(h + up, c));
                    }
                    self.prism(&mat, rings)?;
                }
            }
        }
        // The inner side of the breastwork.
        let bond = Bond {
            long: front.bond.long.map(|v| 1.2 * v),
            ..front.bond
        };
        let mut lay = Lay::new(k, bond, vec![h, breast], 0, "breast");
        for c in &mut lay.cells {
            let xs = steps(c.x[0].max(0.02), c.x[1].min(k.long - 0.02), 4);
            c.there = xs.iter().all(|x| holds(*x) >= breast - 1e-6);
        }
        let around = [-half + 0.5 * SHELL, inner];
        let mut above = vec![];
        for c in lay.cells.iter().filter(|c| c.there) {
            above.push([c.x[0], c.x[1], lay.lines[c.k[1]]]);
            let mut rng = k.rng("breast", c.id + 1);
            let mat = k.mat(if rng.unit() < 0.7 { 0 } else { 1 }).to_owned();
            self.dress(k, &mat, &lay.bond, lay.quad(c), around, &mut rng)?;
        }
        // Merlons, their middles away from the joints of the pieces.
        let n = (k.long / 2.).round().max(1.) as usize;
        let pitch = k.long / n as f64;
        for i in 0..n {
            let mid = (i as f64 + 0.5) * pitch;
            let wide = 0.31 * pitch;
            let mut under = true;
            for row in 0..3 {
                let z = [0., 0.42, 0.8].map(|t| breast + t * (full - breast));
                let cap = row == 2;
                let [lo, hi] = [z[row], if cap { full } else { z[row + 1] }];
                let mut rng = k.rng("merlon", 3 * i + row);
                let q = hi / full + rng.between(-0.03, 0.);
                under &= k.loss(mid) <= 1. - q.min(1.)
                    && steps(mid - wide, mid + wide, 4)
                        .iter()
                        .all(|x| holds(*x) >= breast - 1e-6);
                if !under {
                    break;
                }
                let g = 0.006;
                if cap {
                    let over = 0.05;
                    let ring = |x: f64| {
                        let [a, b] = [-half - over, inner + over];
                        let m = 0.5 * (a + b);
                        [(a, lo), (b, lo), (b, lo + 0.13), (m, hi), (a, lo + 0.13)]
                            .map(|(y, z)| k.at(x, y, z))
                            .to_vec()
                    };
                    let mat = k.mat(3).to_owned();
                    let rings = vec![ring(mid - wide - over), ring(mid + wide + over)];
                    self.prism(&mat, rings)?;
                    continue;
                }
                above.push([mid - wide, mid + wide, hi]);
                let cut = mid + wide * rng.between(-0.35, 0.35);
                for [a, b] in [[mid - wide, cut], [cut, mid + wide]] {
                    let quad = [
                        [a + g, lo + g],
                        [b - g, lo + g],
                        [b - g, hi - g],
                        [a + g, hi - g],
                    ];
                    let pick = rng.unit();
                    let mat = k.mat(if pick < 0.6 { 0 } else { 1 }).to_owned();
                    let bond = Bond {
                        cut: 0.05,
                        ..front.bond
                    };
                    // Both faces of one block are worked.
                    let m = 0.5 * (inner - half);
                    self.dress(k, &mat, &bond, quad, [m, -half], &mut rng)?;
                    self.dress(k, &mat, &bond, quad, [m - 0.03, inner], &mut rng)?;
                }
            }
        }
        Ok(above)
    }
    /// Stones around an opening, through the whole wall.
    fn vault(&mut self, k: &Work<'_>, a: Arch, tower: bool) -> Result<()> {
        let half = 0.5 * k.thick + 0.03;
        let half = [-half, if tower { half } else { half + 0.02 }];
        let n = if k.coarse > 0 {
            7
        } else {
            (3.4 * (a.half + a.ring) / 0.3) as usize | 1
        };
        let n = n.clamp(7, 17);
        let mid = 0.5 * (half[0] + half[1]);
        for i in (0..n).filter(|_| a.stands(k)) {
            let mut rng = k.rng("arch", i);
            let [p, q] = [i, i + 1].map(|i| PI * i as f64 / n as f64);
            let key = i == n / 2;
            let out = a.half + a.ring * if key { 1.15 } else { rng.between(0.96, 1.06) };
            let e = 0.006 / a.half;
            for y in [[half[0], mid - 0.004], [mid + 0.004, half[1]]] {
                let ring = |y: f64, inset: f64| {
                    [
                        (p + e, a.half + inset),
                        (q - e, a.half + inset),
                        (q - e, out - inset),
                        (p + e, out - inset),
                    ]
                    .map(|(t, r)| {
                        let (s, c) = libm::sincos(t);
                        k.at(a.mid + r * c, y, a.spring + r * s)
                    })
                    .to_vec()
                };
                let mat = k.mat(if key || i % 2 == 0 { 3 } else { 1 }).to_owned();
                let c = 0.02;
                let rings = if k.coarse > 0 {
                    vec![ring(y[0], 0.), ring(y[1], 0.)]
                } else {
                    vec![
                        ring(y[0], c),
                        ring(y[0] + c, 0.),
                        ring(y[1] - c, 0.),
                        ring(y[1], c),
                    ]
                };
                self.prism(&mat, rings)?;
            }
        }
        // Upright stones at both sides.
        let foot = a.low.max(FOOT);
        let rows = ((a.spring - foot) / (1.3 * QUOIN)).round().max(1.) as usize;
        for side in [-1., 1.] {
            for i in 0..rows {
                let mut rng = k.rng("jamb", 2 * i + usize::from(side > 0.));
                let z = [i, i + 1].map(|i| foot + (a.spring - foot) * i as f64 / rows as f64);
                if k.loss(a.mid + side * a.half) > 1. - z[1] / (k.high + MERLON) {
                    break;
                }
                let deep = a.ring * if i % 2 == 0 { 1.35 } else { 0.9 };
                let x = [a.mid + side * a.half, a.mid + side * (a.half + deep)];
                let c = 0.02;
                let ring = |z: f64, c: f64| {
                    let s = side * c;
                    [
                        (x[0] + s, half[0] + c),
                        (x[1] - s, half[0] + c),
                        (x[1] - s, half[1] - c),
                        (x[0] + s, half[1] - c),
                    ]
                    .map(|(x, y)| k.at(x, y, z))
                    .to_vec()
                };
                let mat = k.mat(if rng.unit() < 0.6 { 3 } else { 1 }).to_owned();
                let [lo, hi] = [z[0] + 0.004, z[1] - 0.004];
                let rings = if k.coarse > 0 {
                    vec![ring(lo, 0.), ring(hi, 0.)]
                } else {
                    vec![ring(lo, c), ring(lo + c, 0.), ring(hi - c, 0.), ring(hi, c)]
                };
                self.prism(&mat, rings)?;
            }
        }
        Ok(())
    }
    /// A few large bodies for the far distance.
    fn distant(
        &mut self,
        k: &Work<'_>,
        sky: &dyn Fn(f64) -> f64,
        arch: Option<Arch>,
        full: f64,
        town: bool,
    ) -> Result<()> {
        let half = 0.5 * k.thick;
        let main = k.mat(0).to_owned();
        let work = Work {
            mats: vec![&main; 6],
            ..*k
        };
        self.core(&work, sky, arch, half, false)?;
        if !town {
            return self.cope(
                &Work {
                    mats: k.mats.clone(),
                    coarse: 1,
                    ..*k
                },
                sky,
            );
        }
        let n = (k.long / 2.).round().max(1.) as usize;
        let pitch = k.long / n as f64;
        let rows = [
            [k.high - 0.05, k.high + BREAST, 0.5],
            [k.high + BREAST - 0.02, full - 0.1, 0.31],
        ];
        for i in 0..n {
            for [lo, hi, wide] in rows {
                let mid = (i as f64 + 0.5) * pitch;
                if k.loss(mid) > 0. {
                    continue;
                }
                let ring = |x: f64| {
                    [
                        (-half, lo),
                        (-half + SHELL, lo),
                        (-half + SHELL, hi),
                        (-half, hi),
                    ]
                    .map(|(y, z)| k.at(x, y, z))
                    .to_vec()
                };
                self.prism(
                    &main,
                    vec![ring(mid - wide * pitch), ring(mid + wide * pitch)],
                )?;
            }
        }
        Ok(())
    }
    /// Collision that follows what is left of a wall.
    fn boxes(
        &mut self,
        k: &Work<'_>,
        sky: &dyn Fn(f64) -> f64,
        arch: Option<Arch>,
        (breast, above): (Option<f64>, &[[f64; 3]]),
        tower: bool,
    ) {
        if !k.hulls {
            return;
        }
        let half = 0.5 * k.thick;
        let low = deep(k);
        let whole = k.decay.ruin <= 0.;
        let n = if whole {
            1
        } else {
            (k.long / 0.6).ceil() as usize
        };
        let mut spans: Vec<[f64; 3]> = vec![];
        let xs = steps(0., k.long, n);
        for p in xs.windows(2) {
            let top = steps(p[0], p[1], 4)
                .iter()
                .map(|x| sky(*x))
                .fold(low, f64::max);
            match spans.last_mut() {
                Some(s) if (s[2] - top).abs() < 0.12 => (s[1], s[2]) = (p[1], s[2].max(top)),
                _ => spans.push([p[0], p[1], top]),
            }
        }
        for [a, b, top] in spans {
            // Nobody stumbles over the lowest stones.
            if top < 0.12 {
                continue;
            }
            let most = top >= k.high - 1e-6;
            let edge = if breast.is_none() && most { 0.15 } else { 0.05 };
            let mut parts = vec![[a, b, low, top + if most { edge } else { 0. }]];
            if let Some(o) = arch {
                let crown = o.spring + o.half;
                parts = vec![
                    [a, b.min(o.mid - o.half), low, parts[0][3]],
                    [a.max(o.mid + o.half), b, low, parts[0][3]],
                    [
                        a.max(o.mid - o.half),
                        b.min(o.mid + o.half),
                        crown,
                        parts[0][3],
                    ],
                ];
                if tower {
                    parts.push([a.max(o.mid - o.half), b.min(o.mid + o.half), low, o.low]);
                }
            }
            for [a, b, lo, mut hi] in parts {
                // Beside an arch only a strip of the span is left.
                if !whole && arch.is_some() && b > a {
                    let left = steps(a, b, 4);
                    hi = hi.min(left.iter().map(|x| sky(*x)).fold(low, f64::max) + edge);
                }
                if b - a > 0.05 && hi - lo > 0.05 {
                    self.hull(k, [a, -half, lo], [b, half, hi], k.slope);
                }
            }
            if let Some(z) = breast.filter(|_| most && whole) {
                self.hull(k, [a, -half, top], [b, -half + SHELL, z + 0.4], k.slope);
            }
        }
        if whole || breast.is_none() {
            return;
        }
        // Only the stones that are left of a broken breastwork stop anybody.
        let n = (k.long / 0.1).ceil() as usize;
        let mut spans: Vec<[f64; 3]> = vec![];
        for p in steps(0., k.long, n).windows(2) {
            let x = 0.5 * (p[0] + p[1]);
            let here = above.iter().filter(|s| s[0] <= x && x <= s[1]);
            let top = here.map(|s| s[2]).fold(k.high, f64::max);
            match spans.last_mut() {
                Some(s) if (s[2] - top).abs() < 0.05 => s[1] = p[1],
                _ => spans.push([p[0], p[1], top]),
            }
        }
        for [a, b, top] in spans.into_iter().filter(|s| s[2] > k.high + 0.05) {
            self.hull(k, [a, -half, k.high], [b, -half + SHELL, top], k.slope);
        }
    }

    /// Brick, or brick below plaster, on a foot of stone.
    pub(super) fn faced(&mut self, k: &Work<'_>) -> Result<()> {
        let plaster = k.kind == "plaster";
        let (h, half) = (k.high, 0.5 * k.thick);
        let foot = if plaster {
            0.36_f64.min(0.3 * h)
        } else {
            0.28_f64.min(0.25 * h)
        };
        // Three courses of bricks, or one brick where a wall is broken.
        let (wide, row) = (0.125, 0.075);
        let whole = k.decay.ruin <= 0.;
        let full = h + 0.12;
        let line = |x: f64, salt: i64| {
            if whole {
                return h;
            }
            let i = (x / wide).floor() as i64;
            let tooth = hash(k.seed, i, salt) * 0.12;
            let z = (1. - k.loss((i as f64 + 0.5) * wide) - tooth * k.loss(x).min(0.2) * 5.) * full;
            (z / row).floor() * row
        };
        let sky = |x: f64| {
            let z = line(x, 1).max(line(x, 2));
            if z >= h { h } else { z }
        };
        let low = deep(k);
        let brick = if plaster { k.mat(4) } else { k.mat(0) }.to_owned();
        let body = half - if plaster { 0.03 } else { 0. };
        let n = (k.long / wide).round() as usize;
        let xs = if whole {
            vec![0., k.long]
        } else {
            let mut all = vec![0.];
            for x in &steps(0., k.long, n)[1..n] {
                all.extend([x - 0.002, x + 0.002]);
            }
            all.push(k.long);
            all
        };
        for (side, salt) in [(-1., 1), (1., 2)] {
            let ys = if side < 0. {
                [-body, 0.01]
            } else {
                [-0.01, body]
            };
            let top = |i: usize, _: usize| line(xs[i], salt).min(h - 0.004);
            self.filling(k, &brick, [&xs, &ys], low, top)?;
        }
        if plaster {
            // It comes off before the wall does.
            let mat = k.mat(0).to_owned();
            let m = if whole { 1 } else { (k.long / 0.15) as usize };
            let xs = steps(0., k.long, m);
            for (side, salt) in [(-1., 11), (1., 12)] {
                let ys = if side < 0. {
                    [-half, -body + 0.01]
                } else {
                    [body - 0.01, half]
                };
                let top = |i: usize, _: usize| {
                    if whole {
                        return h - 0.006;
                    }
                    let x = xs[i];
                    let around =
                        [x - 0.13, x, x + 0.13].map(|x| line(x.clamp(0., k.long), salt - 10));
                    let bare = 0.3 * hash(k.seed, i as i64, salt) + 0.55 * k.loss(x);
                    let z = around.into_iter().fold(h, f64::min) - bare * k.decay.ruin.sqrt() * h;
                    z.min(h - 0.006).max(-0.05)
                };
                self.filling(k, &mat, [&xs, &ys], low, top)?;
            }
        }
        // The foot is a row of dressed stones.
        let m = (k.long / 0.6).round().max(1.) as usize;
        let ends = steps(0., k.long, m);
        for i in 0..m {
            let mut rng = k.rng("foot", i);
            let [a, b] = [ends[i], ends[i + 1]];
            if sky(0.5 * (a + b)) < foot {
                continue;
            }
            let quad = [
                [a + 0.003, FOOT],
                [b - 0.003, FOOT],
                [b - 0.003, foot],
                [a + 0.003, foot],
            ];
            let mat = k.mat(if rng.unit() < 0.7 { 1 } else { 2 }).to_owned();
            for side in [-1., 1.] {
                self.dress(
                    k,
                    &mat,
                    &ASHLAR,
                    quad,
                    [side * (half - 0.08), side * (half + 0.035)],
                    &mut rng,
                )?;
            }
        }
        if !whole && k.coarse < 2 {
            // Single bricks stand out of the broken edge.
            for i in 0..n {
                let mut rng = k.rng("brick", i);
                let x = (i as f64 + 0.5) * wide;
                let salt = if rng.unit() < 0.5 { 1 } else { 2 };
                let z = line(x, salt);
                let (keep, turn) = (rng.unit(), rng.between(-9., 9.));
                if z >= h || z < foot || keep > 0.4 || self.body.parts.len() > 200 {
                    continue;
                }
                let y = 0.5 * body * if salt == 1 { -1. } else { 1. };
                let at = k.at(x, y, z + 0.5 * row - 0.008);
                self.block(&brick, at, v(0.115, 0.9 * body, 0.068), Z * turn)?;
            }
        }
        if plaster {
            self.tiles(k, &sky)?;
        } else {
            self.rowlock(k, &sky)?;
        }
        self.boxes(k, &sky, None, (None, &[]), false);
        Ok(())
    }
    /// Bricks on edge across the top of a wall.
    fn rowlock(&mut self, k: &Work<'_>, sky: &dyn Fn(f64) -> f64) -> Result<()> {
        if k.coarse > 0 {
            return self.cope(k, sky);
        }
        let n = (k.long / 0.078).round() as usize;
        let step = k.long / n as f64;
        let half = 0.5 * k.thick + 0.025;
        for i in 0..n {
            let mut rng = k.rng("rowlock", i);
            let x = (i as f64 + 0.5) * step;
            if sky(x) < k.high - 1e-6 || k.loss(x) > 0. {
                continue;
            }
            let up = 0.112 + rng.between(-0.004, 0.004);
            let c = 0.008;
            let ring = |z: f64, c: f64| {
                let d = 0.5 * step - 0.004 - c;
                [
                    (-d, -half + c),
                    (d, -half + c),
                    (d, half - c),
                    (-d, half - c),
                ]
                .map(|(a, y)| k.at(x + a, y, k.high - 0.01 + z))
                .to_vec()
            };
            let mat = k.mat(if rng.unit() < 0.75 { 3 } else { 0 }).to_owned();
            self.prism(&mat, vec![ring(0., 0.), ring(up - c, 0.), ring(up, c)])?;
        }
        Ok(())
    }
    /// A small roof of tiles on a plastered wall.
    fn tiles(&mut self, k: &Work<'_>, sky: &dyn Fn(f64) -> f64) -> Result<()> {
        let n = (k.long / 0.2).round() as usize;
        let step = k.long / n as f64;
        let half = 0.5 * k.thick + 0.09;
        let mat = k.mat(3).to_owned();
        let rise = 0.42 * half;
        let there = |x: f64| sky(x) >= k.high - 1e-6 && k.loss(x) <= 0.;
        for i in 0..n {
            let mut rng = k.rng("tile", i);
            let x = (i as f64 + 0.5) * step;
            if !there(x) {
                continue;
            }
            for side in [-1., 1.] {
                let lift = rng.between(0., 0.01);
                let m = if k.coarse > 0 { 2 } else { 5 };
                // A half round tile from the eaves to the ridge.
                let ring = |t: f64, thick: f64| {
                    let r = 0.54 * step * (1. - 0.12 * t);
                    let y = side * half * (1. - t);
                    let z = k.high + 0.01 + lift + rise * t;
                    let line = (0..=m).map(|j| PI * j as f64 / m as f64);
                    let arc = |r: f64, up: f64| {
                        line.clone()
                            .map(move |a| (r * a.cos(), up + 0.62 * r * a.sin()))
                            .collect::<Vec<_>>()
                    };
                    let mut all = arc(r, thick);
                    all.extend(arc(r - 0.4 * thick, 0.).into_iter().rev());
                    all.iter()
                        .map(|(a, d)| k.at(x + a, y, z + d))
                        .collect::<Vec<_>>()
                };
                // Closed strips of quads, both ends included.
                self.loft(
                    &mat,
                    &facing_strip(vec![ring(0., 0.022), ring(1., 0.022)]),
                    "strip",
                )?;
            }
        }
        // The bed below and the caps on the ridge.
        let runs = (0..n).filter(|i| there((*i as f64 + 0.5) * step));
        let mut spans: Vec<[usize; 2]> = vec![];
        for i in runs {
            match spans.last_mut() {
                Some(s) if s[1] == i => s[1] = i + 1,
                _ => spans.push([i, i + 1]),
            }
        }
        for [a, b] in spans {
            let (a, b) = (a as f64 * step, b as f64 * step);
            let ring = |x: f64| {
                let e = half - 0.04;
                [(-e, 0.), (e, 0.), (e, 0.03), (0., rise + 0.02), (-e, 0.03)]
                    .map(|(y, z)| k.at(x, y, k.high - 0.01 + z))
                    .to_vec()
            };
            self.prism(&mat, vec![ring(a), ring(b)])?;
            let caps = ((b - a) / 0.42).ceil() as usize;
            let ends = steps(a, b, caps);
            for p in ends.windows(2) {
                let ring = |x: f64, r: f64| {
                    [0., 0.25, 0.5, 0.75, 1.]
                        .map(|t| {
                            let (s, c) = libm::sincos(PI * t);
                            k.at(x, r * c, k.high + rise + 0.03 + 0.8 * r * s)
                        })
                        .to_vec()
                };
                self.prism(
                    &mat,
                    vec![ring(p[0], 0.075), ring((p[1] + 0.03).min(b), 0.066)],
                )?;
            }
        }
        Ok(())
    }
}
/// The same as `facing` for rings that enclose a bent strip.
fn facing_strip(mut rings: Vec<Vec<Vec3>>) -> Vec<Vec<Vec3>> {
    let area = |r: &[Vec3]| {
        (0..r.len())
            .map(|i| r[i].cross(r[(i + 1) % r.len()]))
            .sum::<Vec3>()
    };
    let mid = |r: &[Vec3]| r.iter().copied().sum::<Vec3>() / r.len() as f64;
    let c = mid(&rings[0]);
    let first: Vec<_> = rings[0].iter().map(|p| *p - c).collect();
    if area(&first).dot(mid(&rings[1]) - c) < 0. {
        rings.iter_mut().for_each(|r| r.reverse());
    }
    rings
}
