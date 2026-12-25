//! A hall cut into a mountain: broad chamfered piers below stepped capitals,
//! corbelled openings, a ceiling that rises in steps, bronze bands and embers.
use super::*;
pub(super) mod outside;

pub(super) const STYLE: Style = Style {
    name: "dwarven",
    prefix: "ThDwarven",
    arch: "flat",
    roof: "beams",
    windows: "none",
    bay: 0.36,
    columns: 10.,
    thick: [0.08, 0.8, 3.],
    lamp: ("ffcf9e", 1.95),
    materials: r#"mat ThDwarvenWall 626d79 detail=hewn edges=.35 dirt=.35 streaks=.3 smooth=20
mat ThDwarvenStone 4b5663 detail=hewn edges=.45 dirt=.3 streaks=.3 smooth=20
mat ThDwarvenTrim 969b9c detail=hewn bump=.3 edges=.3 dirt=.35 streaks=.25 smooth=20
mat ThDwarvenFloor 434d59 detail=granite rough=.35 smooth=24
mat ThDwarvenBronze b9803f detail=metal metal=.75 age=.35 smooth=24
mat ThDwarvenIron 474c51 detail=metal metal=.55 rough=.52 rust=.3 edges=.3 smooth=24
mat ThDwarvenEmber b0521a detail=oxide frequency=7 contrast=.7 bump=.3 rough=.9 smooth=10 glow=.3,.075,.001
mat ThDwarvenFlame e8902c detail=oxide frequency=9 contrast=.5 bump=.2 rough=.8 smooth=10 glow=1.5,.52,.012"#,
    hooks: outside::HOOKS,
};

/// A square of half width `r` with cut corners, at height `z`.
fn octagon(r: f64, cut: f64, z: f64) -> Vec<[f64; 3]> {
    let k = r - cut;
    [
        [-k, -r],
        [k, -r],
        [r, -k],
        [r, k],
        [k, r],
        [-k, r],
        [-r, k],
        [-r, -k],
    ]
    .map(|[x, y]| [x, y, z])
    .to_vec()
}
/// Octagons of half width `r` at the heights `z`, all with the same corners.
fn shaft(mat: &str, cut: f64, levels: &[[f64; 2]]) -> String {
    let rings: Vec<_> = levels.iter().map(|[r, z]| octagon(*r, cut, *z)).collect();
    loft(mat, &rings)
}
/// A block between two corners with a chamfer on every edge.
pub(super) fn hewn(mat: &str, a: [f64; 3], b: [f64; 3], cut: f64) -> String {
    let least = (0..3).map(|i| b[i] - a[i]).fold(f64::MAX, f64::min);
    let c = cut.min(0.3 * least);
    if c < 0.004 {
        return block(mat, a, b);
    }
    let ring = |inset: f64, cut: f64, z: f64| -> Vec<[f64; 3]> {
        let [x, u] = [a[0] + inset, b[0] - inset];
        let [y, v] = [a[1] + inset, b[1] - inset];
        [
            [x + cut, y],
            [u - cut, y],
            [u, y + cut],
            [u, v - cut],
            [u - cut, v],
            [x + cut, v],
            [x, v - cut],
            [x, y + cut],
        ]
        .map(|[x, y]| [x, y, z])
        .to_vec()
    };
    loft(
        mat,
        &[
            ring(c, 0.4 * c, a[2]),
            ring(0., c, a[2] + c),
            ring(0., c, b[2] - c),
            ring(c, 0.4 * c, b[2]),
        ],
    )
}
/// A convex stone in X and Z with a chamfer around its front, towards -Y.
pub(super) fn facet(mat: &str, outline: &[[f64; 2]], [front, back]: [f64; 2], cut: f64) -> String {
    let n = outline.len();
    let next = |i: usize| outline[(i + 1) % n];
    let turn: f64 = (0..n)
        .map(|i| outline[i][0] * next(i)[1] - next(i)[0] * outline[i][1])
        .sum();
    let normal = |i: usize| {
        let ([x, z], [u, w]) = (outline[i], next(i));
        let l = ((u - x) * (u - x) + (w - z) * (w - z)).sqrt() * turn.signum();
        [(w - z) / l, (x - u) / l]
    };
    // The chamfer ends well before the shortest edge would vanish, which
    // happens early beside a sharp corner.
    let sharp = |i: usize| {
        let (a, b) = (normal((i + n - 1) % n), normal(i % n));
        (a[0] * b[1] - a[1] * b[0]).abs() / (1. + a[0] * b[0] + a[1] * b[1])
    };
    let least = (0..n)
        .map(|i| {
            let ([x, z], [u, w]) = (outline[i], next(i));
            ((u - x) * (u - x) + (w - z) * (w - z)).sqrt() / (sharp(i) + sharp(i + 1))
        })
        .fold(2. * (back - front), f64::min);
    let cut = cut.min(0.45 * least);
    let inner: Vec<_> = (0..n)
        .map(|i| {
            let (a, b) = (normal((i + n - 1) % n), normal(i));
            let k = cut / (1. + a[0] * b[0] + a[1] * b[1]);
            [0, 1].map(|j| outline[i][j] - k * (a[j] + b[j]))
        })
        .collect();
    let ring = |line: &[[f64; 2]], y: f64| line.iter().map(|[x, z]| [*x, y, *z]).collect();
    let rings = [
        ring(&inner, front),
        ring(outline, front + cut),
        ring(outline, back),
    ];
    loft(mat, &rings)
}
/// Two stones that meet at `z` and form an angle, which opens upwards with a
/// positive slope and downwards with a negative one.
fn chevron(mat: &str, [x, z]: [f64; 2], a: f64, [slope, w]: [f64; 2], y: [f64; 2]) -> String {
    [-a, a]
        .map(|a| {
            let [u, v] = [x + a, z + slope * a.abs()];
            let line = [[x, z], [u, v], [u, v + w], [x, z + w]];
            facet(mat, &line, y, 0.2 * w.min(y[1] - y[0]))
        })
        .concat()
}
/// The corners of a square that stands on one of them.
pub(super) fn lozenge([x, z]: [f64; 2], [a, h]: [f64; 2]) -> [[f64; 2]; 4] {
    [[x, z - h], [x + a, z], [x, z + h], [x - a, z]]
}
/// Four bars around such a square, `w` wide as a share of its size.
fn diamond(mat: &str, at: [f64; 2], a: [f64; 2], w: f64, y: [f64; 2]) -> String {
    let (p, q) = (lozenge(at, a), lozenge(at, a.map(|v| (1. - w) * v)));
    (0..4)
        .map(|i| {
            let k = (i + 1) % 4;
            facet(mat, &[p[i], p[k], q[k], q[i]], y, 0.15 * w * a[0].min(a[1]))
        })
        .collect()
}
/// The same opening, smaller by `d` on every side.
fn tighter(o: Hole, d: f64) -> Hole {
    Hole {
        half: o.half - d,
        sill: if o.sill > 0. { o.sill + d } else { 0. },
        spring: o.spring - d,
        ..o
    }
}
/// The first joint above `z` between courses of about this height.
fn joint([low, high]: [f64; 2], course: f64, z: f64) -> f64 {
    let step = (high - low) / ((high - low) / course).round().clamp(1., 60.);
    low + step * ((z - low) / step).ceil().max(1.)
}
/// The same shapes on another side of a pier.
fn turned(s: &str, yaw: f64) -> String {
    s.lines().map(|l| format!("{l} rot=0,0,{yaw}\n")).collect()
}
fn moved(s: &str, x: f64) -> String {
    let x = neat(x);
    s.lines().map(|l| format!("{l} at={x},0,0\n")).collect()
}
/// One ribbon that runs up and down `n` times between two heights.
pub(super) fn zigzag(
    mat: &str,
    [a, b]: [f64; 2],
    z: [f64; 2],
    n: usize,
    w: f64,
    y: [f64; 2],
) -> String {
    let rings: Vec<_> = (0..=2 * n)
        .map(|i| {
            let x = a + (b - a) * i as f64 / (2 * n) as f64;
            let z = z[i % 2];
            [[y[0], z - w], [y[0], z + w], [y[1], z + w], [y[1], z - w]]
                .map(|[y, z]| [x, y, z])
                .to_vec()
        })
        .collect();
    loft(mat, &rings)
}

/// A ceiling in steps: the lower edges, then where each one ends.
struct Steps {
    level: [f64; 4],
    /// Half widths from the walls to the middle.
    edge: [f64; 5],
    /// Depth of the ribs below it.
    rib: f64,
}

/// An end wall: length and height, then the top of the plinth of the side
/// walls and the lower edge of the frieze.
#[derive(Clone, Copy)]
struct Front {
    length: f64,
    height: f64,
    foot: f64,
    crest: f64,
}
/// Lines of a solid part and of its decoration, then the half width and the
/// height that the frieze has to leave free.
type Facade = ([String; 2], [f64; 2]);

impl Kit<'_> {
    pub(super) fn dwarven(&mut self) {
        let [width, _, height] = self.size;
        let (bay, t) = (self.bay, self.thick);
        let [wall, stone, trim, bronze, iron] =
            ["Wall", "Stone", "Trim", "Bronze", "Iron"].map(|r| self.mat(r));
        let fine = self.q != Quality::Blockout;
        // Ribs above the free height carry a ceiling that rises to the middle.
        let rib = (0.036 * width).clamp(0.14, 1.2).min(0.075 * height);
        let lift = (0.032 * width).min(0.05 * height).max(0.1);
        match self.roof {
            "beams" => {
                self.top = height + rib;
                self.ceiling = height + rib + 3. * lift;
            }
            "pitched" => {
                self.pitched(&wall, &trim, &wall, rib);
            }
            _ => {}
        }
        let top = self.top;
        let free = top.min(height);

        // Pier sizes come first, since the openings lie between them.
        let post = (0.085 * bay).min(0.05 * width).clamp(0.1, 0.9);
        let out = (0.03 * width).clamp(0.08, 0.8);

        let relief = if fine {
            (0.012 * height).clamp(0.03, 0.12)
        } else {
            0.
        };
        let unit = (0.1 * height).clamp(0.3, 1.5);
        let blocks = Courses {
            height: unit,
            length: 1.9 * unit,
            relief,
            bevel: 0.7 * relief,
            rough: 0.5,
        };
        let foot = (0.09 * free).clamp(0.24, 1.2);
        // The openings end below a frieze and a cornice.
        let crest = 0.86 * free;
        let room = bay - 2.6 * post;
        // Tall windows stay narrow and stand on a massive foot, so that the
        // side of the hall still reads as a wall.
        let mut hole = self.window(0.36 * room, 0.2, 0.76);
        if let Some(o) = hole.as_mut().filter(|_| self.windows == "tall") {
            o.sill = o.sill.max(0.35 * free);
        }
        let niche = (hole.is_none() && fine).then(|| {
            let wide = (0.7 * room).min(0.46 * free);
            let sill = 0.95 * foot;
            let high = (0.68 * free).min(sill + 4. * wide);
            Hole::new(self.arch, 0.5 * bay, wide, sill, high)
        });
        // Frames end just above a joint, so that no stone hangs into a corner.
        let rim = |o: Hole| (0.2 * o.half).clamp(0.06, 0.4);
        let snap = |mut o: Hole| {
            let off = 0.7 * rim(o);
            let z = joint([foot, top], unit, o.top() + off - 0.5 * unit) - off + 0.002;
            if fine && z < 0.8 * free && z - o.rise > o.sill + 0.1 {
                o.spring = z - o.rise;
            }
            o
        };
        let [hole, niche] = [hole, niche].map(|o| o.map(snap));
        self.light = hole;
        let deep = 0.6 * t;
        let mut body = self.wall(&wall, bay, top, [relief, t], hole, 0.);
        if let Some(o) = niche {
            body = self.wall(&wall, bay, top, [relief, deep], Some(o), 0.)
                + &block(&stone, [0., deep, 0.], [bay, t, top]);
        }
        if fine {
            // What people could walk into belongs to the solid wall.
            let open = hole.or(niche);
            let rim = open.map_or(0., rim);
            let cut = open.map(|o| (o, 0.7 * rim));
            let mut s = self.courses(&[&wall, &wall, &stone], bay, [foot, top], cut, &blocks);
            body += &hewn(
                &trim,
                [0., -0.12 * foot - 0.03, 0.],
                [bay, relief + 0.02, 0.9 * foot],
                0.12 * foot,
            );
            s += &self.dwarven_frieze([0., bay], crest, free + 0.004);
            if let Some(o) = open {
                let back = if hole.is_some() {
                    t - 0.02
                } else {
                    deep + 0.02
                };
                body += &self.dwarven_mouth(o, rim, [-0.5 * relief - 0.03, relief + 0.03], back);
                if hole.is_some() {
                    let bar = 0.07 * o.half + 0.02;
                    let rows = ((o.top() - o.sill) / (1.1 * o.half)).round().clamp(2., 8.);
                    let y = [0.7 * t, 0.7 * t + 1.4 * bar];
                    body += &self.bars(&iron, o, [3, rows as usize], bar, y);
                } else {
                    let [bed, coals] = self.dwarven_fire(o, 0., deep);
                    body += &bed;
                    s += &coals;
                }
                let room = o.sill - foot;
                if room > 0.25 * height {
                    // The wall below a high window carries the peaks instead.
                    let a = (0.3 * bay).min(0.6 * room);
                    let z = foot + 0.5 * (room + 0.75 * a);
                    body += &self.dwarven_peaks([o.mid, z], a, 0.1 * a, [-0.12 * out - 0.02, 0.1]);
                }
            }
            self.model("Stones", false, &s);
            self.sides("Stones");
        }
        self.model("Bay", true, &body);
        self.sides("Bay");
        if let Some(o) = hole.filter(|_| self.glass) {
            let body = self.pane(o, 0.85 * t);
            self.model("Glass", false, &body);
            self.sides("Glass");
        }

        // Half piers between the bays, with the capitals below the ribs.
        let head = if self.roof == "vault" { top } else { height };
        let step = (0.05 * head).min(1.1 * post);
        let mut s = String::new();
        let half = |w: f64, y: f64| ([-w * post, -y * out], [w * post, 0.1]);
        let c = 0.2 * post;
        for (mat, w, y, lo, hi) in [
            (&trim, 1.35, 1.25, 0., 0.7 * foot),
            (&stone, 1.18, 1.1, 0.7 * foot - 0.01, 1.7 * foot),
            (&stone, 1., 0.85, 1.7 * foot - c, head - 2.9 * step),
            (&trim, 1.14, 1., head - 3. * step, head - 2. * step),
            (&trim, 1.32, 1.3, head - 2.01 * step, head - step),
            (&trim, 1.52, 1.65, head - 1.01 * step, head),
        ] {
            let (a, b) = half(w, y);
            s += &hewn(mat, [a[0], a[1], lo], [b[0], b[1], hi], c);
        }
        if fine {
            for (z, k) in [(1.7 * foot - c, 1.06), (head - 3.6 * step, 1.05)] {
                let (a, b) = half(k, 0.95);
                let h = 0.24 * step;
                s += &hewn(&bronze, [a[0], a[1], z - h], [b[0], b[1], z + h], 0.2 * h);
            }
            // A raised slab on the shaft, with cut corners.
            let z = [1.7 * foot + 0.4 * step, head - 4.4 * step];
            let (a, k) = (0.62 * post, 0.3 * post);
            if z[1] - z[0] > 3. * k {
                let line = [
                    [k - a, z[0]],
                    [a - k, z[0]],
                    [a, z[0] + k],
                    [a, z[1] - k],
                    [a - k, z[1]],
                    [k - a, z[1]],
                    [-a, z[1] - k],
                    [-a, z[0] + k],
                ];
                s += &facet(&wall, &line, [-1.05 * out, 0.], 0.12 * out);
            }
        }
        self.model("Pier", true, &s);
        self.posts("Pier");

        self.dwarven_ends(&blocks, [foot, crest, free]);
        if fine && width >= 3. {
            self.dwarven_nooks([foot, crest], unit, post);
        }
        self.slab(&stone);

        let steps = {
            let x = if self.columns > 0 {
                self.aisle - 0.05 * width
            } else {
                0.78 * self.half[0]
            };
            let z = height + rib;
            Steps {
                level: [z, z + lift, z + 2. * lift, z + 3. * lift],
                edge: [self.half[0], x, 0.72 * x, 0.44 * x, 0.],
                rib,
            }
        };
        let r = self.dwarven_piers(rib);
        self.dwarven_floor(r);
        match self.roof {
            "beams" => self.dwarven_ceiling(&steps, post),
            "pitched" => self.dwarven_gables(rib, post),
            "vault" => {
                self.vault(&[&wall, &stone], &trim);
                self.dwarven_ribs(post);
            }
            "flat" => self.dwarven_lid(post),
            _ => self.dwarven_crest(),
        }
        let body = self.dwarven_bowl();
        self.fixtures(&body);
    }

    /// Lower side of the roof above a point `x` from the middle.
    fn dwarven_roof(&self, x: f64) -> f64 {
        if self.roof == "vault" {
            let k = (x / self.half[0]).clamp(0., 1.);
            self.top + self.rise * (1. - k * k).sqrt()
        } else {
            self.size[2]
        }
    }
    /// A zigzag between two bars below a cornice that steps into the room.
    fn dwarven_frieze(&self, [a, b]: [f64; 2], crest: f64, free: f64) -> String {
        let [stone, trim, bronze] = ["Stone", "Trim", "Bronze"].map(|r| self.mat(r));
        let h = free - crest;
        let out = (0.03 * self.size[0]).clamp(0.08, 0.8);
        let z = |f: f64| crest + f * h;
        let mut s = block(&stone, [a, -0.012, z(0.02)], [b, 0.1, z(0.6)]);
        for (mat, y, lo, hi) in [
            (&trim, 0.16, 0., 0.1),
            (&trim, 0.34, 0.5, 0.64),
            (&stone, 0.6, 0.63, 0.82),
            (&trim, 0.95, 0.81, 1.),
        ] {
            s += &hewn(mat, [a, -y * out - 0.02, z(lo)], [b, 0.1, z(hi)], 0.05 * h);
        }
        let n = ((b - a) / (0.62 * h)).round().clamp(2., 60.) as usize;
        let y = [-0.1 * out - 0.02, 0.05];
        s + &zigzag(
            &bronze,
            [a + 0.004, b - 0.004],
            [z(0.17), z(0.43)],
            n,
            0.055 * h,
            y,
        )
    }
    /// Three blocks above each other, the lowest widest and furthest out.
    fn dwarven_stack(
        &self,
        x: f64,
        wide: [f64; 3],
        [z, h]: [f64; 2],
        y: [f64; 2],
        out: f64,
    ) -> String {
        let trim = self.mat("Trim");
        let mut s = String::new();
        for (k, w) in wide.into_iter().enumerate() {
            let z = [k, k + 1].map(|k| z + h * k as f64);
            let front = y[0] - out * (2 - k) as f64;
            s += &hewn(&trim, [x - w, front, z[0]], [x + w, y[1], z[1]], 0.15 * h);
        }
        s
    }
    /// A peak in front of another one, below the point `at`.
    fn dwarven_peaks(&self, at: [f64; 2], a: f64, w: f64, y: [f64; 2]) -> String {
        let low = [at[0], at[1] - 3.1 * w];
        chevron(&self.mat("Trim"), at, a, [-0.75, w], y)
            + &chevron(&self.mat("Bronze"), low, a, [-0.75, w], y)
    }
    /// Single stones along an arch, or a lintel, then blocks down to the sill.
    fn dwarven_ring(&self, mat: &str, o: Hole, off: f64, rim: f64, y: [f64; 2]) -> String {
        let cut = 0.12 * rim;
        let n = self.q.pick(6, 10, 16);
        let (p, q) = (o.curve(n, off), o.curve(n, off + rim));
        let mut s = String::new();
        let [a, b] = [o.half + off, o.half + off + rim];
        let mut head = o.spring;
        if o.rise > 0. {
            for i in 1..p.len() {
                s += &facet(mat, &[p[i - 1], p[i], q[i], q[i - 1]], y, cut);
            }
        } else {
            head += off;
            let z = [head, head + rim];
            s += &hewn(mat, [o.mid - b, y[0], z[0]], [o.mid + b, y[1], z[1]], cut);
        }
        let tall = head - o.sill;
        if tall > 0.02 {
            let m = (tall / (2.6 * rim)).round().clamp(1., 9.) as usize;
            for side in [-1., 1.] {
                let [a, b] = [a, b].map(|x| o.mid + side * x);
                for k in 0..m {
                    let z = [k, k + 1].map(|k| o.sill + tall * k as f64 / m as f64);
                    s += &hewn(mat, [a.min(b), y[0], z[0]], [a.max(b), y[1], z[1]], cut);
                }
            }
        }
        s
    }
    /// The edge of an opening. Without an arch, stones step in below the
    /// lintel and out again above it.
    fn dwarven_mouth(&self, o: Hole, rim: f64, y: [f64; 2], back: f64) -> String {
        let trim = self.mat("Trim");
        let mut s = self.dwarven_ring(&trim, o, -0.01, rim, y);
        let cut = 0.12 * rim;
        if o.rise == 0. {
            let tall = (0.36 * (o.top() - o.sill)).min(1.3 * o.half);
            let set = (0.12 * rim).min(0.2 * (back - y[1]));
            for k in 0..3 {
                let reach = o.half * 0.18 * (k + 1) as f64;
                let z = [k, k + 1].map(|k| o.spring - tall * (1. - k as f64 / 3.));
                let front = y[1] + set * (3 - k) as f64;
                for side in [-1., 1.] {
                    let [a, b] = [o.half + 0.02, o.half - reach].map(|x| o.mid + side * x);
                    s += &hewn(
                        &trim,
                        [a.min(b), front, z[0]],
                        [a.max(b), back, z[1] + 0.01],
                        cut,
                    );
                }
            }
            let wide = [1., 0.72, 0.4].map(|k| k * o.half + (0.6 + 0.9 * k) * rim);
            let z = [o.top() - 0.01, 0.72 * rim];
            s += &self.dwarven_stack(o.mid, wide, z, [y[0] - 0.14 * rim, y[1]], 0.14 * rim);
        }
        if o.sill > 0. {
            let w = o.half + 1.4 * rim;
            s += &hewn(
                &trim,
                [o.mid - w, y[0] - 0.5 * rim, o.sill - 0.8 * rim],
                [o.mid + w, y[1], o.sill + 0.006],
                cut,
            );
        }
        s
    }
    /// A glowing bed behind a stone lip, which is solid, then loose coals with
    /// nested angles on the wall behind them.
    fn dwarven_fire(&mut self, o: Hole, front: f64, deep: f64) -> [String; 2] {
        let [trim, bronze, iron, ember, flame] =
            ["Trim", "Bronze", "Iron", "Ember", "Flame"].map(|r| self.mat(r));
        let a = o.half - 0.005;
        let lip = (0.24 * o.half).min(0.12 * (o.top() - o.sill));
        let depth = deep - front;
        let mut s = hewn(
            &trim,
            [o.mid - a, front, o.sill],
            [o.mid + a, front + 0.16 * depth, o.sill + lip],
            0.15 * lip,
        );
        s += &block(
            &bronze,
            [o.mid - 0.8 * a, front - 0.012, o.sill + 0.38 * lip],
            [o.mid + 0.8 * a, front + 0.05, o.sill + 0.62 * lip],
        );
        let bed = o.sill + 0.8 * lip;
        s += &block(
            &ember,
            [o.mid - a, front + 0.1 * depth, o.sill + 0.01],
            [o.mid + a, deep + 0.01, bed],
        );
        // The heap is highest in the middle, with the hottest coals on top.
        let heap = 0.42 * o.half;
        for (w, y, up) in [
            (0.94, [0.2, 0.97], 0.2),
            (0.76, [0.26, 0.95], 0.45),
            (0.5, [0.32, 0.86], 0.7),
            (0.27, [0.4, 0.74], 0.92),
        ] {
            let [y0, y1] = y.map(|y| front + y * depth);
            s += &hewn(
                &ember,
                [o.mid - w * a, y0, bed - 0.01],
                [o.mid + w * a, y1, bed + up * heap],
                0.2 * up * heap,
            );
        }
        let mut coals = String::new();
        let n = self.q.pick(0, 45, 80);
        for i in 0..n {
            let r = (0.095 * o.half).min(0.17 * depth) * self.rng.between(0.7, 1.4);
            let u = 2. * (i as f64 + 0.5) / n as f64 - 1.;
            let v = self.rng.between(-1., 1.);
            let y = front + depth * (0.55 + 0.33 * v);
            let up = (1. - u * u) * (1. - 0.6 * v * v);
            let mat = [&iron, &ember, &ember, &iron, &flame][i % 5];
            let at = [o.mid + u * (a - 1.5 * r), y, bed + heap * up];
            coals += &self.dwarven_coal(mat, at, r);
        }
        let h = o.top() - bed;
        let y = [deep - 0.07 * depth, deep + 0.01];
        coals += &self.dwarven_peaks([o.mid, bed + 0.62 * h], 0.66 * a, 0.055 * h, y);
        [s, coals]
    }
    /// A broken lump with five uneven sides.
    fn dwarven_coal(&mut self, mat: &str, at: [f64; 3], r: f64) -> String {
        let [turn, tilt] = [self.rng.unit(), self.rng.between(-0.4, 0.4)];
        let rings = [(0.6, -0.7), (1.15, -0.1), (0.7, 0.7)].map(|(w, z)| {
            (0..5)
                .map(|i| {
                    let (b, a) = libm::sincos(std::f64::consts::TAU * (i as f64 / 5. + turn));
                    let [x, y] = [a, b].map(|k| k * w * r * self.rng.between(0.8, 1.25));
                    [at[0] + x, at[1] + y, at[2] + z * r + tilt * x]
                })
                .collect()
        });
        loft(mat, &rings)
    }
    /// A tall panel on the side of a pier or a wall: its frame, then a chain of
    /// squares around embers or a stack of angles above embers.
    fn dwarven_panel(
        &self,
        [x, y]: [f64; 2],
        a: f64,
        z: [f64; 2],
        rim: f64,
        angles: bool,
    ) -> [String; 2] {
        let [trim, bronze, iron, ember] = ["Trim", "Bronze", "Iron", "Ember"].map(|r| self.mat(r));
        let b = a - 0.5 * rim;
        let mut frame = block(
            &iron,
            [x - b, y - 0.1 * rim, z[0] + 0.01],
            [x + b, y + 0.05, z[1] - 0.01],
        );
        for (p, q) in [
            ([-a, z[0]], [rim - a, z[1]]),
            ([a - rim, z[0]], [a, z[1]]),
            ([rim - a, z[0]], [a - rim, z[0] + rim]),
            ([rim - a, z[1] - rim], [a - rim, z[1]]),
        ] {
            let line = [p, [q[0], p[1]], q, [p[0], q[1]]].map(|[u, z]| [x + u, z]);
            frame += &facet(&trim, &line, [y - 0.9 * rim, y + 0.05], 0.2 * rim);
        }
        let b = a - rim;
        let [low, high] = [z[0] + rim, z[1] - rim];
        if angles {
            let n = ((high - low) / (1.35 * b)).round().clamp(1., 7.) as usize;
            let h = (high - low) / n as f64;
            let slope = -(0.42 * h / b).min(0.7);
            let mut s = String::new();
            for k in 0..n {
                let at = [x, low + h * (k as f64 + 0.98) - 0.24 * h];
                s += &chevron(&trim, at, b, [slope, 0.24 * h], [y - 0.7 * rim, y]);
                let at = [x, at[1] - 0.2 * h];
                s += &chevron(&bronze, at, b, [slope, 0.13 * h], [y - 0.5 * rim, y]);
                let z = low + h * k as f64;
                let foot = [
                    [x - 0.4 * b, z + 0.06 * h],
                    [x + 0.4 * b, z + 0.06 * h],
                    [x, at[1] - 0.06 * h],
                ];
                s += &facet(&ember, &foot, [y - 0.45 * rim, y], 0.06 * b);
            }
            return [frame, s];
        }
        let n = ((high - low) / (2.7 * b)).round().clamp(1., 5.) as usize;
        let h = 0.5 * (high - low) / n as f64;
        let mut s = String::new();
        for k in 0..n {
            let m = low + (2 * k + 1) as f64 * h;
            s += &diamond(&bronze, [x, m], [b, h], 0.24, [y - 0.7 * rim, y]);
            let [u, v] = [0.4 * b, 0.4 * h];
            let core = lozenge([x, m], [u, v]);
            s += &facet(&ember, &core, [y - 0.5 * rim, y], 0.3 * u.min(v));
            for side in [-1., 1.] {
                // Wedges fill the corners between two squares.
                for up in [-1., 1.] {
                    let line = [
                        [x + side * b, m + up * 0.3 * h],
                        [x + side * b, m + up * h],
                        [x + side * 0.3 * b, m + up * h],
                    ];
                    s += &facet(&trim, &line, [y - 0.4 * rim, y], 0.06 * b);
                }
            }
        }
        [frame, s]
    }
    /// Both end walls with a portal or a great hearth, below the frieze.
    fn dwarven_ends(&mut self, blocks: &Courses, [foot, crest, free]: [f64; 3]) {
        let [wall, trim] = ["Wall", "Trim"].map(|r| self.mat(r));
        let (t, l) = (self.thick, self.end_length());
        let cover = (0.02 * self.size[0]).clamp(0.2, 1.);
        let high = match self.roof {
            "beams" => self.ceiling + 0.8 * cover,
            "vault" => self.size[2] + 0.15,
            _ => self.ends_top(),
        };
        let front = Front {
            length: l,
            height: high,
            foot,
            crest,
        };
        let gates = self.gates();
        for (part, faced, open) in [("Door", "Gate", true), ("End", "Back", false)] {
            if gates.iter().all(|g| *g != open) {
                continue;
            }
            let ([mut body, mut s], [skip, over]) = if open {
                self.dwarven_portal(front, blocks)
            } else {
                self.dwarven_hearth(front, blocks)
            };
            if self.q != Quality::Blockout {
                // Blocks inside the side walls close the corners.
                let e = t - blocks.relief - 0.01;
                for x in [[0.004, e], [l - e, l - 0.004]] {
                    let to = [x[1], blocks.relief + 0.02, high - 0.01];
                    body += &block(&wall, [x[0], -0.02, 0.], to);
                }
                s += &self.dwarven_seam(front, blocks.relief + 0.02);
                let from = self.dwarven_corner(blocks);
                let spans = if over > crest {
                    vec![[from, 0.5 * l - skip], [0.5 * l + skip, l - from]]
                } else {
                    vec![[from, l - from]]
                };
                let mut band = String::new();
                for x in spans {
                    band += &self.dwarven_frieze(x, crest + 0.004, free + 0.008);
                }
                if over > crest {
                    // A stone closes each end that the gap leaves open.
                    let h = free - crest;
                    let out = (0.03 * self.size[0]).clamp(0.08, 0.8);
                    let y = [-1.02 * out - 0.04, 0.1];
                    for x in [0.5 * l - skip, 0.5 * l + skip] {
                        let [a, b] = [x - 0.2 * h, x + 0.2 * h];
                        let z = [crest - 0.02, free - 0.006];
                        band += &hewn(&trim, [a, y[0], z[0]], [b, y[1], z[1]], 0.06 * h);
                    }
                }
                // Below a low vault it hangs beside the heads of people.
                if crest < 2. {
                    body += &band;
                } else {
                    s += &band;
                }
            }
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
    /// Pale stones in the corners of the room, which the lamps hardly reach.
    /// A slanted edge faces the light and carries a chain of embers. They stay
    /// so close to the walls that they need no boxes.
    fn dwarven_nooks(&mut self, [foot, crest]: [f64; 2], unit: f64, post: f64) {
        let [trim, bronze, ember] = ["Trim", "Bronze", "Ember"].map(|r| self.mat(r));
        let [low, high] = [0.85 * foot, crest + 0.01];
        let n = ((high - low) / unit).round().max(2.) as usize;
        let step = (high - low) / n as f64;
        // No stone reaches the pier or the niche of the first bay.
        let long = (1.5 * unit).min(1.7 * post).min(0.2 * self.half[0]);
        let edge = (0.6 * long).clamp(0.1, 0.3);
        let out = 0.025 + 0.006 * self.size[2].min(8.);
        let [x, y] = self.half;
        for (part, side) in [("NookL", 1.), ("NookR", -1.)] {
            // The end wall runs along X, the side wall towards -Y.
            let stone = |a: [f64; 2], b: [f64; 2], z: [f64; 2]| {
                let [u, v] = [side * a[0], side * b[0]];
                hewn(
                    &trim,
                    [u.min(v), a[1], z[0]],
                    [u.max(v), b[1], z[1]],
                    0.05 * step,
                )
            };
            let ring = |z: f64| {
                [
                    [-0.04, 0.04],
                    [edge, 0.04],
                    [edge, -0.01],
                    [0.01, -edge],
                    [-0.04, -edge],
                ]
                .map(|[u, v]| [side * u, v, z])
                .to_vec()
            };
            let mut s = loft(&trim, &[ring(low), ring(high)]);
            let mut signs = String::new();
            for k in 0..n {
                let z = [k, k + 1].map(|k| low + step * k as f64);
                let [a, b] = if k % 2 == 0 {
                    [long, 0.62 * long]
                } else {
                    [0.62 * long, long]
                };
                s += &stone([-0.04, -out], [a, 0.05], z);
                s += &stone([-0.05, -b], [out, 0.04], z);
                if k % 2 == 1 {
                    let at = [0., 0.5 * (z[0] + z[1])];
                    let (w, h) = (0.42 * edge, 0.44 * step);
                    let front = [-0.02, 0.03];
                    signs += &diamond(&bronze, at, [w, h], 0.3, front);
                    let core = lozenge(at, [0.55 * w, 0.55 * h]);
                    signs += &facet(&ember, &core, front, 0.1 * w);
                }
            }
            s += &self.dwarven_brazier(side, crest);
            let mid = 0.5 * edge;
            s += &outside::placed(&signs, side * 45., [side * mid, -mid, 0.]);
            self.model(part, false, &s);
            self.text += &self.site.put(part, -side * x, y, 0.);
            self.text += &self.site.put(part, side * x, -y, 180.);
        }
    }
    /// A bowl of embers on a stepped corbel, which lights the end of an aisle.
    /// It hangs above the heads of people and needs no box either.
    fn dwarven_brazier(&self, side: f64, crest: f64) -> String {
        let [width, _, height] = self.size;
        let r = (0.04 * width).min(0.16 * self.bay).clamp(0.24, 0.6);
        let z = (0.36 * height).clamp(2.4 + 0.5 * r, 3.6);
        // Only rows of piers keep the light of the lamps out.
        if self.columns == 0 || z + 2. * r > crest {
            return String::new();
        }
        let [trim, bronze, iron, flame, ember] =
            ["Trim", "Bronze", "Iron", "Flame", "Ember"].map(|r| self.mat(r));
        // A corner of the room with a slanted front.
        let ring = |k: f64, z: f64| {
            let (a, b) = (k * r, 0.42 * k * r);
            [[-0.04, 0.04], [a, 0.04], [a, -b], [b, -a], [-0.04, -a]]
                .map(|[u, v]| [side * u, v, z])
                .to_vec()
        };
        let part = |mat: &str, rings: &[[f64; 2]]| {
            let rings: Vec<_> = rings.iter().map(|[k, f]| ring(*k, z + f * r)).collect();
            loft(mat, &rings)
        };
        let mut s = part(&trim, &[[0.36, -1.], [0.5, -0.9], [0.5, -0.62]]);
        s += &part(&trim, &[[0.6, -0.64], [0.74, -0.55], [0.74, -0.24]]);
        s += &part(&iron, &[[0.8, -0.26], [1., 0.], [1., 0.12]]);
        s += &part(
            &bronze,
            &[[0.98, 0.1], [1.07, 0.14], [1.07, 0.24], [0.98, 0.28]],
        );
        s += &part(&ember, &[[0.9, 0.2], [0.86, 0.34]]);
        // Glowing lumps in a heap.
        for (u, v, a, f, mat) in [
            (0.3, 0.3, 0.2, 0.62, &flame),
            (0.62, 0.22, 0.15, 0.5, &ember),
            (0.22, 0.62, 0.15, 0.5, &flame),
            (0.5, 0.5, 0.14, 0.46, &flame),
        ] {
            let [x, y] = [side * u * r, -v * r];
            let a = a * r;
            let [low, high] = [z + 0.28 * r, z + f * r];
            s += &hewn(mat, [x - a, y - a, low], [x + a, y + a, high], 0.4 * a);
        }
        // Light from the middle of the heap would burn out the walls.
        let out = r + 0.03 * width;
        let power = (0.075 * width * width).clamp(3., 18.);
        if !self.bowls {
            return s;
        }
        s + &format!(
            "  glow {} power={} range={} color=ff9e54 flicker=.12 radius=.1\n",
            show([side * out, -out, z + r]),
            neat(power),
            neat((0.7 * width).clamp(5., 14.))
        )
    }
    /// The stones of an end wall stand a little behind the end of the roof.
    /// This strip inside the roof keeps the sky out of the seam.
    fn dwarven_seam(&self, w: Front, back: f64) -> String {
        let wall = self.mat("Wall");
        match self.roof {
            "beams" => {
                let low = 0.6 * self.ceiling + 0.4 * w.height;
                let [a, b] = [
                    [0.01, -0.02, low],
                    [w.length - 0.01, back, w.height - 0.014],
                ];
                block(&wall, a, b)
            }
            "vault" => {
                // As many corners as the vault itself has.
                let n = self.q.pick(8, 14, 20);
                let o = self.dwarven_vault(0.5 * w.length);
                let rings: Vec<_> = o
                    .curve(n, 0.03)
                    .iter()
                    .zip(o.curve(n, 0.12))
                    .map(|([x, z], [u, v])| {
                        vec![[*x, -0.02, *z], [u, -0.02, v], [u, back, v], [*x, back, *z]]
                    })
                    .collect();
                loft(&wall, &rings)
            }
            _ => String::new(),
        }
    }
    /// Where the stones of an end wall end inside a side wall, out of sight
    /// from both sides.
    fn dwarven_corner(&self, blocks: &Courses) -> f64 {
        self.thick - blocks.relief - 0.04
    }
    fn dwarven_courses(&mut self, w: Front, (o, off): (Hole, f64), blocks: &Courses) -> String {
        let [wall, stone] = ["Wall", "Stone"].map(|r| self.mat(r));
        let from = self.dwarven_corner(blocks);
        let cut = Hole {
            mid: o.mid - from,
            ..o
        };
        let z = [0., w.height - 0.004];
        let stones = [&*wall, &wall, &stone];
        let s = self.courses(&stones, w.length - 2. * from, z, Some((cut, off)), blocks);
        moved(&s, from)
    }
    /// A door in three rings below stepped stones, between two tall panels.
    fn dwarven_portal(&mut self, w: Front, blocks: &Courses) -> Facade {
        let [wall, stone, trim, bronze, ember] =
            ["Wall", "Stone", "Trim", "Bronze", "Ember"].map(|r| self.mat(r));
        let (t, relief) = (self.thick, blocks.relief);
        let mid = 0.5 * w.length;
        let mut o = self.door(0.22, 1.3, 5.5, 1.6);
        o.half = o.half.min(0.34 * self.size[0]);
        self.gate.set(Some(o));
        let room = self.dwarven_roof(1.4 * o.half) - o.top() - 0.02;
        let rim = (0.2 * o.half).clamp(0.1, 0.6).min(room / 5.6).max(0.03);
        let free = [o.half + 3. * rim, o.top() + 5.2 * rim];
        // The innermost ring covers the edge of the wall. It leaves exactly the
        // passage free, and every ring is as solid as it looks.
        let edge = tighter(o, -0.01);
        let mut body = self.wall(&wall, w.length, w.height, [relief, t], Some(edge), 0.);
        // Each ring stands further out than the one inside it.
        let p = (0.3 * rim).max(0.03);
        for (k, mat) in [&trim, &stone, &trim].into_iter().enumerate() {
            let y = -relief - p * (1. + 1.6 * k as f64);
            let back = if k == 0 { t + 0.05 } else { relief + 0.03 };
            let off = (rim - 0.01) * k as f64;
            let ring = Hole {
                spring: o.spring + 0.004 * k as f64,
                ..o
            };
            body += &self.dwarven_ring(mat, ring, off, rim, [y, back]);
        }
        if self.q == Quality::Blockout {
            return ([body, String::new()], free);
        }
        // Smooth stone around the rings, up to the next joint.
        let a = o.half + 3. * rim - 0.03;
        let z = joint([0., w.height - 0.004], blocks.height, o.top() + 2.6 * rim);
        let hole = tighter(Hole { mid: a, ..edge }, 0.004);
        let y = [-0.006, relief + 0.03];
        let slab = self.wall(&stone, 2. * a, z + blocks.bevel + 0.01, y, Some(hole), 0.);
        let mut s = moved(&slab, mid - a);
        let mut cut = Hole::new("flat", mid, 2. * a - 0.04, 0., z + 0.002);
        cut.sill = -1.;
        s += &self.dwarven_courses(w, (cut, 0.), blocks);
        // Stepped stones above them, with a square that holds an ember.
        let base = o.top() + 2.95 * rim;
        let y = -relief - 4.6 * p;
        let wide = [1., 0.72, 0.44].map(|k| k * (o.half + 3.6 * rim));
        s += &self.dwarven_stack(mid, wide, [base, 0.7 * rim], [y, relief + 0.03], 0.4 * p);
        if o.rise > 0. {
            // Brackets carry them beside an arch.
            for side in [-1., 1.] {
                let x = mid + side * (o.half + 3.1 * rim);
                s += &hewn(
                    &stone,
                    [x - 0.4 * rim, y + 0.4 * p, base - 1.5 * rim],
                    [x + 0.4 * rim, relief + 0.03, base + 0.01],
                    0.12 * rim,
                );
            }
        }
        let (at, a) = ([mid, o.top() + 1.5 * rim], 0.8 * rim);
        let y = [y - 0.2 * p, 0.];
        s += &diamond(&bronze, at, [1.7 * a, 1.7 * a], 0.3, y);
        s += &facet(&ember, &lozenge(at, [a, a]), y, 0.4 * a);
        // The panels need some wall before the next pier.
        let end = if self.columns > 0 {
            self.aisle
        } else {
            0.92 * self.half[0]
        };
        let space = end - free[0];
        let a = (0.18 * space).min(0.07 * self.size[2]);
        if a > 0.16 {
            let z = [1.2 * w.foot, 0.66 * w.crest];
            let x = free[0] + 0.33 * space;
            for x in [mid - x, mid + x] {
                let at = [x, -relief - 0.02];
                let [frame, squares] = self.dwarven_panel(at, a, z, 0.17 * a, false);
                body += &frame;
                s += &squares;
            }
        }
        ([body, s], free)
    }
    /// A forge in a broad chimney breast that narrows towards the ceiling.
    fn dwarven_hearth(&mut self, w: Front, blocks: &Courses) -> Facade {
        let [wall, stone, trim, bronze, ember] =
            ["Wall", "Stone", "Trim", "Bronze", "Ember"].map(|r| self.mat(r));
        let [width, _, height] = self.size;
        let mid = 0.5 * w.length;
        let (relief, deep) = (blocks.relief, 0.6 * self.thick);
        // It keeps its proportions in a low and wide hall.
        let unit = width.min(1.7 * height);
        let (sill, p) = (0.7 * w.foot, 0.04 * unit);
        let mouth = (0.4 * height).min(sill + 0.3 * unit);
        let o = Hole::new(self.arch, mid, 0.3 * unit, sill, mouth);
        let hole = (self.q != Quality::Blockout).then_some(o);
        let mut body = self.wall(&wall, w.length, w.height, [relief, deep], hole, 0.);
        body += &block(&stone, [0., deep, 0.], [w.length, self.thick, w.height]);
        let a = 0.27 * unit;
        let up = mouth + (0.14 * height).min(0.1 * unit);
        let hole = hole.map(|o| tighter(Hole { mid: a, ..o }, 0.004));
        let breast = self.wall(&stone, 2. * a, up, [-p, relief + 0.03], hole, 0.);
        body += &moved(&breast, mid - a);
        let top = self.dwarven_roof(0.12 * unit);
        let hood = [
            [mid - 0.2 * unit, up - 0.02],
            [mid + 0.2 * unit, up - 0.02],
            [mid + 0.11 * unit, top],
            [mid - 0.11 * unit, top],
        ];
        body += &facet(&stone, &hood, [-0.66 * p, relief + 0.03], 0.1 * p);
        body += &hewn(
            &trim,
            [mid - 1.25 * a, -1.6 * p, 0.],
            [mid + 1.25 * a, relief + 0.03, 0.35 * w.foot],
            0.1 * p,
        );
        let free = [0.125 * unit, top];
        if hole.is_none() {
            return ([body, String::new()], free);
        }
        let mut s = self.dwarven_courses(w, (o, 0.3 * o.half), blocks);
        let wide = [1.06, 0.9, 0.76].map(|k| k * a);
        let z = [up - 0.02, (0.035 * height).min(0.03 * unit)];
        body += &self.dwarven_stack(mid, wide, z, [-0.88 * p, 0.05], 0.16 * p);
        body += &self.dwarven_mouth(o, 0.2 * o.half, [-1.25 * p, relief], deep + 0.02);
        // A single great fire can afford a solid heap.
        body += &self.dwarven_fire(o, -p, deep).concat();
        // The sign of the house: nested squares around an ember.
        let low = up + 3. * z[1];
        let at = [mid, 0.5 * (low + top)];
        let h = (0.4 * (top - low)).min(0.13 * unit);
        let a = [(0.095 * unit).min(h), h];
        let y = [-0.95 * p, 0.];
        s += &diamond(&trim, at, a, 0.2, y);
        s += &diamond(&bronze, at, a.map(|v| 0.66 * v), 0.3, y);
        let core = lozenge(at, a.map(|v| 0.3 * v));
        s += &facet(&ember, &core, [-0.85 * p, 0.], 0.06 * a[0]);
        ([body, s], free)
    }
    /// Two rows of broad piers. Their capitals grow in steps until they meet
    /// the lintel. Returns half the width of a pier, 0 without any.
    fn dwarven_piers(&mut self, rib: f64) -> f64 {
        if self.columns == 0 {
            return 0.;
        }
        let [stone, trim, bronze] = ["Stone", "Trim", "Bronze"].map(|r| self.mat(r));
        let bay = self.bay;
        let crown = match self.roof {
            "beams" => self.size[2] + rib + 0.02,
            _ => self.crown(0.),
        };
        // In a tiny hall people still pass between two feet.
        let r = (0.075 * crown)
            .min(0.155 * bay)
            .min((bay - 0.64) / 3.)
            .min(0.055 * self.size[0])
            .max(0.08);
        let lintel = (0.82 * crown).max(2.15_f64.min(crown - 0.08));
        let mut open =
            Hole::new(self.arch, 0.5 * bay, bay - 2.7 * r, 0.4 * crown, lintel).passable();
        if open.rise > 0. && open.spring < 1.85 {
            // A flatter arch keeps the shoulders above the heads of people.
            let top = open.top();
            open.spring = 1.85_f64.min(top - 0.1);
            open.rise = top - open.spring;
        }
        let head = if open.rise > 0. {
            open.spring
        } else {
            0.66 * crown
        };
        let step = (0.42 * r).min(0.06 * head);
        let neck = head - 3. * step;
        let foot = (0.12 * head).min(1.7 * r);
        let set = 0.3 * head;
        let c = 0.3 * r;
        // Half widths are shares of `r`.
        let part = |mat: &str, rings: &[[f64; 2]]| {
            let rings: Vec<_> = rings.iter().map(|[w, z]| [w * r, *z]).collect();
            shaft(mat, c, &rings)
        };
        let mut s = part(&trim, &[[1.5, 0.], [1.5, 0.32 * foot], [1.42, 0.4 * foot]]);
        let line = [
            [1.24, 0.3 * foot],
            [1.2, set - 0.2 * r],
            [1.02, set],
            [0.96, neck + 0.05 * r],
        ];
        s += &part(&stone, &line);
        for (k, w) in [1.12, 1.32, 1.54].into_iter().enumerate() {
            let z = neck + step * k as f64;
            let line = [
                [w - 0.14, z - 0.01],
                [w, z + 0.14 * r.min(step)],
                [w, z + step - 0.04 * r],
                [w - 0.04, z + step],
            ];
            s += &part(&trim, &line);
        }
        // The core continues between the stones above the capital.
        s += &part(&stone, &[[0.7, head - 0.02], [0.7, lintel + 0.05]]);
        self.model("Column", true, &s);
        if self.q != Quality::Blockout {
            // Bands with rivets around both ends of the shaft, then a panel.
            let h = 0.11 * r;
            let mut s = String::new();
            let mut side = String::new();
            for [w, z] in [[1.28, 0.4 * foot + 1.4 * h], [1.02, neck - 1.8 * h]] {
                let e = 0.12 * h;
                let line = [
                    [w - 0.013, z - h],
                    [w, z - h + e],
                    [w, z + h - e],
                    [w - 0.013, z + h],
                ];
                s += &part(&bronze, &line);
                for x in [-0.5, 0., 0.5] {
                    let at = show([x * r, -w * r, z]);
                    side += &format!("  orb {trim} {at} {} sides=6\n", show([0.05 * r; 3]));
                }
            }
            let z = [set + 0.12 * r, neck - 4. * h];
            for (i, yaw) in [0., 90., 180., 270.].into_iter().enumerate() {
                s += &turned(&side, yaw);
                if z[1] - z[0] > 0.8 * r {
                    let panel =
                        self.dwarven_panel([0., -0.99 * r], 0.52 * r, z, 0.11 * r, i % 2 > 0);
                    s += &turned(&panel.concat(), yaw);
                }
            }
            self.model("Relief", false, &s);
        }
        for x in [-self.aisle, self.aisle] {
            self.lines("Column", x, 0.);
            // Every second pier is turned and shows its other motif.
            for (i, yaw) in [(1, 0.), (2, 90.)] {
                let n = (self.bays - i).div_ceil(2);
                if n > 0 && self.q != Quality::Blockout {
                    let y = bay * i as f64 - self.half[1];
                    self.text += &self.site.row("Relief", n, x, y, 2. * bay, yaw);
                }
            }
        }
        self.dwarven_lintel(r, head, crown, open);
        r
    }
    /// Stones from pier to pier: an arch, or corbels that step towards each
    /// other below a lintel. X runs along the row.
    fn dwarven_lintel(&mut self, r: f64, head: f64, crown: f64, open: Hole) {
        let [stone, trim, bronze] = ["Stone", "Trim", "Bronze"].map(|r| self.mat(r));
        let bay = self.bay;
        let (deep, cut) = (0.95 * r, 0.07 * r);
        let low = open.top();
        let mut s = String::new();
        if open.rise > 0. {
            let mut line = vec![[0., open.spring]];
            line.extend(open.curve(self.q.pick(6, 10, 16), 0.));
            line.push([bay, open.spring]);
            let (y, high) = (0.9 * deep, low + 0.02);
            let rings: Vec<_> = line
                .iter()
                .map(|&[x, z]| vec![[x, -y, z], [x, y, z], [x, y, high], [x, -y, high]])
                .collect();
            s += &loft(&stone, &rings);
        } else {
            let tall = (low - head) / 3.;
            for k in 0..3 {
                let y = deep * (0.9 + 0.035 * k as f64);
                let z = [k, k + 1].map(|k| head + tall * k as f64);
                let mut reach = 1.35 * r + 0.32 * open.half * (k as f64 + 0.6);
                if z[0] < 2. {
                    // Nobody hits their head on a low corbel.
                    reach = reach.min(0.5 * bay - 0.32);
                }
                let mat = if k % 2 == 0 { &stone } else { &trim };
                for [a, b] in [[0., reach], [bay - reach, bay]] {
                    s += &hewn(mat, [a, -y, z[0]], [b, y, z[1] + 0.01], cut);
                }
            }
        }
        // Towards the wall a vault comes down, so the top ends in steps.
        let lift = |w: f64| {
            if self.roof == "vault" {
                self.dwarven_roof(self.aisle + w * deep) + 0.4 * self.thick.min(0.6)
            } else {
                crown
            }
        };
        let y = 1.05 * deep;
        let high = lift(1.05).max(low + 0.1);
        s += &hewn(&stone, [0., -y, low], [bay, y, high], cut);
        if self.roof == "vault" {
            for w in [0.7, 0.35] {
                let y = w * deep;
                s += &block(&stone, [0., -y, low + 0.05], [bay, y, lift(w)]);
            }
        }
        self.model("Beam", true, &s);
        let mut parts = vec!["Beam"];
        let z = [0.12, 0.88].map(|f| low + f * (high - low));
        let h = z[1] - z[0];
        if self.q != Quality::Blockout && h > 0.15 {
            let mut side = String::new();
            for z in [z[0], z[1] - 0.1 * h] {
                let [a, b] = [[0., -y - 0.09 * r, z], [bay, 0.05 - y, z + 0.1 * h]];
                side += &hewn(&trim, a, b, 0.03 * h);
            }
            // Teeth between two bars, and a ribbon that runs around them.
            let n = (bay / (1.3 * h)).round().clamp(1., 9.) as usize;
            let step = bay / n as f64;
            for i in 0..n {
                let (x, z) = (step * (i as f64 + 0.5), z[0] + 0.1 * h);
                let line = [[x - 0.3 * step, z], [x + 0.3 * step, z], [x, z + 0.5 * h]];
                side += &facet(&trim, &line, [-y - 0.07 * r, 0.05 - y], 0.05 * r);
            }
            let z = [z[0] + 0.13 * h, z[1] - 0.13 * h];
            let front = [-y - 0.05 * r, 0.05 - y];
            side += &zigzag(&bronze, [0., bay], z, n, 0.05 * h, front);
            let mut s = moved(&turned(&side, 180.), bay) + &side;
            if open.rise > 0. {
                let mut o = open;
                o.spring -= 0.006;
                o.sill = o.spring;
                s += &self.dwarven_ring(&trim, o, -0.012, 0.3 * r, [-deep, deep]);
            }
            self.model("Frieze", false, &s);
            parts.push("Frieze");
        }
        for x in [-self.aisle, self.aisle] {
            for part in &parts {
                self.bays(part, x, 90.);
            }
        }
    }
    /// Dark slabs beside a runner of nested squares, crossed by bright bands.
    fn dwarven_floor(&mut self, r: f64) {
        if self.q == Quality::Blockout {
            return;
        }
        let [floor, stone, trim, bronze] =
            ["Floor", "Stone", "Trim", "Bronze"].map(|r| self.mat(r));
        let (bay, half) = (self.bay, self.half[0]);
        let inner = if r > 0. {
            self.aisle - 1.9 * r
        } else {
            0.62 * half
        };
        let c = (0.3 * half).min(0.8 * inner);
        let gap = 0.004;
        let tile = |mat: &str, line: &[[f64; 2]]| {
            let ring = |z: f64| line.iter().map(|[x, y]| [*x, *y, z]).collect();
            loft(mat, &[ring(-0.1), ring(0.)])
        };
        let rect = |mat: &str, [a, b]: [f64; 2], [p, q]: [f64; 2]| {
            let [a, b, p, q] = [a + gap, b - gap, p + gap, q - gap];
            tile(mat, &[[a, p], [b, p], [b, q], [a, q]])
        };
        let mut s = String::new();
        let stone_width = (self.size[0] / 11.).clamp(0.5, 3.);
        let band = (0.09 * bay).min(0.4 * stone_width).max(0.06);
        let side = [c * 1.24, half];
        let nx = ((side[1] - side[0]) / stone_width).round().clamp(1., 12.) as usize;
        let long = bay - 2. * band;
        let ny = (long / stone_width).round().clamp(1., 8.) as usize;
        for x in [-side[1], side[0]] {
            s += &format!(
                "  paving {floor}/{floor}/{stone} {nx} {ny} {} joint=.012 chip=.012 wear=.15 at={}\n",
                show([(side[1] - side[0]) / nx as f64, long / ny as f64, 0.12]),
                show([x, band, 0.])
            );
        }
        for y in [[0., band], [bay - band, bay]] {
            for x in [[-side[1], -side[0]], [side[0], side[1]]] {
                s += &rect(&trim, x, y);
            }
            s += &rect(&trim, [-c, c], y);
        }
        for k in [-1., 1.] {
            for (mat, a, b) in [
                (&trim, 1., 1.08),
                (&bronze, 1.08, 1.13),
                (&trim, 1.13, 1.24),
            ] {
                let [a, b] = [k * a * c, k * b * c];
                s += &rect(mat, [a.min(b), a.max(b)], [0., bay]);
            }
        }
        // Squares on their corners fill the runner from band to band.
        let (mid, h) = (0.5 * bay, 0.5 * long);
        let at = |k: f64, i: usize| {
            let [p, q] = [[0., -1.], [1., 0.], [0., 1.], [-1., 0.]][i % 4];
            [k * c * p, mid + k * h * q]
        };
        for i in 0..4 {
            let [p, q] = [at(1., i), at(1., i + 1)];
            let corner = [
                if p[0] == 0. { q[0] } else { p[0] },
                if p[0] == 0. { p[1] } else { q[1] },
            ];
            let near = |v: [f64; 2]| [0.985 * v[0], mid + 0.985 * (v[1] - mid)];
            let line = [p, corner, q].map(near);
            s += &tile(&floor, &line);
            for (mat, a, b) in [
                (&trim, 0.965, 0.8),
                (&floor, 0.79, 0.52),
                (&bronze, 0.51, 0.45),
                (&stone, 0.44, 0.24),
            ] {
                s += &tile(mat, &[at(a, i), at(a, i + 1), at(b, i + 1), at(b, i)]);
            }
        }
        s += &tile(&trim, &[0, 1, 2, 3].map(|i| at(0.23, i)));
        self.model("Paving", false, &s);
        self.bays("Paving", 0., 0.);
    }
    /// Slabs that rise in steps towards the middle, on stepped ribs.
    fn dwarven_ceiling(&mut self, steps: &Steps, post: f64) {
        let [wall, stone, trim] = ["Wall", "Stone", "Trim"].map(|r| self.mat(r));
        let (bay, half, t) = (self.bay, self.half[0], self.thick);
        let fine = self.q != Quality::Blockout;
        let cover = (0.02 * self.size[0]).clamp(0.2, 1.);
        let high = self.ceiling + cover;
        let mut s = String::new();
        let n = (bay / (0.09 * self.size[0]).clamp(0.6, 2.4))
            .round()
            .clamp(1., 8.) as usize;
        let lift = steps.level[1] - steps.level[0];
        for side in [-1., 1.] {
            for k in 0..4 {
                let [a, b] = [
                    if k == 0 { half + t } else { steps.edge[k] },
                    steps.edge[k + 1],
                ]
                .map(|x| side * x);
                let x = [a.min(b), a.max(b)];
                let mat = if k % 2 == 0 { &wall } else { &stone };
                let z = steps.level[k];
                s += &if fine {
                    // Shallow joints below, one mass above.
                    boards(mat, x, [0., bay], n, z, z + 0.16)
                        + &block(mat, [x[0], 0.004, z + 0.12], [x[1], bay - 0.004, high])
                } else {
                    block(mat, [x[0], 0., z], [x[1], bay, high])
                };
                if k > 0 && fine {
                    // A bright edge on every step.
                    let e = 0.12 * lift;
                    let [p, q] = [steps.edge[k] - 1.6 * e, steps.edge[k] + e].map(|x| side * x);
                    s += &hewn(
                        &trim,
                        [p.min(q), 0., steps.level[k - 1] - 0.7 * e],
                        [p.max(q), bay, steps.level[k - 1] + 2. * e],
                        0.3 * e,
                    );
                }
            }
        }
        if fine {
            let a = [0.8 * steps.edge[3], 0.5 * bay - 1.3 * post];
            s += &self.dwarven_sign(a, steps.level[3], 0.4 * lift);
        }
        self.model("Roof", false, &s);
        self.bays("Roof", 0., 0.);

        let b = 0.8 * post;
        let cut = 0.16 * b;
        let mut s = String::new();
        for k in 0..4 {
            let low = steps.level[k] - steps.rib;
            let top = (steps.level[k] + 0.95 * lift).min(self.ceiling + 0.6 * cover);
            let w = b * (1. - 0.05 * k as f64);
            let a = if k == 0 {
                half + 0.1
            } else {
                steps.edge[k] + 0.5 * lift
            };
            if k == 3 {
                s += &hewn(&trim, [-a, -w, low], [a, w, top], cut);
                continue;
            }
            for side in [-1., 1.] {
                let [p, q] = [side * a, side * (steps.edge[k + 1] - 0.6 * lift)];
                s += &hewn(&trim, [p.min(q), -w, low], [p.max(q), w, top], cut);
            }
        }
        s += &self.dwarven_haunch(b, self.size[2]);
        self.model("Truss", false, &s);
        self.lines("Truss", 0., 0.);
    }
    /// Two nested squares below a ceiling at height `z`, in the middle of a bay.
    fn dwarven_sign(&self, a: [f64; 2], z: f64, deep: f64) -> String {
        let y = [-deep, 0.05];
        let at = [0., -0.5 * self.bay];
        [("Trim", 1., 0.14), ("Bronze", 0.62, 0.2)]
            .map(|(m, k, w)| diamond(&self.mat(m), at, a.map(|v| k * v), w, y))
            .concat()
            .lines()
            .map(|l| format!("{l} rot=90,0,0 at=0,0,{}\n", neat(z)))
            .collect()
    }
    /// A level ceiling with flat bands from pier to pier.
    fn dwarven_lid(&mut self, post: f64) {
        self.lid(&self.mat("Wall"));
        if self.q == Quality::Blockout {
            return;
        }
        let (trim, h) = (self.mat("Trim"), self.size[2]);
        let deep = (0.008 * h).clamp(0.02, 0.12);
        let (b, x) = (0.8 * post, 0.44 * self.half[0]);
        let mut s = String::new();
        for y in [[0., b], [self.bay - b, self.bay]] {
            let half = self.half[0] + 0.05;
            s += &block(&trim, [-half, y[0], h - deep], [half, y[1], h + 0.05]);
        }
        for x in [-x, x] {
            let w = 0.35 * b;
            s += &block(
                &trim,
                [x - w, 0., h - 0.7 * deep],
                [x + w, self.bay, h + 0.05],
            );
        }
        s += &self.dwarven_sign([0.8 * x, 0.5 * self.bay - 1.6 * post], h, deep);
        self.model("Truss", false, &s);
        self.bays("Truss", 0., 0.);
    }
    /// Corbels below a rib, beside the piers or the walls.
    fn dwarven_haunch(&self, b: f64, z: f64) -> String {
        let [stone, trim] = ["Stone", "Trim"].map(|r| self.mat(r));
        let from = if self.columns > 0 {
            self.aisle
        } else {
            self.half[0] + 0.05
        };
        let reach = (0.1 * self.size[0]).min(0.2 * self.size[2]);
        let tall = 0.045 * self.size[2];
        let mut s = String::new();
        for side in [-1., 1.] {
            for k in 0..3 {
                let x = [from, from - reach * (1. - 0.24 * k as f64)].map(|x| side * x);
                let w = b * (0.98 - 0.06 * k as f64);
                let hi = z - tall * k as f64;
                let mat = if k % 2 == 0 { &stone } else { &trim };
                s += &hewn(
                    mat,
                    [x[0].min(x[1]), -w, hi - tall],
                    [x[0].max(x[1]), w, hi + 0.01],
                    0.12 * tall,
                );
            }
        }
        s
    }
    /// Stepped blocks on a beam carry the ridge.
    fn dwarven_gables(&mut self, rib: f64, post: f64) {
        let [stone, trim] = ["Stone", "Trim"].map(|r| self.mat(r));
        let h = self.size[2];
        let out = self.half[0] + self.thick;
        let b = 0.8 * post;
        let slope = (self.ceiling - self.top) / out;
        let mut s = hewn(
            &trim,
            [-self.half[0] - 0.1, -b, h],
            [self.half[0] + 0.1, b, h + rib],
            0.16 * b,
        );
        let mut low = h + rib;
        for (k, w) in [0.62, 0.46, 0.3, 0.14].into_iter().enumerate() {
            let w = w * self.half[0];
            let high = self.ceiling - slope * w - 0.03 * self.size[0];
            if high - low < 0.03 {
                continue;
            }
            let y = b * (0.9 - 0.06 * k as f64);
            let mat = if k % 2 == 0 { &stone } else { &trim };
            s += &hewn(mat, [-w, -y, low - 0.01], [w, y, high], 0.16 * b);
            low = high;
        }
        s += &self.dwarven_haunch(b, h);
        self.model("Truss", false, &s);
        self.lines("Truss", 0., 0.);
    }
    /// The lower side of a vault as an opening.
    fn dwarven_vault(&self, mid: f64) -> Hole {
        Hole {
            mid,
            half: self.half[0],
            sill: self.top,
            spring: self.top,
            rise: self.rise,
            point: 0.,
        }
    }
    /// Broad arches of single stones below a vault.
    fn dwarven_ribs(&mut self, post: f64) {
        let o = self.dwarven_vault(0.);
        let deep = (0.045 * self.size[0]).min(0.09 * self.size[2]);
        let b = 0.8 * post;
        let trim = self.mat("Trim");
        let body = self.dwarven_ring(&trim, o, -deep, deep + 0.03, [-b, b]);
        self.model("Truss", false, &body);
        self.lines("Truss", 0., 0.);
    }
    /// Without a roof the walls end in sloping blocks on a stepped ledge.
    fn dwarven_crest(&mut self) {
        let [stone, trim] = ["Stone", "Trim"].map(|r| self.mat(r));
        let (h, t) = (self.size[2], self.thick);
        let tall = (0.07 * h).clamp(0.25, 1.8);
        for (part, l) in [("Coping", self.bay), ("Ledge", self.end_length())] {
            let ends = part == "Ledge";
            let e = if ends { 0.004 } else { 0. };
            let mut s = hewn(
                &trim,
                [0., -0.06 * t - 0.03, h + e],
                [l, 1.08 * t, h + 0.4 * tall + e],
                0.08 * tall,
            );
            let n = (l / (2.6 * tall)).round().clamp(1., 40.);
            let step = l / n;
            for i in 0..n as usize {
                let x = (i as f64 + 0.5) * step;
                for (w, z) in [(0.36, [0.38, 0.85]), (0.24, [0.84, 1.25])] {
                    let line = [
                        [x - w * step, h + z[0] * tall],
                        [x + w * step, h + z[0] * tall],
                        [x + (w - 0.05) * step, h + z[1] * tall],
                        [x - (w - 0.05) * step, h + z[1] * tall],
                    ];
                    let y = [0.22 + 0.3 * (0.36 - w), 0.95 - 0.3 * (0.36 - w)];
                    s += &facet(&stone, &line, y.map(|y| y * t), 0.08 * tall);
                }
            }
            self.model(part, false, &s);
        }
        self.sides("Coping");
        self.end("Ledge", true);
        self.end("Ledge", false);
    }
    /// A stepped bowl of iron on four chains, with light between its steps.
    fn dwarven_bowl(&self) -> String {
        let [iron, bronze, flame, ember] =
            ["Iron", "Bronze", "Flame", "Ember"].map(|r| self.mat(r));
        let [width, _, h] = self.size;
        // Far above the floor a small lamp would hardly be seen.
        let r = (0.05 * width).min(0.13 * h).clamp(0.2, 1.7).max(0.004 * h);
        let z = self.lamp() + 0.08 * h;
        let tall = 0.2 * r;
        let mut s = String::new();
        for (k, w) in [0.34, 0.66, 0.98].into_iter().enumerate() {
            let z = z + tall * k as f64;
            let c = 0.25 * w * r;
            let rings = [
                [(w - 0.05) * r, z],
                [w * r, z + 0.2 * tall],
                [w * r, z + 1.02 * tall],
            ];
            s += &shaft(&iron, c, &rings);
            if k > 0 {
                // A narrow glow around the step below.
                let rings = [-0.06, 0.05].map(|f| [(w - 0.24) * r, z + f * tall]);
                s += &shaft(&flame, 0.8 * c, &rings);
            }
        }
        let z = z + 3. * tall;
        for (mat, w, low, high) in [(&bronze, 1.04, 0., 0.5), (&ember, 0.8, 0.1, 0.62)] {
            let rings = [low, high].map(|f| [w * r, z + f * tall]);
            s += &shaft(mat, 0.25 * w * r, &rings);
        }
        let k = 0.72 * r;
        let up = (z + 2.6 * r).min(self.ceiling - 0.14 * r);
        for [x, y] in [[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]] {
            s += &beam(
                &iron,
                [x * k, y * k, z + 0.4 * tall],
                [0., 0., up],
                0.05 * r,
                0.05 * r,
            );
        }
        s += &hewn(
            &bronze,
            [-0.1 * r, -0.1 * r, up - 0.12 * r],
            [0.1 * r, 0.1 * r, up + 0.12 * r],
            0.04 * r,
        );
        s + &beam(
            &iron,
            [0., 0., up],
            [0., 0., self.ceiling + 0.02],
            0.06 * r,
            0.06 * r,
        )
    }
}
