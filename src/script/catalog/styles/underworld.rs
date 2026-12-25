//! Black basalt shards above beds of embers, ribs with a pale keel that close
//! over the room like claws, glowing cracks and the cold light of the lamps.
use super::*;
use std::f64::consts::{FRAC_PI_2, PI, TAU};
mod outside;

pub(super) const STYLE: Style = Style {
    name: "underworld",
    prefix: "ThUnderworld",
    arch: "pointed",
    roof: "vault",
    windows: "none",
    bay: 0.27,
    columns: 10.,
    thick: [0.07, 0.8, 2.6],
    lamp: ("dde4dc", 1.6),
    materials: r#"mat ThUnderworldWall 676077 detail=hewn cracks=.4 edges=.3 dirt=.3 smooth=12
mat ThUnderworldStone 484355 detail=hewn cracks=.4 edges=.35 dirt=.3 smooth=16
mat ThUnderworldBone cdbea8 detail=hewn contrast=.4 bump=.3 cracks=.4 dirt=.5 streaks=.35 smooth=30
mat ThUnderworldThorn 211e28 detail=hewn bump=.35 edges=.35 smooth=16
mat ThUnderworldFloor 504a5d detail=hewn rough=.3 bump=.35 cracks=.4 smooth=16
mat ThUnderworldIron 524d4a detail=metal metal=.6 rust=.45
mat ThUnderworldEmber 5a1606 detail=oxide frequency=2 contrast=.8 bump=.1 rough=.8 glow=.5,.05,.002
mat ThUnderworldCore a8420c rough=.7 glow=1.05,.25,.015
mat ThUnderworldFlame 5fd8a0 glow=.18,1.7,.8 rough=.4"#,
    hooks: outside::HOOKS,
};

/// A body stops here before the shards, seen from the edge of the room.
const FRONT: f64 = 0.035;
/// A section of a rib: a point on its back, half its width, the way to its keel.
type Section = [[f64; 3]; 3];
/// A side line of a crack: height, shift and half the gap.
type Crack = Vec<[f64; 3]>;

/// `p` moved by `k` times `d`.
fn go(p: [f64; 3], k: f64, d: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| p[i] + k * d[i])
}
fn norm(v: [f64; 3]) -> f64 {
    v.iter().map(|x| x * x).sum::<f64>().sqrt()
}
fn unit(v: [f64; 2]) -> [f64; 2] {
    let d = (v[0] * v[0] + v[1] * v[1]).sqrt().max(1e-9);
    v.map(|x| x / d)
}
/// A point of the curve from `a` to `c` that leans towards `b`.
fn arc([a, b, c]: [[f64; 2]; 3], f: f64) -> [f64; 2] {
    let g = 1. - f;
    [0, 1].map(|i| g * g * a[i] + 2. * f * g * b[i] + f * f * c[i])
}
/// A dark rib with a pale keel.
fn rib(body: &str, edge: &str, line: &[Section]) -> String {
    rib_parts(body, edge, line).concat()
}
fn rib_parts(body: &str, edge: &str, line: &[Section]) -> [String; 2] {
    let n = line.len() - 1;
    let sweep = |mat: &str, more: f64, cut: &[[f64; 2]]| {
        let rings: Vec<Vec<_>> = (0..=n)
            .map(|i| {
                let [mut p, side, keel] = line[i];
                if i == 0 || i == n {
                    let d = go(p, -1., line[if i == 0 { 1 } else { n - 1 }][0]);
                    p = go(p, more / norm(d), d);
                }
                cut.iter()
                    .map(|[u, f]| go(go(p, *u, side), *f, keel))
                    .collect()
            })
            .collect();
        loft(mat, &rings)
    };
    let back = [[-1., 0.], [-0.84, 0.5], [-0.26, 0.86]];
    let front = [[0.26, 0.86], [0.84, 0.5], [1., 0.]];
    let strip = [
        [-0.34, 0.72],
        [-0.3, 0.9],
        [0., 1.],
        [0.3, 0.9],
        [0.34, 0.72],
    ];
    // The keel is a little longer, so that no two ends share a plane.
    [
        sweep(body, 0., &[back, front].concat()),
        sweep(edge, 0.005, &strip),
    ]
}
/// Pieces of a rib between some heights and the rest above them. Every piece
/// gets a box of its own, so that the boxes follow the shape.
fn pieces(line: &[Section], heights: &[f64]) -> Vec<Vec<Section>> {
    let mut rest = line.to_vec();
    let mut all = vec![];
    for z in heights {
        let i = rest.iter().position(|s| s[0][2] >= z - 1e-6);
        let i = i.unwrap_or(rest.len() - 1).max(1);
        let [a, b] = [rest[i - 1], rest[i]];
        // A cut close to a row goes through that row, or a face gets too thin.
        let f = match ((z - a[0][2]) / (b[0][2] - a[0][2])).clamp(0., 1.) {
            f if f < 0.06 && i > 1 => 0.,
            f if f > 0.94 && i + 1 < rest.len() => 1.,
            f => f,
        };
        let mid: Section = std::array::from_fn(|k| go(a[k], f, go(b[k], -1., a[k])));
        let mut low = rest[..i - usize::from(f == 0. && i > 1)].to_vec();
        low.push(mid);
        let high = rest[i + usize::from(f > 1. - 1e-6)..].iter().copied();
        rest = [mid].into_iter().chain(high).collect();
        all.push(low);
    }
    all.push(rest);
    all
}
/// Flared toes of a rib are no obstacle up to this height.
fn toe(size: f64) -> f64 {
    (0.4 * size).min(0.2)
}
/// A square thorn from its foot to its tip, curved by `bend` in the middle.
fn thorn(mat: &str, a: [f64; 3], b: [f64; 3], bend: [f64; 3], r: f64) -> String {
    let mid = go(go(a, 0.5, go(b, -1., a)), 1., bend);
    format!(
        "  tube {mat} {},{} {},{} {},{} steps=2 sides=4\n",
        show(a),
        neat(r),
        show(mid),
        neat(0.66 * r),
        show(b),
        neat(0.05 * r)
    )
}
/// Upright shard with a faceted front. Rows hold height, left, right, front.
fn shard(mat: &str, rows: &[[f64; 4]], cut: f64, back: f64) -> String {
    let rings: Vec<_> = rows
        .iter()
        .map(|[z, a, b, d]| {
            let c = 0.27 * (b - a);
            let e = (d + (cut * (b - a)).min(0.8 * cut)).min(back - 0.01);
            vec![
                [*a, back, *z],
                [*a, e, *z],
                [a + c, *d, *z],
                [b - c, *d, *z],
                [*b, e, *z],
                [*b, back, *z],
            ]
        })
        .collect();
    loft(mat, &rings)
}
/// The hot middle of a crack. Points hold height, position and half width.
pub(super) fn vein(mat: &str, line: &[[f64; 3]], y: [f64; 2]) -> String {
    let rings: Vec<_> = line
        .iter()
        .map(|[z, x, w]| {
            let [a, b] = [x - w, x + w];
            vec![[a, y[0], *z], [b, y[0], *z], [b, y[1], *z], [a, y[1], *z]]
        })
        .collect();
    loft(mat, &rings)
}
/// An outline moved inwards, each edge by its own distance.
pub(super) fn inset(p: &[[f64; 2]], by: &[f64]) -> Vec<[f64; 2]> {
    let n = p.len();
    let edge = |i: usize| {
        let (a, b) = (p[i], p[(i + 1) % n]);
        let [x, y] = unit([b[0] - a[0], b[1] - a[1]]);
        (
            [x, y],
            [a[0] - y * by[i], a[1] + x * by[i]],
            [b[0] - y * by[i], b[1] + x * by[i]],
        )
    };
    (0..n)
        .map(|i| {
            let (u, _, a) = edge((i + n - 1) % n);
            let (v, b, _) = edge(i);
            let turn = u[0] * v[1] - u[1] * v[0];
            if turn.abs() < 0.12 {
                return [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])];
            }
            let k = ((b[0] - a[0]) * v[1] - (b[1] - a[1]) * v[0]) / turn;
            [a[0] + k * u[0], a[1] + k * u[1]]
        })
        .collect()
}
/// A broken slab with a small bevel, its top at `z`.
fn flag(mat: &str, p: &[[f64; 2]], gaps: &[f64], z: f64, bevel: f64) -> String {
    let wide: Vec<_> = gaps.iter().map(|g| g + bevel).collect();
    let ring = |p: Vec<[f64; 2]>, z: f64| p.iter().map(|[x, y]| [*x, *y, z]).collect::<Vec<_>>();
    let foot = inset(p, gaps);
    loft(
        mat,
        &[
            ring(foot.clone(), z - 0.05),
            ring(foot, z - bevel),
            ring(inset(p, &wide), z),
        ],
    )
}
/// Links of a chain between two heights, in turns along X and Y.
fn chain(mat: &str, at: [f64; 2], z: [f64; 2], r: f64) -> String {
    // A long chain has larger links instead of more of them.
    let n = ((z[1] - z[0]) / (1.5 * r)).ceil().clamp(1., 90.) as usize;
    let step = (z[1] - z[0]) / n as f64;
    let r = r.max(0.66 * step);
    let mut s = String::new();
    for (i, turn) in ["90,0,0", "90,0,90"].into_iter().enumerate() {
        let count = (n + 1 - i).div_ceil(2);
        if count > 0 {
            s += &format!(
                "  hoop {mat} 0,0,0 {} {} sides=8 rot={turn} at={} repeat={count} by={}\n",
                neat(r),
                neat(0.24 * r),
                show([at[0], at[1], z[0] + (i as f64 + 0.5) * step]),
                show([0., 0., 2. * step])
            );
        }
    }
    s
}

impl Kit<'_> {
    pub(super) fn underworld(&mut self) {
        let [width, _, height] = self.size;
        let (bay, t) = (self.bay, self.thick);
        let fine = self.q != Quality::Blockout;
        // The ceiling is the darkest part, so that the pale ribs stand out from it.
        let [wall, stone, dark] = ["Wall", "Stone", "Thorn"].map(|r| self.mat(r));
        let depth = (0.035 * width).clamp(0.16, 0.9).min(0.09 * height);
        match self.roof {
            "beams" => {
                self.top = height + depth;
                self.ceiling = height + depth;
            }
            "pitched" => {
                // The eaves hang below the walls, and nothing solid may enter the room.
                let slope = (0.3 * width).min(0.26 * height).max(0.3) / (self.half[0] + t);
                self.pitched(&dark, &stone, &wall, slope * (0.03 * width + 0.15));
            }
            _ => {}
        }
        let top = self.top;
        let free = top.min(height);
        // The masonry stands back, and the shards fill the space before it.
        let back = if fine { (0.36 * t).min(0.45) } else { 0. };
        // The ribs reach this far into the room.
        let out = (0.033 * width)
            .min(0.075 * height)
            .min(0.2 * bay)
            .clamp(0.1, 0.8);

        let slit = (0.24 * bay).min(0.17 * free).clamp(0.2, 1.4);
        let hole = self.window(slit, 0.2, 0.82);
        let mut body = self.wall(&wall, bay, top, [back, t], hole, 0.);
        if fine {
            if let Some(o) = hole {
                let [a, b] = [o.mid - o.half - 0.02, o.mid + o.half + 0.02];
                for (x, z) in [([0., a], top), ([a, b], o.sill), ([b, bay], top)] {
                    body += &self.underworld_ledge(x, z, back);
                }
            } else {
                body += &self.underworld_ledge([0., bay], top, back);
            }
        }
        self.model("Bay", true, &body);
        self.sides("Bay");
        let low = self.underworld_slot(free);
        let mouth = hole.or_else(|| {
            let [a, b] = [low + 0.05 * free, 0.88 * free];
            (fine && b - a > 0.5).then(|| Hole::new(self.arch, 0.5 * bay, slit, a, b))
        });
        let rim = (0.2 * slit).clamp(0.05, 0.22);
        if fine {
            // Two bays in turns, so that no crack returns too soon.
            for (part, side) in [("Shards", -1.), ("Cracks", 1.)] {
                let cut = mouth.map(|o| (o, 0.5 * rim));
                let at = [0.5 + side * 0.3];
                let mut s = self.underworld_face([0., bay], top, back, cut, &at);
                if let Some(o) = mouth {
                    if hole.is_none() {
                        s += &self.underworld_fissure(o, back);
                    } else {
                        let bar = 0.06 * o.half + 0.012;
                        let rows = (o.top() / (3.5 * slit)).round().clamp(2., 5.) as usize;
                        let y = [back + 0.3 * t, back + 0.3 * t + bar];
                        s += &self.bars(&self.mat("Iron"), o, [3, rows], bar, y);
                    }
                    s += &self.underworld_mouth(o, rim, back, 0.);
                }
                if let Some(o) = hole.filter(|_| self.glass) {
                    s += &self.pane(o, 0.8 * t);
                }
                self.model(part, false, &s);
            }
            self.underworld_turns("Shards", "Cracks");
        } else if let Some(o) = mouth {
            let mut s = self.frame(&self.mat("Bone"), o, -0.01, rim, [-0.05, 0.02]);
            if self.glass {
                s += &self.pane(o, 0.8 * t);
            }
            self.model("Shards", false, &s);
            self.sides("Shards");
        }

        // Ribs from the floor to the middle of the roof.
        let line = self.underworld_claw(out, back + 0.03);
        let bone = self.mat("Bone");
        // Only the foot is solid, a box around the bend would close the room.
        let [low, shoulder] = [2, 5].map(|i| line[i][0][2]);
        let stop = low.max(2.3).min(shoulder);
        let parts = pieces(&line, &[toe(low / 0.7), low, stop]);
        let feet = rib(&stone, &bone, &parts[1]) + &rib(&stone, &bone, &parts[2]);
        self.model("Foot", true, &feet);
        self.posts("Foot");
        let mut s = rib(&stone, &bone, &parts[0]) + &rib(&stone, &bone, &parts[3]);
        if fine {
            s += &self.underworld_barbs(&line, 0.9 * out, 2.3, 40.);
        }
        self.model("Claw", false, &s);
        self.posts("Claw");

        self.slab(&stone);
        self.underworld_ends(back, out);
        if fine {
            self.underworld_floor();
        }
        if self.columns > 0 {
            self.underworld_piers();
        }
        match self.roof {
            "beams" => {
                // Folded like a wing between the ribs.
                let half = self.half[0] + t + 0.01;
                let ring = |y: f64, z: f64| {
                    vec![
                        [-half, y, z],
                        [half, y, z],
                        [half, y, top + 0.3],
                        [-half, y, top + 0.3],
                    ]
                };
                let low = top - 0.6 * depth;
                let s = loft(
                    &dark,
                    &[ring(0., low), ring(0.5 * bay, top), ring(bay, low)],
                );
                self.model("Roof", false, &s);
                self.bays("Roof", 0., 0.);
                self.cap(&wall, low + 0.02, top + 0.28);
                self.underworld_spine([low, top], out);
            }
            "vault" => self.underworld_vault(out),
            "flat" => {
                self.lid(&dark);
                self.underworld_spine([height; 2], 0.7 * out);
            }
            "open" => self.underworld_crest(),
            _ => {}
        }
        if self.doors < 2 && width >= 5. && self.size[1] >= 8. {
            self.underworld_throne();
        }
        let body = self.underworld_lamp();
        self.fixtures(&body);
    }

    /// Height of the open slot with embers at the foot of the walls.
    fn underworld_slot(&self, free: f64) -> f64 {
        if self.q == Quality::Blockout {
            0.
        } else {
            (0.1 * free).clamp(0.2, 1.1)
        }
    }
    /// A hidden ledge below the shards and behind them. Its box ends at their
    /// front, so that nobody walks into them.
    fn underworld_ledge(&self, x: [f64; 2], high: f64, back: f64) -> String {
        let [a, b, high] = [back + 0.03, back + 0.05, high - 0.02];
        // It begins at the inner corner, which sees all others.
        let ring = |x: f64| {
            [
                [a, 0.03],
                [FRONT, 0.03],
                [FRONT, 0.],
                [b, 0.],
                [b, high],
                [a, high],
            ]
            .map(|[y, z]| [x, y, z])
            .to_vec()
        };
        loft(&self.mat("Stone"), &x.map(ring))
    }
    /// Two models in turns along both side walls.
    fn underworld_turns(&mut self, a: &str, b: &str) {
        let ([x, y], n, bay) = (self.half, self.bays, self.bay);
        for (part, first, n) in [(a, 0., n.div_ceil(2)), (b, 1., n / 2)] {
            if n > 0 {
                let [near, far] = [y - first * bay, first * bay - y];
                self.text += &self.site.row(part, n, x, near, -2. * bay, -90.);
                self.text += &self.site.row(part, n, -x, far, 2. * bay, 90.);
            }
        }
    }

    /// Basalt shards before a wall, with fangs above a bed of embers. `span` is
    /// its start and end, `cracks` are shares of it where the wall has split.
    fn underworld_face(
        &mut self,
        span: [f64; 2],
        top: f64,
        back: f64,
        hole: Option<(Hole, f64)>,
        cracks: &[f64],
    ) -> String {
        let mut s = self.underworld_shards(span, top, back, hole, cracks);
        let [from, to] = span;
        let mut spans = vec![span];
        if let Some((o, off)) = hole.filter(|h| h.0.sill <= 0.) {
            let a = o.half + off;
            spans = vec![[from, o.mid - a], [o.mid + a, to]];
        }
        for part in &spans {
            s += &self.underworld_bed(*part, back, spans.len());
        }
        s
    }
    fn underworld_shards(
        &mut self,
        span: [f64; 2],
        top: f64,
        back: f64,
        hole: Option<(Hole, f64)>,
        cracks: &[f64],
    ) -> String {
        let [wall, stone, ember, core] = ["Wall", "Stone", "Ember", "Core"].map(|r| self.mat(r));
        let low = self.underworld_slot(self.top.min(self.size[2]));
        let step = (0.125 * self.bay).clamp(0.28, 1.);
        let [from, to] = span;
        let l = to - from;
        let pairs = (0.5 * l / step).round().clamp(2., 22.) as usize;
        let n = 2 * pairs;
        let step = l / n as f64;
        // One joint lies on the middle of the opening.
        let mid = hole.map_or(from + 0.5 * l, |h| h.0.mid);
        let seam = if (mid - from - 0.5 * l).abs() < 1e-6 {
            pairs
        } else {
            (((mid - from) / step).round() as usize).clamp(1, n - 1)
        };
        let xs: Vec<f64> = (0..=n)
            .map(|i| {
                let loose = if i == 0 || i == n || i == seam {
                    0.
                } else {
                    0.33
                };
                let x = from + (i as f64 + self.rng.between(-loose, loose)) * step;
                if i == seam && seam != pairs { mid } else { x }
            })
            .collect();
        let mut s = String::new();
        // A split joint wanders and becomes narrower towards its end.
        let mut split: Vec<Option<Crack>> = vec![None; n + 1];
        for share in cracks {
            let i = ((share * n as f64).round() as usize).clamp(1, n - 1);
            let high = low + self.rng.between(0.55, 0.95) * (top - low);
            let k = self.q.pick(3, 8, 13);
            // It stays between the joints on both sides.
            let [p, q] = [xs[i] - xs[i - 1], xs[i + 1] - xs[i]];
            let m = p.min(q).min(step);
            let line: Crack = (0..=k)
                .map(|j| {
                    let f = j as f64 / k as f64;
                    let gap = 0.15 * m * (1. - f).sqrt() * self.rng.between(0.5, 1.1);
                    let shift = 0.24 * m * self.rng.between(-1., 1.) * (1. - 0.6 * f);
                    [low + f * (high - low), shift, gap + 0.002]
                })
                .collect();
            s += &block(
                &ember,
                [xs[i] - 0.5 * p, 0.12, low + 0.02],
                [xs[i] + 0.5 * q, back, high],
            );
            let hot: Vec<_> = line[..k]
                .iter()
                .map(|[z, x, gap]| [*z, xs[i] + x, 0.42 * gap])
                .collect();
            s += &vein(&core, &hot, [0.105, 0.14]);
            split[i] = Some(line);
        }
        let shift = |i: usize, z: f64| -> [f64; 2] {
            let Some(line) = &split[i] else {
                return [0.; 2];
            };
            let at = line.partition_point(|p| p[0] <= z);
            if at == 0 {
                return [line[0][1], line[0][2]];
            }
            let Some(q) = line.get(at) else {
                return [line[at - 1][1], 0.];
            };
            let p = line[at - 1];
            let f = (z - p[0]) / (q[0] - p[0]);
            [1, 2].map(|k| p[k] + f * (q[k] - p[k]))
        };
        for i in 0..n {
            let cracked = split[i].is_some() || split[i + 1].is_some();
            let mut fronts = vec![[low, self.rng.between(0.02, 0.55 * back)]];
            if cracked {
                fronts[0][1] = 0.05;
            } else {
                for f in [0.38, 0.72] {
                    let z = low + (f + self.rng.between(-0.18, 0.18)) * (top - low);
                    fronts.push([z, self.rng.between(0.02, 0.6 * back)]);
                }
            }
            let mut zs = vec![low, top];
            for f in &fronts[1..] {
                zs.extend([f[0] - 0.012, f[0]]);
            }
            for line in [&split[i], &split[i + 1]].into_iter().flatten() {
                zs.extend(line.iter().map(|p| p[0]));
            }
            if let Some((o, off)) = hole {
                let foot = o.sill - off;
                zs.extend([foot - 0.002, foot + 0.002, o.top() + off]);
                let k = self.q.pick(4, 7, 12);
                zs.extend((0..k).map(|j| o.spring + (o.rise + off) * j as f64 / k as f64));
            }
            zs.retain(|z| *z >= low && *z <= top);
            zs.sort_by(f64::total_cmp);
            zs.dedup_by(|b, a| *b - *a < 0.0015);
            let mat = if self.rng.unit() < 0.6 { &wall } else { &stone };
            let cut = if cracked { 0.12 } else { 0.4 };
            let row = |z: f64| {
                let front = fronts
                    .iter()
                    .rev()
                    .find(|f| z >= f[0])
                    .unwrap_or(&fronts[0])[1];
                let ([p, g], [q, k]) = (shift(i, z), shift(i + 1, z));
                let (mut a, mut b) = (xs[i] + p + g, xs[i + 1] + q - k);
                if let Some((o, off)) = hole {
                    let r = o.reach(z, off);
                    if r > 0. {
                        if i < seam {
                            b = b.min(o.mid - r);
                        } else {
                            a = a.max(o.mid + r);
                        }
                    }
                }
                [z, a, b, front]
            };
            // Beside an opening a shard ends in a thin edge.
            let close = |z: f64| {
                let [_, _, _, front] = row(z);
                if i < seam {
                    [z, xs[i], xs[i] + 0.008, front]
                } else {
                    [z, xs[i + 1] - 0.008, xs[i + 1], front]
                }
            };
            let mut run: Vec<[f64; 4]> = vec![];
            let mut last = low;
            for (k, &z) in zs.iter().enumerate() {
                let r = row(z);
                if r[2] - r[1] > 0.02 {
                    if run.is_empty() {
                        if k == 0 {
                            let long = self.rng.between(0.3, 0.85) * low;
                            let mid = r[1] + self.rng.between(0.3, 0.7) * (r[2] - r[1]);
                            let w = 0.05 * (r[2] - r[1]);
                            run.push([z - long, mid - w, mid + w, r[3] + 0.4 * (back - r[3])]);
                        } else {
                            run.push(close(last));
                        }
                    }
                    run.push(r);
                } else if !run.is_empty() {
                    run.push(close(z));
                    s += &shard(mat, &std::mem::take(&mut run), cut, back + 0.02);
                }
                last = z;
            }
            if run.len() > 1 {
                s += &shard(mat, &run, cut, back + 0.02);
            }
        }
        // The end wall of a vault needs no moulding, it reaches the ridge.
        if top <= self.top {
            s += &self.underworld_fangs(span, back);
        }
        s
    }
    /// A moulding below the roof with a saw of fangs.
    fn underworld_fangs(&mut self, [from, to]: [f64; 2], back: f64) -> String {
        let [stone, bone, thorn_mat] = ["Stone", "Bone", "Thorn"].map(|r| self.mat(r));
        let edge = self.top.min(self.size[2]);
        let k = (0.018 * edge).clamp(0.04, 0.16);
        let slab = |mat: &str, out: f64, back: f64, z: [f64; 2]| {
            block(mat, [from, -out * k, edge - z[0]], [to, back, edge - z[1]])
        };
        let mut s = slab(&stone, 0.6, back + 0.01, [1.1 * k, 0.004]);
        s += &slab(&bone, 0.95, 0.05, [0.62 * k, 0.3 * k]);
        let l = to - from;
        let m = (l / (2.4 * k)).round().clamp(3., 72.) as usize;
        let ring = |x: f64, z: f64| {
            vec![
                [x, 0.3 * k, edge - k],
                [x, -0.55 * k, edge - k],
                [x, -0.3 * k, z],
            ]
        };
        let mut rings = vec![];
        for i in 0..m {
            let [a, b] = [0.08, 0.5].map(|f| from + (i as f64 + f) * l / m as f64);
            let long = k * if i % 2 == 0 { 3.9 } else { 2.2 } * self.rng.between(0.8, 1.2);
            rings.extend([ring(a, edge - 1.25 * k), ring(b, edge - 1.1 * k - long)]);
        }
        rings.push(ring(to - 0.001, edge - 1.25 * k));
        s + &loft(&thorn_mat, &rings)
    }
    /// Embers behind a low kerb, below a crust that has broken into plates.
    fn underworld_bed(&mut self, [a, b]: [f64; 2], back: f64, parts: usize) -> String {
        let [stone, ember, thorn_mat] = ["Stone", "Ember", "Thorn"].map(|r| self.mat(r));
        let kerb = (0.03 * self.top.min(self.size[2])).clamp(0.06, 0.24);
        let mut s = block(&ember, [a, 0.03, -0.05], [b, back + 0.01, 0.75 * kerb]);
        let k = ((b - a) / (4. * kerb.max(0.12))).round().clamp(1., 40.) as usize;
        let w = (b - a) / k as f64;
        let ring = |x: f64, z: f64| {
            vec![
                [x, -0.45 * kerb, -0.05],
                [x, -0.45 * kerb, 0.55 * z],
                [x, -0.15 * kerb, z],
                [x, 0.06, z],
                [x, 0.06, -0.05],
            ]
        };
        let mut rings = vec![];
        for i in 0..k {
            let z = kerb * self.rng.between(0.72, 1.15);
            let tilt = self.rng.between(0.86, 1.);
            let x = a + i as f64 * w;
            rings.extend([ring(x + 0.003, z), ring(x + w - 0.003, tilt * z)]);
        }
        s += &loft(&stone, &rings);
        let deep = back - 0.05;
        let k = ((b - a) / (0.6 * deep))
            .round()
            .clamp(1., 28. / parts as f64) as usize;
        let w = (b - a) / k as f64;
        let grid: Vec<Vec<[f64; 2]>> = (0..3)
            .map(|j| {
                (0..=k)
                    .map(|i| {
                        let loose = if i == 0 || i == k { 0. } else { 0.3 * w };
                        let [x, y] = [a + i as f64 * w, 0.05 + 0.5 * j as f64 * deep];
                        let up = if j == 1 { 0.13 * deep } else { 0. };
                        [
                            x + loose * self.rng.between(-1., 1.),
                            y + up * self.rng.between(-1., 1.),
                        ]
                    })
                    .collect()
            })
            .collect();
        for i in 0..k {
            for j in 0..2 {
                if self.rng.unit() < 0.2 {
                    continue;
                }
                let p = [[0, 0], [0, 1], [1, 1], [1, 0]].map(|[u, v]| grid[j + u][i + v]);
                let gap = deep * self.rng.between(0.02, 0.075);
                let z = 0.75 * kerb + 0.02 + 0.03 * self.rng.unit();
                // A plate needs room for its bevels.
                let least = [(0, 1, 0), (3, 2, 0), (0, 3, 1), (1, 2, 1)]
                    .map(|(a, b, k): (usize, usize, usize)| (p[b][k] - p[a][k]).abs())
                    .into_iter()
                    .fold(f64::MAX, f64::min);
                if least - 2. * gap > 0.0245 {
                    s += &flag(&thorn_mat, &p, &[gap; 4], z, 0.012);
                }
            }
        }
        s
    }

    /// Two rock halves in a blind opening, torn apart above glowing stone.
    fn underworld_fissure(&mut self, o: Hole, back: f64) -> String {
        let [stone, ember, core, thorn_mat] =
            ["Stone", "Ember", "Core", "Thorn"].map(|r| self.mat(r));
        let k = self.q.pick(4, 13, 20);
        let tall = o.top() - o.sill;
        let r = o.half.min(0.14 * tall);
        let line: Vec<_> = (0..=k)
            .map(|j| {
                let f = j as f64 / k as f64;
                let gap = (0.15 + 3.4 * f * (1. - f)) * self.rng.between(0.08, 0.3);
                [
                    o.sill - 0.02 + f * (tall + 0.03),
                    o.mid + r * 0.3 * self.rng.between(-1., 1.) * (1. - 0.7 * f),
                    r * gap,
                ]
            })
            .collect();
        let front = 0.5 * back;
        let mut s = String::new();
        for side in [-1., 1.] {
            let rows: Vec<_> = line
                .iter()
                .map(|[z, x, gap]| {
                    let far = o.mid + side * (o.reach(z.max(o.sill + 1e-6), 0.) + 0.05);
                    let near = x + side * gap;
                    let near = if side * (far - near) < 0.03 {
                        far - side * 0.03
                    } else {
                        near
                    };
                    let front = front - 0.12 * back * self.rng.unit();
                    [*z, near.min(far), near.max(far), front]
                })
                .collect();
            s += &shard(&stone, &rows, 0.08, back + 0.02);
        }
        let w = 0.6 * o.half;
        s += &block(
            &ember,
            [o.mid - w, front + 0.05, o.sill],
            [o.mid + w, back + 0.01, o.spring + 0.75 * o.rise],
        );
        let hot: Vec<_> = line[1..k]
            .iter()
            .map(|[z, x, gap]| [*z, *x, 0.45 * gap])
            .collect();
        s += &vein(&core, &hot, [front + 0.03, front + 0.07]);
        // Teeth on both lips.
        for (j, [z, x, gap]) in line.iter().enumerate().take(k).skip(1) {
            let side = if j % 2 == 0 { 1. } else { -1. };
            let long = (gap + 0.22 * r) * self.rng.between(1., 1.6);
            let y = front - 0.1 * back;
            let foot = x + side * (gap + 0.08 * r);
            s += &thorn(
                &thorn_mat,
                [foot, y, *z],
                [foot - side * long, y - 0.3 * long, z - 0.35 * long],
                [0., 0., 0.12 * long],
                0.09 * r + 0.01,
            );
        }
        s
    }

    /// Two claws around an opening, thorns along its rim and above its point.
    fn underworld_mouth(&mut self, o: Hole, rim: f64, back: f64, low: f64) -> String {
        // They have no boxes, so they stay close to the wall.
        let y = [back, rim - 0.1];
        let [stone, bone, thorn_mat] = ["Stone", "Bone", "Thorn"].map(|r| self.mat(r));
        let keel = [0., y[1] - rim - y[0], 0.];
        let n = self.q.pick(4, 8, 14);
        let mut s = String::new();
        let mut spikes = vec![];
        if o.rise == 0. {
            s += &self.frame(&stone, o, -0.01, rim, [y[1] - 0.4 * rim, y[0]]);
            s += &self.frame(&bone, o, 0.25 * rim, 0.4 * rim, [y[1] - 0.75 * rim, y[1]]);
            let k = (2. * o.half / (1.1 * rim)).round().clamp(3., 14.) as usize;
            for i in 0..k {
                let x = o.half * (2. * (i as f64 + 0.5) / k as f64 - 1.);
                spikes.push(([o.mid + x, o.spring], [0., -1.]));
                spikes.push(([o.mid + x, o.spring + rim], [0.3 * x / o.half, 1.]));
            }
        } else {
            let curve = o.curve(2 * n, 0.5 * rim - 0.01);
            for side in [-1., 1.] {
                let mut p: Vec<_> = curve[..=curve.len() / 2]
                    .iter()
                    .map(|[x, z]| [o.mid - side * (x - o.mid).abs(), *z])
                    .collect();
                p.insert(
                    0,
                    [o.mid - side * (o.half + 0.5 * rim - 0.01), o.sill - 0.04],
                );
                // Beyond the point both tips cross and end free.
                let (a, b) = (p[p.len() - 2], p[p.len() - 1]);
                let [u, v] = unit([b[0] - a[0], b[1] - a[1]]);
                let long = 2.6 * rim * o.point.min(1.);
                if long > 0. {
                    p.push([b[0] + 0.5 * long * u, b[1] + 0.5 * long * v]);
                    p.push([b[0] + 0.9 * long * u, b[1] + long * (v + 0.1)]);
                }
                let m = p.len();
                let normal = |i: usize| {
                    let (a, b) = (p[i.max(1) - 1], p[(i + 1).min(m - 1)]);
                    let [u, v] = unit([b[0] - a[0], b[1] - a[1]]);
                    [side * v, -side * u]
                };
                let line: Vec<_> = (0..m)
                    .map(|i| {
                        let f = i as f64 / (m - 1) as f64;
                        let w = 0.5 * rim * if i + 1 == m { 0.12 } else { 1.1 - 0.5 * f };
                        let [a, b] = normal(i);
                        let deep = if i + 1 == m { 0.3 } else { 1. };
                        [
                            [p[i][0], y[0] + (1. - deep) * keel[1], p[i][1]],
                            [w * a, 0., w * b],
                            [0., deep * keel[1], 0.],
                        ]
                    })
                    .collect();
                s += &rib(&stone, &bone, &line);
                for (i, at) in p.iter().enumerate().take(n + 1).skip(1) {
                    let [a, b] = normal(i);
                    if i % 2 == 1 {
                        spikes.push((*at, [a, b + 0.25]));
                    }
                    if i > n / 3 && i < n {
                        spikes.push((*at, [-1.2 * a, 0.3 - 1.2 * b]));
                    }
                }
            }
        }
        for ([x, z], d) in spikes {
            let [a, b] = unit(d);
            let inner = (x - o.mid) * a <= 0. && b < 0.9;
            let long = rim * if inner { 1.3 } else { 2.3 } * self.rng.between(0.8, 1.2);
            let tip = z + long * b;
            // Nothing sharp at the height of a head.
            if inner && tip.min(z) < low {
                continue;
            }
            let y0 = y[1] - 0.2 * rim;
            s += &thorn(
                &thorn_mat,
                [x, y0, z],
                [x + long * a, y0 - 0.25 * long, tip],
                [0., 0.08 * long, 0.06 * long],
                0.24 * rim,
            );
        }
        s
    }

    /// The line of a wall rib and its way under each roof, seen from the wall.
    fn underworld_claw(&self, out: f64, back: f64) -> Vec<Section> {
        let h = self.size[2];
        let half = self.half[0];
        let n = self.q.pick(5, 12, 20);
        let wide = 0.42 * out;
        // Points as distance from the wall and height: back, keel, half width.
        let mut line: Vec<([f64; 2], [f64; 2], f64)> = vec![];
        let bend = (0.2 * self.size[0]).min(0.36 * h);
        let slope = if self.roof == "pitched" {
            (self.ceiling - self.top) / (half + self.thick)
        } else {
            0.
        };
        let (base, deep) = match self.roof {
            "beams" => (self.top, self.top - h),
            "pitched" => (
                self.top + slope * self.thick,
                5. * (0.011 * self.size[0]).clamp(0.05, 0.22),
            ),
            _ => (h, 0.6 * out),
        };
        let shoulder = match self.roof {
            "vault" => self.top,
            "open" => h,
            _ => base - deep - bend,
        };
        let k = out.min(shoulder / 3.4);
        for (z, p, w) in [
            (0., 1.3, 1.4),
            (0.2 * k, 1.18, 1.3),
            (0.7 * k, 0.92, 1.05),
            (2. * k, 0.74, 0.86),
            (0.5 * (2. * k + shoulder), 0.66, 0.76),
            (shoulder, 0.8, 0.84),
        ] {
            line.push(([-back, z], [p * out, z], w * wide));
        }
        let p = 0.8 * out;
        match self.roof {
            "vault" => {
                // Both sides run along the shell. A flat vault bends too sharply
                // at its shoulder for a line that keeps its distance.
                let arc = |f: f64, k: f64| {
                    let (s, c) = libm::sincos(FRAC_PI_2 * f);
                    [half - (half + k) * c, self.top + (self.rise + k) * s]
                };
                // The shell is flat between its edges, and the back stays in it.
                let m = 0.5 * self.underworld_folds() as f64;
                let depth = 0.5 * self.thick.min(0.6);
                let n = self.q.pick(4, 14, 20);
                for i in 1..=n {
                    let f = i as f64 / n as f64;
                    let j = (f * m + 1e-9).floor();
                    let [a, b] = [j, j + 1.].map(|j| arc((j / m).min(1.), depth));
                    let g = f * m - j;
                    let outer = [0, 1].map(|i| a[i] + g * (b[i] - a[i]));
                    let k = out * (0.8 - 0.15 * f);
                    line.push((outer, arc(f, -k), wide * (0.84 - 0.1 * f)));
                }
            }
            // A room above stands on them.
            "open" if self.place.covered => {
                line.push(([-back, h + 0.01], [p, h + 0.01], 0.8 * wide))
            }
            "open" => {
                // Free horns above the wall.
                let tall = (0.34 * h).clamp(0.6, 0.5 * self.size[0].max(3.));
                let tip = [0.42 * tall, h + tall];
                let foot = 0.7 * self.thick;
                line.push(([-foot, h + 0.01], [p, h + 0.01], 0.9 * wide));
                for i in 1..=n {
                    let f = 0.985 * i as f64 / n as f64;
                    line.push((
                        arc([[-foot, h], [-0.8 * foot, h + 0.75 * tall], tip], f),
                        arc([[p, h], [-0.1 * foot, h + 0.55 * tall], tip], f),
                        wide * (0.9 - 0.75 * f),
                    ));
                }
            }
            _ => {
                let level = |d: f64| base + slope * d;
                let far = p + bend;
                let bow = [
                    [p, shoulder],
                    [p, level(p) - deep],
                    [far, level(far) - deep],
                ];
                for i in 1..=n {
                    let f = i as f64 / n as f64;
                    let outer = if f <= 0.5 {
                        [-back, shoulder + 2. * f * (level(-back) + 0.05 - shoulder)]
                    } else {
                        let d = -back + (2. * f - 1.) * (far + back);
                        [d, level(d) + 0.05]
                    };
                    line.push((outer, arc(bow, f), 0.84 * wide));
                }
                // On a flat ceiling the claw ends before the middle.
                let end = if self.roof == "flat" {
                    0.7 * half
                } else {
                    half + 0.01
                };
                if end > far + 0.05 {
                    let m = self.q.pick(1, 4, 6);
                    for i in 1..=m {
                        let f = i as f64 / m as f64;
                        let d = far + f * (end - far);
                        let z = level(d);
                        let k = if self.roof == "flat" {
                            1. - 0.9 * f
                        } else {
                            1.
                        };
                        line.push(([d, z + 0.05], [d, z - k * deep], (0.3 + 0.54 * k) * wide));
                    }
                }
            }
        }
        line.into_iter()
            .map(|(o, k, w)| {
                [
                    [0., -o[0], o[1]],
                    [w, 0., 0.],
                    [0., o[0] - k[0], k[1] - o[1]],
                ]
            })
            .collect()
    }
    /// Thorns along the keel of a rib, from a height on.
    fn underworld_barbs(&mut self, line: &[Section], size: f64, low: f64, most: f64) -> String {
        let mat = self.mat("Thorn");
        let tips: Vec<_> = line.iter().map(|[p, _, keel]| go(*p, 1., *keel)).collect();
        let ways: Vec<_> = tips.windows(2).map(|p| go(p[1], -1., p[0])).collect();
        let gap = (1.5 * size).max(ways.iter().map(|d| norm(*d)).sum::<f64>() / most);
        let mut s = String::new();
        let mut left = 0.5 * gap;
        let mut short = false;
        for (i, way) in ways.iter().enumerate() {
            let long = norm(*way);
            let keel = line[i + 1][2];
            let [up, along] = [(keel, norm(keel)), (*way, long)].map(|(d, k)| d.map(|x| x / k));
            while left < long {
                let at = go(tips[i], left, along);
                left += gap;
                if at[2] < low {
                    continue;
                }
                let k = size * if short { 0.6 } else { 1. } * self.rng.between(0.85, 1.15);
                short = !short;
                s += &thorn(
                    &mat,
                    go(at, -0.3 * k, up),
                    go(go(at, 0.85 * k, up), 0.5 * k, along),
                    along.map(|x| -0.13 * k * x),
                    0.15 * k,
                );
            }
            left -= long;
        }
        s
    }

    /// Walls at both ends, with the entrance or a great split behind the seat.
    fn underworld_ends(&mut self, back: f64, out: f64) {
        let (t, high) = (self.thick, self.ends_top());
        let gate = self.door(0.2, 1.3, 5., 1.7);
        let gates = self.gates();
        let all = self.end_length();
        for (part, faced, open) in [("Door", "Gate", true), ("End", "Back", false)] {
            if gates.iter().all(|g| *g != open) {
                continue;
            }
            let o = if open { gate } else { self.underworld_split() };
            let [body, s] = self.underworld_end(o, open, [0., all, high], [back, out], t + 0.05);
            self.model(part, true, &body);
            self.model(faced, false, &s);
            for (near, _) in [true, false].into_iter().zip(gates).filter(|g| g.1 == open) {
                self.end(part, near);
                if !s.is_empty() {
                    self.end(faced, near);
                }
            }
        }
    }
    /// The great split in the middle of a closed end wall.
    fn underworld_split(&self) -> Hole {
        let height = self.size[2];
        let low = self.underworld_slot(self.top.min(height));
        let w = (0.2 * self.size[0]).clamp(0.5, 7.);
        let mid = self.half[0] + self.thick;
        Hole::new(self.arch, mid, w, low + 0.03 * height, 0.84 * height)
    }
    /// Great bones on an end wall. They bend down from a split like ribs from
    /// a spine and rise beside a doorway like wings. Each side ends at `ends`
    /// or at a half pier, whose half width follows the list.
    fn underworld_bones(
        &self,
        o: Hole,
        open: bool,
        rim: f64,
        ends: [f64; 2],
        (piers, r): (&[f64], f64),
        out: f64,
    ) -> String {
        let bone = self.mat("Bone");
        let height = self.size[2];
        let middle = self.half[0] + self.thick;
        // They have no boxes, so they lie half inside the wall.
        let thick = (0.014 * height).clamp(0.04, 0.095);
        let n = self.q.pick(0, 5, 6);
        let k = self.q.pick(3, 7, 10);
        let mut s = String::new();
        for (side, end) in [-1., 1.].into_iter().zip(ends) {
            let wall = side * (end - o.mid) - 0.5 * out - thick;
            let limit = piers
                .iter()
                .map(|x| side * (x - o.mid) - 0.9 * r - thick)
                .filter(|x| *x > o.half)
                .fold(wall, f64::min);
            for i in 0..n {
                let f = i as f64 / (n - 1) as f64;
                let foot = if open { 0.42 } else { 0.24 };
                let z = o.sill + (foot + (0.94 - foot) * f) * (o.top() - o.sill);
                let from = o.reach(z, 0.) + 0.4 * rim;
                // The middle ones are longest, as in a chest.
                let share = if open {
                    0.55 + 0.45 * f
                } else {
                    0.7 + 0.3 * libm::sin(PI * (0.15 + 0.7 * f))
                };
                let long = (share * (limit - from)).min(0.55 * height);
                if long < 0.35 {
                    continue;
                }
                let (bow, drop) = if open {
                    (-0.02 * height, 0.62 * long.min(0.3 * height))
                } else {
                    (0.12 * long, -0.55 * long.min(0.3 * height))
                };
                let line = [
                    [from, z],
                    [from + 0.62 * long, z + bow],
                    [from + long, z + drop],
                ];
                let points: Vec<_> = (0..=k)
                    .map(|j| {
                        let f = j as f64 / k as f64;
                        let [x, z] = arc(line, f);
                        let x = o.mid + side * x;
                        // The roof comes down towards the sides.
                        let w = ((x - middle) / self.half[0]).clamp(-1., 1.);
                        let roof = self.top.min(height) + self.rise * (1. - w * w).sqrt();
                        let z = z.min(roof - 0.05 * height - thick);
                        let w = thick * (1. - 0.75 * f * f);
                        format!("{},{}", show([x, 0.2 * thick, z]), neat(w))
                    })
                    .collect();
                s += &format!("  tube {bone} {} steps=1 sides=6\n", points.join(" "));
            }
        }
        s
    }
    /// An end wall around a doorway or a split. Solid parts, then the rest.
    /// The frame of a doorway ends at `far`. Two doorways share the wall, so
    /// each piece has a start and a length.
    fn underworld_end(
        &mut self,
        o: Hole,
        open: bool,
        [from, l, high]: [f64; 3],
        [back, out]: [f64; 2],
        far: f64,
    ) -> [String; 2] {
        let [wall, stone, bone] = ["Wall", "Stone", "Bone"].map(|r| self.mat(r));
        let (t, all) = (self.thick, self.end_length());
        let [first, last] = [from < 1e-3, from + l > all - 1e-3];
        let [a, b] = [
            if first { t - 0.02 } else { 0. },
            if last { l - t + 0.02 } else { l },
        ];
        let fine = self.q != Quality::Blockout;
        let gate = o;
        let mid = self.half[0] + t - from;
        // Half piers stand beside a doorway, never in it.
        let (r, up, _) = self.underworld_pier();
        let aisles: Vec<_> = [-self.aisle, self.aisle]
            .into_iter()
            .filter(|x| self.columns > 0 && (0. ..l).contains(&(mid + x)))
            .filter(|x| !open || (mid + x - o.mid).abs() > o.half + 1.2 * r)
            .collect();
        let mut body = self.wall(&wall, l, high, [back, t], open.then_some(gate), 0.);
        if fine {
            // Solid corners close the space that the shards fill.
            for (x, _) in [(0., first), (l - t, last)].iter().filter(|c| c.1) {
                body += &block(&wall, [*x, 0., 0.], [x + t, 0.5 * (back + t), high]);
            }
            let rim = 0.3 * (0.13 * gate.half).clamp(0.09, 0.5);
            let door = [gate.mid - gate.half - rim, gate.mid + gate.half + rim];
            for x in if open {
                vec![[a, door[0]], [door[1], b]]
            } else {
                vec![[a, b]]
            } {
                body += &self.underworld_ledge(x, high, back);
            }
            if self.roof == "vault" {
                // The core of the last rib in both corners.
                let [a, b] = [0.43 * out, 0.27 * out];
                for (x, _) in [(t - 0.02, first), (l - t - b, last)]
                    .iter()
                    .filter(|c| c.1)
                {
                    let far = [x + b + 0.02, back + 0.02, 2.3_f64.min(self.top)];
                    body += &block(&stone, [*x, -a, 0.], far);
                }
            }
            for x in &aisles {
                for p in &self.underworld_half(mid + x, back)[1..3] {
                    body += &rib(&stone, &bone, p);
                }
            }
        }
        let rim = (0.13 * o.half).clamp(0.09, 0.5);
        let mut s = String::new();
        if fine {
            let cut = Some((o, 0.5 * rim));
            // It ends inside the corners and below the top, so that nothing
            // shows outside.
            let span = [
                if first { 0.5 * t } else { 0. },
                if last { l - 0.5 * t } else { l },
            ];
            // The glow of a crack must not show in a doorway beside it.
            let cracks = if open && (o.mid - mid).abs() > 0.01 {
                outside::clear(&[0.22, 0.83], l, cut, self.bay)
            } else {
                vec![0.22, 0.83]
            };
            s += &self.underworld_face(span, high - 0.01, back, cut, &cracks);
            if !open {
                s += &self.underworld_fissure(o, back);
            }
            s += &self.underworld_mouth(o, rim, back, 2.4);
            let ends = [if first { a } else { 0. }, if last { b } else { l }];
            let piers: Vec<_> = aisles.iter().map(|x| mid + x).collect();
            s += &self.underworld_bones(o, open, rim, ends, (&piers, r), out);
        }
        if open {
            s += &self.frame(&bone, o, -0.016, 0.7 * rim, [back - 0.02, far]);
        }
        if fine && first && self.roof == "vault" {
            // The last rib covers the joint between the vault and the end.
            let n = self.q.pick(8, 20, 32);
            let sweep = |cut: &[[f64; 2]]| -> Vec<Vec<[f64; 3]>> {
                let mut rings: Vec<Vec<_>> = (0..=n)
                    .map(|i| {
                        let (s, c) = libm::sincos(PI * i as f64 / n as f64);
                        cut.iter()
                            .map(|[k, y]| {
                                let z = self.top + (self.rise + k) * s;
                                [mid - (self.half[0] + k) * c, *y, z]
                            })
                            .collect()
                    })
                    .collect();
                // Down to the floor in both corners.
                let down = |ring: &[[f64; 3]]| ring.iter().map(|p| [p[0], p[1], 0.]).collect();
                rings.insert(0, down(&rings[0]));
                rings.push(down(&rings[n + 1]));
                rings
            };
            let (a, b) = (0.45 * out, 0.3 * out);
            s += &loft(
                &stone,
                &sweep(&[[0.3, back], [0.3, -a], [-b, -a], [-1.6 * b, back]]),
            );
            let edge = [
                [0.03, 0.],
                [-0.15, -1.3],
                [-0.7, -1.2],
                [-1.15, -0.9],
                [-0.9, -0.5],
            ];
            s += &loft(&bone, &sweep(&edge.map(|[k, y]| [k * b, y * a])));
        }
        if fine {
            for x in aisles {
                // Half a pier on the wall carries the last claw.
                let parts = self.underworld_half(mid + x, back);
                let line = &parts[3];
                s += &rib(&stone, &bone, &parts[0]);
                s += &rib(&stone, &bone, line);
                s += &self.underworld_barbs(line, 0.8 * r, 2.3, 16.);
                s += &self.underworld_arch(r, up, [mid + x, -1.]);
            }
        }
        [body, s]
    }

    /// Half a pier on an end wall: its toe, two solid pieces and the rest.
    fn underworld_half(&self, x: f64, back: f64) -> Vec<Vec<Section>> {
        let (r, up, _) = self.underworld_pier();
        let k = r.min(0.2 * up);
        let line = [
            (0., 1.5, 1.2),
            (0.2 * k, 1.3, 1.1),
            (0.7 * k, 1., 0.95),
            (0.6 * up, 0.8, 0.8),
            (up + 0.02, 1.3, 1.),
        ]
        .map(|(z, p, w)| {
            let foot = [x, back + 0.02, z];
            [foot, [0.62 * w * r, 0., 0.], [0., -p * r - back, 0.]]
        });
        pieces(&line, &[toe(k), 0.7 * k, self.underworld_reach()])
    }

    /// Broken slabs whose joints glow along two wandering lines.
    fn underworld_floor(&mut self) {
        let [floor, stone, ember, core] = ["Floor", "Stone", "Ember", "Core"].map(|r| self.mat(r));
        let ([width, _, _], bay) = (self.size, self.bay);
        let size = (width / 9.).clamp(0.6, 3.);
        let nx = ((width / size).round() as usize).clamp(4, 16);
        let ny = ((bay / size).round() as usize).clamp(1, 5);
        let [dx, dy] = [width / nx as f64, bay / ny as f64];
        // Both ends of a bay share one line, so that all bays fit together.
        let mut loose = |_| [0.16 * dx, 0.16 * dy].map(|d| d * self.rng.between(-1., 1.));
        let seam: Vec<[f64; 2]> = (0..=2 * nx).map(&mut loose).collect();
        let glow = [nx / 4, nx - nx / 4 - 1];
        let joint = (0.006 * size).clamp(0.004, 0.014);
        let hot = (0.02 * size).clamp(0.014, 0.05);
        for part in ["Paving", "Flags"] {
            // Corners at even places, and a bend in the middle of each edge.
            let mut grid = vec![vec![[0.; 2]; 2 * nx + 1]; 2 * ny + 1];
            for (j, row) in grid.iter_mut().enumerate() {
                for (i, p) in row.iter_mut().enumerate() {
                    let edge = j == 0 || j == 2 * ny;
                    let d = [0.16 * dx, 0.16 * dy].map(|d| d * self.rng.between(-1., 1.));
                    *p = if edge { seam[i] } else { d };
                    if i == 0 || i == 2 * nx {
                        p[0] = 0.;
                    }
                }
            }
            let bend = grid.clone();
            for j in 0..=2 * ny {
                for i in 0..=2 * nx {
                    let [u, v] = [i % 2, j % 2];
                    if u + v > 0 {
                        let (a, b) = (bend[j - v][i - u], bend[j + v][i + u]);
                        grid[j][i] = [0, 1].map(|k| 0.5 * (a[k] + b[k]) + 0.35 * bend[j][i][k]);
                    }
                    let at = &mut grid[j][i];
                    at[0] += 0.5 * i as f64 * dx - 0.5 * width;
                    at[1] += 0.5 * j as f64 * dy;
                }
            }
            // Half the gap at the left edge of a slab, and where it is split.
            let mut left = vec![vec![joint; nx + 1]; ny];
            let mut split = vec![vec![None; nx]; ny];
            for g in glow {
                let mut away = false;
                for j in 0..ny {
                    let wide = hot * self.rng.between(0.6, 1.3);
                    // Every bay ends in the column of the next one.
                    let turn = if j + 1 == ny {
                        away
                    } else {
                        self.rng.unit() < 0.6
                    };
                    if turn && ny > 1 {
                        split[j][g] = Some((if away { 2 } else { 0 }, wide));
                        away = !away;
                        continue;
                    }
                    let i = g + usize::from(away);
                    left[j][i] = wide;
                    if self.rng.unit() < 0.4 {
                        // A thin branch into the next slab.
                        split[j][i] = Some((0, 0.4 * hot));
                    }
                }
            }
            for part in split.iter_mut().flatten() {
                if part.is_none() && self.rng.unit() < 0.45 {
                    *part = Some(((self.rng.unit() * 4.) as usize, joint));
                }
            }
            let mut s = String::new();
            for j in 0..ny {
                for i in 0..nx {
                    let (a, b) = (2 * i, 2 * j);
                    let round = [
                        [0, 0],
                        [0, 1],
                        [0, 2],
                        [1, 2],
                        [2, 2],
                        [2, 1],
                        [2, 0],
                        [1, 0],
                    ];
                    let p = round.map(|[v, u]| grid[b + v][a + u]);
                    let g = [joint, left[j][i + 1], joint, left[j][i]];
                    let g: Vec<_> = (0..8).map(|k| g[k / 2]).collect();
                    // Faces of a slab start at a corner that sees all the others.
                    let turned = |k: usize| (k + 1) % 8;
                    let mut pieces = vec![(
                        (0..8).map(|k| p[turned(k)]).collect::<Vec<_>>(),
                        (0..8).map(|k| g[turned(k)]).collect::<Vec<_>>(),
                    )];
                    let c = grid[b + 1][a + 1];
                    if let Some((k, gap)) = split[j][i] {
                        let half = |k: usize| {
                            let mut q = vec![c];
                            let mut h = vec![gap];
                            q.extend((0..5).map(|m| p[(k + m) % 8]));
                            h.extend((0..4).map(|m| g[(k + m) % 8]));
                            h.push(gap);
                            (q, h)
                        };
                        pieces = vec![half(k), half(k + 4)];
                    }
                    for (p, g) in pieces {
                        let mat = if self.rng.unit() < 0.7 {
                            &floor
                        } else {
                            &stone
                        };
                        let z = -0.006 * self.rng.unit();
                        s += &flag(mat, &p, &g, z, 0.5 * joint + 0.003);
                    }
                    let mut strip = |p: &[[f64; 2]], gap: f64| {
                        if gap <= joint {
                            return;
                        }
                        for q in p.windows(2) {
                            let [u, v] = unit([q[1][0] - q[0][0], q[1][1] - q[0][1]]);
                            for (mat, w, z) in [
                                (&ember, 1.4 * gap + 0.01, -0.0115),
                                (&core, 0.42 * gap, -0.007),
                            ] {
                                let [u, v] = [u, v].map(|x| x * w);
                                let out = [
                                    [q[0][0] - v, q[0][1] + u],
                                    [q[0][0] - u, q[0][1] - v],
                                    [q[0][0] + v, q[0][1] - u],
                                    [q[1][0] + v, q[1][1] - u],
                                    [q[1][0] + u, q[1][1] + v],
                                    [q[1][0] - v, q[1][1] + u],
                                ];
                                let ring = |z: f64| out.iter().map(|[x, y]| [*x, *y, z]).collect();
                                s += &loft(mat, &[ring(-0.04), ring(z)]);
                            }
                        }
                    };
                    strip(&[p[6], p[7], p[0]], left[j][i]);
                    if let Some((k, gap)) = split[j][i] {
                        strip(&[p[k], c, p[k + 4]], gap);
                    }
                }
            }
            self.model(part, false, &s);
        }
        let (n, y) = (self.bays, -self.half[1]);
        self.text += &self.site.row("Paving", n.div_ceil(2), 0., y, 2. * bay, 0.);
        if n > 1 {
            self.text += &self.site.row("Flags", n / 2, 0., y + bay, 2. * bay, 0.);
        }
    }

    /// Radius of a pier, the lower edge of its beam and the depth of that beam.
    fn underworld_pier(&self) -> (f64, f64, f64) {
        let crown = self.crown(0.);
        let r = (0.052 * crown)
            .min(0.13 * self.bay)
            .clamp(0.12, 0.045 * self.size[0].max(8.));
        let lie = (0.05 * crown).min(crown - 2.05).max(0.06);
        (r, crown - lie, lie)
    }
    /// Piers have close boxes up to this height.
    fn underworld_reach(&self) -> f64 {
        let (r, up, _) = self.underworld_pier();
        2.3_f64.max(1.6 * r.min(0.2 * up)).min(0.6 * up)
    }
    /// Bundles of twisted ribs. Their claws meet between the piers.
    fn underworld_piers(&mut self) {
        let [stone, bone, iron, flame] = ["Stone", "Bone", "Iron", "Flame"].map(|r| self.mat(r));
        let (bay, width) = (self.bay, self.size[0]);
        let fine = self.q != Quality::Blockout;
        let crown = self.crown(0.);
        let (r, up, lie) = self.underworld_pier();
        // The core stands inside the ribs.
        let ring = |z: f64, q: f64| -> Vec<[f64; 3]> {
            (0..6)
                .map(|i| {
                    let (b, a) = libm::sincos(TAU * i as f64 / 6.);
                    [a * q * r, b * q * r, z]
                })
                .collect()
        };
        let foot = r.min(0.2 * up);
        let stop = self.underworld_reach();
        let mut s = loft(
            &stone,
            &[ring(0., 0.72), ring(1.4 * foot, 0.66), ring(stop, 0.62)],
        );
        s += &loft(
            &stone,
            &[ring(stop, 0.62), ring(0.9 * up, 0.72), ring(up + 0.02, 1.1)],
        );
        let n = self.q.pick(3, 9, 16);
        // Thin toes and the upper ribs are no obstacle, the shafts are.
        let toe = toe(foot);
        let mut free = String::new();
        let mut spikes = String::new();
        for k in 0..6 {
            let line: Vec<_> = [0., 0.2 * foot, 0.6 * foot]
                .into_iter()
                .chain((0..=n).map(|i| 1.2 * foot + i as f64 / n as f64 * (up + 0.02 - 1.2 * foot)))
                .map(|z| {
                    let low = if fine {
                        (1. - z / (0.6 * foot)).max(0.)
                    } else {
                        0.
                    };
                    let top = (2. * z / up - 1.).max(0.);
                    let q = 0.96 + 0.6 * low * low + 0.53 * top * top * top;
                    let turn = TAU * k as f64 / 6. + 1.1 * z / up;
                    let (b, a) = libm::sincos(turn);
                    let w = 0.36 * (0.92 - 0.1 * z / up - 0.35 * low) * r;
                    let p = 0.4 * r;
                    [
                        [a * p, b * p, z],
                        [-b * w, a * w, 0.],
                        [a * (q * r - p), b * (q * r - p), 0.],
                    ]
                })
                .collect();
            if fine {
                let parts = pieces(&line, &[toe, stop]);
                // The narrow keel would only make the box larger.
                let [shaft, keel] = rib_parts(&stone, &bone, &parts[1]);
                s += &shaft;
                free += &keel;
                free += &rib(&stone, &bone, &parts[0]);
                free += &rib(&stone, &bone, &parts[2]);
                spikes += &self.underworld_barbs(&line, 0.8 * r, 2.3, 16.);
            } else {
                s += &rib(&stone, &bone, &line);
            }
        }
        self.model("Column", true, &s);
        for x in [-self.aisle, self.aisle] {
            self.lines("Column", x, 0.);
        }
        // A slim beam follows the folds of the roof.
        let w = 0.55 * r;
        let swell = if self.roof == "vault" {
            self.underworld_swell() * (crown - self.top) / self.rise
        } else {
            0.
        };
        let ring = |y: f64, z: f64| {
            vec![
                [-w, y, up + 0.3 * lie],
                [0., y, up],
                [w, y, up + 0.3 * lie],
                [w, y, z],
                [-w, y, z],
            ]
        };
        let z = crown + if self.roof == "vault" { 0.12 } else { -0.004 };
        let body = loft(
            &stone,
            &[ring(0., z), ring(0.5 * bay, z + swell), ring(bay, z)],
        );
        self.model("Beam", true, &body);
        for x in [-self.aisle, self.aisle] {
            self.bays("Beam", x, 0.);
        }
        if !fine {
            return;
        }
        let mut s = free + &spikes;
        for way in [-1., 1.] {
            s += &self.underworld_arch(r, up, [0., way]);
        }
        // An arm towards the nave carries a cage with a cold flame.
        let reach = (0.075 * width).min(0.2 * crown).min(0.45 * bay);
        let [a, b] = [[0.5 * r, 0.56 * up], [0.5 * r + reach, 0.8 * up]];
        let m = self.q.pick(3, 8, 12);
        let line: Vec<_> = (0..=m)
            .map(|i| {
                let f = i as f64 / m as f64;
                let (s, c) = libm::sincos(FRAC_PI_2 * f);
                let k = 1. - 0.9 * f;
                let p = [a[0] + (b[0] - a[0]) * (1. - c), a[1] + (b[1] - a[1]) * s];
                [
                    [p[0] - 0.3 * r * c * k, 0., p[1] + 0.3 * r * s * k],
                    [0., 0.3 * r * k, 0.],
                    [0.6 * r * c * k, 0., -0.6 * r * s * k],
                ]
            })
            .collect();
        s += &rib(&stone, &bone, &line);
        let tall = (0.13 * crown).min(0.3 * reach + 0.5);
        let x = b[0] - 0.12 * reach;
        let head = 0.62 * up;
        if head - tall > 2.1 {
            let q = 0.24 * tall;
            s += &chain(&iron, [x, 0.], [head, 0.8 * up], 0.1 * q + 0.012);
            for (z, w) in [(head - 0.12 * tall, 0.55), (head - 0.8 * tall, 1.)] {
                s += &format!(
                    "  hoop {iron} {} {} {} sides=12\n",
                    show([x, 0., z]),
                    neat(w * q),
                    neat(0.09 * q)
                );
            }
            for i in 0..6 {
                let (b, a) = libm::sincos(TAU * i as f64 / 6.);
                let at = |w: f64, z: f64| {
                    format!(
                        "{},{}",
                        show([x + a * w * q, b * w * q, head - z * tall]),
                        neat(0.06 * q)
                    )
                };
                s += &format!(
                    "  tube {iron} {} {} {} {} steps=1 sides=4\n",
                    at(0.08, 0.),
                    at(0.55, 0.12),
                    at(1., 0.8),
                    at(0.05, 1.1)
                );
            }
            s += &underworld_flame(&flame, [x, 0., head - 0.78 * tall], 0.42 * q, 10);
        }
        self.model("Arch", false, &s);
        self.lines("Arch", -self.aisle, 0.);
        self.lines("Arch", self.aisle, 180.);
    }
    /// Half of a claw arch from a pier or an end wall to the middle of a bay.
    fn underworld_arch(&mut self, r: f64, up: f64, [x, way]: [f64; 2]) -> String {
        let [stone, bone] = ["Stone", "Bone"].map(|r| self.mat(r));
        let bay = self.bay;
        let n = self.q.pick(4, 10, 16);
        let half = 0.5 * bay - 0.55 * r;
        let line: Vec<Section> = if self.arch == "flat" {
            // Two brackets below a level beam.
            (0..=n)
                .map(|i| {
                    let f = i as f64 / n as f64;
                    let near = (1. - f) * (1. - f);
                    let k = r * (0.5 + 2. * near * near);
                    [
                        [x, way * (0.5 * bay - (1. - f) * half), up + 0.03],
                        [r * (0.45 - 0.2 * f), 0., 0.],
                        [0., 0., -k],
                    ]
                })
                .collect()
        } else {
            let (rise, point) = if self.arch == "round" {
                (half.min(0.42 * up), 0.)
            } else {
                ((1.75 * half).min(0.52 * up), 0.9)
            };
            // It begins above the heads of people, also in a low hall.
            let rise = rise.min((up - 0.35 * r - 2.).max(0.12 * up));
            let o = Hole {
                mid: 0.5 * bay,
                half,
                sill: 0.,
                spring: up - 0.35 * r - rise,
                rise,
                point,
            };
            let curve = o.curve(2 * n, 0.);
            let m = curve.len() / 2;
            (0..=m)
                .map(|i| {
                    let f = i as f64 / m as f64;
                    let (a, b) = (curve[i.max(1) - 1], curve[i + 1]);
                    let [u, v] = unit([b[0] - a[0], b[1] - a[1]]);
                    let k = r * (0.95 - 0.65 * f);
                    let [y, z] = curve[i];
                    [
                        [x, way * (y - 0.6 * k * v), z + 0.6 * k * u],
                        [0.5 * k, 0., 0.],
                        [0., way * k * v, -k * u],
                    ]
                })
                .collect()
        };
        rib(&stone, &bone, &line) + &self.underworld_barbs(&line, 0.75 * r, 2.3, 10.)
    }
    /// Flat strips of a vault from wall to wall.
    fn underworld_folds(&self) -> usize {
        self.q.pick(8, 14, 20)
    }
    /// The skin of a vault rises this much between two ribs.
    fn underworld_swell(&self) -> f64 {
        (0.045 * self.size[0])
            .min(0.18 * self.bay)
            .min(0.25 * self.rise)
            .min(1.2)
    }
    /// A barrel whose skin rises between the ribs, with a spine at the ridge.
    fn underworld_vault(&mut self, out: f64) {
        let shell = self.mat("Thorn");
        let n = self.underworld_folds();
        let (half, spring, rise) = (self.half[0], self.top, self.rise);
        let t = self.thick.min(0.6);
        let swell = self.underworld_swell();
        let at = |i: usize, k: f64, [y, b]: [f64; 2]| {
            let (s, c) = libm::sincos(PI * i as f64 / n as f64);
            [-(half + k) * c, y, spring + (rise + b + k) * s]
        };
        let mut s = String::new();
        for i in 0..n {
            let ring = |y| vec![at(i, 0., y), at(i, t, y), at(i + 1, t, y), at(i + 1, 0., y)];
            let folds = [[0., 0.], [0.5 * self.bay, swell], [self.bay, 0.]];
            s += &loft(&shell, &folds.map(ring));
        }
        self.model("Roof", true, &s);
        self.bays("Roof", 0., 0.);
        let h = self.size[2];
        self.underworld_spine([h, h + swell], out);
    }
    /// Thin ribs from the corners of a bay to the middle of its ridge.
    fn underworld_fingers(&self, out: f64) -> String {
        if self.q == Quality::Blockout {
            return String::new();
        }
        let [stone, bone] = ["Stone", "Bone"].map(|r| self.mat(r));
        let n = self.q.pick(4, 9, 16);
        let mut s = String::new();
        for (side, y) in [(-1., 0.), (1., 0.), (-1., self.bay), (1., self.bay)] {
            // A place `k` below the skin, on a line that runs along with it.
            let skin = |f: f64, k: f64| -> [f64; 3] {
                let y = y + f * (0.5 * self.bay - y);
                if self.roof == "beams" {
                    let z = self.top - 0.6 * (self.top - self.size[2]) * (1. - f);
                    return [side * self.half[0] * (1. - f), y, z - k];
                }
                let (b, a) = libm::sincos(FRAC_PI_2 * f);
                let rise = self.rise + f * self.underworld_swell();
                [side * (self.half[0] - k) * a, y, self.top + (rise - k) * b]
            };
            let line: Vec<Section> = (0..=n)
                .map(|i| {
                    let f = i as f64 / n as f64;
                    let k = out * (0.42 - 0.12 * f);
                    let p = skin(f, -0.08);
                    let keel = go(skin(f, k), -1., p);
                    let way = go(skin(f + 0.01, -0.08), -1., p);
                    let across: [f64; 3] = std::array::from_fn(|i| {
                        let (m, n) = ((i + 1) % 3, (i + 2) % 3);
                        way[m] * keel[n] - way[n] * keel[m]
                    });
                    [p, across.map(|x| 0.36 * k / norm(across) * x), keel]
                })
                .collect();
            s += &rib(&stone, &bone, &line);
        }
        s
    }
    /// Vertebrae along the ridge. `z` is the ceiling at the ribs and between.
    fn underworld_spine(&mut self, z: [f64; 2], out: f64) {
        let [stone, bone, thorn_mat] = ["Stone", "Bone", "Thorn"].map(|r| self.mat(r));
        let bay = self.bay;
        let n = (bay / (1.5 * out)).round().clamp(2., 14.) as usize;
        let step = bay / n as f64;
        let low = self.size[2];
        let ring = |y: f64, w: f64, deep: f64| {
            let f = 1. - (2. * y / bay - 1.).abs();
            let roof = z[0] + f * (z[1] - z[0]) + 0.05;
            let keel = low - deep * out;
            vec![
                [-0.6 * w * out, y, roof],
                [-w * out, y, 0.55 * keel + 0.45 * low.max(keel + 0.1 * out)],
                [0., y, keel],
                [w * out, y, 0.55 * keel + 0.45 * low.max(keel + 0.1 * out)],
                [0.6 * w * out, y, roof],
            ]
        };
        let mut rings = vec![];
        for i in 0..n {
            let y = i as f64 * step;
            rings.extend([
                ring(y, 0.3, 0.3),
                ring(y + 0.22 * step, 0.34, 0.32),
                ring(y + 0.34 * step, 0.62, 0.62),
                ring(y + 0.66 * step, 0.62, 0.62),
                ring(y + 0.78 * step, 0.34, 0.32),
            ]);
        }
        rings.push(ring(bay, 0.3, 0.3));
        let mut s = loft(&stone, &rings);
        if self.q != Quality::Blockout {
            for i in 0..n {
                let y = (i as f64 + 0.5) * step;
                let at = [0., y, low - 0.45 * out];
                s += &thorn(
                    &bone,
                    at,
                    [0., y + 0.3 * out, low - 1.5 * out],
                    [0., -0.08 * out, 0.],
                    0.2 * out,
                );
                for side in [-1., 1.] {
                    s += &thorn(
                        &thorn_mat,
                        [side * 0.4 * out, y, low - 0.3 * out],
                        [side * 1.7 * out, y + 0.2 * out, low - 0.6 * out],
                        [0., 0., 0.12 * out],
                        0.17 * out,
                    );
                }
            }
        }
        if self.roof != "flat" {
            s += &self.underworld_fingers(out);
        }
        self.model("Spine", false, &s);
        self.bays("Spine", 0., 0.);
    }

    /// Without a roof a row of spikes stands on the walls.
    fn underworld_crest(&mut self) {
        let [stone, thorn_mat] = ["Stone", "Thorn"].map(|r| self.mat(r));
        let (h, t) = (self.size[2], self.thick);
        let tall = (0.03 * h).clamp(0.08, 0.5);
        let long = (0.13 * h).clamp(0.3, 2.4);
        for (part, l, lift) in [
            ("Crest", self.bay, 0.),
            ("Rampart", self.end_length(), 0.004),
        ] {
            let mut s = block(
                &stone,
                [-lift, -0.05 - lift, h],
                [l + lift, t + 0.05 + lift, h + tall + lift],
            );
            if self.q != Quality::Blockout {
                let n = (l / (0.62 * long)).round().clamp(2., 60.) as usize;
                for i in 0..n {
                    let x = (i as f64 + 0.5) * l / n as f64;
                    let k = long * if i % 2 == 0 { 1. } else { 0.6 } * self.rng.between(0.85, 1.15);
                    s += &thorn(
                        &thorn_mat,
                        [x, 0.45 * t, h + 0.5 * tall],
                        [x, 0.45 * t + 0.16 * k, h + tall + k],
                        [0., -0.05 * k, 0.],
                        0.14 * k,
                    );
                }
            }
            self.model(part, false, &s);
        }
        self.sides("Crest");
        self.end("Rampart", true);
        self.end("Rampart", false);
    }

    /// A seat of black spikes on low steps before the end wall.
    fn underworld_throne(&mut self) {
        let [floor, stone, bone, thorn_mat, iron, flame] =
            ["Floor", "Stone", "Bone", "Thorn", "Iron", "Flame"].map(|r| self.mat(r));
        let [width, depth, height] = self.size;
        let fine = self.q != Quality::Blockout;
        let deep = (0.1 * depth).clamp(1.2, 6.);
        let wide = 0.17 * width;
        let y = self.half[1];
        let mut s = String::new();
        // Steps this low carry a walking figure without a ramp.
        for i in 0..4 {
            let k = (3 - i) as f64 * (0.1 * deep).clamp(0.16, 0.45);
            let z = 0.08 * i as f64;
            let mat = if i % 2 == 0 { &stone } else { &floor };
            // Blocks in place of a slanted corner, so that boxes fit them.
            let a = wide + k;
            for (p, q, b) in [
                (-1., -0.8, 0.34),
                (-0.8, -0.55, 0.15),
                (-0.55, 0.55, 0.),
                (0.55, 0.8, 0.15),
                (0.8, 1., 0.34),
            ] {
                let ring = |g: f64, z: f64| {
                    let [p, q, b] = [p * a + g, q * a - g, y - deep - k + b * deep + g];
                    vec![[p, y - 0.06, z], [p, b, z], [q, b, z], [q, y - 0.06, z]]
                };
                s += &loft(
                    mat,
                    &[
                        ring(0., z - 0.03),
                        ring(0., z + 0.065),
                        ring(0.015, z + 0.08),
                    ],
                );
            }
        }
        let k = (0.07 * width).clamp(0.62, 1.8).min(0.17 * height);
        let y = y - 0.42 * deep;
        let z = 0.32;
        let slab = |mat: &str, x: f64, w: f64, y: [f64; 2], z: [f64; 2]| {
            block(mat, [x - w, y[0], z[0]], [x + w, y[1], z[1]])
        };
        let [front, rear] = [y - 0.46 * k, y + 0.42 * k];
        // The seat grows out of a narrow foot.
        let rings = [(0., 0.5, 0.), (0.16, 0.4, 0.1), (0.42, 0.52, -0.02)].map(|(h, w, inner)| {
            let [a, b, z] = [front + inner * k, rear, z - 0.01 + h * k];
            let w = w * k;
            vec![
                [-w, b, z],
                [-w, a + 0.14 * k, z],
                [-0.5 * w, a, z],
                [0.5 * w, a, z],
                [w, a + 0.14 * k, z],
                [w, b, z],
            ]
        });
        s += &loft(&thorn_mat, &rings);
        s += &slab(
            &stone,
            0.,
            0.42 * k,
            [front - 0.05 * k, rear],
            [z + 0.4 * k, z + 0.5 * k],
        );
        for side in [-1., 1.] {
            let x = side * 0.52 * k;
            s += &slab(
                &thorn_mat,
                x,
                0.08 * k,
                [front + 0.12 * k, rear],
                [z + 0.36 * k, z + 0.76 * k],
            );
            if fine {
                s += &thorn(
                    &bone,
                    [x, front + 0.2 * k, z + 0.72 * k],
                    [x, front - 0.28 * k, z + 0.86 * k],
                    [0., 0., 0.12 * k],
                    0.1 * k,
                );
            }
        }
        // Blades in a fan form the back.
        for i in -3..=3 {
            let f = f64::from(i) / 3.;
            let tall = k * (3.1 - 1.7 * f.abs().sqrt()) * if i % 2 == 0 { 1. } else { 0.86 };
            let line: Vec<_> = [
                (0., 0.13, 0.),
                (0.3, 0.17, 0.02),
                (0.65, 0.12, 0.09),
                (1., 0.012, 0.24),
            ]
            .into_iter()
            .map(|(h, w, lean)| {
                let x = k * f * (0.42 + 0.62 * h);
                [
                    [x, rear + (0.16 + lean) * k, z + h * tall],
                    [w * k, 0., -0.5 * f * w * k],
                    [0., -(0.06 + 0.9 * w) * k, 0.],
                ]
            })
            .collect();
            s += &rib(&thorn_mat, &bone, &line);
        }
        // Two stands with cold flames beside the seat.
        let sides = self.q.pick(6, 8, 12);
        for side in [-1., 1.].into_iter().filter(|_| fine) {
            let at = [side * 0.8 * wide, y - 0.1 * deep];
            let q = 0.3 * k;
            for i in 0..3 {
                let (b, a) = libm::sincos(TAU * (i as f64 + 0.25) / 3.);
                let p = |w: f64, h: f64| [at[0] + a * w * q, at[1] + b * w * q, z + h * q];
                s += &thorn(
                    &iron,
                    p(0.8, -0.03),
                    p(0.9, 5.6),
                    [-0.75 * a * q, -0.75 * b * q, 0.],
                    0.17 * q,
                );
            }
            s += &cylinder(
                &iron,
                [at[0], at[1], z + 3.9 * q],
                0.5 * q,
                0.16 * q,
                sides,
                "",
            );
            s += &underworld_flame(&flame, [at[0], at[1], z + 3.95 * q], 0.42 * q, sides);
        }
        self.model("Dais", true, &s);
        self.text += &self.site.put("Dais", 0., 0., 0.);
    }

    /// Claws around a cold flame, above a hanging spike.
    fn underworld_lamp(&self) -> String {
        let [iron, flame, thorn_mat] = ["Iron", "Flame", "Thorn"].map(|r| self.mat(r));
        let [width, _, h] = self.size;
        let r = (0.055 * width).min(0.13 * h).clamp(0.2, 1.8);
        let z = self.lamp();
        let n = self.q.pick(4, 8, 10);
        let mut s = format!(
            "  hoop {iron} {} {} {} sides={}\n",
            show([0., 0., z + 0.12 * r]),
            neat(0.62 * r),
            neat(0.045 * r),
            self.q.pick(12, 24, 40)
        );
        for i in 0..n {
            let (b, a) = libm::sincos(TAU * i as f64 / n as f64);
            let at = |q: f64, z: f64| [a * q * r, b * q * r, z];
            s += &thorn(
                &thorn_mat,
                at(0.1, z - 0.12 * r),
                at(1.02, z + 0.62 * r),
                at(0.18, -0.2 * r),
                0.055 * r,
            );
            s += &thorn(
                &thorn_mat,
                at(0.6, z + 0.12 * r),
                at(1.1, z - 0.12 * r),
                [0.; 3],
                0.05 * r,
            );
            s += &underworld_flame(&flame, at(0.62, z + 0.18 * r), 0.075 * r, 8);
            if i % 2 == 0 {
                s += &beam(
                    &iron,
                    at(0.62, z + 0.12 * r),
                    [0., 0., z + 1.7 * r],
                    0.03 * r,
                    0.03 * r,
                );
            }
        }
        s += &thorn(
            &thorn_mat,
            [0., 0., z + 0.1 * r],
            [0., 0., z - (0.45 * r).min(0.3 * (z - 1.7))],
            [0.; 3],
            0.2 * r,
        );
        s + &chain(
            &iron,
            [0.; 2],
            [z + 1.62 * r, self.ceiling + 0.02],
            0.07 * r + 0.01,
        )
    }
}
fn underworld_flame(mat: &str, at: [f64; 3], r: f64, sides: usize) -> String {
    let line = [
        [0.05, 0.],
        [0.7, 0.35],
        [0.9, 0.9],
        [0.6, 1.7],
        [0.24, 2.6],
        [0.03, 3.4],
    ];
    lathe(mat, at, &line.map(|p| p.map(|v| v * r)), sides)
}
