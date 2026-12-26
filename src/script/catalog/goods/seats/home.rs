//! The rest of a furnished room: counter, wardrobe, desk, stove, rug and more.
//! Each idea has one shape. Its supports, tops and fronts come from `Set`,
//! which knows how a style builds these, so that all pieces match its table.
use super::*;
pub(in super::super::super) mod bath;
pub(in super::super) mod tombs;

/// Materials of a style and the way it joins them.
struct Set {
    q: Quality,
    style: &'static str,
    wood: String,
    board: String,
    frame: String,
    metal: String,
    cloth: String,
    glow: String,
    /// Boards along X in a second shade.
    other: String,
    /// Round shapes: stems, bones and tubes.
    round: String,
    /// The body of a cabinet.
    body: String,
}
impl Set {
    fn new(g: &mut Good) -> Self {
        let [wood, board, frame, metal, cloth, glow] =
            roles(g, ["Wood", "Board", "Frame", "Metal", "Cloth", "Glow"]);
        let other = match g.style {
            "station" => frame.clone(),
            "underworld" => board.clone(),
            "desert" => self::wood(g, "HomeBoard", "Board", "[1,0,0]", 1.45),
            "dwarven" => self::wood(g, "HomeBoard", "Board", "[1,0,0]", 1.28),
            _ => self::wood(g, "HomeBoard", "Board", "[1,0,0]", 0.84),
        };
        let round = match g.style {
            "elven" => smooth(g, "HomeStem", "Wood"),
            "underworld" => smooth(g, "HomeStem", "Frame"),
            _ => frame.clone(),
        };
        let body = match g.style {
            "temple" | "dwarven" | "industrial" => &frame,
            "underworld" => &board,
            _ => &wood,
        }
        .clone();
        Self {
            q: g.q,
            style: g.style,
            wood,
            board,
            frame,
            metal,
            cloth,
            glow,
            other,
            round,
            body,
        }
    }
    fn fine(&self) -> bool {
        self.q != Quality::Blockout
    }

    /// An upright support about `w` thick. `out` points away from the middle.
    fn leg(&self, [x, y]: Flat, w: f64, [lo, hi]: Flat, out: Flat) -> String {
        let q = self.q;
        let h = hi - lo;
        let soft = |k: f64| q.pick(Cut::Square, Cut::Soft(k * w), Cut::Soft(k * w));
        let bow = |k: f64, z: f64| [x + k * out[0] * w, y + k * out[1] * w, lo + z * h];
        match self.style {
            "castle" => {
                let rows = [[w, w, lo], [w, w, hi - 0.2 * w], [1.2 * w, 1.2 * w, hi]];
                let e = 1.12 * w;
                stack(&self.wood, [x, y], soft(0.18), &rows)
                    + &stack(
                        &self.metal,
                        [x, y],
                        Cut::Square,
                        &[[e, e, lo], [e, e, lo + 0.6 * w]],
                    )
            }
            "temple" => {
                let (e, p) = (1.15 * w, 0.4 * w);
                block(
                    &self.frame,
                    [x - 0.5 * e, y - 0.5 * e, lo],
                    [x + 0.5 * e, y + 0.5 * e, lo + p],
                ) + &colonette(
                    q,
                    [&self.frame, &self.metal],
                    [x, y],
                    [lo + p - 0.001, hi],
                    0.38 * w,
                )
            }
            "industrial" => {
                let (e, f) = (0.6 * w, 1.2 * w);
                let foot = [[f, f, lo], [f, f, lo + 0.008]];
                stack(&self.frame, [x, y], Cut::Square, &[[e, e, lo], [e, e, hi]])
                    + &stack(&self.metal, [x, y], Cut::Square, &foot)
            }
            "elven" => {
                // The curved foot rests on its lower side.
                let run = 0.75 * w;
                let foot = 0.42 * w / h * run / libm::hypot(run, 0.22 * h);
                let line = [
                    bow(0.8, foot),
                    bow(0.05, 0.22 + 0.5 * foot),
                    bow(-0.35, 0.55),
                    bow(0., 1.),
                ];
                stem(
                    q,
                    &self.round,
                    &line,
                    [0.42 * w, 0.26 * w, 0.36 * w],
                    q.pick(1, 3, 6),
                )
            }
            "dwarven" => stepped(
                q,
                &self.frame,
                [x, y],
                [1.5 * w, 1.5 * w],
                [lo, hi],
                0.2 * w,
                &[
                    [0., 0.],
                    [0., 0.14],
                    [0.2 * w, 0.24],
                    [0.2 * w, 0.8],
                    [0., 0.92],
                    [0., 1.],
                ],
            ),
            "desert" => octagonal(q, [&self.wood, &self.metal], [x, y], 0.82 * w, [lo, hi]),
            "station" => {
                let foot = [[1.25 * w, 1.25 * w, lo], [1.25 * w, 1.25 * w, lo + 0.02]];
                let rows = [
                    [1.1 * w, 1.1 * w, lo + 0.018],
                    [0.9 * w, 0.9 * w, hi - 0.5 * w],
                    [1.1 * w, 1.1 * w, hi],
                ];
                stack(&self.wood, [x, y], soft(0.25), &rows)
                    + &stack(&self.frame, [x, y], soft(0.25), &foot)
            }
            "nordic" if h > 0.3 => carved(q, &self.wood, [x, y], w, [lo, hi], 0.6),
            "underworld" => {
                let foot = 0.16 * w / h;
                let line = if h > 0.3 {
                    vec![
                        bow(1.1, foot),
                        bow(0.1, 0.14),
                        bow(-0.5, 0.5),
                        bow(0.1, 0.84),
                        bow(0.3, 1.),
                    ]
                } else {
                    vec![bow(0.4, foot), bow(0., 0.5), bow(0.2, 1.)]
                };
                let mut s = stem(
                    q,
                    &self.round,
                    &line,
                    [0.16 * w, 0.5 * w, 0.34 * w],
                    q.pick(1, 2, 5),
                );
                if self.fine() && h > 0.3 {
                    let l = 0.7 * w;
                    s += &thorn(
                        q,
                        &self.round,
                        bow(-0.15, 0.62),
                        [out[0], out[1], 0.6],
                        0.24 * w,
                        l,
                    );
                }
                s
            }
            _ => {
                let rows = [[w, w, lo], [w, w, lo + 0.65 * h], [0.86 * w, 0.86 * w, hi]];
                stack(&self.wood, [x, y], soft(0.2), &rows)
            }
        }
    }
    /// Four of them, `inset` from the edges of a rectangle.
    fn legs(&self, [x, y]: Flat, half: Flat, w: f64, z: Flat) -> String {
        let mut s = String::new();
        for i in [-1., 1.] {
            for j in [-1., 1.] {
                s += &self.leg([x + i * half[0], y + j * half[1]], w, z, [i, j]);
            }
        }
        s
    }

    /// A table top of this style around `at`.
    fn top(&self, at: Flat, [w, d]: Flat, [lo, hi]: Flat) -> String {
        let q = self.q;
        let [a, b] = [0.5 * w, 0.5 * d];
        let t = hi - lo;
        let mats = [self.board.as_str(), self.other.as_str()];
        let n = ((d / 0.2).round() as usize).max(2);
        let ends = |mat: &str, c: f64, out: f64| {
            [-1., 1.]
                .map(|k: f64| {
                    let [u, v] = [k * (a - c), k * (a + out)];
                    slab(
                        q,
                        mat,
                        [u.min(v), -b, lo],
                        [u.max(v), b, hi + 0.001],
                        0.12 * t,
                    )
                })
                .concat()
        };
        let boards = |c: f64| {
            planks(
                q,
                mats,
                [c - a, -b, lo],
                [a - c, b, hi],
                n,
                [0.005, 0.1 * t],
            )
        };
        let s = match self.style {
            "castle" => {
                let c = 0.09_f64.min(0.2 * w);
                let mut s = boards(c - 0.002) + &ends(&self.wood, c, 0.);
                if self.fine() {
                    s += &irons(q, &self.metal, [w, d], [lo + 0.15 * t, hi - 0.15 * t], 0.09);
                }
                s
            }
            "temple" => moulded(q, &self.frame, [0., 0.], [w, d], [lo, hi], 0.5 * t),
            "industrial" => boards(0.006) + &ends(&self.frame, 0.008, 0.),
            "timber" => {
                let c = 0.08_f64.min(0.2 * w);
                boards(c - 0.002) + &ends(&self.wood, c, 0.)
            }
            "elven" => {
                let c = 0.32 * w.min(d);
                let rows = [
                    [0.3 * t, lo],
                    [0., lo + 0.35 * t],
                    [0., hi - 0.1 * t],
                    [0.1 * t, hi],
                ];
                let gold = [
                    [-0.01, lo + 0.4 * t],
                    [0.004, lo + 0.4 * t],
                    [0.004, lo + 0.7 * t],
                    [-0.01, lo + 0.7 * t],
                ];
                shell(&self.board, [0., 0.], [w, d, c], &rows) + &rim(&self.metal, [a, b], c, &gold)
            }
            "dwarven" => {
                let c = 0.05;
                let band = [
                    [-0.025, lo - 0.006],
                    [0., lo],
                    [0., hi - 0.008],
                    [-0.006, hi - 0.003],
                    [-0.025, hi - 0.003],
                ];
                cut_top(
                    q,
                    mats,
                    [a - 0.018, b - 0.018, c],
                    [lo, hi],
                    n,
                    [0.006, 0.006],
                ) + &rim(&self.metal, [a, b], c, &band)
                    + &rivets(q, &self.metal, [a, b, c], 0.5 * (lo + hi), 0.16, 0.009)
            }
            "desert" if self.fine() => {
                let n = [((w / 0.2) as i32).max(2), 2];
                inlaid(
                    q,
                    [&self.board, &self.other, &self.frame, &self.metal],
                    [a, b],
                    [lo, hi],
                    n,
                )
            }
            "station" => {
                let c = 0.09_f64.min(0.25 * w.min(d));
                let rows = [
                    [0.012, lo],
                    [0., lo + 0.3 * t],
                    [0., hi - 0.005],
                    [0.005, hi],
                ];
                // On the floor the light shines from the lower edge itself.
                let low = (lo - 0.014).max(0.);
                let strip = [
                    [-0.02, low],
                    [-0.006, low],
                    [-0.006, low + 0.016],
                    [-0.02, low + 0.016],
                ];
                let mut s = shell(&self.wood, [0., 0.], [w, d, c], &rows)
                    + &rim(&self.glow, [a, b], c, &strip);
                if self.fine() {
                    let k = 0.36 * w;
                    s += &slab(
                        q,
                        &self.board,
                        [-k, 0.035 - b, hi - 0.004],
                        [k, b - 0.035, hi + 0.003],
                        0.003,
                    );
                }
                s
            }
            "nordic" => boards(0.03) + &ends(&self.frame, 0.032, 0.),
            "underworld" => cracked(
                q,
                [&self.board, &self.wood, &self.glow],
                [w, d],
                [lo, hi],
                0.006,
            ),
            _ => boards(0.),
        };
        moved(&s, [at[0], at[1], 0.])
    }

    /// One door or drawer of a cabinet on the plane `y`, seen from -Y.
    fn front(&self, [a, b]: Flat, [lo, hi]: Flat, y: f64, drawer: bool) -> String {
        let q = self.q;
        let put = |u: f64, v: f64, d: f64| [u, y - d, v];
        let (mid, w, h) = (0.5 * (a + b), b - a, hi - lo);
        let high = 0.5 * (lo + hi);
        let sheet = |mat: &str, d: f64| slab(q, mat, [a, y - d, lo], [b, y + 0.004, hi], 0.004);
        let boards = |mats: [&str; 2]| {
            let n = q.pick(
                1,
                ((w / 0.13).round() as usize).max(2),
                ((w / 0.11).round() as usize).max(2),
            );
            let step = w / n as f64;
            (0..n)
                .map(|i| {
                    let x = a + i as f64 * step;
                    slab(
                        q,
                        mats[i % 2],
                        [x, y - 0.014, lo],
                        [x + step - 0.004, y + 0.004, hi],
                        0.004,
                    )
                })
                .collect::<String>()
        };
        if !self.fine() {
            return sheet(&self.board, 0.014);
        }
        // Doors open at their inner edge, drawers in the middle.
        let grip = if drawer {
            [mid, high]
        } else {
            [b - 0.05, high]
        };
        let knob = |mat: &str| nail(q, mat, put(grip[0], grip[1], 0.018), [0., -1., 0.], 0.016);
        let band = |mat: &str, z: f64, t: f64, d: f64| {
            slab(
                q,
                mat,
                [a + 0.012, y - d, z - t],
                [b - 0.012, y - 0.006, z + t],
                0.003,
            )
        };
        let [r0, r1] = [lo + 0.2 * h, hi - 0.2 * h];
        let wide = 0.5 * w - 0.03;
        let tall = 0.5 * h - 0.03;
        match self.style {
            "castle" => {
                let mut s = if drawer {
                    sheet(&self.board, 0.014)
                } else {
                    boards([&self.wood, &self.wood])
                };
                for z in if drawer { vec![] } else { vec![r0, r1] } {
                    s += &band(&self.metal, z, 0.018, 0.02);
                    for x in [a + 0.035, mid, b - 0.035] {
                        s += &nail(q, &self.metal, put(x, z, 0.02), [0., -1., 0.], 0.008);
                    }
                }
                s + &knob(&self.metal)
            }
            "temple" => {
                let r = 0.3 * w.min(h);
                let disc = [
                    [0., r],
                    [0.008, r],
                    [0.014, 0.8 * r],
                    [0.01, 0.6 * r],
                    [0.018, 0.2 * r],
                ];
                let e = 0.03_f64.min(0.2 * h);
                slab(
                    q,
                    &self.frame,
                    [a, y - 0.008, lo],
                    [b, y + 0.004, hi],
                    0.004,
                ) + &slab(
                    q,
                    &self.wood,
                    [a + e, y - 0.014, lo + e],
                    [b - e, y, hi - e],
                    0.005,
                ) + &turned_along(
                    &self.metal,
                    put(mid, high, 0.012),
                    [0., -1., 0.],
                    &disc,
                    q.pick(6, 10, 18),
                )
            }
            "industrial" => {
                let mut s = sheet(&self.frame, 0.012);
                if !drawer {
                    for i in 0..3 {
                        let z = hi - 0.08 - 0.045 * i as f64;
                        s += &slab(
                            q,
                            &self.frame,
                            [mid - 0.3 * w, y - 0.02, z],
                            [mid + 0.3 * w, y - 0.01, z + 0.022],
                            0.004,
                        );
                    }
                }
                let half = if drawer { [0.07, 0.008] } else { [0.008, 0.07] };
                s + &slab(
                    q,
                    &self.metal,
                    [grip[0] - half[0], y - 0.034, grip[1] - half[1]],
                    [grip[0] + half[0], y - 0.01, grip[1] + half[1]],
                    0.004,
                )
            }
            "timber" => {
                if drawer {
                    return sheet(&self.other, 0.014) + &knob(&self.frame);
                }
                let z = [lo + 0.12 * h, hi - 0.12 * h];
                let mut s = boards([&self.wood, &self.wood]);
                s += &band(&self.frame, z[0], 0.026, 0.026);
                s += &band(&self.frame, z[1], 0.026, 0.026);
                s += &bar(
                    &self.frame,
                    put(a + 0.05, z[0] + 0.02, 0.016),
                    put(b - 0.05, z[1] - 0.02, 0.016),
                    [0., 1., 0.],
                    [0.018, 0.045],
                    Cut::Square,
                );
                s + &nail(
                    q,
                    &self.metal,
                    put(b - 0.03, high, 0.012),
                    [0., -1., 0.],
                    0.015,
                )
            }
            "elven" => {
                let mut s = sheet(&self.wood, 0.014);
                if drawer {
                    return s + &knob(&self.metal);
                }
                let (spring, rise) = (0.52 * h, 0.42 * h);
                let half: Vec<_> = [0., 0.52, 0.62, 0.72, 0.82, 0.9, 0.94]
                    .map(|t| {
                        let z = t * h;
                        [point_arch(z, wide, spring, rise).max(0.004), lo + 0.03 + z]
                    })
                    .to_vec();
                let line = mirrored(&half);
                s += &panel(&self.board, &line, [0., 0.02], 0.006, &put);
                let vein = [
                    put(mid, lo + 0.05, 0.022),
                    put(mid + 0.02 * w, high, 0.026),
                    put(mid, hi - 0.1 * h, 0.022),
                ];
                s += &stem(q, &self.metal, &vein, [0.007, 0.005, 0.003], 4);
                for (i, t) in [0.25, 0.42, 0.59].into_iter().enumerate() {
                    let k = if i % 2 == 0 { 1. } else { -1. };
                    let p = put(mid, lo + t * h, 0.022);
                    let e = put(mid + k * 0.3 * w, lo + (t + 0.13) * h, 0.03);
                    s += &leaf(q, &self.metal, p, e, [0., -1., 0.], 0.13 * w);
                }
                s
            }
            "dwarven" => {
                let mut s = sheet(&self.frame, 0.012);
                let r = [0.72 * wide, 0.8 * tall];
                let size = if drawer { [1.6 * tall, 0.7 * tall] } else { r };
                for (mat, k, d) in [
                    (&self.metal, 1., 0.02),
                    (&self.frame, 0.74, 0.026),
                    (&self.glow, 0.3, 0.03),
                ] {
                    s += &lozenge(mat, [mid, high], size.map(|v| v * k), [0., d], 0.004, &put);
                }
                s
            }
            "desert" => {
                let mut s = boards([&self.wood, &self.board]);
                if drawer {
                    return s + &knob(&self.metal);
                }
                // A star of two squares.
                let r = 0.66 * wide.min(tall);
                let z = high - 0.04 * h;
                s += &lozenge(
                    &self.frame,
                    [mid, z],
                    [1.3 * r, 1.3 * r],
                    [0., 0.02],
                    0.003,
                    &put,
                );
                s += &slab(
                    q,
                    &self.frame,
                    [mid - 0.92 * r, y - 0.0215, z - 0.92 * r],
                    [mid + 0.92 * r, y, z + 0.92 * r],
                    0.003,
                );
                s += &lozenge(
                    &self.cloth,
                    [mid, z],
                    [0.8 * r, 0.8 * r],
                    [0., 0.026],
                    0.003,
                    &put,
                );
                s += &nail(q, &self.metal, put(mid, z, 0.026), [0., -1., 0.], 0.02);
                let heights = [hi - 0.13 * h, hi - 0.05 * h, hi];
                s + &arcade(q, &self.board, [a, b], 2, heights, [0., 0.024], &put)
            }
            "station" => {
                let line = mirrored(&[
                    [0.5 * w - 0.03, lo + 0.004],
                    [0.5 * w - 0.004, lo + 0.03],
                    [0.5 * w - 0.004, hi - 0.03],
                    [0.5 * w - 0.03, hi - 0.004],
                ]);
                let line: Vec<_> = line.iter().map(|[u, v]| [mid + u, *v]).collect();
                let bright = slab(
                    q,
                    &self.glow,
                    [mid - 0.2 * w, y - 0.021, hi - 0.05],
                    [mid + 0.2 * w, y - 0.012, hi - 0.04],
                    0.,
                );
                sheet(&self.frame, 0.004)
                    + &panel(&self.wood, &line, [0., 0.016], 0.005, &put)
                    + &slab(
                        q,
                        &self.frame,
                        [mid - 0.16 * w, y - 0.022, high - 0.018],
                        [mid + 0.16 * w, y - 0.012, high + 0.018],
                        0.004,
                    )
                    + if drawer { "" } else { &bright }
            }
            "nordic" => {
                if drawer {
                    return sheet(&self.other, 0.014) + &knob(&self.metal);
                }
                let mut s = boards([&self.wood, &self.wood]);
                s += &band(&self.board, high, 0.055, 0.02);
                let size = [0.036, 0.16, 0.017, 0.007];
                let ends = [a + 0.03, b - 0.03];
                s += &braid(
                    q,
                    &self.frame,
                    ends,
                    high,
                    size,
                    [0., 1., 0.],
                    &|x, z, d| [x, y - 0.022 + d, z],
                );
                s + &nail(
                    q,
                    &self.metal,
                    put(b - 0.04, high - 0.1, 0.014),
                    [0., -1., 0.],
                    0.016,
                )
            }
            "underworld" => {
                let mut s = sheet(&self.board, 0.012);
                if drawer {
                    return s + &knob(&self.round);
                }
                s += &slab(
                    q,
                    &self.glow,
                    [mid - 0.008, y - 0.0145, lo + 0.1 * h],
                    [mid + 0.008, y - 0.01, hi - 0.1 * h],
                    0.,
                );
                for t in [-0.62, 0.62] {
                    let x = mid + t * wide;
                    let line = [
                        put(x, lo + 0.02, 0.012),
                        put(x - 0.25 * t * wide, high, 0.032),
                        put(x, hi - 0.02, 0.012),
                    ];
                    s += &stem(
                        q,
                        &self.round,
                        &line,
                        [0.008, 0.016, 0.008],
                        q.pick(1, 3, 5),
                    );
                }
                s
            }
            _ => {
                if drawer {
                    return sheet(&self.other, 0.014) + &knob(&self.metal);
                }
                boards([&self.wood, &self.wood])
                    + &band(&self.other, r0, 0.028, 0.024)
                    + &band(&self.other, r1, 0.028, 0.024)
                    + &nail(
                        q,
                        &self.metal,
                        put(b - 0.035, high, 0.012),
                        [0., -1., 0.],
                        0.016,
                    )
            }
        }
    }
    /// A closed body with `n` doors, or `n` drawers above each other.
    fn cabinet(&self, x: Flat, y: Flat, z: Flat, n: usize, drawers: bool) -> String {
        let q = self.q;
        let e = 0.045;
        let mut s = slab(
            q,
            &self.body,
            [x[0] + 0.004, y[0] + 0.02, z[0]],
            [x[1] - 0.004, y[1], z[1]],
            0.006,
        );
        let rail = match self.style {
            "station" | "temple" | "dwarven" | "industrial" => &self.body,
            "underworld" => &self.wood,
            _ => &self.frame,
        };
        for u in [x[0], x[1] - e] {
            let hi = [u + e, y[0] + 0.05, z[1] - 0.002];
            s += &slab(q, rail, [u, y[0], z[0]], hi, 0.006);
        }
        let inner = [x[0] + e + 0.004, x[1] - e - 0.004];
        let level = [z[0] + 0.015, z[1] - 0.015];
        for i in 0..n {
            let part = |r: Flat| {
                let step = (r[1] - r[0]) / n as f64;
                let from = r[0] + i as f64 * step;
                [from + 0.003, from + step - 0.003]
            };
            let (u, v) = if drawers {
                (inner, part(level))
            } else {
                (part(inner), level)
            };
            let door = self.front(u, v, y[0] + 0.018, drawers);
            // The left door is the mirror image, its handle lies inside too.
            s += &door;
        }
        s
    }
    /// A cushion on a seat.
    fn cushion(&self, at: Flat, [w, d]: Flat, z: f64, h: f64) -> String {
        let line = Cut::Soft(0.22 * w.min(d)).ring(w, d);
        moved(&pad(self.q, &self.cloth, &line, z, h), [at[0], at[1], 0.])
    }
}

/// A bar for drinks and wares. Guests stand in front of it.
pub(in super::super) fn counter(g: &mut Good) {
    let s = Set::new(g);
    let [w, d, h] = g.size;
    let q = g.q;
    let [a, b] = [0.5 * w, 0.5 * d];
    let t = 0.06;
    let n = 3;
    let mut text = slab(
        q,
        if s.style == "station" {
            &s.frame
        } else {
            &s.body
        },
        [0.06 - a, 0.13 - b, 0.],
        [a - 0.06, b - 0.06, 0.09],
        0.01,
    );
    text += &s.cabinet(
        [0.04 - a, a - 0.04],
        [0.1 - b, b - 0.04],
        [0.088, h - t + 0.003],
        n,
        false,
    );
    text += &s.top([0., 0.], [w, d], [h - t, h]);
    if s.fine() {
        // A rail for the feet.
        let y = 0.045 - b;
        let line = [[0.02 - a, y, 0.17], [a - 0.02, y, 0.17]];
        text += &tube(q, &s.metal, &line, 0.016);
        for x in [0.12 - a, 0., a - 0.12] {
            let hold = [[x, y, 0.17], [x, 0.14 - b, 0.17]];
            text += &tube(q, &s.metal, &hold, 0.011);
        }
    }
    g.add(&text);
}

pub(in super::super) fn wardrobe(g: &mut Good) {
    let s = Set::new(g);
    let [w, d, h] = g.size;
    let [a, b] = [0.5 * w, 0.5 * d];
    let foot = 0.1;
    let mut text = s.legs([0., 0.], [a - 0.08, b - 0.08], 0.075, [0., foot + 0.02]);
    text += &s.top([0., 0.], [w - 0.02, d - 0.02], [foot, foot + 0.05]);
    text += &s.cabinet(
        [0.04 - a, a - 0.04],
        [0.05 - b, b - 0.02],
        [foot + 0.045, h - 0.16],
        2,
        false,
    );
    text += &s.top([0., 0.], [w, d], [h - 0.165, h - 0.1]);
    if s.fine() {
        text += &crest(&s, a - 0.05, [h - 0.102, h], [0.03 - b, 0.075 - b]);
    }
    g.add(&text);
}
/// The ornament on top of a tall piece: half its width, heights and depth.
fn crest(s: &Set, a: f64, [lo, hi]: Flat, y: Flat) -> String {
    let q = s.q;
    let h = hi - lo;
    let place = |u: f64, v: f64, d: f64| [u, d, lo + v];
    let shape = |mat: &str, half: &[Flat]| panel(mat, &mirrored(half), [y[1], y[0]], 0.004, &place);
    match s.style {
        "castle" => {
            let n = 7;
            let step = 2. * a / n as f64;
            (0..n)
                .step_by(2)
                .map(|i| {
                    let x = i as f64 * step - a;
                    slab(
                        q,
                        &s.frame,
                        [x, y[0], lo],
                        [x + step, y[1], hi - 0.02],
                        0.006,
                    )
                })
                .collect::<String>()
                + &slab(
                    q,
                    &s.frame,
                    [-a, y[0], lo - 0.001],
                    [a, y[1], lo + 0.4 * h],
                    0.004,
                )
        }
        "temple" => {
            shape(&s.frame, &[[a, 0.], [a, 0.16 * h], [0.03, h - 0.004]])
                + &nail(
                    q,
                    &s.metal,
                    [0., y[0] - 0.002, lo + 0.45 * h],
                    [0., -1., 0.],
                    0.026,
                )
        }
        "dwarven" => {
            let steps = [
                [a, 0.],
                [a, 0.3 * h],
                [0.7 * a, 0.3 * h + 0.003],
                [0.7 * a, 0.6 * h],
            ];
            let tip = [[0.4 * a, 0.], [0.4 * a, h - 0.03], [0.34 * a, h]];
            shape(&s.frame, &steps)
                + &shape(&s.frame, &tip)
                + &moved(
                    &lozenge(
                        &s.metal,
                        [0., 0.5 * h],
                        [0.05, 0.035],
                        [y[0] + 0.01, y[0] - 0.008],
                        0.003,
                        &place,
                    ),
                    [0.; 3],
                )
        }
        "station" | "industrial" => slab(
            q,
            &s.frame,
            [-0.7 * a, y[0] + 0.02, lo],
            [0.7 * a, y[1] + 0.14, hi - 0.03],
            0.01,
        ),
        "underworld" => (0..7)
            .map(|i| {
                let x = (i as f64 / 3. - 1.) * (a - 0.09);
                let tall = h * (1. - 0.16 * (i as f64 - 3.).abs());
                let m = 0.5 * (y[0] + y[1]);
                shard(
                    q,
                    &s.wood,
                    [x, m, lo - 0.014],
                    [x * 1.04, m, lo + tall],
                    [0.07, 0.05],
                    i as f64,
                )
            })
            .collect(),
        "elven" => {
            let m = 0.5 * (y[0] + y[1]);
            let mut t = String::new();
            for k in [-1., 1.] {
                let line = [
                    [k * a, m, lo],
                    [k * 0.6 * a, m, lo + 0.25 * h],
                    [k * 0.25 * a, m, lo + 0.5 * h],
                    [0., m, hi - 0.01],
                ];
                t += &stem(q, &s.round, &line, [0.014, 0.012, 0.006], 4);
                let p = [k * 0.5 * a, m, lo + 0.32 * h];
                t += &leaf(q, &s.metal, p, [k * 0.28 * a, m, hi], [0., -1., 0.], 0.05);
            }
            t
        }
        "desert" => {
            let half = [
                [a, 0.],
                [a, 0.3 * h],
                [0.75 * a, 0.42 * h],
                [0.5 * a, 0.5 * h],
                [0.25 * a, 0.72 * h],
                [0.02, h],
            ];
            shape(&s.board, &half)
                + &nail(
                    q,
                    &s.metal,
                    [0., y[0] - 0.002, lo + 0.4 * h],
                    [0., -1., 0.],
                    0.022,
                )
        }
        "nordic" => {
            let mut t = shape(&s.frame, &[[a, 0.], [a, 0.3 * h], [0.05, 0.9 * h]]);
            let m = 0.5 * (y[0] + y[1]);
            for k in [-1., 1.] {
                let at = [k * (a - 0.02), m, lo + 0.3 * h];
                t += &beast(
                    q,
                    [&s.frame, &s.metal],
                    at,
                    [k, 0., 0.12],
                    [0., 0., 1.],
                    0.11,
                );
            }
            t
        }
        _ => {
            let half = [
                [a, 0.],
                [a, 0.24 * h],
                [0.8 * a, 0.36 * h],
                [0.45 * a, 0.8 * h],
                [0.1, h],
            ];
            shape(&s.wood, &half)
        }
    }
}

/// A place to write. The chair stands in front.
pub(in super::super) fn desk(g: &mut Good) {
    let s = Set::new(g);
    let [w, d, h] = g.size;
    let q = g.q;
    let [a, b] = [0.5 * w, 0.5 * d];
    let t = 0.045;
    let z = h - t + 0.003;
    let mut text = s.top([0., 0.], [w, d], [h - t, h]);
    // Drawers at one side, legs at the other.
    let x = [a - 0.46, a - 0.05];
    text += &s.cabinet(x, [0.05 - b, b - 0.04], [0.08, z], 3, true);
    let foot = [x[0] + 0.03, 0.09 - b, 0.];
    text += &slab(q, &s.frame, foot, [x[1] - 0.03, b - 0.07, 0.083], 0.006);
    for y in [0.075 - b, b - 0.075] {
        text += &s.leg([0.075 - a, y], 0.065, [0., z], [-1., y.signum()]);
    }
    let low = z - 0.075;
    let rail = match s.style {
        "elven" => &s.wood,
        "temple" | "dwarven" => &s.board,
        _ => &s.other,
    };
    text += &slab(
        q,
        rail,
        [0.07 - a, b - 0.09, low],
        [x[0] + 0.01, b - 0.065, z],
        0.004,
    );
    text += &slab(
        q,
        rail,
        [0.07 - a, 0.066 - b, low],
        [x[0] + 0.01, 0.09 - b, z],
        0.004,
    );
    g.add(&text);
}

/// A small table beside a bed or chair, with a board near the floor.
pub(in super::super) fn stand(g: &mut Good) {
    let s = Set::new(g);
    let [w, d, h] = g.size;
    let half = [0.5 * w - 0.065, 0.5 * d - 0.065];
    let t = 0.036;
    let low = 0.3 * h;
    let text = s.top([0., 0.], [w, d], [h - t, h])
        + &s.legs([0., 0.], half, 0.05, [0., h - t + 0.004])
        + &slab(
            s.q,
            if s.style == "temple" {
                &s.frame
            } else {
                &s.board
            },
            [-half[0], -half[1], low],
            [half[0], half[1], low + 0.02],
            0.004,
        )
        + &slab(
            s.q,
            if s.style == "temple" {
                &s.frame
            } else {
                &s.body
            },
            [-half[0], -half[1], h - t - 0.07],
            [half[0], half[1], h - t + 0.003],
            0.004,
        );
    g.add(&text);
}

pub(in super::super) fn stool(g: &mut Good) {
    let s = Set::new(g);
    let [w, _, h] = g.size;
    let q = g.q;
    let r = 0.5 * w;
    let soft = matches!(s.style, "temple" | "desert" | "station" | "elven");
    let top = if soft { h - 0.05 } else { h };
    let t = 0.045;
    let n = q.pick(8, 12, 20);
    // Round seats, square ones where the style has no round shapes.
    let ring = match s.style {
        "castle" | "temple" | "timber" => Cut::Soft(0.12 * r).ring(1.84 * r, 1.84 * r),
        "dwarven" | "station" | "desert" => Cut::Soft(0.55 * r).ring(1.94 * r, 1.94 * r),
        _ => Cut::Round(n).ring(2. * r, 2. * r),
    };
    let seat = match s.style {
        "temple" | "dwarven" => &s.frame,
        "station" => &s.wood,
        _ => &s.board,
    };
    let mut text = tile(q, seat, &ring, [top - t, top], 0.008);
    if s.style == "station" {
        let rows = [
            [0., 0.17],
            [0.016, 0.17],
            [0.03, 0.05],
            [top - 0.1, 0.04],
            [top - t + 0.002, 0.11],
        ];
        text += &turned_along(&s.metal, [0.; 3], [0., 0., 1.], &rows, n);
    } else {
        text += &s.legs([0., 0.], [0.62 * r, 0.62 * r], 0.05, [0., top - t + 0.004]);
        if s.fine() && !matches!(s.style, "elven" | "dwarven" | "underworld") {
            let z = 0.36 * h;
            for y in [-0.62 * r, 0.62 * r] {
                text += &rung(q, &s.frame, [-0.62 * r, y, z], [0.62 * r, y, z], 0.011);
            }
        }
    }
    if soft {
        text += &s.cushion([0., 0.], [1.74 * r, 1.74 * r], top - 0.002, 0.052);
    }
    g.add(&text);
}

/// A slanted desk for reading, with an open book.
pub(in super::super) fn lectern(g: &mut Good) {
    let s = Set::new(g);
    let [w, d, h] = g.size;
    let q = g.q;
    let page = g.common("Paper", PAPER);
    let mut text = s.top([0., 0.], [0.86 * w, 0.86 * d], [0., 0.07]);
    text += &s.leg([0., 0.02], 0.13, [0.066, h - 0.24], [0., 1.]);
    // The reader stands in front and looks down on the slope.
    let tilt = 0.45_f64;
    let (sin, cos) = libm::sincos(tilt);
    let mid = [0., 0.02, h - 0.19];
    let place = |u: f64, v: f64, o: f64| {
        [
            mid[0] + u,
            mid[1] + v * cos - o * sin,
            mid[2] + v * sin + o * cos,
        ]
    };
    let deep = 0.5 * d / cos - 0.02;
    let flat = |mat: &str, [a, b]: Flat, [c, e]: Flat, [lo, hi]: Flat| {
        let ring = |o: f64| {
            vec![
                place(a, c, o),
                place(b, c, o),
                place(b, e, o),
                place(a, e, o),
            ]
        };
        loft(mat, &[ring(lo), ring(hi)])
    };
    let a = 0.5 * w;
    let plate = if s.style == "temple" {
        &s.frame
    } else {
        &s.board
    };
    text += &flat(plate, [-a, a], [-deep, deep], [-0.02, 0.012]);
    text += &flat(
        &s.frame,
        [-a, a],
        [-deep - 0.012, 0.012 - deep],
        [-0.024, 0.045],
    );
    text += &slab(
        q,
        &s.body,
        [-0.09, -0.06, h - 0.262],
        [0.09, 0.1, h - 0.19],
        0.01,
    );
    if s.fine() {
        text += &flat(
            &s.cloth,
            [-0.19, 0.19],
            [0.016 - deep, 0.29 - deep],
            [0.011, 0.018],
        );
        for k in [-1., 1.] {
            let rows = [[0.004, 0.02], [0.05, 0.04], [0.12, 0.036], [0.18, 0.022]];
            let rings: Vec<_> = rows
                .iter()
                .map(|[u, o]| {
                    let (c, e) = (0.024 - deep, 0.282 - deep);
                    let u = k * u;
                    vec![
                        place(u, c, 0.017),
                        place(u, e, 0.017),
                        place(u, e, *o),
                        place(u, c, *o),
                    ]
                })
                .collect();
            text += &loft(&page, &rings);
        }
    }
    g.add(&text);
}

/// The seat of a ruler. Its back has the outline of the arches of the style.
pub(in super::super) fn throne(g: &mut Good) {
    let s = Set::new(g);
    let [w, d, h] = g.size;
    let q = g.q;
    let [a, b] = [0.5 * w, 0.5 * d];
    let seat = 0.46;
    let mut text = s.top([0., 0.], [w, d], [0., 0.08]);
    text += &s.cabinet(
        [0.1 - a, a - 0.1],
        [0.1 - b, b - 0.12],
        [0.076, seat - 0.045],
        1,
        true,
    );
    text += &s.top([0., 0.], [w - 0.14, d - 0.16], [seat - 0.05, seat]);
    text += &s.cushion([0., -0.02], [w - 0.3, d - 0.3], seat - 0.002, 0.07);
    let y = [b - 0.16, b - 0.09];
    let place = |u: f64, v: f64, o: f64| [u, o, v];
    let half = a - 0.1;
    let tall = h - 0.04;
    let outline: Vec<Flat> = match s.style {
        "castle" | "elven" | "stone" => {
            let spring = 0.62 * tall;
            (0..7)
                .map(|i| {
                    let z = spring + (tall - spring) * i as f64 / 6.;
                    [point_arch(z, half, spring, tall - spring).max(0.01), z]
                })
                .collect()
        }
        "temple" => vec![
            [half, 0.84 * tall],
            [half + 0.03, 0.86 * tall],
            [0.01, tall],
        ],
        "dwarven" => vec![
            [half, 0.72 * tall],
            [0.7 * half, 0.72 * tall + 0.01],
            [0.7 * half, 0.87 * tall],
            [0.36 * half, 0.87 * tall + 0.01],
            [0.36 * half, tall],
        ],
        "desert" => (0..9)
            .map(|i| {
                let t = i as f64 / 8.;
                let round = libm::sqrt((1. - t * t).max(0.));
                [
                    (half * (round + 0.1 * hill(2. * t - 0.7))).max(0.01),
                    mix(0.66 * tall, tall, t),
                ]
            })
            .collect(),
        "station" => vec![[half, 0.8 * tall], [0.6 * half, tall]],
        "underworld" if !s.fine() => vec![[half, 0.7 * tall], [0.01, tall]],
        "underworld" => vec![[half, 0.7 * tall], [0.8 * half, 0.78 * tall]],
        _ => vec![[half, 0.82 * tall], [0.5 * half, 0.9 * tall], [0.01, tall]],
    };
    let mut line = vec![[half, 0.075]];
    line.extend(&outline);
    let back = if s.style == "underworld" {
        &s.board
    } else {
        &s.body
    };
    text += &panel(back, &mirrored(&line), [y[1], y[0]], 0.008, &place);
    if s.fine() {
        // Cloth on the back, a little smaller than its outline.
        let mut line = vec![[half - 0.09, seat + 0.1]];
        line.extend(outline.iter().map(|[u, v]| {
            let k = (v - seat - 0.1) / (tall - seat - 0.1);
            [(u - 0.09).max(0.01), seat + 0.1 + k * (tall - seat - 0.32)]
        }));
        text += &panel(
            &s.cloth,
            &mirrored(&line),
            [y[0] + 0.004, y[0] - 0.02],
            0.012,
            &place,
        );
        if s.style == "underworld" {
            for i in 0..7 {
                let t = i as f64 / 3. - 1.;
                let top = h - 0.3 * t.abs();
                let foot = [t * (half - 0.03), y[0] + 0.03, 0.62 * tall];
                let tip = [t * (half + 0.03), y[0] + 0.05, top];
                text += &shard(q, &s.wood, foot, tip, [0.13, 0.08], 0.7 * i as f64);
            }
        } else if s.style == "station" {
            let z = [0.86 * tall, 0.875 * tall];
            text += &slab(
                q,
                &s.glow,
                [-0.16, y[0] - 0.006, z[0]],
                [0.16, y[0] + 0.01, z[1]],
                0.,
            );
        } else {
            let at = [0., y[0] - 0.004, 0.86 * tall];
            text += &nail(q, &s.metal, at, [0., -1., 0.], 0.04);
        }
    }
    for k in [-1., 1.] {
        let x = k * (a - 0.1);
        text += &s.leg([x, 0.14 - b], 0.075, [seat - 0.01, 0.7], [k, -1.]);
        let arm = match s.style {
            "temple" | "dwarven" => &s.frame,
            _ => &s.board,
        };
        text += &slab(
            q,
            arm,
            [x - 0.05, 0.09 - b, 0.696],
            [x + 0.05, y[0] + 0.02, 0.742],
            0.012,
        );
        // Knobs on both corners of the back.
        if !matches!(s.style, "underworld" | "station" | "industrial" | "elven") {
            let z = outline[0][1];
            let r = 0.034;
            let e = [x - k * 0.012, 0.5 * (y[0] + y[1]), z - 0.06];
            text += &finial(q, &s.metal, e, [0., 0., 1.], r, 0.15);
        }
    }
    g.add(&text);
}

/// Colours of the hearth, by style.
fn masonry(g: &mut Good) -> String {
    let color = match g.style {
        "castle" => "7d776d",
        "temple" => "e2d9c8",
        "timber" => "857d70",
        "elven" => "c3c2b4",
        "dwarven" => "56616e",
        "desert" => "b98a62",
        "nordic" => "6d6a66",
        "underworld" => "484355",
        _ => "8d8478",
    };
    g.own("HomeStone", &format!("{color} detail=hewn smooth=24"))
}
fn coal(g: &mut Good) -> [String; 2] {
    let cold = g.style == "underworld";
    let (ember, flame) = if cold {
        (
            "1c2a24 glow=.1,.9,.45 rough=.8",
            "9dffd0 glow=1.2,6,3.4 rough=.5",
        )
    } else {
        (
            "4a1a0c detail=oxide frequency=14 contrast=1 bump=.3 rough=.9 glow=1.5,.3,.03",
            "ffb050 glow=8,3,.5 rough=.5",
        )
    };
    if cold {
        return [g.own("HomeEmber", ember), g.own("HomeFlame", flame)];
    }
    [g.common("Embers", ember), g.common("Flame", flame)]
}
/// Tongues of fire above a bed of embers.
fn blaze(q: Quality, mat: &str, at: Point, r: f64, h: f64) -> String {
    let spots = [
        [0., 0., 1.],
        [0.6, 0.2, 0.62],
        [-0.55, 0.25, 0.7],
        [0.15, -0.5, 0.5],
        [-0.3, -0.4, 0.4],
    ];
    spots
        .iter()
        .take(q.pick(1, 4, 5))
        .map(|[x, y, k]| {
            let foot = [at[0] + r * x, at[1] + 0.7 * r * y, at[2]];
            let (w, h) = (0.42 * r * (0.5 + 0.5 * k), h * k);
            let rows = [
                [0., 0.5 * w],
                [0.18 * h, w],
                [0.42 * h, 0.84 * w],
                [0.7 * h, 0.42 * w],
                [h, 0.03 * w],
            ];
            turned_along(mat, foot, [-0.12 * x, -0.05, 1.], &rows, q.pick(4, 6, 9))
        })
        .collect()
}
fn log(q: Quality, mat: &str, a: Point, b: Point, r: f64) -> String {
    let d = less(b, a);
    let l = dot(d, d).sqrt();
    turned_along(
        mat,
        a,
        d,
        &[[0., r], [0.5 * l, 1.06 * r], [l, 0.92 * r]],
        q.pick(5, 7, 10),
    )
}

/// Where a room is warm: a hearth with a hood, an iron stove or a hob.
pub(in super::super) fn stove(g: &mut Good) {
    let s = Set::new(g);
    match g.style {
        "industrial" => iron_stove(g, &s),
        "station" => hob(g, &s),
        _ => hearth(g, &s),
    }
}
fn hearth(g: &mut Good, s: &Set) {
    let [w, d, h] = g.size;
    let q = g.q;
    let [a, b] = [0.5 * w, 0.5 * d];
    let stone = masonry(g);
    let [ember, flame] = coal(g);
    let soot = g.common("Soot", "17130f rough=.96");
    let base = 0.34;
    let open = 0.98;
    let mut t = slab(q, &stone, [-a, -b, 0.], [a, b, base], 0.02);
    // Cheeks and the back.
    let side = 0.2;
    for k in [-1., 1.] {
        let n = q.pick(1, 3, 3);
        let step = (open - base) / n as f64;
        for i in 0..n {
            let z = base + i as f64 * step;
            let e = 0.012 * (i % 2) as f64;
            let [u, v] = [k * (a - 0.02 - e), k * (a - side - e)];
            t += &slab(
                q,
                &stone,
                [u.min(v), 0.1 - b + e, z - 0.002],
                [
                    u.max(v),
                    b,
                    z + step + if i + 1 < n { -0.004 } else { 0.012 },
                ],
                0.012,
            );
        }
        t += &s.leg(
            [k * (a - 0.1), 0.06 - b],
            0.085,
            [base - 0.002, open + 0.002],
            [0., -1.],
        );
    }
    t += &block(
        &soot,
        [side - a, b - 0.06, base],
        [a - side, b - 0.002, open],
    );
    // A mantel carries the hood, which leans against the wall.
    t += &s.top([0., -0.01], [w, d - 0.02], [open, open + 0.075]);
    let ring = |x: f64, y: f64, z: f64| vec![[-x, y, z], [x, y, z], [x, b, z], [-x, b, z]];
    let low = open + 0.07;
    let rows: &[f64] = q.pick(
        &[0., 1.],
        &[0., 0.25, 0.6, 1.],
        &[0., 0.2, 0.4, 0.6, 0.8, 1.],
    );
    let rings: Vec<_> = rows
        .iter()
        .map(|t| {
            let k = libm::pow(*t, 0.8);
            ring(
                mix(a - 0.1, 0.26, k),
                mix(0.1 - b, b - 0.22, k),
                mix(low, h, *t),
            )
        })
        .collect();
    t += &loft(&stone, &rings);
    // The fire on two logs.
    let z = base;
    let bed = [[0., 0.3], [0.03, 0.27], [0.055, 0.12]];
    t += &turned_along(
        &ember,
        [0., 0.03, z - 0.004],
        [0., 0., 1.],
        &bed,
        q.pick(6, 9, 14),
    );
    if s.fine() {
        for (x, y, r) in [(0.26, -0.06, 0.045), (0.24, 0.1, 0.05)] {
            t += &log(q, &soot, [-x, y, z + 0.055], [x, y + 0.03, z + 0.06], r);
        }
        // A kettle hangs from a hook.
        let k = [0.2, 0.0, 0.];
        let pot = [
            [0., 0.03],
            [0.02, 0.085],
            [0.08, 0.11],
            [0.13, 0.095],
            [0.15, 0.1],
            [0.156, 0.085],
        ];
        t += &turned_along(
            &s.metal,
            [k[0], k[1], z + 0.25],
            [0., 0., 1.],
            &pot,
            q.pick(6, 9, 16),
        );
        let hook = [[k[0], k[1], z + 0.39], [k[0], k[1], open + 0.01]];
        t += &tube(q, &s.metal, &hook, 0.007);
    }
    t += &blaze(q, &flame, [-0.05, 0.02, z + 0.04], 0.17, 0.36);
    let color = if g.style == "underworld" {
        "6dffb8"
    } else {
        "ff9a48"
    };
    t += &format!(
        "  glow -0.05,-0.12,{} power=2.2 range=6 color={color} flicker=.25 radius=.12\n",
        neat(z + 0.32)
    );
    g.add(&t);
}
fn iron_stove(g: &mut Good, s: &Set) {
    let [_, d, h] = g.size;
    let q = g.q;
    let b = 0.5 * d;
    let iron = g.common(
        "Iron",
        "4a4b4d detail=metal rust=.12 metal=.7 rough=.45 smooth=24",
    );
    let [_, flame] = coal(g);
    let (a, top) = (0.36, 0.86);
    let plate = |t: &mut String, r: Flat, z: Flat, cut: f64| {
        *t += &slab(q, &iron, [-r[0], -r[1], z[0]], [r[0], r[1], z[1]], cut);
    };
    let mut t = slab(q, &s.metal, [-0.69, -b, 0.], [0.69, b, 0.02], 0.004);
    t += &s.legs([0., 0.], [a - 0.06, b - 0.14], 0.07, [0.018, 0.2]);
    plate(&mut t, [a, b - 0.08], [0.19, top - 0.04], 0.03);
    plate(&mut t, [a + 0.04, b - 0.04], [top - 0.045, top], 0.012);
    let y = 0.08 - b;
    t += &slab(
        q,
        &s.metal,
        [-0.2, y - 0.02, 0.36],
        [0.2, y + 0.004, 0.68],
        0.008,
    );
    for i in 0..3 {
        let z = 0.42 + 0.075 * i as f64;
        t += &slab(
            q,
            &flame,
            [-0.14, y - 0.025, z],
            [0.14, y - 0.01, z + 0.035],
            0.,
        );
    }
    t += &slab(
        q,
        &s.metal,
        [0.15, y - 0.045, 0.5],
        [0.18, y - 0.015, 0.6],
        0.005,
    );
    if s.fine() {
        for x in [-0.17, 0.17] {
            let rows = [[0., 0.12], [0.012, 0.12], [0.016, 0.1]];
            t += &turned_along(
                &s.metal,
                [x, -0.05, top - 0.002],
                [0., 0., 1.],
                &rows,
                q.pick(6, 12, 18),
            );
        }
        let pot = [
            [0., 0.09],
            [0.13, 0.1],
            [0.14, 0.108],
            [0.15, 0.1],
            [0.165, 0.02],
            [0.19, 0.022],
        ];
        t += &turned_along(
            &s.metal,
            [0.17, -0.05, top + 0.012],
            [0., 0., 1.],
            &pot,
            q.pick(6, 12, 18),
        );
    }
    // The pipe bends into the wall.
    let line = [
        [0., b - 0.16, top - 0.02],
        [0., b - 0.16, h - 0.1],
        [0., b, h - 0.1],
    ];
    t += &tube(q, &iron, &line, 0.07);
    t += &collar(q, &s.metal, [0., b - 0.16, top], 0.075, 0.03);
    t += &format!(
        "  glow 0,{},.5 power=1.2 range=4.5 color=ff9a48 flicker=.2 radius=.1\n",
        neat(y - 0.14)
    );
    g.add(&t);
}
fn hob(g: &mut Good, s: &Set) {
    let [w, d, h] = g.size;
    let q = g.q;
    let [a, b] = [0.5 * w, 0.5 * d];
    let hot = g.common("Hot", "ff7a3a glow=2.6,.7,.12 rough=.4");
    let mut t = slab(
        q,
        &s.frame,
        [0.05 - a, 0.09 - b, 0.],
        [a - 0.05, b, 0.09],
        0.01,
    );
    t += &s.cabinet([0.01 - a, a - 0.01], [0.06 - b, b], [0.088, 0.86], 3, false);
    t += &s.top([0., 0.], [w, d], [0.855, 0.9]);
    let n = q.pick(8, 14, 24);
    for (x, y, r) in [(-0.4, -0.06, 0.13), (-0.08, -0.1, 0.09), (-0.1, 0.14, 0.1)] {
        for (mat, k, z) in [
            (&s.frame, 1., 0.0),
            (&hot, 0.86, 0.003),
            (&s.frame, 0.7, 0.0055),
        ] {
            let rows = [[0., k * r], [0.006 + z, k * r]];
            t += &turned_along(mat, [x, y, 0.899], [0., 0., 1.], &rows, n);
        }
    }
    let pot = [
        [0., 0.1],
        [0.01, 0.12],
        [0.14, 0.12],
        [0.148, 0.126],
        [0.158, 0.11],
        [0.17, 0.02],
        [0.19, 0.025],
    ];
    t += &turned_along(&s.metal, [0.36, 0.04, 0.899], [0., 0., 1.], &pot, n);
    // Back wall with a hood and light below it.
    t += &slab(
        q,
        &s.board,
        [0.01 - a, b - 0.03, 0.89],
        [a - 0.01, b, 1.5],
        0.004,
    );
    let ring = |x: f64, y: f64, z: f64| vec![[-x, y, z], [x, y, z], [x, b, z], [-x, b, z]];
    t += &loft(
        &s.wood,
        &[
            ring(0.6, 0.12 - b, 1.48),
            ring(0.6, 0.12 - b, 1.56),
            ring(0.24, b - 0.3, 1.8),
            ring(0.24, b - 0.3, h),
        ],
    );
    t += &slab(q, &s.glow, [-0.4, -0.05, 1.468], [0.4, 0.02, 1.484], 0.);
    t += "  glow 0,-.05,1.42 power=.7 range=3.5 color=dbe8ff\n";
    g.add(&t);
}

fn woven(g: &mut Good, role: &str, color: &str) -> String {
    g.own(role, &format!("{color} detail=weave smooth=62"))
}
/// Colours of woven things: border, then pattern.
fn weave(g: &mut Good) -> [String; 2] {
    let (edge, mark) = match g.style {
        "castle" => ("2f2a3c", "b98a3c"),
        "temple" => ("e6d9bd", "c79a48"),
        "industrial" => ("2f3331", "8b8a78"),
        "timber" => ("5b4632", "d8c39a"),
        "elven" => ("3f5f58", "d8cf9f"),
        "dwarven" => ("2d2836", "b9803f"),
        "desert" => ("28405a", "e0b765"),
        "station" => ("2c3136", "9aa6ae"),
        "nordic" => ("7a3b2e", "d9cba8"),
        "underworld" => ("1e1a24", "8f7f72"),
        _ => ("4e5a3c", "cdbb8c"),
    };
    [woven(g, "HomeEdge", edge), woven(g, "HomeMark", mark)]
}
/// A woven rug or a long runner: a border, diamonds and fringes.
pub(in super::super) fn rug(g: &mut Good) {
    let [w, d, _] = g.size;
    let q = g.q;
    let [edge, mark] = weave(g);
    let field = g.mat("Cloth");
    let [a, b] = [
        0.5 * w,
        0.5 * d - if g.style == "station" { 0. } else { 0.05 },
    ];
    let corner = match g.style {
        "elven" => 0.42 * w,
        "station" => 0.12,
        _ => 0.,
    };
    let sheet = |mat: &str, k: f64, z: f64| {
        let c = if corner > 0. {
            Cut::Soft(corner)
        } else {
            Cut::Square
        };
        let [w, d] = [2. * (a - k), 2. * (b - k)];
        stack(
            mat,
            [0., 0.],
            c,
            &[[w, d, 0.], [w, d, z - 0.002], [w - 0.004, d - 0.004, z]],
        )
    };
    let mut t = sheet(&edge, 0., 0.009);
    if q == Quality::Blockout {
        return g.add(&t);
    }
    t += &sheet(&mark, 0.07, 0.0115);
    t += &sheet(&field, 0.09, 0.014);
    if g.style != "station" {
        let n = ((2. * b - 0.3) / (0.62 * w)).round().max(1.);
        let step = (2. * b - 0.3) / n;
        for i in 0..n as usize {
            let y = 0.15 - b + (i as f64 + 0.5) * step;
            let r = [(a - 0.16).min(0.62 * step), 0.46 * step];
            for (mat, k, z) in [
                (&edge, 1., 0.0165),
                (&mark, 0.7, 0.0185),
                (&field, 0.48, 0.0205),
                (&mark, 0.16, 0.022),
            ] {
                let line = [
                    [0., -r[1] * k],
                    [r[0] * k, 0.],
                    [0., r[1] * k],
                    [-r[0] * k, 0.],
                ];
                t += &moved(&tile(q, mat, &line, [0.004, z], 0.), [0., y, 0.]);
            }
        }
        // Fringes where the warp ends.
        if corner == 0. {
            let n = (w / 0.045) as usize;
            let step = (w - 0.02) / n as f64;
            for y in [-b - 0.02, b + 0.02] {
                let first = block(
                    &mark,
                    [0.012 - a, y - 0.03, 0.],
                    [0.012 - a + 0.55 * step, y + 0.03, 0.006],
                );
                t += &again(&first, n, [step, 0., 0.]);
            }
        }
    } else {
        for x in [-0.5, 0.5] {
            t += &block(
                &mark,
                [x * a - 0.01, 0.16 - b, 0.004],
                [x * a + 0.01, b - 0.16, 0.0165],
            );
        }
    }
    g.add(&t);
}

pub(in super::super) fn plate(g: &mut Good) {
    let r = 0.5 * g.size[0];
    let h = g.size[2];
    let mat = ware(g);
    let rows = [
        [r * 0.05, h - 0.016],
        [r * 0.6, h - 0.015],
        [r * 0.7, h - 0.012],
        [r * 0.97, h],
        [r, h - 0.004],
        [r * 0.62, 0.],
        [r * 0.05, 0.],
    ];
    let t = lathe(&mat, [0.; 3], &rows, g.q.pick(8, 14, 26));
    g.add(&t);
}
/// Glazed clay, pewter or silver, by style.
fn ware(g: &mut Good) -> String {
    let text = match g.style {
        "castle" | "dwarven" => "9a9a98 detail=metal metal=.8 rough=.36 smooth=60",
        "temple" => "d8b26a detail=metal metal=.85 rough=.3 smooth=60",
        "industrial" => "d9dcd8 rough=.32 smooth=60",
        "elven" => "e4e4d6 rough=.3 smooth=60",
        "desert" => "2f7f93 rough=.28 smooth=60",
        "station" => "e6e8e8 rough=.4 smooth=60",
        "nordic" => "8a6a48 detail=wood smooth=60",
        "underworld" => "b7a893 detail=plain cracks=.3 rough=.6 smooth=60",
        "timber" => "a98a5e detail=plain rough=.4 smooth=60",
        _ => "a5673f detail=plain rough=.42 smooth=60",
    };
    g.own("HomeWare", text)
}
pub(in super::super) fn cup(g: &mut Good) {
    let h = g.size[2];
    let q = g.q;
    let mat = ware(g);
    let wine = g.common("Wine", "3a0f12 rough=.12 smooth=60");
    let n = q.pick(6, 10, 18);
    let goblet = matches!(g.style, "castle" | "temple" | "elven" | "underworld");
    let rows: Vec<Flat> = if goblet {
        vec![
            [0.004, 0.],
            [0.03, 0.],
            [0.028, 0.006],
            [0.007, 0.014],
            [0.007, 0.42 * h],
            [0.03, 0.56 * h],
            [0.036, 0.8 * h],
            [0.034, h],
            [0.03, h],
            [0.031, 0.8 * h],
            [0.004, 0.66 * h],
        ]
    } else {
        vec![
            [0.004, 0.],
            [0.034, 0.],
            [0.037, 0.12 * h],
            [0.035, 0.6 * h],
            [0.037, h],
            [0.032, h],
            [0.031, 0.78 * h],
            [0.004, 0.76 * h],
        ]
    };
    let mut t = lathe(&mat, [0.; 3], &rows, n);
    if q != Quality::Blockout {
        let z = 0.86 * h;
        t += &format!("  cylinder {wine} 0,0,{} 0.0315 0.004 sides={n}\n", neat(z));
        if !goblet {
            let line = [
                [0.034, 0., 0.84 * h],
                [0.062, 0., 0.7 * h],
                [0.06, 0., 0.36 * h],
                [0.034, 0., 0.24 * h],
            ];
            t += &tube(q, &mat, &bent(&line, 0.02, q.pick(1, 2, 4)), 0.005);
        }
    }
    g.add(&t);
}
/// A bowl with bread and fruit. Copies differ in what lies in it.
pub(in super::super) fn bowl(g: &mut Good) {
    let r = 0.5 * g.size[0];
    let q = g.q;
    let mat = ware(g);
    let h = 0.075;
    let rows = [
        [0.05 * r, 0.],
        [0.42 * r, 0.],
        [0.44 * r, 0.008],
        [0.86 * r, 0.62 * h],
        [r, h],
        [0.95 * r, h],
        [0.8 * r, 0.62 * h],
        [0.05 * r, 0.016],
    ];
    let mut t = lathe(&mat, [0.; 3], &rows, q.pick(8, 14, 24));
    if q == Quality::Blockout {
        return g.add(&t);
    }
    let bread = g.common("Bread", BREAD);
    let red = g.common(
        "Fruit",
        "9c2b1f detail=stone frequency=6 contrast=.3 bump=.01 rough=.4 smooth=60",
    );
    let loaf = g.rng.unit() < 0.5;
    if loaf {
        let turn = g.rng.between(-0.5, 0.5);
        let (s, c) = libm::sincos(turn);
        let l = 0.78 * r;
        let rows = [
            [0., 0.012],
            [0.12 * l, 0.03],
            [0.6 * l, 0.044],
            [1.4 * l, 0.044],
            [1.88 * l, 0.03],
            [2. * l, 0.012],
        ];
        t += &turned_along(
            &bread,
            [-l * c, -l * s, 0.07],
            [c, s, 0.02],
            &rows,
            q.pick(5, 8, 12),
        );
    }
    let n = if loaf { 2 } else { 5 };
    for i in 0..n {
        let k = TAU * i as f64 / n as f64 + g.rng.between(0., 0.5);
        let (s, c) = libm::sincos(k);
        let out = if loaf {
            0.62
        } else if i == 4 {
            0.
        } else {
            0.42
        } * r;
        // The one on top is the largest and rests on the others.
        let more = if !loaf && i == 4 { 0.006 } else { 0. };
        let e = g.rng.between(0.026, 0.032) + more;
        let mat = if g.rng.unit() < 0.7 { &red } else { &bread };
        let z = 0.045 + if !loaf && i == 4 { 0.034 } else { 0.008 };
        let rows = [
            [-e, 0.25 * e],
            [-0.6 * e, 0.82 * e],
            [0., e],
            [0.6 * e, 0.8 * e],
            [0.86 * e, 0.3 * e],
        ];
        t += &turned_along(
            mat,
            [out * c, out * s, z],
            [0.1, 0., 1.],
            &rows,
            q.pick(5, 7, 12),
        );
    }
    g.add(&t);
}
/// One or more books that lie on each other.
pub(in super::super) fn book(g: &mut Good) {
    let page = g.common("Paper", PAPER);
    let covers = [
        g.mat("Cloth"),
        g.common("Red", RED),
        g.common("Green", GREEN),
    ];
    let q = g.q;
    let first = (g.rng.unit() * 3.) as usize;
    let mut t = String::new();
    let mut z = 0.;
    for i in 0..3 {
        let [w, d] = [0.17 - 0.015 * i as f64, 0.24 - 0.02 * i as f64];
        let h = g.rng.between(0.028, 0.044);
        let (s, c) = libm::sincos(g.rng.between(-0.2, 0.2));
        let flat = |mat: &str, a: Flat, b: Flat, z: Flat| {
            let ring = |z: f64| {
                [[a[0], b[0]], [a[1], b[0]], [a[1], b[1]], [a[0], b[1]]]
                    .map(|[x, y]| [x * c - y * s, x * s + y * c, z])
                    .to_vec()
            };
            loft(mat, &[ring(z[0]), ring(z[1])])
        };
        let cover = &covers[(first + i) % 3];
        let (a, b, e) = (0.5 * w, 0.5 * d, 0.004);
        t += &flat(cover, [-a, a], [-b, b], [z, z + e]);
        t += &flat(cover, [-a, a], [-b, b], [z + h - e, z + h]);
        t += &flat(cover, [-a, e - a], [-b, b], [z, z + h]);
        if q != Quality::Blockout {
            t += &flat(
                &page,
                [e - a - 0.001, a - 0.006],
                [0.006 - b, b - 0.006],
                [z + 0.003, z + h - 0.003],
            );
        }
        z += h - 0.0004;
    }
    g.add(&t);
}
/// Grain or flour in linen, tied at the top.
pub(in super::super) fn sack(g: &mut Good) {
    let [w, d, h] = g.size;
    let q = g.q;
    let color = match g.style {
        "station" => "6f7a80",
        "industrial" => "7a7458",
        "underworld" => "5a4a48",
        "elven" => "b9b59a",
        _ => "a08c66",
    };
    let linen = g.own(
        "HomeLinen",
        &format!("{color} detail=weave frequency=110 smooth=62"),
    );
    let cord = g.common("Cord", "5b4630 detail=weave frequency=300");
    let n = q.pick(7, 12, 20);
    let lean = [g.rng.between(-0.05, 0.05), g.rng.between(-0.04, 0.04)];
    let turn = g.rng.between(0., TAU);
    // Height, width, how deep the folds are.
    let rows = [
        [0., 0.78, 0.],
        [0.03, 0.92, 0.01],
        [0.2, 1., 0.02],
        [0.45, 0.94, 0.03],
        [0.65, 0.76, 0.05],
        [0.76, 0.48, 0.1],
        [0.81, 0.25, 0.16],
        [0.84, 0.22, 0.16],
        [0.9, 0.34, 0.2],
        [1., 0.5, 0.26],
        [0.985, 0.42, 0.26],
        [0.93, 0.1, 0.],
    ];
    let rings: Vec<Vec<Point>> = rows
        .iter()
        .map(|[z, k, fold]| {
            (0..n)
                .map(|i| {
                    let t = TAU * i as f64 / n as f64;
                    let (s, c) = libm::sincos(t);
                    let r = k
                        * (1. + fold * libm::sin(5. * t + turn) + 0.03 * libm::sin(2. * t + turn));
                    [
                        0.48 * w * r * c + lean[0] * z * z,
                        0.48 * d * r * s + lean[1] * z * z,
                        z * h,
                    ]
                })
                .collect()
        })
        .collect();
    let mut t = loft(&linen, &rings);
    if q != Quality::Blockout {
        let at = [lean[0] * 0.67, lean[1] * 0.67, 0.8 * h];
        t += &collar(q, &cord, at, 0.125 * w, 0.03);
    }
    g.add(&t);
}
/// Blades, spears and a shield in a stand against the wall.
pub(in super::super) fn rack(g: &mut Good) {
    let s = Set::new(g);
    let [w, d, h] = g.size;
    let q = g.q;
    let [a, b] = [0.5 * w, 0.5 * d];
    let steel = g.common("Steel", "a9aeb2 detail=metal rough=.32");
    let post = 0.78 * h;
    let mut t = s.top([0., 0.], [w, d], [0., 0.07]);
    for x in [0.11 - a, a - 0.11] {
        t += &s.leg([x, b - 0.09], 0.075, [0.04, post], [x.signum(), 0.]);
        // A batten inside holds the planks together.
        t += &block(
            &s.wood,
            [x - 0.03, 0.03 - b, 0.012],
            [x + 0.03, b - 0.03, 0.05],
        );
    }
    let rail = if matches!(s.style, "temple" | "dwarven") {
        &s.board
    } else {
        &s.other
    };
    for z in [0.52 * post, post - 0.06] {
        t += &slab(
            q,
            rail,
            [0.03 - a, b - 0.13, z],
            [a - 0.03, b - 0.05, z + 0.055],
            0.008,
        );
    }
    let far = b - 0.15;
    let near = 0.09 - b;
    let lean = |x: f64, z: f64| [x, mix(near + 0.1, far - 0.012, z / post), 0.058 + z];
    let shaft = |t: &mut String, x: f64, high: f64| {
        *t += &tube(q, &s.wood, &[lean(x, 0.), lean(x, high - 0.07)], 0.0145);
    };
    let dir = less(lean(0., 1.), lean(0., 0.));
    // Spears.
    for (x, high) in [(0.2 - a, h - 0.24), (0.34 - a, h - 0.28)] {
        shaft(&mut t, x, high);
        let foot = lean(x, high - 0.08);
        let rows = [
            [0., 0.012, 0.012],
            [0.05, 0.034, 0.012],
            [0.1, 0.028, 0.011],
            [0.24, 0.002, 0.002],
        ];
        let rings: Vec<_> = rows
            .iter()
            .map(|[l, w, d]| {
                let p = go(foot, *l, unit(dir));
                vec![
                    [p[0] - w, p[1], p[2]],
                    [p[0], p[1] - d, p[2]],
                    [p[0] + w, p[1], p[2]],
                    [p[0], p[1] + d, p[2]],
                ]
            })
            .collect();
        t += &loft(&steel, &rings);
    }
    // Swords stand on their points.
    for (i, x) in [0.52 - a, 0.66 - a].into_iter().enumerate() {
        let l = 0.86 - 0.06 * i as f64;
        let blade = |z: f64, w: f64| {
            let p = lean(x, z);
            vec![
                [p[0] - w, p[1], p[2]],
                [p[0], p[1] - 0.006, p[2]],
                [p[0] + w, p[1], p[2]],
                [p[0], p[1] + 0.006, p[2]],
            ]
        };
        t += &loft(
            &steel,
            &[blade(0., 0.003), blade(0.09, 0.019), blade(l, 0.026)],
        );
        let p = lean(x, l);
        t += &slab(
            q,
            &s.metal,
            [x - 0.095, p[1] - 0.014, p[2] - 0.004],
            [x + 0.095, p[1] + 0.014, p[2] + 0.02],
            0.006,
        );
        t += &tube(q, &s.cloth, &[lean(x, l + 0.012), lean(x, l + 0.14)], 0.014);
        t += &nail(q, &s.metal, lean(x, l + 0.14), dir, 0.022);
    }
    // An axe.
    let x = a - 0.42;
    shaft(&mut t, x, 1.12);
    let p = lean(x, 0.98);
    let line = [[0.03, -0.02], [0.034, 0.04], [0.09, 0.12], [0.07, 0.14]];
    t += &panel(
        &steel,
        &mirrored(&line),
        [0.013, -0.013],
        0.004,
        &|v, u, o| [p[0] + u, p[1] + o, p[2] + v],
    );
    // A shield leans in front.
    let (x, r) = (a - 0.2, 0.19);
    // The flat side of a coarse outline lies lower.
    let low = q.pick(0.9, 1., 1.) * r;
    let mid = [x, near + 0.075, 0.066 + low];
    let face = [0., -1., 0.24];
    let n = q.pick(8, 14, 24);
    let disc = [
        [-0.012, 0.97 * r],
        [0.004, r],
        [0.03, 0.72 * r],
        [0.04, 0.3 * r],
    ];
    t += &turned_along(&s.cloth, mid, face, &disc, n);
    if s.fine() {
        let ring = [[-0.016, 1.01 * r], [0.012, 1.03 * r], [0.018, 0.93 * r]];
        t += &turned_along(&s.metal, mid, face, &ring, n);
        t += &nail(q, &s.metal, go(mid, 0.04, unit(face)), face, 0.05);
    }
    g.add(&t);
}
/// A heap of coins with cups and stones.
pub(in super::super) fn hoard(g: &mut Good) {
    let [w, d, h] = g.size;
    let q = g.q;
    let gold = g.common(
        "Gold",
        "e0a83c detail=stone frequency=26 contrast=.5 bump=.22 rough=.34 metal=.85 smooth=26",
    );
    let coin = g.common(
        "Coin",
        "f0bd52 detail=metal bump=.2 rough=.26 metal=.9 smooth=30",
    );
    let gem = [
        g.common("Ruby", "a3142a rough=.08 smooth=4"),
        g.common("Jade", "1f8f5f rough=.08 smooth=4"),
    ];
    // The bare heap stands for the coins and goblets as well.
    let (wide, tall) = if q == Quality::Blockout {
        (0.48, 1.)
    } else {
        (0.43, 0.86)
    };
    let n = q.pick(8, 16, 26);
    let turn = g.rng.between(0., TAU);
    let level = |k: f64| h * tall * (1. - k * k) * (1. - 0.2 * k);
    let edge = |t: f64| 1. + 0.06 * libm::sin(3. * t + turn) + 0.015 * libm::sin(5. * t);
    let rings: Vec<Vec<Point>> = [1., 0.9, 0.72, 0.5, 0.28, 0.06]
        .map(|k| {
            (0..n)
                .map(|i| {
                    let t = TAU * i as f64 / n as f64;
                    let (s, c) = libm::sincos(t);
                    [
                        wide * w * k * edge(t) * c,
                        wide * d * k * edge(t) * s,
                        level(k),
                    ]
                })
                .collect()
        })
        .to_vec();
    let mut t = loft(&gold, &rings);
    let many = q.pick(0, 46, 90);
    for _ in 0..many {
        let k = libm::sqrt(g.rng.between(0.01, 1.25));
        let a = g.rng.between(0., TAU);
        let (s, c) = libm::sincos(a);
        let e = edge(a) * k;
        let (x, y) = (wide * w * e * c, wide * d * e * s);
        let slope = if k > 1.02 { 0. } else { 26. };
        let z = if k > 1.02 { 0.004 } else { level(k) + 0.004 };
        t += &format!(
            "  cylinder {coin} 0,0,0 .021 .006 sides={} rot={},{},0 at={}\n",
            q.pick(5, 7, 10),
            neat(g.rng.between(-0.6, 0.6) * slope),
            neat(g.rng.between(-0.6, 0.6) * slope),
            show([x, y, z])
        );
    }
    if q != Quality::Blockout {
        let cup = [
            [0.004, 0.],
            [0.05, 0.],
            [0.045, 0.01],
            [0.012, 0.025],
            [0.012, 0.08],
            [0.05, 0.12],
            [0.058, 0.19],
            [0.05, 0.19],
            [0.044, 0.13],
            [0.004, 0.11],
        ];
        for (x, y, tilt) in [(-0.2, -0.12, 70.), (0.2, 0.1, 64.)] {
            let k = libm::sqrt((x / (wide * w)).powi(2) + (y / (wide * d)).powi(2));
            let line = lathe(&coin, [0.; 3], &cup, q.pick(6, 10, 18));
            t += &format!(
                "{} rot={tilt},0,{} at={}\n",
                line.trim_end(),
                60. * x,
                show([x, y, level(k) - 0.012])
            );
        }
        for i in 0..6 {
            let (a, k) = (g.rng.between(0., TAU), g.rng.between(0.3, 0.85));
            let (s, c) = libm::sincos(a);
            let e = edge(a) * k;
            let at = [wide * w * e * c, wide * d * e * s, level(k) + 0.004];
            let rows = [[-0.018, 0.012], [0., 0.026], [0.012, 0.018]];
            t += &turned_along(&gem[i % 2], at, [0.2 * c, 0.2 * s, 1.], &rows, 6);
        }
    }
    g.add(&t);
}
/// A bench for craftsmen with tools on a board behind it.
pub(in super::super) fn workbench(g: &mut Good) {
    let s = Set::new(g);
    let [w, d, h] = g.size;
    let q = g.q;
    let [a, b] = [0.5 * w, 0.5 * d];
    let top = 0.9;
    let t0 = 0.075;
    let steel = g.common("Steel", "a9aeb2 detail=metal rough=.32");
    let mut t = s.top([0., -0.0125], [w, d - 0.025], [top - t0, top]);
    for x in [-0.5 * a, 0.5 * a] {
        let far = [x + 0.035, b - 0.05, top - t0 + 0.03];
        t += &block(&s.wood, [x - 0.035, 0.05 - b, top - t0 - 0.03], far);
    }
    t += &s.legs(
        [0., -0.01],
        [a - 0.12, b - 0.12],
        0.1,
        [0., top - t0 + 0.02],
    );
    t += &slab(
        q,
        &s.board,
        [0.1 - a, 0.1 - b, 0.2],
        [a - 0.1, b - 0.1, 0.235],
        0.005,
    );
    // The board with tools.
    let y = b - 0.035;
    let back = if s.style == "temple" {
        &s.wood
    } else {
        &s.other
    };
    let n = 4;
    let step = (h - top) / n as f64;
    for i in 0..n {
        let z = top + i as f64 * step;
        let mat = if i % 2 == 0 { back } else { &s.board };
        t += &slab(
            q,
            mat,
            [0.05 - a, y, if i == 0 { z - 0.05 } else { z - 0.002 }],
            [a - 0.05, b, z + step - 0.005],
            0.004,
        );
    }
    for x in [0.06 - a, a - 0.06] {
        t += &slab(
            q,
            &s.frame,
            [x - 0.04, y - 0.02, 0.2],
            [x + 0.04, b - 0.001, h - 0.01],
            0.006,
        );
    }
    if !s.fine() {
        return g.add(&t);
    }
    let out = y - 0.022;
    let peg = |x: f64, z: f64| {
        turned_along(
            &s.metal,
            [x, y + 0.006, z],
            [0., -1., 0.],
            &[[0., 0.006], [0.045, 0.006]],
            5,
        )
    };
    // Hammer, saw, tongs and two chisels.
    let (x, z) = (-0.62, h - 0.2);
    t += &peg(x, z + 0.028);
    t += &tube(q, &s.wood, &[[x, out, z - 0.3], [x, out, z + 0.03]], 0.013);
    t += &slab(
        q,
        &steel,
        [x - 0.07, out - 0.02, z],
        [x + 0.055, out + 0.02, z + 0.045],
        0.008,
    );
    let (x, z) = (-0.24, h - 0.3);
    let blade = [[-0.2, 0.02], [-0.2, 0.05], [0.16, 0.12], [0.16, -0.01]];
    let ring = |y: f64| {
        blade
            .iter()
            .map(|[u, v]| [x + u, y, z + v])
            .collect::<Vec<_>>()
    };
    t += &loft(&steel, &[ring(out - 0.002), ring(out + 0.002)]);
    t += &slab(
        q,
        &s.wood,
        [x + 0.15, out - 0.013, z - 0.03],
        [x + 0.25, out + 0.013, z + 0.13],
        0.01,
    );
    t += &peg(x + 0.17, z + 0.11);
    let (x, z) = (0.2, h - 0.17);
    t += &peg(x, z - 0.07);
    for k in [-1., 1.] {
        let line = [
            [x + k * 0.05, out, z - 0.36],
            [x + k * 0.012, out, z - 0.09],
            [x - k * 0.03, out, z + 0.02],
            [x - k * 0.004, out, z + 0.06],
        ];
        t += &tube(q, &steel, &line, 0.007);
    }
    for x in [0.42, 0.52, 0.62] {
        let z = h - 0.18;
        t += &peg(x, z);
        t += &tube(q, &s.wood, &[[x, out, z - 0.11], [x, out, z + 0.01]], 0.014);
        t += &slab(
            q,
            &steel,
            [x - 0.01, out - 0.003, z - 0.25],
            [x + 0.01, out + 0.003, z - 0.105],
            0.,
        );
    }
    // A vice at the edge and work in progress.
    let (x, y) = (0.62, -b);
    t += &slab(
        q,
        &s.metal,
        [x - 0.08, y + 0.06, top - 0.015],
        [x + 0.08, y + 0.2, top + 0.05],
        0.01,
    );
    t += &slab(
        q,
        &steel,
        [x - 0.07, y + 0.13, top + 0.045],
        [x + 0.07, y + 0.17, top + 0.13],
        0.006,
    );
    t += &slab(
        q,
        &steel,
        [x - 0.07, y + 0.07, top + 0.045],
        [x + 0.07, y + 0.1, top + 0.13],
        0.006,
    );
    t += &tube(
        q,
        &steel,
        &[[x, y + 0.165, top + 0.075], [x, y + 0.01, top + 0.075]],
        0.012,
    );
    t += &tube(
        q,
        &steel,
        &[
            [x - 0.06, y + 0.02, top + 0.075],
            [x + 0.06, y + 0.02, top + 0.075],
        ],
        0.006,
    );
    let boards = [
        ([-0.6, -0.2, 0.], [0.02, -0.08, 0.025]),
        ([-0.52, -0.16, 0.024], [0.1, -0.05, 0.046]),
    ];
    for (p, r) in boards {
        t += &slab(
            q,
            &s.board,
            [p[0], p[1], top + p[2] - 0.001],
            [r[0], r[1], top + r[2]],
            0.004,
        );
    }
    g.add(&t);
}
/// An anvil on a block of wood.
pub(in super::super) fn anvil(g: &mut Good) {
    let q = g.q;
    let steel = g.common(
        "Iron",
        "54575b detail=metal edges=.5 metal=.8 rough=.42 smooth=24",
    );
    let bark = g.mat("Wood");
    let band = g.mat("Metal");
    let n = q.pick(7, 11, 18);
    let log = [[0., 0.27], [0.03, 0.29], [0.42, 0.265], [0.45, 0.25]];
    let mut t = turned_along(&bark, [0.; 3], [0., 0., 1.], &log, n);
    for z in [0.1, 0.33] {
        t += &collar(q, &band, [0., 0., z], 0.272, 0.035);
    }
    let z = 0.448;
    let rows = [
        [0.34, 0.24, z],
        [0.34, 0.24, z + 0.04],
        [0.2, 0.12, z + 0.1],
        [0.2, 0.12, z + 0.15],
        [0.4, 0.15, z + 0.2],
        [0.4, 0.15, z + 0.29],
    ];
    t += &stack(
        &steel,
        [0.02, 0.],
        q.pick(Cut::Square, Cut::Soft(0.012), Cut::Soft(0.012)),
        &rows,
    );
    let horn = [[0., 0.058], [0.1, 0.05], [0.2, 0.026], [0.24, 0.008]];
    t += &turned_along(
        &steel,
        [-0.17, 0., z + 0.235],
        [-1., 0., 0.1],
        &horn,
        q.pick(6, 9, 14),
    );
    // The hammer lies on it.
    if q != Quality::Blockout {
        let y = 0.01;
        let top = z + 0.29;
        t += &tube(
            q,
            &bark,
            &[[0.02, y - 0.16, top + 0.028], [0.06, y + 0.06, top + 0.028]],
            0.012,
        );
        t += &slab(
            q,
            &band,
            [0., y + 0.02, top - 0.001],
            [0.13, y + 0.065, top + 0.05],
            0.008,
        );
    }
    g.add(&t);
}
/// A fire in a ring of stones, for a camp.
pub(in super::super) fn campfire(g: &mut Good) {
    let [w, _, _] = g.size;
    let q = g.q;
    let stone = masonry(g);
    let [ember, flame] = coal(g);
    let char = g.common("Soot", "17130f rough=.96");
    let bark = g.common(
        "Bark",
        "4b3a2a detail=bark frequency=7 contrast=.5 bump=.2 rough=.92 smooth=40",
    );
    let r = 0.5 * w - 0.13;
    let mut t = String::new();
    let n = 11;
    for i in 0..n {
        let k = TAU * i as f64 / n as f64;
        let (s, c) = libm::sincos(k);
        let e = g.rng.between(0.1, 0.135);
        let rows = [
            [-0.3 * e, 0.86 * e],
            [0.25 * e, e],
            [0.75 * e, 0.74 * e],
            [1. * e, 0.3 * e],
        ];
        let dir = [g.rng.between(-0.1, 0.1), g.rng.between(-0.1, 0.1), 1.];
        t += &turned_along(
            &stone,
            [r * c, r * s, 0.34 * e],
            dir,
            &rows,
            q.pick(5, 6, 8),
        );
    }
    let bed = [[0., r], [0.035, r - 0.09], [0.06, 0.1]];
    t += &turned_along(&ember, [0.; 3], [0., 0., 1.], &bed, q.pick(7, 11, 16));
    for i in 0..q.pick(3, 5, 6) {
        let k = TAU * i as f64 / q.pick(3., 5., 6.) + 0.3;
        let (s, c) = libm::sincos(k);
        let mat = if i % 2 == 0 { &char } else { &bark };
        t += &log(
            q,
            mat,
            [0.36 * c, 0.36 * s, 0.05],
            [-0.05 * c, -0.05 * s, 0.3],
            0.042,
        );
    }
    t += &blaze(q, &flame, [0., 0., 0.08], 0.22, 0.56);
    let color = if g.style == "underworld" {
        "6dffb8"
    } else {
        "ff9a48"
    };
    t += &format!("  glow 0,0,.55 power=4 range=9 color={color} flicker=.3 radius=.15\n");
    g.add(&t);
}

/// A board for the wall of a kitchen: jars on it, pans, ladles and herbs
/// below. Its back touches the wall.
pub(in super::super) fn hooks(g: &mut Good) {
    let s = Set::new(g);
    let q = g.q;
    let [a, b, h] = [0.5 * g.size[0], 0.5 * g.size[1], g.size[2]];
    let (rod, board) = (0.43, 0.52);
    let mut t = slab(q, &s.other, [-a, -b, board], [a, b, board + 0.028], 0.005);
    t += &slab(
        q,
        &s.wood,
        [0.02 - a, b - 0.028, rod - 0.06],
        [a - 0.02, b, board + 0.002],
        0.004,
    );
    for m in [-1., 1.] {
        let x = m * (a - 0.1);
        t += &slab(
            q,
            &s.frame,
            [x - 0.018, 0.045 - b, rod - 0.03],
            [x + 0.018, b - 0.01, board + 0.002],
            0.004,
        );
    }
    let y = 0.01;
    let ends = [[-a + 0.09, y, rod], [a - 0.09, y, rod]];
    t += &tube(q, &s.metal, &ends, 0.009);
    let iron = g.common("Pan", "55575a detail=metal metal=.75 rough=.42 smooth=60");
    let copper = g.common("Copper", "b4683c detail=metal metal=.85 rough=.3 smooth=60");
    let green = g.common(
        "Herb",
        "5d7038 detail=fabric frequency=30 contrast=.6 bump=.3 rough=.9 smooth=40",
    );
    let bulb = g.common("Garlic", "ddd3bf detail=plain rough=.6 smooth=60");
    let cord = g.common("Cord", "5b4630 detail=weave frequency=300");
    // From the left: P a large pan, p a small one, l a ladle, h herbs, g garlic.
    let plan = ["PhlpgPh", "hPhlhpP", "PplghPl"][g.variant % 3];
    let n = plan.len();
    for (i, kind) in plan.chars().enumerate() {
        let x = (a - 0.16) * (2. * i as f64 / (n - 1) as f64 - 1.) + g.rng.between(-0.012, 0.012);
        match kind {
            'P' | 'p' => {
                // The lowest pan ends at the lower edge of the piece.
                let r = if kind == 'P' { 0.105 } else { 0.078 };
                let mid = if kind == 'P' { r } else { 0.16 };
                let mat = if (i + g.variant) % 2 == 0 {
                    &iron
                } else {
                    &copper
                };
                let deep = q.pick(0.03, 0.04, 0.045);
                let rows = [
                    [0., 0.004],
                    [0., 0.8 * r],
                    [0.006, 0.86 * r],
                    [deep, r],
                    [deep, 0.95 * r],
                    [0.009, 0.8 * r],
                    [0.008, 0.004],
                ];
                // The bottom shows to the wall.
                t += &turned_along(
                    mat,
                    [x, y + 0.03, mid],
                    [0., -1., 0.],
                    &rows,
                    q.pick(8, 14, 28),
                );
                t += &slab(
                    q,
                    mat,
                    [x - 0.011, y - 0.004, mid + 0.93 * r],
                    [x + 0.011, y + 0.004, rod - 0.012],
                    0.002,
                );
                t += &hook(q, &s.metal, [x, y, rod]);
            }
            'l' => {
                let line = [[x, y, rod - 0.012], [x, y, 0.2], [x, y - 0.012, 0.15]];
                t += &tube(q, &iron, &line, 0.0065);
                let rows = [
                    [0., 0.004],
                    [0.006, 0.02],
                    [0.022, 0.036],
                    [0.04, 0.041],
                    [0.04, 0.036],
                    [0.024, 0.03],
                    [0.012, 0.004],
                ];
                t += &turned_along(
                    &iron,
                    [x, y - 0.03, 0.112],
                    [0., -0.25, 1.],
                    &rows,
                    q.pick(6, 10, 18),
                );
                t += &hook(q, &s.metal, [x, y, rod]);
            }
            'h' => {
                // Stems tied together, the leaves hang down.
                let long = g.rng.between(0.24, 0.31);
                let tie = rod - 0.045;
                for k in 0..q.pick(1, 5, 9) {
                    let turn = TAU * f64::from(k) / f64::from(q.pick(1, 5, 9)) + 0.4;
                    let (sin, cos) = libm::sincos(turn);
                    let wide = q.pick(0., 0.17, 0.2);
                    let l = long * g.rng.between(0.82, 1.);
                    let rows = [
                        [0., 0.006],
                        [0.24 * l, 0.009],
                        [0.42 * l, 0.024],
                        [0.7 * l, 0.03],
                        [0.88 * l, 0.018],
                        [l, 0.003],
                    ];
                    let dir = [wide * cos, 0.6 * wide * sin, -1.];
                    t += &turned_along(
                        &green,
                        [x + 0.003 * cos, y + 0.003 * sin, tie + 0.02],
                        dir,
                        &rows,
                        q.pick(5, 5, 8),
                    );
                }
                let rows = [[0., 0.014], [0.018, 0.014]];
                t += &turned_along(
                    &cord,
                    [x, y, tie - 0.012],
                    [0., 0., 1.],
                    &rows,
                    q.pick(4, 6, 10),
                );
                t += &tube(q, &cord, &[[x, y, tie], [x, y, rod]], 0.004);
            }
            _ => {
                t += &tube(q, &cord, &[[x, y, 0.13], [x, y, rod]], 0.005);
                for k in 0..q.pick(3, 7, 9) {
                    let turn = 2.4 * f64::from(k);
                    let z = 0.13 + 0.22 * f64::from(k) / f64::from(q.pick(2, 6, 8));
                    let at = [x + 0.016 * libm::cos(turn), y + 0.016 * libm::sin(turn), z];
                    t += &format!(
                        "  orb {bulb} {} {} sides={}\n",
                        show(at),
                        show([0.024, 0.024, 0.022]),
                        q.pick(4, 6, 10)
                    );
                }
            }
        }
    }
    // Jars and cups on the board, the largest one reaches the upper edge.
    let clay = ware(g);
    let up = board + 0.0275;
    let lid = s.other.clone();
    let mut x = 0.06 - a;
    let mut k = g.variant;
    while x < a - 0.16 {
        let (r, tall) = [(0.062, h - up), (0.045, 0.1), (0.052, 0.125), (0.05, 0.07)][k % 4];
        let c = [x + r, g.rng.between(-0.02, 0.02), up];
        let open = k % 4 == 3;
        let body = if open { tall } else { tall - 0.018 };
        let mut rows = vec![
            [0.004, 0.],
            [0.72 * r, 0.],
            [0.94 * r, 0.16 * body],
            [r, 0.45 * body],
            [0.92 * r, 0.8 * body],
            [0.76 * r, body],
        ];
        if open {
            rows.extend([[0.68 * r, body], [0.8 * r, 0.5 * body]]);
            rows.push([0.004, 0.2 * body]);
        } else {
            rows.push([0.004, body]);
        }
        t += &lathe(&clay, c, &rows, q.pick(6, 10, 20));
        if !open {
            let z = c[2] + body - 0.001;
            let rows = [
                [0.004, 0.],
                [0.84 * r, 0.],
                [0.84 * r, 0.019],
                [0.004, 0.019],
            ];
            t += &lathe(&lid, [c[0], c[1], z], &rows, q.pick(6, 10, 20));
        }
        x += 2. * r + g.rng.between(0.02, 0.07);
        k += 1;
        if g.rng.unit() < 0.2 {
            x += 0.1;
        }
    }
    g.add(&t);
}
/// Hangs over a rod along X.
fn hook(q: Quality, mat: &str, [x, y, z]: Point) -> String {
    slab(
        q,
        mat,
        [x - 0.005, y - 0.013, z - 0.03],
        [x + 0.005, y + 0.013, z + 0.013],
        0.002,
    )
}
