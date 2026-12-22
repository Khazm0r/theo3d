//! Thick clay walls with deep arched recesses and pierced screens, star tiles
//! at the foot, paired columns below lobed arches and a ceiling of cedar.
use super::*;

pub(super) const STYLE: Style = Style {
    name: "desert",
    prefix: "ThDesert",
    arch: "round",
    roof: "beams",
    windows: "high",
    bay: 0.25,
    columns: 9.,
    thick: [0.06, 0.6, 2.2],
    lamp: ("ffdca8", 0.9),
    materials: r#"mat ThDesertWall d4a47c detail=stone frequency=.5 contrast=.1 bump=.05 rough=.92 smooth=40
mat ThDesertTrim f1e3c8 detail=stone frequency=1.2 contrast=.12 bump=.03 rough=.7 smooth=34
mat ThDesertClay a34a30 detail=stone frequency=1.4 contrast=.24 bump=.04 rough=.7 smooth=34
mat ThDesertTile 2592c6 detail=stone frequency=2.6 contrast=.24 bump=.012 rough=.27 smooth=20
mat ThDesertBlue 27509c detail=stone frequency=2.6 contrast=.3 bump=.012 rough=.3 smooth=20
mat ThDesertFloor cfa67c detail=stone frequency=.9 contrast=.2 bump=.015 rough=.34 smooth=30
material ThDesertWood {"color":"6b4027","roughness":0.7,"smooth":34,"detail":{"pattern":"bark","scale":3.2,"contrast":0.4,"bump":0.1,"axis":[1,0,0]}}
mat ThDesertBrass c98f3d detail=oxide frequency=3 contrast=.3 bump=.04 rough=.34 metal=.85 smooth=30
mat ThDesertFlame ffb866 glow=1.9,.86,.24 rough=.5"#,
};

/// Half the height of a motif along its length, both from -1 to 1.
type Motif = [[f64; 2]];
const TIP: f64 = 0.004;
/// Two squares, one of them turned, and the cross that four of them leave.
const STAR: &Motif = &[
    [-1., TIP],
    [-0.717, 0.287],
    [-0.697, 0.703],
    [-0.293, 0.707],
    [0., 1.],
    [0.293, 0.707],
    [0.697, 0.703],
    [0.717, 0.287],
    [1., TIP],
];
const CROSS: &Motif = &[
    [-1., TIP],
    [-0.707, 0.293],
    [-0.303, 0.293],
    [-0.283, 0.707],
    [0., 1.],
    [0.283, 0.707],
    [0.303, 0.293],
    [0.707, 0.293],
    [1., TIP],
];
const DIAMOND: &Motif = &[[-1., TIP], [0., 1.], [1., TIP]];
/// Eight equal sides. The narrow ends are the joints to the next one.
const OCTAGON: &Motif = &[
    [-1., TIP],
    [-0.99, 0.41],
    [-0.414, 1.],
    [0.414, 1.],
    [0.99, 0.41],
    [1., TIP],
];

/// A loft of any length, in pieces that fit into a line of the script.
fn long(mat: &str, rings: &[Vec<[f64; 3]>]) -> String {
    let most = 3600 / rings[0].len();
    let pieces = (rings.len() - 1).div_ceil(most);
    (0..pieces)
        .map(|i| {
            let end = ((i + 1) * most + 1).min(rings.len());
            loft(mat, &rings[i * most..end])
        })
        .collect()
}

/// A surface that carries a pattern: along, across and out of it.
type Face<'a> = &'a dyn Fn(f64, f64, f64) -> [f64; 3];

/// One row of motifs as a single part. `at` is the middle of the row, `r` half
/// a motif, `u` cuts the row off and `v` its height, `d` runs from back to front.
struct Row<'a> {
    motif: &'a Motif,
    first: f64,
    step: f64,
    at: f64,
    r: [f64; 2],
    u: [f64; 2],
    v: [f64; 2],
    d: [f64; 2],
}
impl Row<'_> {
    fn draw(&self, mat: &str, face: Face) -> String {
        let mut rings = vec![];
        let n = ((self.u[1] - self.first) / self.step).round() as usize;
        let [back, front] = self.d;
        // Between two motifs further apart the part runs below the surface.
        let gap = self.step - 2. * self.r[0];
        let sunk = (gap > 0.1 * self.step).then_some((0.02 * gap).max(2e-4));
        for i in 0..=n {
            let mid = self.first + i as f64 * self.step;
            let ends = |x: f64| sunk.map(|k| [x * (1. + k / self.r[0]), TIP, 0.7 * back]);
            let points = self.motif.iter().map(|[x, h]| [*x, *h, front]);
            for [x, h, front] in ends(-1.).into_iter().chain(points).chain(ends(1.)) {
                let u = mid + x * self.r[0];
                if u < self.u[0] - 1e-6 || u > self.u[1] + 1e-6 {
                    continue;
                }
                let h = (h * self.r[1]).max(3e-4);
                let [a, b] = [-h, h].map(|h| (self.at + h).clamp(self.v[0], self.v[1]));
                // A wedge is enough, its back lies in the wall.
                rings.push(vec![
                    face(u, 0.5 * (a + b), back),
                    face(u, b, front),
                    face(u, a, front),
                ]);
            }
        }
        if rings.len() < 2 {
            return String::new();
        }
        long(mat, &rings)
    }
}

/// Tiles of stars and crosses on a pale ground, `n` along and across.
/// The ground lies at `d`, the tiles stand out from it.
fn stars(mats: [&str; 3], face: Face, u: [f64; 2], v: [f64; 2], n: [usize; 2], d: f64) -> String {
    let [ground, star, cross] = mats;
    let step = [(u[1] - u[0]) / n[0] as f64, (v[1] - v[0]) / n[1] as f64];
    // A little larger than the tiles, whose cut edges would share its own.
    let [low, high] = [v[0] - 0.007, v[1] + 0.007];
    let ring = |u: f64| {
        [(low, -0.03), (high, -0.03), (high, d), (low, d)]
            .map(|(v, d)| face(u, v, d))
            .to_vec()
    };
    let mut s = loft(ground, &[ring(u[0] - 0.004), ring(u[1] + 0.004)]);
    let r = step.map(|s| 0.5 * s * 0.93);
    let row = |motif, first: f64, at: f64, out: f64| Row {
        motif,
        first,
        step: step[0],
        at,
        r,
        u,
        v,
        d: [-0.02, d + out],
    };
    for j in 0..n[1] {
        let at = v[0] + (j as f64 + 0.5) * step[1];
        s += &row(STAR, u[0] + 0.5 * step[0], at, 0.006).draw(star, face);
    }
    for j in 0..=n[1] {
        let at = v[0] + j as f64 * step[1];
        s += &row(CROSS, u[0], at, 0.006).draw(cross, face);
    }
    s
}

/// The same opening, larger by `m` on every side but the sill.
fn grown(o: Hole, m: f64, sill: f64) -> Hole {
    let flat = o.rise == 0.;
    Hole {
        half: o.half + m,
        sill,
        spring: if flat { o.spring + m } else { o.spring },
        rise: if flat { 0. } else { o.rise + m },
        ..o
    }
}

/// A straight strap between two points of a surface.
fn strap(mat: &str, face: Face, a: [f64; 2], b: [f64; 2], w: f64, d: [f64; 2]) -> String {
    let v = [b[0] - a[0], b[1] - a[1]];
    let k = 0.5 * w / (v[0] * v[0] + v[1] * v[1]).sqrt();
    let n = [-v[1] * k, v[0] * k];
    let ring = |p: [f64; 2]| {
        let [l, r] = [-1., 1.].map(|s| [p[0] + s * n[0], p[1] + s * n[1]]);
        vec![
            face(l[0], l[1], d[0]),
            face(r[0], r[1], d[0]),
            face(r[0], r[1], d[1]),
            face(l[0], l[1], d[1]),
        ]
    };
    loft(mat, &[ring(a), ring(b)])
}
/// The part of the line `n·p = c` inside a convex outline.
fn inside(outline: &[[f64; 2]], n: [f64; 2], c: f64) -> Option<[[f64; 2]; 2]> {
    let far = |p: [f64; 2]| n[0] * p[0] + n[1] * p[1] - c;
    let mut hits: Vec<[f64; 2]> = vec![];
    for (i, p) in outline.iter().enumerate() {
        let q = outline[(i + 1) % outline.len()];
        let (a, b) = (far(*p), far(q));
        if a * b < 0. {
            let t = a / (a - b);
            hits.push([p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])]);
        }
    }
    (hits.len() == 2).then(|| [hits[0], hits[1]])
}
/// Straps that cross in eight-pointed stars. `mid` is the centre of one star,
/// `cell` their distance. Every direction lies a little behind the other.
fn screen(
    mat: &str,
    face: Face,
    outline: &[[f64; 2]],
    mid: [f64; 2],
    cell: [f64; 2],
    w: f64,
    d: [f64; 2],
) -> String {
    let span = |k: usize| {
        let v = outline.iter().map(|p| p[k]);
        let lo = v.clone().fold(f64::MAX, f64::min);
        [lo, v.fold(f64::MIN, f64::max)]
    };
    let (sx, sz) = (span(0), span(1));
    let mut s = String::new();
    let mut lines = |n: [f64; 2], shifts: &[f64], layer: f64| {
        let ends = [sx, sz].map(|v| v.iter().map(|v| v.abs()).fold(0., f64::max));
        let far = (ends[0] * n[0].abs() + ends[1] * n[1].abs()).ceil() as i64 + 2;
        let base = n[0] * mid[0] + n[1] * mid[1];
        for k in -2 * far..=2 * far {
            for shift in shifts {
                let c = base + k as f64 + shift;
                if let Some([a, b]) = inside(outline, n, c) {
                    let v = [b[0] - a[0], b[1] - a[1]];
                    let l = (v[0] * v[0] + v[1] * v[1]).sqrt();
                    if l > 1.5 * w {
                        let e = v.map(|v| v / l * 0.3 * w);
                        s += &strap(
                            mat,
                            face,
                            [a[0] - e[0], a[1] - e[1]],
                            [b[0] + e[0], b[1] + e[1]],
                            w,
                            [d[0] + layer, d[1] - layer],
                        );
                    }
                }
            }
        }
    };
    let [p, q] = cell.map(|c| 1. / c);
    let step = (0.12 * (d[1] - d[0])).min(0.006);
    lines([p, 0.], &[-0.3536, 0.3536], 0.);
    lines([0., q], &[-0.3536, 0.3536], step);
    lines([p, q], &[0.5], 2. * step);
    lines([p, -q], &[0.5], 3. * step);
    s
}

/// How deep lobes or brackets may reach into an opening above people's heads.
fn lobe(o: Hole, deep: f64) -> f64 {
    let room = if o.rise > 0. {
        0.6 * (o.spring - 1.82)
    } else {
        0.45 * (o.spring - 1.85)
    };
    deep.min(room.max(0.02))
}

/// The openings between the columns and what stands above and below them.
struct Span {
    /// Radius of a shaft, and half the thickness of the wall above.
    r: f64,
    deep: f64,
    arch: Hole,
    /// Depth of the lobes, then half the length and thickness of the stone
    /// below two arches and its height.
    lobe: f64,
    wide: f64,
    thick: f64,
    stone: f64,
    /// How far the lobes continue below the start of the arch, then the height
    /// where the wall stands on its columns.
    drop: f64,
    foot: f64,
    crown: f64,
}

/// One kind of end wall: with the door, or closed behind a tiled recess.
struct Front {
    open: bool,
    hole: Hole,
    rim: f64,
    /// Half the width inside the tiled frame, its height and its band.
    frame: Option<[f64; 3]>,
    /// Half the width and the height of all that surrounds the opening.
    edge: [f64; 2],
}

impl Kit<'_> {
    pub(super) fn desert(&mut self) {
        let [width, _, height] = self.size;
        let (bay, t) = (self.bay, self.thick);
        let [wall, trim, wood] = ["Wall", "Trim", "Wood"].map(|r| self.mat(r));
        // Round beams or coffers lie above the free height.
        let depth = match self.roof {
            "beams" => (0.02 * width).clamp(0.12, 0.6).min(0.06 * height),
            "flat" => (0.012 * width).clamp(0.05, 0.36).min(0.04 * height),
            "pitched" => (0.024 * width).clamp(0.12, 0.7).min(0.07 * height),
            _ => 0.,
        };
        if self.roof == "pitched" {
            self.pitched(&wood, &trim, &wall, depth);
        } else {
            self.top += depth;
            self.ceiling += depth;
        }
        let top = self.top;
        let free = top.min(height);

        // A deep recess in every bay, with the window in its upper part.
        let frieze = (0.115 * free).clamp(0.14, 1.8);
        let hole = self.window(0.42 * bay, 0.2, 0.78);
        let seen = hole.unwrap_or_else(|| {
            let [sill, top] = [0.3, 0.78].map(|k| k * free);
            Hole::new(self.arch, 0.5 * bay, 0.42 * bay, sill, top)
        });
        let foot = (0.16 * free).clamp(0.3, 1.7).min(seen.sill - 0.06);
        let m = (0.12 * bay)
            .min(0.6 * (free - frieze - seen.top()))
            .max(0.04);
        let inner = 0.32 * t;
        let recess = Some(grown(seen, m, foot));
        let body = self.wall(&wall, bay, top, [0., inner + 0.01], recess, 0.)
            + &self.wall(&wall, bay, top, [inner, t], hole, 0.);
        self.model("Bay", true, &body);
        self.sides("Bay");

        let mut s = self.desert_dado([0., bay], foot);
        if self.q != Quality::Blockout {
            s += &self.desert_hood(seen, m, foot, 0.6 * inner);
            s += &self.desert_roll(&trim, seen, 0.2 * m, inner);
            // Below the window the plaster carries a flat net of stars.
            let a = seen.half + 0.55 * m;
            let b = (seen.sill - 0.5 * m).min(foot + 6. * a);
            if b - foot > 0.6 * a {
                let line = [[-a, foot], [a, foot], [a, b], [-a, b]].map(|[x, z]| [seen.mid + x, z]);
                let cell = [
                    2. * a / 3.,
                    (b - foot) / (1.5 * (b - foot) / a).round().max(1.),
                ];
                let mid = [seen.mid, foot + 0.5 * cell[1]];
                let w = 0.1 * cell[0];
                let d = [-0.02, (0.5 * w).clamp(0.012, 0.09)];
                let face = |u: f64, v: f64, d: f64| [u, inner - d, v];
                s += &screen(&wall, &face, &line, mid, cell, w, d);
                for (i, p) in line.iter().enumerate() {
                    // A flat border joins the ends of the net.
                    let d = [d[0], d[1] + 0.004 + 0.002 * (i % 2) as f64];
                    let ([a, b], q) = (*p, line[(i + 1) % 4]);
                    let k = if i % 2 == 0 {
                        [w * (1. - i as f64) * 0.8, 0.]
                    } else {
                        [0.; 2]
                    };
                    let from = [a - k[0], b];
                    let to = [q[0] + k[0], q[1]];
                    s += &strap(&wall, &face, from, to, 1.6 * w, d);
                }
            }
        }
        self.model("Face", false, &s);
        self.sides("Face");
        // The screen stands far outside, so that the wall shows its depth.
        let body = if hole.is_some() {
            self.desert_screen(seen, inner + 0.45 * (t - inner))
        } else {
            self.desert_blind(seen, inner)
        };
        if self.model("Screen", false, &body) {
            self.sides("Screen");
        }
        if let Some(h) = hole.filter(|_| self.glass) {
            let body = self.pane(h, 0.86 * t);
            self.model("Glass", false, &body);
            self.sides("Glass");
        }
        let body = self.desert_cornice([0., bay], free, frieze, 0.);
        self.model("Cornice", false, &body);
        self.sides("Cornice");

        let span = self.desert_span();
        self.desert_ends(foot, frieze, seen, m, &span);
        self.slab(&trim);
        self.desert_floor();
        if self.columns > 0 {
            self.desert_arcade(&span, depth, frieze);
        }

        match self.roof {
            "beams" => self.desert_beams(depth),
            "flat" => self.desert_coffers(depth),
            "pitched" => {
                let r = 0.45 * depth;
                let at = [0., 0., height + r];
                let sides = self.q.pick(8, 14, 22);
                let body = cylinder(&wood, at, r, width + 0.2, sides, " angle=0,90,0");
                self.model("Truss", false, &body);
                self.lines("Truss", 0., 0.);
            }
            "vault" => {
                self.vault(&[&wall], &trim);
                self.desert_sky();
            }
            _ => self.desert_merlons(),
        }
        let body = self.desert_lantern();
        self.fixtures(&body);
    }

    /// The pierced screen of an opening, `y` is its outer side.
    fn desert_screen(&self, o: Hole, y: f64) -> String {
        if self.q == Quality::Blockout {
            return String::new();
        }
        let tall = o.top() - o.sill;
        let cell = (0.48 * o.half).max(tall / 8.);
        let cell = 2. * o.half / (2. * o.half / cell).round().max(1.);
        // Only a very narrow opening stretches the stars.
        let cell = [cell, cell.max(tall / 12.)];
        let w = 0.13 * cell[0];
        screen(
            &self.mat("Trim"),
            &|u, v, d| [u, y - d, v],
            &o.path(self.q.pick(6, 12, 16), 0.),
            [o.mid, o.spring],
            cell,
            w,
            [-0.05_f64.max(0.8 * w), 0.],
        )
    }
    /// The same screen on tiles, where the wall behind it stays closed.
    fn desert_blind(&self, o: Hole, y: f64) -> String {
        let sill = o.sill - 0.006;
        let line = Hole { sill, ..o }.path(self.q.pick(6, 12, 16), 0.006);
        plate(&self.mat("Tile"), &line, [y - 0.012, y + 0.02]) + &self.desert_screen(o, y - 0.07)
    }
    /// Lobes around an opening that is `m` larger than `o`, on two small
    /// columns that stand on the ledge above the tiles.
    fn desert_hood(&self, o: Hole, m: f64, foot: f64, back: f64) -> String {
        let trim = self.mat("Trim");
        let o = grown(o, m, foot);
        let (deep, rim) = (0.75 * m, 0.5 * m);
        let drop = 0.24;
        let mut s = self.desert_lobes(&[&trim], o, 9, [deep, rim, drop], [-0.03, back]);
        let r = 0.2 * m;
        let z = o.spring - (drop * o.rise).max(0.3 * deep);
        if o.rise == 0. || z - foot < 12. * r {
            return s;
        }
        let up = z - foot;
        let line = [
            [0.1 * r, 0.],
            [1.6 * r, 0.],
            [1.6 * r, 0.7 * r],
            [1.2 * r, 1.1 * r],
            [r, 1.6 * r],
            [0.86 * r, up - 3. * r],
            [1.15 * r, up - 2.8 * r],
            [0.9 * r, up - 2.5 * r],
            [1.6 * r, up - 0.9 * r],
            [0.1 * r, up - 0.9 * r],
        ];
        let y = back.min(1.7 * r) - 1.7 * r;
        for side in [-1., 1.] {
            let x = o.mid + side * (o.half - 1.7 * r);
            s += &lathe(&trim, [x, y, foot - 0.005], &line, self.q.pick(6, 12, 20));
            let x = [o.half - deep - 0.02, o.half + rim].map(|a| o.mid + side * a);
            s += &block(
                &trim,
                [x[0].min(x[1]), y.min(0.) - 1.7 * r, z - 0.9 * r],
                [x[0].max(x[1]), back, z + 0.01],
            );
        }
        s
    }

    /// Star tiles between a dark skirting and a rounded ledge.
    fn desert_dado(&self, x: [f64; 2], h: f64) -> String {
        let [trim, tile, blue] = ["Trim", "Tile", "Blue"].map(|r| self.mat(r));
        let face = |u: f64, v: f64, d: f64| [u, -d, v];
        if self.q == Quality::Blockout {
            return block(&tile, [x[0], -0.02, 0.], [x[1], 0.02, h]);
        }
        let cap = (0.06 * h).clamp(0.02, 0.09);
        let edge = (0.13 * h).clamp(0.04, 0.2);
        let z = [edge, h - cap - 0.8 * edge];
        // Long walls get larger stars.
        let tall = z[1] - z[0];
        let rows = if x[1] - x[0] > 50. * tall {
            1
        } else {
            self.q.pick(2, 2, 3)
        };
        let step = tall / rows as f64;
        let n = ((x[1] - x[0]) / step).round().max(1.) as usize;
        let mut s = stars([&trim, &tile, &blue], &face, x, z, [n, rows], 0.014);
        s += &block(&blue, [x[0], -0.03, 0.], [x[1], 0.02, z[0]]);
        s += &block(&trim, [x[0], -0.018, z[1]], [x[1], 0.02, h - cap]);
        let small = 0.8 * edge;
        let n = n * (step / (1.1 * small)).round().clamp(1., 3.) as usize;
        let step = (x[1] - x[0]) / n as f64;
        let row = Row {
            motif: DIAMOND,
            first: x[0] + 0.5 * step,
            step,
            at: z[1] + 0.5 * small,
            r: [0.42 * step, 0.34 * small],
            u: x,
            v: [z[1], h],
            d: [-0.01, 0.024],
        };
        s += &row.draw(&self.mat("Clay"), &face);
        let ring = |x: f64| {
            [
                [0.02, 0.],
                [-0.03, 0.],
                [-0.055, 0.3],
                [-0.055, 0.7],
                [-0.03, 1.],
                [0.02, 1.],
            ]
            .map(|[y, k]| [x, y, h + 0.006 - cap + k * cap])
            .to_vec()
        };
        s + &loft(&trim, &[ring(x[0]), ring(x[1])])
    }

    /// Rows of small pointed niches, each one further out, below a flat band
    /// and above a line of diamonds. `y` is the face of the wall.
    fn desert_cornice(&self, x: [f64; 2], top: f64, h: f64, y: f64) -> String {
        let [trim, clay, tile] = ["Trim", "Clay", "Tile"].map(|r| self.mat(r));
        let out = (0.024 * self.size[0]).clamp(0.05, 0.55).min(0.42 * h);
        let l = x[1] - x[0];
        if self.q == Quality::Blockout {
            return block(&trim, [x[0], y - out, top - 0.5 * h], [x[1], y + 0.02, top]);
        }
        let band = 0.13 * h;
        let mut s = block(
            &trim,
            [x[0], y - out - 0.012, top - band],
            [x[1], y + 0.02, top],
        );
        let tiers = 3;
        let tall = 0.21 * h;
        let n = (l / (1.05 * tall)).round().max(1.);
        let m = if n > 150. { 2 } else { self.q.pick(2, 4, 6) };
        for i in 0..tiers {
            let high = top - band - i as f64 * tall;
            let front = y - out * (tiers - i) as f64 / tiers as f64;
            let lip = 0.7 * out / tiers as f64;
            let shift = if i % 2 == 0 { 0. } else { 0.5 };
            let rings: Vec<_> = (0..=n as usize * m)
                .map(|j| {
                    let u = j as f64 / m as f64;
                    let k = (2. * (u + shift).fract() - 1.).abs();
                    let low = high - tall * (0.3 + 1.05 * k * k);
                    let x = x[0] + u * l / n;
                    vec![
                        [x, front + lip, low],
                        [x, front, low + 0.28 * tall],
                        [x, front, high + 0.01],
                        [x, y + 0.02, high + 0.01],
                    ]
                })
                .collect();
            s += &long(&trim, &rings);
        }
        // A painted line closes it towards the plain wall.
        let z = [top - h, top - h + 0.13 * h];
        s += &block(&tile, [x[0], y - 0.012, z[0]], [x[1], y + 0.02, z[1]]);
        let n = (l / (1.4 * (z[1] - z[0]))).round().max(1.);
        let row = Row {
            motif: DIAMOND,
            first: x[0] + 0.5 * l / n,
            step: l / n,
            at: 0.5 * (z[0] + z[1]),
            r: [0.46 * l / n, 0.4 * (z[1] - z[0])],
            u: x,
            v: z,
            d: [-0.01, 0.018],
        };
        s += &row.draw(&trim, &|u, v, d| [u, y - d, v]);
        for z in z {
            let k = (0.018 * h).max(0.005);
            s += &block(&clay, [x[0], y - 0.024, z - k], [x[1], y + 0.02, z + k]);
        }
        s
    }

    /// A band around an arch whose inner edge is cut into `n` round lobes. It
    /// continues below the start of the arch by `drop` of its rise, which draws
    /// a horseshoe. A flat opening gets a bracket in both corners instead.
    fn desert_lobes(
        &self,
        mats: &[&str],
        o: Hole,
        n: usize,
        [deep, rim, drop]: [f64; 3],
        y: [f64; 2],
    ) -> String {
        let mut s = String::new();
        let m = self.q.pick(3, 6, 10);
        if o.rise == 0. {
            s += &block(
                mats[0],
                [o.mid - o.half - rim, y[0], o.spring - 0.01],
                [o.mid + o.half + rim, y[1], o.spring + rim],
            );
            let mat = mats[mats.len() - 1];
            // Three rolls above each other, the upper ones reach further.
            let k = (2.2 * deep)
                .min(0.4 * o.half)
                .min(0.3 * (o.spring - o.sill));
            for side in [-1., 1.] {
                let mut rings = vec![];
                for i in 0..3 {
                    for j in 0..=m {
                        let v = 0.04 + 0.92 * j as f64 / m as f64;
                        let round = (1. - (2. * v - 1.).powi(2)).sqrt();
                        let out = (0.43 * (3 - i) as f64 - 0.2 * (1. - round)) * k;
                        let z = o.spring + 0.01 - (i as f64 + v) * k / 3.;
                        let [a, b] = [0.01, -out].map(|u| o.mid + side * (o.half + u));
                        let [f, t] = [y[0] + 0.01, y[1] - 0.004];
                        rings.push(vec![[a, f, z], [b, f, z], [b, t, z], [a, t, z]]);
                    }
                }
                s += &loft(mat, &rings);
            }
            return s;
        }
        let end = (o.point / (1. + o.point)).acos();
        let low = -(drop * end.sin()).min(0.9).asin();
        let at = |f: f64, off: f64| {
            let side = if f < 0.5 { -1. } else { 1. };
            let angle = end - (2. * f - 1.).abs() * (end - low);
            // Outside, the jamb goes straight down.
            let turn = if off > 0. { angle.max(0.) } else { angle };
            let x = (1. + o.point) * turn.cos() - o.point;
            // Both edges end at the same height, on the stone below.
            let lift = if angle < 0. { 0. } else { off };
            [
                o.mid + side * x * (o.half + off),
                o.spring + angle.sin() / end.sin() * (o.rise + lift),
            ]
        };
        // Both curves have flat facets, this keeps the lobes below the wall.
        let below = 0.008 + 0.007 * o.half;
        for i in 0..n {
            let rings: Vec<_> = (0..=m)
                .map(|j| {
                    let k = j as f64 / m as f64;
                    let f = (i as f64 + k) / n as f64;
                    let round = (1. - (2. * k - 1.).powi(2)).max(0.).sqrt();
                    let inner = -deep * (1. - round) - below;
                    let ([a, b], [c, d]) = (at(f, inner), at(f, rim));
                    vec![[a, y[0], b], [c, y[0], d], [c, y[1], d], [a, y[1], b]]
                })
                .collect();
            s += &loft(mats[i % mats.len()], &rings);
        }
        s
    }

    /// A round moulding of radius `r` on a wall face around an opening.
    fn desert_roll(&self, mat: &str, o: Hole, r: f64, y: f64) -> String {
        let n = self.q.pick(6, 12, 18);
        let arc = [0., 0.2, 0.4, 0.6, 0.8, 1.].map(|k| libm::sincos(std::f64::consts::PI * k));
        let paths = arc.map(|(_, c)| o.path(n, (0.9 + c) * r));
        let rings: Vec<_> = (0..paths[0].len())
            .map(|i| {
                let points = arc.iter().zip(&paths);
                points
                    .map(|((s, _), p)| [p[i][0], y + 0.01 - s * r, p[i][1]])
                    .collect()
            })
            .collect();
        loft(mat, &rings)
    }

    /// The opening of an end wall and the frame that fits around it, below `low`.
    fn desert_front(&self, open: bool, free: f64, low: f64) -> Front {
        let [half, height] = [self.half[0], self.size[2]];
        let mut hole = self.door(0.2, 1.3, 5., 1.7);
        if !open {
            let wide = 0.56 * half;
            let top = (0.68 * free).max(0.6 * height).min(2.6 * wide.max(0.9));
            hole = Hole::new(self.arch, hole.mid, wide, 0., top);
        }
        let rim = (0.24 * hole.half).clamp(0.1, 0.8);
        let [a, z] = [hole.half, hole.top()].map(|v| v + 1.35 * rim);
        let band = (0.7 * rim).max(0.12);
        // Where the roof or the cornice begins, seen from the middle.
        let limit = if self.roof == "vault" {
            let k = ((a + band) / half).min(1.);
            self.top + self.rise * (1. - k * k).sqrt()
        } else {
            low
        };
        let fits = a + 1.2 * band < 0.94 * half && z + 1.2 * band < limit;
        let frame = (self.q != Quality::Blockout && fits).then_some([a, z, band]);
        let edge = match frame {
            Some(_) => [a + 1.1 * band, z + 1.1 * band],
            None => [hole.half + 0.5 * rim, hole.top() + rim],
        };
        Front {
            open,
            hole,
            rim,
            frame,
            edge,
        }
    }

    /// Tiles and cornice of the end walls as one model that both sides of all
    /// ends share. Returns how far it reaches from the corner on each of them.
    fn desert_strips(&mut self, fronts: &[Front], [foot, free, frieze]: [f64; 3]) -> Vec<f64> {
        let t = self.thick;
        let flanks: Vec<_> = fronts.iter().map(|f| self.half[0] - f.edge[0]).collect();
        let mut least = flanks.iter().copied().fold(f64::MAX, f64::min);
        // What a longer side has left over must have room for some whole stars.
        let few = 0.8 * foot;
        if flanks.iter().any(|f| f - least > 1e-6 && f - least < few) {
            least -= few;
        }
        if least < foot {
            return vec![t; fronts.len()];
        }
        let unit = least / (least / (30. * foot)).ceil();
        let body =
            self.desert_dado([0., unit], foot) + &self.desert_cornice([0., unit], free, frieze, 0.);
        self.model("Strip", false, &body);
        let gates = self.gates();
        let mut ends = vec![];
        for (front, flank) in fronts.iter().zip(flanks) {
            let mut n = (flank / unit + 1e-6).floor();
            let rest = flank - n * unit;
            if rest > 1e-6 && rest < few - 1e-6 {
                n -= 1.;
            }
            for (side, _) in [-1., 1.]
                .into_iter()
                .zip(gates)
                .filter(|g| g.1 == front.open)
            {
                for i in 0..n as usize {
                    let far = self.half[0] - i as f64 * unit;
                    for x in [far, unit - far] {
                        let yaw = if side < 0. { 180. } else { 0. };
                        let at = [-side * x, side * self.half[1]];
                        self.text += &self.site.put("Strip", at[0], at[1], yaw);
                    }
                }
            }
            ends.push(t + n * unit);
        }
        ends
    }

    /// The gate in a tiled frame, or a tall tiled recess where no door is.
    fn desert_ends(&mut self, foot: f64, frieze: f64, seen: Hole, m: f64, span: &Span) {
        let [half, height] = [self.half[0], self.size[2]];
        let t = self.thick;
        let [wall, trim, clay, tile, blue] =
            ["Wall", "Trim", "Clay", "Tile", "Blue"].map(|r| self.mat(r));
        let fine = self.q != Quality::Blockout;
        let l = self.end_length();
        let high = self.ends_top();
        let free = self.top.min(height);
        let low = free - frieze;
        let deep = 0.42 * t;
        let gates = self.gates();
        let fronts: Vec<_> = [true, false]
            .into_iter()
            .filter(|open| gates.contains(open))
            .map(|open| self.desert_front(open, free, low))
            .collect();
        let strips = self.desert_strips(&fronts, [foot, free, frieze]);
        for (front, start) in fronts.into_iter().zip(strips) {
            let Front {
                open,
                hole: o,
                rim,
                frame,
                edge,
            } = front;
            let (part, faced) = if open {
                ("Door", "Gate")
            } else {
                ("End", "Back")
            };
            let body = if open {
                self.wall(&wall, l, high, [0., t], Some(o), 0.)
            } else {
                self.wall(&wall, l, high, [0., deep + 0.01], Some(o), 0.)
                    + &block(&wall, [0., deep, 0.], [l, t, high])
            };
            self.model(part, true, &body);

            let back = if open { t + 0.03 } else { 0.6 * deep };
            let mut s = String::new();
            if fine {
                let drop = if o.rise > 0. {
                    ((o.spring - 1.95) / o.rise).clamp(0., 0.3)
                } else {
                    0.
                };
                let lobe = lobe(o, (0.13 * o.half).min(0.3));
                let y = [-0.04, back];
                s += &self.desert_lobes(&[&trim, &clay], o, 11, [lobe, rim, drop], y);
            } else {
                s += &self.frame(&trim, o, -0.01, rim, [-0.04, back]);
            }
            // A band of tiles frames the arch.
            if let Some([a, z, band]) = frame {
                s += &self.desert_frame(o.mid, a, z, band);
                // Stars in the corners above the arch.
                let r = 0.42 * rim;
                if o.rise > 0. {
                    for side in [-1., 1.] {
                        let at = [o.mid + side * (a - 1.6 * r), z - 1.6 * r];
                        s += &self.desert_star(at, r, 0., [0., l]);
                    }
                }
            }
            let flanks = [[start, o.mid - edge[0]], [o.mid + edge[0], l - start]];
            for x in flanks.into_iter().filter(|x| x[1] - x[0] > 1e-6) {
                s += &self.desert_dado(x, foot);
                if edge[1] > low {
                    s += &self.desert_cornice(x, free, frieze, 0.);
                }
            }
            if edge[1] <= low {
                s += &self.desert_cornice([start, l - start], free, frieze, 0.);
            }
            if !open {
                s += &plate(
                    &blue,
                    &o.path(self.q.pick(6, 12, 20), 0.),
                    [deep - 0.01, deep + 0.02],
                );
            }
            if !open && fine {
                let size = 0.9_f64.max(0.1 * o.half).min(0.4 * o.half);
                let n = 2 * (o.half / size).round() as usize + 1;
                let step = 2. * o.half / n as f64;
                let up = (o.spring / step).round().clamp(1., 24.) as usize;
                let u = [o.mid - o.half, o.mid + o.half];
                let v = [0., o.spring];
                let mats = [trim.as_str(), &tile, &blue];
                s += &stars(mats, &|u, v, d| [u, deep - d, v], u, v, [n, up], 0.014);
                if o.rise > 0. {
                    let at = [o.mid, o.spring + 0.45 * o.rise];
                    s += &self.desert_star(at, 0.32 * o.half, deep, [0., l]);
                }
            }
            if fine {
                // The aisles end in a closed window, the nave in a gallery.
                let inner = if self.columns > 0 {
                    self.aisle + span.deep
                } else {
                    edge[0]
                };
                let room = half - inner;
                let k = (0.3 * room / seen.half).min(1.);
                // On a very long wall a tiny window is lost, and so is the
                // precision of its bars.
                if k * seen.half > 0.12_f64.max(0.0016 * l) {
                    for side in [-1., 1.] {
                        let o = Hole {
                            mid: o.mid + side * (inner + 0.5 * room),
                            half: k * seen.half,
                            spring: seen.top() - k * seen.rise,
                            rise: k * seen.rise,
                            ..seen
                        };
                        s += &self.desert_blind(o, 0.);
                        s += &self.desert_hood(o, k * m, foot, 0.02);
                    }
                }
                let room = low - edge[1];
                let wide = if self.columns > 0 {
                    self.aisle - span.deep
                } else {
                    0.
                };
                if wide > 0. && room > 0.12 * free {
                    let z = [edge[1] + 0.2 * room, low - 0.14 * room];
                    s += &self.desert_gallery([o.mid - wide, o.mid + wide], z);
                }
                let peak = match self.roof {
                    "vault" => [edge[1].max(free), height],
                    "pitched" => [self.top, self.ceiling - 0.1 * (self.ceiling - self.top)],
                    _ => [0.; 2],
                };
                let r = 0.24 * (peak[1] - peak[0]);
                if r > 0.1 {
                    let at = [o.mid, peak[0] + 0.45 * (peak[1] - peak[0])];
                    s += &self.desert_star(at, r, 0., [0., l]);
                }
            }
            if self.columns > 0 {
                // The last arches rest on brackets.
                let r = span.r;
                let ring = |a: f64, out: f64, z: f64| {
                    [[-a, 0.02], [a, 0.02], [a, -out], [-a, -out]].map(|[x, y]| [x, y, z])
                };
                let out = span.wide;
                let z = span.foot;
                for side in [-1., 1.] {
                    let rings = [
                        ring(0.5 * r, 0.3 * r, z - 5.5 * r),
                        ring(1.3 * r, 1.2 * r, z - 3. * r),
                        ring(1.62 * r, 0.7 * out, z - 1.7 * r),
                        ring(span.thick, out, z - 0.6 * r),
                        ring(span.thick, out, z),
                    ];
                    let rings: Vec<_> = rings
                        .iter()
                        .map(|r| {
                            r.map(|[x, y, z]| [o.mid + side * self.aisle + x, y, z])
                                .to_vec()
                        })
                        .collect();
                    s += &loft(&trim, &rings);
                }
            }
            self.model(faced, false, &s);
            for (near, _) in [true, false].into_iter().zip(gates).filter(|g| g.1 == open) {
                self.end(part, near);
                self.end(faced, near);
            }
        }
    }

    /// A band of tiles beside and above an arch, between two pale lines.
    fn desert_frame(&self, mid: f64, a: f64, z: f64, band: f64) -> String {
        let [trim, tile, blue] = ["Trim", "Tile", "Blue"].map(|r| self.mat(r));
        let mats = [trim.as_str(), &tile, &blue];
        let mut s = String::new();
        let n = ((z + band) / band).round().max(1.) as usize;
        for side in [-1., 1.] {
            let v = [mid + side * a, mid + side * (a + band)];
            let v = [v[0].min(v[1]), v[0].max(v[1])];
            s += &stars(mats, &|u, v, d| [v, -d, u], [0., z + band], v, [n, 1], 0.02);
        }
        let n = (2. * a / band).round().max(1.) as usize;
        let u = [mid - a, mid + a];
        s += &stars(mats, &|u, v, d| [u, -d, v], u, [z, z + band], [n, 1], 0.02);
        let k = 0.1 * band;
        for (a, z) in [(a, z), (a + band, z + band)] {
            for x in [mid - a, mid + a] {
                s += &block(&trim, [x - k, -0.045, 0.], [x + k, 0.02, z + k]);
            }
            s += &block(&trim, [mid - a, -0.041, z - k], [mid + a, 0.02, z + k]);
        }
        s
    }

    /// Small blind arches side by side, cut out of one pale board.
    fn desert_gallery(&self, x: [f64; 2], z: [f64; 2]) -> String {
        let [trim, clay, tile, blue] = ["Trim", "Clay", "Tile", "Blue"].map(|r| self.mat(r));
        let l = x[1] - x[0];
        let h = z[1] - z[0];
        let n = (l / (0.62 * h)).round().max(1.);
        let step = l / n;
        let o = Hole::new(self.arch, 0.5, 0.72, 0., 0.86 * h / step);
        let mut line = vec![[0., 0.]];
        let arch = o.curve(self.q.pick(4, 8, 14), 0.);
        line.push([arch[0][0] - 0.01, 0.]);
        line.extend(&arch);
        line.push([arch[arch.len() - 1][0] + 0.01, 0.]);
        let mut rings = vec![];
        for i in 0..n as usize {
            for [u, v] in &line {
                let [x, low] = [x[0] + (i as f64 + u) * step, z[0] + v * step];
                rings.push(
                    [[-0.05, low], [-0.05, z[1]], [0.02, z[1]], [0.02, low]]
                        .map(|[y, z]| [x, y, z])
                        .to_vec(),
                );
            }
        }
        let last = [[-0.05, z[0]], [-0.05, z[1]], [0.02, z[1]], [0.02, z[0]]];
        rings.push(last.map(|[y, z]| [x[1], y, z]).to_vec());
        let mut s = long(&trim, &rings);
        // The layers end one behind the other, an arch may show them from the side.
        s += &block(
            &blue,
            [x[0] + 0.01, -0.012, z[0]],
            [x[1] - 0.01, 0.02, z[1] - 0.01],
        );
        let r = 0.24 * step;
        let row = Row {
            motif: STAR,
            first: x[0] + 0.5 * step,
            step,
            at: z[0] + 0.48 * h,
            r: [r, r],
            u: x,
            v: z,
            d: [-0.01, 0.024],
        };
        s += &row.draw(&tile, &|u, v, d| [u, -d, v]);
        for (z, out) in [(z[0], 0.075), (z[1], 0.065)] {
            let k = 0.035 * h;
            s += &block(
                &clay,
                [x[0] - 0.01, -out, z - k],
                [x[1] + 0.01, 0.02, z + k],
            );
        }
        s
    }

    /// Stars on top of each other, smaller and smaller. `u` cuts them off along the wall.
    fn desert_star(&self, at: [f64; 2], r: f64, y: f64, u: [f64; 2]) -> String {
        let mut s = String::new();
        let parts = [
            ("Trim", 1.),
            ("Blue", 0.88),
            ("Trim", 0.6),
            ("Clay", 0.48),
            ("Brass", 0.2),
        ];
        for (i, (role, k)) in parts.into_iter().enumerate() {
            let row = Row {
                motif: STAR,
                first: at[0],
                step: 1e9,
                at: at[1],
                r: [k * r; 2],
                u,
                v: [at[1] - r, at[1] + r],
                d: [-0.02, 0.022 + 0.007 * i as f64],
            };
            s += &row.draw(&self.mat(role), &|u, v, d| [u, y - d, v]);
        }
        s
    }

    /// Eight-sided slabs with small inlays, and a mosaic along the middle.
    fn desert_floor(&mut self) {
        if self.q == Quality::Blockout {
            return;
        }
        let [floor, trim, clay, tile, blue] =
            ["Floor", "Trim", "Clay", "Tile", "Blue"].map(|r| self.mat(r));
        let (half, bay) = (self.half[0], self.bay);
        let face = |u: f64, v: f64, d: f64| [v, u, d];
        let mut s = String::new();
        let mut runner = 0.;
        let line = (0.006 * self.size[0]).clamp(0.03, 0.14);
        if half >= 1.5 {
            let wide = (0.17 * half).min(2.8);
            let size = self
                .q
                .pick(0.9, 0.9, 0.6_f64)
                .max(bay / 60.)
                .min(0.7 * wide);
            let n = 2 * (wide / size - 0.5).round().max(1.) as usize + 1;
            let step = 2. * wide / n as f64;
            let along = (bay / step).round().clamp(1., 80.) as usize;
            s += &stars(
                [&trim, &tile, &clay],
                &face,
                [0., bay],
                [-wide, wide],
                [along, n],
                -0.006,
            );
            runner = wide + line;
            for side in [-1., 1.] {
                let x = [side * wide, side * runner];
                s += &block(
                    &blue,
                    [x[0].min(x[1]), 0., -0.03],
                    [x[0].max(x[1]), bay, 0.],
                );
            }
        }
        let step = (0.075 * self.size[0])
            .clamp(0.4, 1.9)
            .max(half / 16.)
            .max(bay / 40.);
        let along = (bay / step).round().max(1.);
        let across = ((half - runner) / step).round().max(1.);
        let step = [bay / along, (half - runner) / across];
        let r = step.map(|s| 0.5 * s - 0.004);
        for side in [-1., 1.] {
            let x = [side * runner, side * half];
            let v = [x[0].min(x[1]), x[0].max(x[1])];
            for j in 0..across as usize {
                let row = Row {
                    motif: OCTAGON,
                    first: 0.5 * step[0],
                    step: step[0],
                    at: v[0] + (j as f64 + 0.5) * step[1],
                    r,
                    u: [0., bay],
                    v,
                    d: [-0.03, 0.],
                };
                s += &row.draw(&floor, &face);
            }
            for j in 0..=across as usize {
                let row = Row {
                    motif: DIAMOND,
                    first: 0.,
                    step: step[0],
                    at: v[0] + j as f64 * step[1],
                    r: step.map(|s| 0.293 * s - 0.01),
                    u: [0., bay],
                    v,
                    d: [-0.03, 0.],
                };
                s += &row.draw(&clay, &face);
            }
        }
        self.model("Paving", false, &s);
        self.bays("Paving", 0., 0.);
    }

    /// The measures of the arches between the columns.
    fn desert_span(&self) -> Span {
        let bay = self.bay;
        let crown = self.crown(0.);
        let r = (0.018 * crown).clamp(0.07, 0.6).min(0.055 * bay);
        let high = (0.76 * crown).max((0.96 * crown - 0.04).min(2.7));
        let mut arch = Hole::new(self.arch, 0.5 * bay, bay - 5.4 * r, 0.2 * crown, high).passable();
        if arch.rise > 0. && arch.spring < 1.87 {
            // Low rooms keep a hint of an arch, people pass below its foot.
            arch.spring = 1.87_f64.min(high - 0.08);
            arch.rise = high - arch.spring;
        }
        let drop = if arch.rise > 0. {
            ((arch.spring - 2.) / arch.rise).clamp(0., 0.32)
        } else {
            0.
        };
        let foot = arch.spring - drop * arch.rise;
        let lobe = lobe(arch, (0.085 * arch.half).min(0.12 * bay));
        Span {
            r,
            deep: 1.55 * r,
            arch,
            lobe,
            wide: (0.55 * bay - 0.94 * arch.half)
                .min(0.5 * bay - arch.half + 3. * lobe)
                .min(0.5 * bay - 0.31)
                .max(3.1 * r),
            // It stands out from the lobes above it.
            thick: (1.84 * r).max(1.55 * r + 0.045),
            stone: (1.7 * r).min(0.1 * foot).min((foot - 1.81).max(0.05)),
            drop,
            foot,
            crown,
        }
    }

    /// Slender columns in pairs, and lobed arches of two colours above them.
    fn desert_arcade(&mut self, span: &Span, depth: f64, frieze: f64) {
        let [wall, trim, clay, tile] = ["Wall", "Trim", "Clay", "Tile"].map(|r| self.mat(r));
        let bay = self.bay;
        let fine = self.q != Quality::Blockout;
        let Span {
            r,
            deep,
            arch,
            lobe,
            wide,
            thick,
            stone,
            drop,
            foot,
            crown,
        } = *span;

        // Two shafts share a plinth, a block and the stone below the arch.
        let sides = self.q.pick(8, 16, 32);
        let gap = 1.5 * r;

        let cap = (2.4 * r).min(0.12 * foot);
        let up = foot - stone - cap;
        let scale =
            |line: &[[f64; 2]]| -> Vec<_> { line.iter().map(|p| p.map(|v| v * r)).collect() };
        let base = scale(&[
            [0.1, 0.45],
            [1.34, 0.45],
            [1.4, 0.62],
            [1.34, 0.8],
            [1.12, 0.86],
            [1.1, 1.],
            [1.2, 1.1],
            [1.16, 1.24],
            [1.02, 1.36],
            [0.1, 1.36],
        ]);
        let neck = scale(&[
            [0.1, -0.34],
            [0.9, -0.34],
            [1.08, -0.22],
            [1.08, -0.12],
            [0.9, 0.],
            [0.1, 0.],
        ]);
        let mut s = block(
            &clay,
            [-1.5 * r, -gap - 1.5 * r, 0.],
            [1.5 * r, gap + 1.5 * r, 0.5 * r],
        );
        for y in [-gap, gap] {
            s += &lathe(&trim, [0., y, 0.], &base, sides);
            s += &self.desert_shaft(&trim, y, r, [1.3 * r, up - 0.2 * r]);
            s += &lathe(&tile, [0., y, up], &neck, sides);
            // From round to square.
            let n = 4 * self.q.pick(2, 4, 8);
            let bell = [
                (0., 0.86, 0.),
                (0.2, 0.92, 0.16),
                (0.7, 1.14, 0.42),
                (0.94, 1.38, 0.62),
                (0.94, 1.38, 1.),
            ];
            let rings = bell.map(|(k, a, z)| {
                (0..n)
                    .map(|i| {
                        let turn = std::f64::consts::TAU * (i as f64 + 0.5) / n as f64;
                        let (sn, cs) = libm::sincos(turn);
                        let q = a * r * (1. + k * (1. / sn.abs().max(cs.abs()) - 1.));
                        [cs * q, y + sn * q, up - 0.01 + z * (cap + 0.015)]
                    })
                    .collect::<Vec<_>>()
            });
            s += &loft(&trim, &rings);
        }

        let k = foot - stone;
        let rings = [
            (1.62 * r, gap + 1.6 * r, k),
            (1.62 * r, gap + 1.6 * r, k + 0.3 * stone),
            (thick, wide, k + 0.7 * stone),
            (thick, wide, foot),
        ]
        .map(|(a, b, z)| vec![[-a, -b, z], [a, -b, z], [a, b, z], [-a, b, z]]);
        s += &loft(&trim, &rings);
        self.model("Column", true, &s);

        // The wall above stands on them. Its boxes leave the passage free.
        let lift = match self.roof {
            "beams" | "flat" => depth,
            _ => 0.,
        };
        let high = crown + lift;
        let mut s = String::new();
        for x in [[0., arch.mid - arch.half], [arch.mid + arch.half, bay]] {
            s += &block(&wall, [x[0], -deep, foot], [x[1], deep, high]);
        }
        let rings: Vec<_> = arch
            .curve(self.q.pick(6, 14, 24), 0.)
            .iter()
            .map(|[x, z]| {
                [[-deep, *z], [deep, *z], [deep, high], [-deep, high]]
                    .map(|[y, z]| [*x, y, z])
                    .to_vec()
            })
            .collect();
        s += &loft(&wall, &rings);
        self.model("Beam", true, &s);

        let mut s = String::new();
        if matches!(self.roof, "open" | "pitched") {
            let y = deep + 0.05;
            s += &block(&trim, [0., -y, crown - 0.01], [bay, y, crown + 0.5 * r]);
        }
        if fine {
            let rim = (2.1 * r).min(crown - arch.top() - 0.02);

            let y = [-deep - 0.03, deep + 0.03];
            s += &self.desert_lobes(&[&trim, &clay], arch, 11, [lobe, rim, drop], y);
            let frieze = frieze.min(0.12 * crown).min(crown - arch.top() - 0.6 * rim);
            if frieze > 0.08 {
                s += &self.desert_cornice([0., bay], crown, frieze, -deep);
            }
            // Half a star on both sides joins with the one of the next bay.
            let low = crown - frieze;
            let z = (arch.top() - 0.1 * arch.rise).min(low);
            let away = (0.25 * bay * bay + (z - arch.spring).powi(2)).sqrt();
            let room = if arch.rise > 0. {
                away - arch.half - rim
            } else {
                0.4 * bay
            };
            let z = z + 0.1 * room;
            let q = (0.8 * room).min(0.85 * (low - z)).min(0.16 * bay);
            if q > 0.06 && (arch.rise > 0. || z - q > arch.spring + rim) {
                for x in [0., bay] {
                    s += &self.desert_star([x, z], q, -deep, [0., bay]);
                }
            }
        }
        if self.model("Arch", false, &s) {
            let half = std::mem::replace(&mut self.half[0], self.aisle);
            self.sides("Arch");
            self.half[0] = half;
        }
        for x in [-self.aisle, self.aisle] {
            self.lines("Column", x, 0.);
            self.bays("Beam", x, 90.);
        }
    }

    /// A shaft with ridges that wind around it.
    fn desert_shaft(&self, mat: &str, y: f64, r: f64, z: [f64; 2]) -> String {
        let (ridges, k, n) = self.q.pick((8, 1, 1), (8, 3, 14), (12, 4, 28));
        let count = ridges * k;
        let rings: Vec<_> = (0..=n)
            .map(|j| {
                let f = j as f64 / n as f64;
                // Both ends are plain circles, which also closes them well.
                let deep = if j == 0 || j == n { 0. } else { 0.13 };
                (0..count)
                    .map(|i| {
                        let phase = (i % k) as f64 / k as f64;
                        let cut = deep * (std::f64::consts::PI * phase).sin();
                        let turn = (i as f64 / count as f64 + 0.75 * f) * std::f64::consts::TAU;
                        let (sn, cs) = libm::sincos(turn);
                        let a = r * (1. - 0.12 * f) * (1. - cut);
                        [cs * a, y + sn * a, z[0] + f * (z[1] - z[0])]
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        loft(mat, &rings)
    }

    /// Round beams across the room with painted ends, below boards with stars.
    fn desert_beams(&mut self, depth: f64) {
        let [wood, tile, trim, clay] = ["Wood", "Tile", "Trim", "Clay"].map(|r| self.mat(r));
        let [width, _, height] = self.size;
        let bay = self.bay;
        let out = self.half[0] + self.thick;
        let r = 0.5 * depth;
        let n = (bay / (3.8 * depth).max(0.45)).round().clamp(1., 24.) as usize;
        let step = bay / n as f64;
        let sides = self.q.pick(6, 12, 24);
        let top = height + depth;
        let mut s = block(&wood, [-out, 0., top], [out, bay, top + 0.25]);
        for i in 0..n {
            let at = |x: f64| [x, i as f64 * step, height + r];
            s += &cylinder(&wood, at(0.), r, width + 0.2, sides, " angle=0,90,0");
            if self.q == Quality::Blockout {
                continue;
            }
            for side in [-1., 1.] {
                for (k, mat) in [(0., &trim), (1., &tile), (2., &trim)] {
                    let x = side * (0.33 * width - 2.2 * depth - 0.45 * k * depth);
                    let wide = r + (0.03 * r).max(0.005);
                    s += &cylinder(mat, at(x), wide, 0.3 * depth, sides, " angle=0,90,0");
                }
            }
            let q = 0.34 * (step - depth);
            let k = (width / (2.9 * q)).round().clamp(1., 64.);
            let row = Row {
                motif: STAR,
                first: 0.5 * width / k - 0.5 * width,
                step: width / k,
                at: (i as f64 + 0.5) * step,
                r: [q; 2],
                u: [-0.5 * width, 0.5 * width],
                v: [0., bay],
                d: [-0.02, 0.012],
            };
            let face = |u: f64, v: f64, d: f64| [u, v, top - d];
            s += &row.draw(if i % 2 == 0 { &tile } else { &clay }, &face);
            let small = Row {
                motif: DIAMOND,
                first: -0.5 * width,
                r: [0.36 * q; 2],
                ..row
            };
            s += &small.draw(&trim, &face);
        }
        self.model("Roof", false, &s);
        self.bays("Roof", 0., 0.);
        self.cap(&wood, top, top + 0.24);
    }

    /// A net of wooden straps in stars, below painted boards.
    fn desert_coffers(&mut self, depth: f64) {
        let [wood, tile, brass, trim] = ["Wood", "Tile", "Brass", "Trim"].map(|r| self.mat(r));
        let [width, _, height] = self.size;
        let bay = self.bay;
        let out = self.half[0] + self.thick;
        let top = height + depth;
        let cover = (0.02 * width).clamp(0.2, 1.);
        let mut s = block(&trim, [-out, 0., top], [out, bay, top + cover]);
        if self.q != Quality::Blockout {
            let cell = (0.12 * width).clamp(0.9, 4.).max(width / 40.);
            let ny = (bay / cell.max(bay / 10.)).round().max(1.);
            // Four straps for each star, a model has 256 parts at most.
            let nx = (width / (bay / ny)).round().clamp(1., 58. - ny);
            let cell = [width / nx, bay / ny];
            let half = 0.5 * width;
            let line = [[-half, 0.], [half, 0.], [half, bay], [-half, bay]];
            let mid = [0.5 * cell[0] - half, 0.5 * cell[1]];
            let w = 0.09 * cell[1];
            let face = |u: f64, v: f64, d: f64| [u, v, top - d];
            s += &screen(&wood, &face, &line, mid, cell, w, [-0.01, depth]);
            for j in 0..ny as usize {
                for (mat, k, d) in [(&tile, 0.3, 0.02), (&brass, 0.1, 0.05)] {
                    let row = Row {
                        motif: STAR,
                        first: mid[0],
                        step: cell[0],
                        at: (j as f64 + 0.5) * cell[1],
                        r: cell.map(|c| k * c),
                        u: [-half, half],
                        v: [0., bay],
                        d: [-0.02, d],
                    };
                    s += &row.draw(mat, &face);
                }
            }
        }
        self.model("Roof", false, &s);
        self.bays("Roof", 0., 0.);
        self.cap(&wood, top, top + cover - 0.01);
    }

    /// Painted stars on the vault, between its ribs.
    fn desert_sky(&mut self) {
        if self.q == Quality::Blockout {
            return;
        }
        let (half, spring, rise, bay) = (self.half[0], self.top, self.rise, self.bay);
        let step = bay / (bay / (0.13 * self.size[0])).round().max(1.);
        // None where the wall above the columns would cut it.
        let near = 0.3 * step + self.desert_span().deep + 0.03 * self.size[0];
        let turns = [-0.72, -0.36, 0., 0.36, 0.72]
            .into_iter()
            .filter(|t: &f64| {
                let x = half * libm::sincos(t.abs()).0;
                self.columns == 0 || (x - self.aisle).abs() > near
            });
        let mut s = String::new();
        for (i, (role, k)) in [("Trim", 0.3), ("Tile", 0.25), ("Trim", 0.1)]
            .into_iter()
            .enumerate()
        {
            // The vault has flat facets, and wide stars bulge towards the room.
            let out = 0.012 + 0.014 * rise + i as f64 * (0.008 + 0.005 * rise);
            for turn in turns.clone() {
                let r = k * step;
                // The width follows the curve, the stars stay regular.
                let face = |u: f64, v: f64, d: f64| {
                    let (b, a) = libm::sincos(turn + v / half);
                    [b * (half - d), u, spring + a * (rise - d)]
                };
                let row = Row {
                    motif: STAR,
                    first: 0.5 * step,
                    step,
                    at: 0.,
                    r: [r; 2],
                    u: [0., bay],
                    v: [-r, r],
                    d: [-0.05, out],
                };
                s += &row.draw(&self.mat(role), &face);
            }
        }
        if self.model("Sky", false, &s) {
            self.bays("Sky", 0., 0.);
        }
    }

    /// Stepped merlons on walls without a roof.
    fn desert_merlons(&mut self) {
        let [wall, trim] = ["Wall", "Trim"].map(|r| self.mat(r));
        let h = self.size[2];
        let t = self.thick;
        let tall = (0.09 * h).clamp(0.4, 2.);
        let l = self.end_length();
        for (part, l) in [("Parapet", self.bay), ("Rampart", l)] {
            let n = (l / (1.5 * tall)).round().max(1.);
            let w = l / n;
            let mut s = block(&trim, [0., -0.06, h - 0.01], [l, t + 0.05, h + 0.14 * tall]);
            let mut rings = vec![];
            for i in 0..n as usize {
                let steps = [
                    [0., 0.3],
                    [0.1, 0.3],
                    [0.104, 0.6],
                    [0.22, 0.6],
                    [0.224, 0.85],
                    [0.35, 0.85],
                    [0.354, 1.1],
                ];
                let back = steps.iter().rev().map(|[x, z]| [1. - x, *z]);
                for [x, z] in steps.into_iter().chain(back) {
                    if x == 1. && i + 1 < n as usize {
                        continue;
                    }
                    let x = (i as f64 + x) * w;
                    let [a, b] = [0.2 * t, 0.8 * t];
                    rings.push(vec![
                        [x, a, h],
                        [x, b, h],
                        [x, b, h + z * tall],
                        [x, a, h + z * tall],
                    ]);
                }
            }
            s += &long(&wall, &rings);
            self.model(part, false, &s);
        }
        self.sides("Parapet");
        self.end("Rampart", true);
        self.end("Rampart", false);
    }

    /// A tall lantern of radius `r` around a light at `z`. Its bars are `w`
    /// wide and hold back most of the light, more leaves it up and down.
    fn desert_shade(&self, r: f64, z: f64, w: f64) -> String {
        let brass = self.mat("Brass");
        let at = |i: usize, a: f64, up: f64| {
            let (b, c) = libm::sincos(std::f64::consts::TAU * i as f64 / 8.);
            [c * a * r, b * a * r, z + up * r]
        };
        let bar = |a: [f64; 3], b: [f64; 3], w: f64, d: f64| beam(&brass, a, b, w * r, d * r);
        let n = self.q.pick(1, 3, 3);
        let level = |k: usize| 1.7 * (2. * k as f64 / n as f64 - 1.);
        let mut s = String::new();
        for i in 0..8 {
            let j = i + 1;
            s += &bar(at(i, 1., -1.7), at(i, 1., 1.7), 0.12, 0.12);
            s += &bar(at(i, 1., 1.7), at(i, 0.12, 2.6), 0.1, 0.1);
            s += &bar(at(i, 1., -1.7), at(i, 0.1, -2.4), 0.08, 0.08);
            for k in 0..=n {
                s += &bar(at(i, 1., level(k)), at(j, 1., level(k)), 0.15, 0.09);
            }
            for k in 0..n {
                let [low, high] = [level(k), level(k + 1)];
                s += &bar(at(i, 1., low), at(j, 1., high), w, 0.05);
                s += &bar(at(j, 1., low), at(i, 1., high), w, 0.065);
            }
        }
        let bead = |mat: &str, up: f64, a: f64| {
            let line = [[0.03, -1.], [0.7, -0.7], [1., 0.], [0.7, 0.7], [0.03, 1.]];
            lathe(
                mat,
                [0., 0., z + up * r],
                &line.map(|p| p.map(|v| v * a * r)),
                8,
            )
        };
        s += &bead(&brass, 2.65, 0.22);
        s += &bead(&self.mat("Flame"), -2.48, 0.18);
        let top = [0., 0., self.ceiling + 0.02];
        s + &beam(&brass, [0., 0., z + 2.7 * r], top, 0.05 * r, 0.05 * r)
    }

    /// An eight-sided lantern of pierced brass around a soft light.
    fn desert_lantern(&self) -> String {
        let [brass, flame] = ["Brass", "Flame"].map(|r| self.mat(r));
        let [width, _, h] = self.size;
        let light = LAMP * h;
        let step = 2. * self.half[1] / self.hang.len().max(1) as f64;
        let reach = width.max(step).max(h);
        // Close to the walls the lantern hangs around its light and shades it.
        let near = reach.min(4. * light) / self.half[0];
        let wide = (0.08 * width).max(1.3 * (0.02 * reach).clamp(0.1, 1.5));
        let wide = wide.min(0.16 * width).min(0.05 * h);
        // Lamps far apart have to light the long way between them.
        let apart = step / width;
        if near > 3.25 && apart < 1.8 && light - 2.7 * wide > 2.3 {
            let bars = (0.06 + 0.03 * near).min(0.4) * (1.15 - 0.45 * apart).min(1.);
            return self.desert_shade(wide, light, bars);
        }
        let r = (0.036 * width).min(0.09 * h).clamp(0.14, 1.2);
        let z = self.lamp();
        let part = |mat: &str, line: &[[f64; 2]]| {
            let line: Vec<_> = line.iter().map(|p| p.map(|v| v * r)).collect();
            lathe(mat, [0., 0., z], &line, 8)
        };
        let mut s = part(
            &brass,
            &[[0.03, 0.], [0.12, 0.1], [0.06, 0.24], [0.03, 0.24]],
        );
        s += &part(
            &self.mat("Wood"),
            &[[0.02, 0.2], [0.4, 0.34], [0.72, 0.6], [0.02, 0.6]],
        );
        s += &part(
            &brass,
            &[
                [0.03, 0.58],
                [0.76, 0.58],
                [0.84, 0.65],
                [0.76, 0.72],
                [0.03, 0.72],
            ],
        );
        s += &part(
            &flame,
            &[[0.03, 0.7], [0.46, 0.7], [0.6, 1.3], [0.46, 2.], [0.03, 2.]],
        );
        s += &part(
            &brass,
            &[
                [0.03, 1.98],
                [0.8, 1.98],
                [0.92, 2.06],
                [0.84, 2.18],
                [0.74, 2.44],
                [0.46, 2.76],
                [0.18, 2.96],
                [0.1, 3.12],
                [0.16, 3.24],
                [0.05, 3.38],
                [0.03, 3.38],
            ],
        );
        // Ribs, a girdle and crossed bars that leave stars of light.
        let at = |i: usize, a: f64, up: f64| {
            let (b, c) = libm::sincos(std::f64::consts::TAU * i as f64 / 8.);
            [c * a * r, b * a * r, z + up * r]
        };
        let bar = |a: [f64; 3], b: [f64; 3], w: f64| beam(&brass, a, b, w * r, w * r);
        for i in 0..8 {
            let j = i + 1;
            let [low, mid, top] = [(0.74, 0.68), (0.94, 1.32), (0.74, 2.02)];
            let p = |i: usize, (a, up): (f64, f64)| at(i, a, up);
            s += &bar(p(i, low), p(i, mid), 0.1);
            s += &bar(p(i, mid), p(i, top), 0.1);
            s += &bar(p(i, mid), p(j, mid), 0.09);
            if self.q != Quality::Blockout {
                for (a, b) in [(low, mid), (mid, low), (mid, top), (top, mid)] {
                    s += &bar(p(i, a), p(j, b), 0.055);
                }
            }
        }
        s + &beam(
            &brass,
            [0., 0., z + 3.3 * r],
            [0., 0., self.ceiling + 0.02],
            0.06 * r,
            0.06 * r,
        )
    }
}
