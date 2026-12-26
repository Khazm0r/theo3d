//! What stands in the streets and yards of a village: a well, market stalls,
//! carts, graves, signs. One shape serves all styles and takes the wood, metal
//! and cloth of each, stone and straw are the same everywhere.
use super::*;

/// Name, size, boxes and maker, as in the list of all things.
pub(in crate::script::catalog::goods) const YARD: [Thing; 16] = [
    thing("well", [2.3, 1.9, 2.75], 1, well),
    thing("stall", [2.7, 1.7, 2.55], 2, stall),
    thing("cart", [1.72, 3.5, 1.3], 1, cart),
    thing("haystack", [2.7, 2.65, 2.7], 1, haystack),
    thing("woodpile", [2.1, 0.62, 1.2], 1, woodpile),
    thing("gravestone", [0.7, 2.1, 0.92], 0, gravestone),
    thing("trough", [1.9, 0.7, 0.56], 1, trough),
    thing("beehive", [0.62, 0.62, 1.15], 1, beehive),
    thing("signpost", [1.5, 0.9, 2.6], 1, signpost),
    thing("lantern_post", [0.35, 1.03, 2.95], 1, lantern_post),
    thing("clothesline", [3.7, 0.7, 1.95], 0, clothesline),
    thing("privy", [1.3, 1.62, 2.35], 1, privy),
    thing("inn_sign", [1.15, 0.24, 2.7], 1, sign),
    thing("smithy_sign", [1.15, 0.24, 2.7], 1, sign),
    thing("bakery_sign", [1.15, 0.24, 2.7], 1, sign),
    thing("store_sign", [1.15, 0.24, 2.7], 1, sign),
];
const fn thing(name: &'static str, size: Point, boxes: usize, make: fn(&mut Good)) -> Thing {
    Thing {
        name,
        size,
        boxes,
        make,
    }
}
/// Copies that differ in goods, cloth or shape.
pub(in crate::script::catalog::goods) fn variants(name: &str) -> usize {
    match name {
        "gravestone" => 6,
        "stall" => 4,
        "cart" | "woodpile" | "haystack" | "clothesline" => 2,
        _ => 1,
    }
}

fn stone(g: &mut Good) -> String {
    g.common(
        "Stone",
        "8f877a detail=hewn contrast=.5 dirt=.35 edges=.2 rough=.86",
    )
}
fn straw(g: &mut Good) -> String {
    g.common(
        "Straw",
        "bfa05a detail=wood axis=z frequency=26 contrast=.7 bump=.35 rough=.96 smooth=40",
    )
}
/// The lines of a shape, turned about Z and moved.
fn placed(lines: &str, yaw: f64, at: Point) -> String {
    let tail = format!(" rot=0,0,{} at={}\n", neat(yaw), show(at));
    lines.lines().map(|l| format!("{l}{tail}")).collect()
}
/// A straight beam with cut edges from `a` to `b`, `half` across and along up.
fn bar(q: Quality, mat: &str, a: Point, b: Point, half: Flat) -> String {
    let up = if (b[2] - a[2]).abs() > (b[0] - a[0]).hypot(b[1] - a[1]) {
        Y
    } else {
        Z
    };
    timber(q, mat, [a, b], up, half, 0.14 * half[0].min(half[1]))
}
/// A round body upright on `at`, rows of radius and height.
fn turned(mat: &str, at: Point, sides: usize, rows: &[Flat]) -> String {
    stack(mat, at, &round(sides), rows)
}
/// A ring around an upright axis with a rectangular section.
fn band(mat: &str, at: Point, [inner, outer]: Flat, [low, high]: Flat, sides: usize) -> String {
    let rows = [[inner, low], [outer, low], [outer, high], [inner, high]];
    let rings: Vec<Vec<Point>> = rows
        .iter()
        .map(|[r, z]| {
            round(sides)
                .iter()
                .map(|p| [at[0] + r * p[0], at[1] + r * p[1], at[2] + z])
                .collect()
        })
        .collect();
    skin(mat, &rings, LOOP)
}
/// Many pointed stalks or blades that may cross, as one part.
#[derive(Default)]
struct Swarm {
    points: Vec<String>,
    faces: Vec<String>,
    /// Finished parts, since a line has a limit.
    done: Vec<String>,
}
impl Swarm {
    /// A stalk with three sides through points with a radius. The last point
    /// is its tip.
    fn stalk(&mut self, line: &[(Point, f64)]) {
        if self.points.len() > 1500 {
            self.close();
        }
        let start = self.points.len();
        let last = line.len() - 1;
        let d = unit(go(line[last].0, -1., line[0].0));
        let u = unit(cross(d, if d[2].abs() < 0.7 { Z } else { X }));
        let v = cross(d, u);
        for (p, r) in &line[..last] {
            for k in 0..3 {
                let (s, c) = libm::sincos(TAU * k as f64 / 3.);
                self.point(go(go(*p, r * c, u), r * s, v));
            }
        }
        self.point(line[last].0);
        let mut face = |a: usize, b: usize, c: usize| {
            let [a, b, c] = [a, b, c].map(|n| n + start);
            self.faces.push(format!("[{a},{b},{c}]"));
        };
        face(0, 2, 1);
        for i in 0..last - 1 {
            for k in 0..3 {
                let (a, b) = (3 * i + k, 3 * i + (k + 1) % 3);
                face(a, b, b + 3);
                face(a, b + 3, a + 3);
            }
        }
        let end = 3 * (last - 1);
        for k in 0..3 {
            face(end + k, end + (k + 1) % 3, end + 3);
        }
    }
    /// Tenths of a millimetre keep the thin tips apart.
    fn point(&mut self, p: Point) {
        self.points
            .push(format!("[{}]", show(p.map(|v| (v * 1e4).round() / 1e4))));
    }
    fn close(&mut self) {
        if self.faces.is_empty() {
            return;
        }
        let (points, faces) = (self.points.join(","), self.faces.join(","));
        self.done.push(format!(
            "{{\"shape\":{{\"mesh\":{{\"vertices\":[{points}],\"triangles\":[{faces}],\"swarm\":true}}}}}}"
        ));
        self.points.clear();
        self.faces.clear();
    }
    fn parts(mut self, mat: &str) -> String {
        self.close();
        let line = |part: &String| format!("  part {mat} {part}\n");
        self.done.iter().map(line).collect()
    }
}

/// Staves, two hoops and a handle. `r` is the radius of the rim.
fn bucket(g: &mut Good, at: Point, r: f64) -> String {
    let (q, wood, iron) = (g.q, g.mat("Wood"), g.mat("Metal"));
    let n = q.pick(8, 12, 18);
    let h = 2.1 * r;
    let rows = [
        [0.8 * r, 0.],
        [r, h],
        [0.87 * r, h],
        [0.7 * r, 0.12 * h],
        [0.02, 0.12 * h],
    ];
    let mut s = turned(&wood, at, n, &rows);
    if q != Quality::Blockout {
        for k in [0.22, 0.72] {
            let wide = (0.8 + 0.2 * k) * r;
            let rows = [k * h, k * h + 0.024];
            s += &band(&iron, at, [wide - 0.006, wide + 0.007], rows, n);
        }
        let arc = |i: usize| {
            let (s, c) = libm::sincos(std::f64::consts::PI * i as f64 / 8.);
            (
                go(at, 1., [0.97 * r * c, 0., h - 0.02 + 0.9 * r * s]),
                0.007,
            )
        };
        s += &rod(&iron, &(0..=8).map(arc).collect::<Vec<_>>(), 5);
    }
    s
}
/// Rows of shingles over a slope from the ridge `a`..`b` down along `d`.
fn shingles(
    g: &mut Good,
    mat: &str,
    [a, b]: [Point; 2],
    d: Point,
    rows: usize,
    n: usize,
) -> String {
    let q = g.q;
    let along = unit(go(b, -1., a));
    let wide = dot(go(b, -1., a), along) / n as f64;
    let out = {
        let c = cross(along, unit(d));
        if c[2] < 0. { c.map(|v| -v) } else { c }
    };
    let mut s = String::new();
    for r in 0..rows {
        let odd = if r % 2 == 1 { 0.5 } else { 0. };
        let count = if r % 2 == 1 { n + 1 } else { n };
        for i in 0..count {
            let from = (i as f64 - odd).max(0.);
            let to = (i as f64 - odd + 1.).min(n as f64);
            let k = |t: f64| (r as f64 + t) / rows as f64;
            let lift = 0.012 + 0.002 * g.rng.between(-1., 1.);
            let low = k(1.22).min(1.03 + 0.2 / rows as f64) + g.rng.between(-0.015, 0.015);
            let mid = 0.5 * (from + to) * wide;
            let p = |t: f64, z: f64| go(go(go(a, mid, along), t, d), z, out);
            let half = [0.5 * (to - from) * wide - 0.004, 0.011];
            let line = [p(k(0.), lift - 0.004), p(low, lift + 0.018)];
            s += &timber(q, mat, line, out, half, 0.004);
        }
    }
    s
}

/// A ring of courses, a windlass below a small roof, and its bucket.
fn well(g: &mut Good) {
    let q = g.q;
    let (rock, wood, dark) = (stone(g), g.mat("Wood"), g.mat("Frame"));
    let iron = g.mat("Metal");
    let shingle = g.own(
        "YardShingle",
        "6d5641 detail=wood contrast=.5 edges=.3 dirt=.2 rough=.86 smooth=24",
    );
    let mortar = g.common("Mortar", "6d675d detail=hewn dirt=.4 rough=.95");
    let water = g.common("DarkWater", "1d2b2c rough=.08 smooth=60");
    let rope = g.common(
        "Rope",
        "a8956c detail=fabric frequency=22 contrast=.4 bump=.12 rough=.95 smooth=60",
    );
    let (inner, outer) = (0.56, 0.82);
    let n = q.pick(12, 20, 28);
    let mut s = band(
        &mortar,
        [0.; 3],
        [inner + 0.02, outer - 0.03],
        [0., 0.74],
        n,
    );
    s += &turned(
        &water,
        [0.; 3],
        n,
        &[[inner + 0.05, 0.05], [inner + 0.05, 0.3]],
    );
    if q == Quality::Blockout {
        s += &band(&rock, [0.; 3], [inner, outer], [0., 0.74], n);
    } else {
        let courses = 4;
        for c in 0..courses {
            let mut t = g.rng.between(0., 0.1) + 0.05 * (c % 2) as f64;
            let end = t + 1.;
            let (low, high) = (0.185 * c as f64 + 0.004, 0.185 * (c + 1) as f64 - 0.006);
            while t < end - 1e-6 {
                let mut next = t + g.rng.between(0.07, 0.11);
                if next > end - 0.05 {
                    next = end;
                }
                let r = 0.5 * (inner + outer) + g.rng.between(-0.012, 0.018);
                let steps = q.pick(1, 2, 3);
                let line: Vec<_> = (0..=steps)
                    .map(|i| {
                        let u = mix(t + 0.002, next - 0.002, i as f64 / steps as f64);
                        let k = if i == 0 || i == steps { 0.93 } else { 1. };
                        (polar(u, r, 0.5 * (low + high)), [k, k])
                    })
                    .collect();
                let half = [0.5 * (outer - inner), 0.5 * (high - low)];
                s += &sweep(&rock, &rect(half, 0.022), &line, Z, "");
                t = next;
            }
        }
    }
    // Slabs of the rim.
    let slabs = 8;
    for i in 0..slabs {
        let steps = q.pick(2, 3, 4);
        let line: Vec<_> = (0..=steps)
            .map(|k| {
                let gap = 0.002;
                let u = mix(gap, 1. - gap, k as f64 / steps as f64);
                (polar((i as f64 + u) / slabs as f64, 0.69, 0.79), [1., 1.])
            })
            .collect();
        s += &sweep(
            &rock,
            &rect([0.19, 0.05], q.pick(0., 0.015, 0.015)),
            &line,
            Z,
            "",
        );
    }
    // Posts beside the ring carry the windlass and the roof.
    for x in [-0.95, 0.95] {
        s += &bar(q, &dark, [x, 0., 0.], [x, 0., 2.45], [0.08, 0.07]);
        for y in [-1., 1.] {
            s += &bar(
                q,
                &dark,
                [x, 0.03 * y, 1.98],
                [x, 0.5 * y, 2.12],
                [0.035, 0.04],
            );
        }
    }
    let drum = |x: f64, r: f64| ([x, 0., 1.36], r);
    s += &rod(
        &wood,
        &[drum(-1., 0.04), drum(1.06, 0.04)],
        q.pick(6, 8, 12),
    );
    s += &rod(
        &wood,
        &[drum(-0.62, 0.095), drum(0.62, 0.095)],
        q.pick(6, 10, 16),
    );
    let crank = [
        ([1.05, 0., 1.36], 0.017),
        ([1.11, 0., 1.36], 0.017),
        ([1.11, -0.2, 1.24], 0.017),
        ([1.13, -0.2, 1.24], 0.017),
    ];
    s += &rod(&iron, &crank, q.pick(4, 6, 8));
    if q != Quality::Blockout {
        // Rope around the drum, and down to the bucket on the rim.
        let turns = 7;
        let around: Vec<_> = (0..=turns * 8)
            .map(|i| {
                let t = i as f64 / 8.;
                let (s, c) = libm::sincos(TAU * t);
                ([-0.2 + 0.034 * t, 0.107 * c, 1.36 + 0.107 * s], 0.014)
            })
            .collect();
        s += &rod(&rope, &around, 5);
    }
    let r = 0.15;
    let at = [0.05, -0.69, 0.84];
    s += &rod(
        &rope,
        &[
            ([0.05, -0.08, 1.36], 0.012),
            ([0.05, -0.4, 1.36], 0.012),
            ([0.05, -0.69, 0.84 + 2.1 * r + 0.115], 0.012),
        ],
        q.pick(4, 5, 6),
    );
    s += &bucket(g, at, r);
    // The roof.
    s += &bar(q, &dark, [-1.1, 0., 2.5], [1.1, 0., 2.5], [0.045, 0.06]);
    for y in [-1., 1.] {
        s += &bar(
            q,
            &dark,
            [-1.08, 0.52 * y, 2.12],
            [1.08, 0.52 * y, 2.12],
            [0.035, 0.035],
        );
        for x in [-0.95, 0., 0.95] {
            s += &bar(
                q,
                &dark,
                [x, 0.02 * y, 2.552],
                [x, 0.76 * y, 1.997],
                [0.035, 0.035],
            );
        }
        let ridge = [[-1.12, 0.01 * y, 2.6], [1.12, 0.01 * y, 2.6]];
        let down = [0., 0.82 * y, -0.615];
        let (rows, n) = q.pick((1, 1), (4, 8), (4, 10));
        s += &shingles(g, &shingle, ridge, down, rows, n);
    }
    s += &bar(
        q,
        &dark,
        [-1.13, 0., 2.635],
        [1.13, 0., 2.635],
        [0.07, 0.03],
    );
    g.add(&s);
}

/// Colours of awnings: field and stripe.
const AWNINGS: [Flat2; 4] = [
    ["a43a2c", "e2d5b8"],
    ["3f6b52", "e2d5b8"],
    ["35567c", "dccfb0"],
    ["c08a33", "e6dcc4"],
];
type Flat2 = [&'static str; 2];
/// A counter with a striped awning and what is for sale.
fn stall(g: &mut Good) {
    let q = g.q;
    let (wood, plank, dark) = (g.mat("Wood"), g.mat("Board"), g.mat("Frame"));
    let kind = g.variant % 4;
    let dye = ["Red", "Green", "Blue", "Ochre"][kind];
    let field = canvas_common(g, &format!("Awning{dye}"), AWNINGS[kind][0]);
    let stripe = canvas_common(g, "AwningPale", AWNINGS[0][1]);
    let mut s = String::new();
    let (x, front, back) = (1.2, -0.62, 0.62);
    for sx in [-x, x] {
        s += &bar(q, &dark, [sx, front, 0.], [sx, front, 2.02], [0.04, 0.04]);
        s += &bar(q, &dark, [sx, back, 0.], [sx, back, 2.42], [0.04, 0.04]);
        s += &bar(
            q,
            &dark,
            [sx, front - 0.28, 1.86],
            [sx, back + 0.05, 2.36],
            [0.028, 0.035],
        );
        s += &bar(q, &dark, [sx, front, 0.8], [sx, back, 0.8], [0.03, 0.045]);
        s += &bar(q, &dark, [sx, front, 0.2], [sx, back, 0.2], [0.03, 0.04]);
    }
    let bars = [(front, 2.02), (back, 2.42), (front, 0.8), (back, 0.2)];
    for (y, z) in bars {
        s += &bar(q, &dark, [-x, y, z], [x, y, z], [0.03, 0.04]);
    }
    // The table top and the boards below it.
    let n = q.pick(2, 5, 5);
    let deep = 0.92 / n as f64;
    for i in 0..n {
        let y = -0.8 + deep * (i as f64 + 0.5);
        let e = g.rng.between(0., 0.03);
        let z = 0.866 + g.rng.between(0., 0.002);
        let half = [0.5 * deep - 0.003, 0.021];
        s += &timber(
            q,
            &plank,
            [[-1.3 + e, y, z], [1.3 - e, y, z]],
            Z,
            half,
            0.005,
        );
    }
    let n = q.pick(1, 9, 11);
    let wide = 2.32 / n as f64;
    for i in 0..n {
        let c = -1.16 + wide * (i as f64 + 0.5);
        let half = 0.5 * wide - 0.003;
        let low = 0.1 + g.rng.between(-0.01, 0.02);
        let line = [
            [c - half, low],
            [c + half, low],
            [c + half, 0.8],
            [c - half, 0.8],
        ];
        s += &board(q, &wood, &line, [front - 0.055, front - 0.028], 0.005);
    }
    // Stripes run down the slope and end in a scalloped edge.
    let n = 9;
    let wide = 2.66 / n as f64;
    let steps = q.pick([1, 2], [3, 6], [4, 9]);
    for i in 0..n {
        let c = -1.33 + wide * i as f64;
        let mat = if i % 2 == 0 { &field } else { &stripe };
        let shape = move |u: f64, v: f64| -> Point {
            let xx = c + wide * u;
            // Down the slope, then over the front edge.
            let t = (v / 0.8).min(1.);
            let y = mix(back + 0.08, front - 0.32, t);
            let sag =
                0.035 * libm::sin(std::f64::consts::PI * t) * (1. - (xx / 1.33).powi(2) * 0.4);
            let z = mix(2.485, 1.985, t) - sag;
            let h = ((v - 0.8) / 0.2).max(0.);
            let tip = 0.13 + 0.07 * libm::sin(std::f64::consts::PI * u);
            [xx, y - 0.03 * libm::sin(1.57 * h), z - tip * h]
        };
        s += &cloth(mat, steps, [0.004, 0.996], [0., 1.], 0.008, &shape);
    }
    s += &wares(g, kind);
    g.add(&s);
}
fn canvas_common(g: &mut Good, role: &str, color: &str) -> String {
    g.common(
        role,
        &format!("{color} detail=weave contrast=.12 dirt=.15 smooth=60"),
    )
}
/// An open box that leans towards the buyer.
fn tray(g: &mut Good, [x, y, z]: Point, [w, d]: Flat) -> String {
    let (q, wood) = (g.q, g.mat("Wood"));
    let h = 0.13;
    let t = 0.012;
    let mut s = hewn(q, &wood, [x - w, y - d, z], [x + w, y + d, z + 0.02], 0.003);
    for k in [-1., 1.] {
        let (a, b) = (y + k * (d - t), x + k * (w - t));
        s += &hewn(q, &wood, [x - w, a - t, z], [x + w, a + t, z + h], 0.003);
        s += &hewn(
            q,
            &wood,
            [b - t, y - d + 2. * t, z],
            [b + t, y + d - 2. * t, z + h],
            0.003,
        );
    }
    s
}
fn wares(g: &mut Good, kind: usize) -> String {
    let q = g.q;
    let top = 0.887;
    let mut s = String::new();
    let fruit = [
        (
            "Apple",
            "a8322a detail=stone frequency=6 contrast=.35 bump=.01 rough=.42 smooth=60",
        ),
        (
            "Pear",
            "a9a03c detail=stone frequency=7 contrast=.3 bump=.01 rough=.5 smooth=60",
        ),
        (
            "Cabbage",
            "6f8d4a detail=stone frequency=11 contrast=.4 bump=.06 rough=.7 smooth=60",
        ),
        ("Bread", BREAD),
        (
            "Onion",
            "b06a35 detail=stone frequency=12 contrast=.35 bump=.02 rough=.5 smooth=60",
        ),
    ];
    let sorts: [[usize; 3]; 4] = [[0, 1, 2], [2, 4, 0], [3, 3, 1], [4, 0, 3]];
    for (i, sort) in sorts[kind].into_iter().enumerate() {
        let x = -0.82 + 0.82 * i as f64;
        let [w, d] = [0.35, 0.3];
        s += &tray(g, [x, -0.36, top], [w, d]);
        let (role, look) = fruit[sort];
        let mat = g.common(role, look);
        let r = [0.056, 0.058, 0.1, 0.08, 0.054][sort];
        let long = if sort == 3 { 1.7 } else { 1. };
        if q == Quality::Blockout {
            s += &hewn(
                q,
                &mat,
                [x - w + 0.03, -0.36 - d + 0.03, top + 0.02],
                [x + w - 0.03, -0.36 + d - 0.03, top + 0.14],
                0.,
            );
            continue;
        }
        // Two layers, the upper one in the gaps of the lower.
        for layer in 0..2 {
            let (nx, ny) = (
                ((w - 0.025) / (r * long) - layer as f64) as usize,
                ((d - 0.025) / r - layer as f64) as usize,
            );
            for a in 0..nx {
                for b in 0..ny {
                    if layer == 1 && g.rng.between(0., 1.) < 0.25 {
                        continue;
                    }
                    let at =
                        |i: usize, n: usize, r: f64| (i as f64 - 0.5 * (n as f64 - 1.)) * 2. * r;
                    let k = g.rng.between(0.9, 1.0);
                    let p = [
                        x + at(a, nx, r * long),
                        -0.36 + at(b, ny, r),
                        top + 0.018 + r * k + layer as f64 * r,
                    ];
                    let size = [r * long * k, r * k, r * k];
                    let sides = q.pick(4, 6, 8);
                    s += &format!("  orb {mat} {} {} sides={sides}\n", show(p), show(size));
                }
            }
        }
    }
    s
}

/// Two tall wheels with spokes, a bed with ladders, and shafts to pull it.
fn cart(g: &mut Good) {
    let q = g.q;
    let (wood, plank, dark, iron) = (
        g.mat("Wood"),
        g.mat("Board"),
        g.mat("Frame"),
        g.mat("Metal"),
    );
    let mut s = String::new();
    let (axle, r) = ([0.45_f64, 0.52], 0.52);
    let n = q.pick(12, 20, 32);
    for side in [-1., 1.] {
        let x = 0.76 * side;
        let hub = |d: f64, k: f64| ([x + d * side, axle[0], axle[1]], k);
        let line = [
            hub(-0.1, 0.06),
            hub(-0.05, 0.085),
            hub(0.05, 0.085),
            hub(0.1, 0.05),
        ];
        s += &rod(&dark, &line, q.pick(6, 8, 14));
        let ring = |mat: &str, r: Flat, w: f64| {
            let rows = [[r[0], -w], [r[1], -w], [r[1], w], [r[0], w]];
            let rings: Vec<Vec<Point>> = rows
                .iter()
                .map(|[k, d]| {
                    round(n)
                        .iter()
                        .map(|p| [x + d, axle[0] + k * p[0], axle[1] + k * p[1]])
                        .collect()
                })
                .collect();
            skin(mat, &rings, LOOP)
        };
        s += &ring(&dark, [r - 0.09, r - 0.012], 0.032);
        s += &ring(&iron, [r - 0.013, r], 0.03);
        let spokes = 10;
        for i in 0..spokes {
            let (sn, c) = libm::sincos(TAU * (i as f64 + 0.5) / spokes as f64);
            let at = |k: f64| [x, axle[0] + k * c, axle[1] + k * sn];
            let line = [(at(0.07), 0.021), (at(0.25), 0.018), (at(r - 0.08), 0.022)];
            s += &rod(&wood, &line, q.pick(4, 5, 8));
        }
    }
    let beam = [[-0.68, axle[0], axle[1]], [0.68, axle[0], axle[1]]];
    s += &timber(q, &dark, beam, Z, [0.05, 0.05], 0.01);
    // Shafts run below the whole bed and out to the front.
    for x in [-0.4, 0.4] {
        let line = [
            ([x, 1.4, 0.62], [1., 1.]),
            ([x, -0.5, 0.62], [1., 1.]),
            ([0.92 * x, -1.3, 0.66], [0.9, 0.9]),
            ([0.8 * x, -2.05, 0.8], [0.7, 0.7]),
        ];
        let outline = rect([0.04, 0.05], q.pick(0., 0.012, 0.012));
        s += &sweep(&dark, &outline, &line, Z, "");
    }
    s += &bar(
        q,
        &dark,
        [-0.33, -1.88, 0.77],
        [0.33, -1.88, 0.77],
        [0.025, 0.025],
    );
    // A prop keeps it level.
    s += &bar(q, &dark, [0., -0.55, 0.], [0., -0.55, 0.64], [0.03, 0.03]);
    s += &bar(
        q,
        &dark,
        [-0.45, -0.55, 0.6],
        [0.45, -0.55, 0.6],
        [0.03, 0.04],
    );
    let n = q.pick(2, 5, 6);
    let wide = 1.12 / n as f64;
    for i in 0..n {
        let x = -0.56 + wide * (i as f64 + 0.5);
        let z = 0.692 + g.rng.between(0., 0.002);
        let half = [0.5 * wide - 0.003, 0.022];
        let e = g.rng.between(0., 0.025);
        s += &timber(
            q,
            &plank,
            [[x, -0.62 + e, z], [x, 1.43 - e, z]],
            Z,
            half,
            0.005,
        );
    }
    // Ladders at both sides, a board at each end.
    for side in [-1., 1.] {
        let at = |y: f64, z: f64| [side * (0.55 + 0.16 * (z - 0.7)), y, z];
        for z in [0.98, 1.24] {
            s += &bar(q, &wood, at(-0.6, z), at(1.42, z), [0.02, 0.028]);
        }
        let n = q.pick(4, 7, 7);
        for i in 0..n {
            let y = mix(-0.53, 1.35, i as f64 / (n as f64 - 1.));
            s += &bar(q, &wood, at(y, 0.7), at(y, 1.26), [0.018, 0.018]);
        }
    }
    for y in [-0.6, 1.4] {
        let line = [[-0.54, 0.715], [0.54, 0.715], [0.59, 1.02], [-0.59, 1.02]];
        s += &board(q, &wood, &line, [y - 0.014, y + 0.014], 0.005);
    }
    if g.variant % 2 == 1 {
        let hay = straw(g);
        s += &heap(g, &hay, [0., 0.4, 0.7], [0.5, 0.94, 0.56], 0.05);
    }
    // The front of the cart is that of its shafts, its middle the bed.
    let s = placed(&s, 0., [0., 0.31, 0.]);
    g.add(&s);
}
/// A soft pile with a wavy surface.
fn heap(g: &mut Good, mat: &str, at: Point, half: Point, wild: f64) -> String {
    let n = g.q.pick(8, 16, 26);
    // The first and last ring stay round, their caps are flat fans.
    let rows: &[Flat] = &[
        [0.1, 0.],
        [0.97, 0.],
        [1., 0.14],
        [0.96, 0.36],
        [0.86, 0.58],
        [0.68, 0.78],
        [0.42, 0.93],
        [0.1, 1.],
    ];
    let phase: [f64; 4] = std::array::from_fn(|_| g.rng.unit());
    let rings: Vec<Vec<Point>> = rows
        .iter()
        .enumerate()
        .map(|(k, [r, z])| {
            (0..n)
                .map(|i| {
                    let t = i as f64 / n as f64;
                    let h = k as f64 / rows.len() as f64;
                    let d = wave(3. * t + phase[0] + h)
                        + 0.7 * wave(5. * t + phase[1] - 2. * h)
                        + 0.5 * wave(9. * t + phase[2] + 3. * h);
                    let calm = k == 0 || k == rows.len() - 1;
                    let r = r * (1. + if calm { 0. } else { wild * d });
                    let [x, y, _] = polar(t, r, 0.);
                    let drop = if calm {
                        0.
                    } else {
                        0.4 * wild * wave(2. * t + phase[3])
                    };
                    [
                        at[0] + half[0] * x,
                        at[1] + half[1] * y,
                        at[2] + half[2] * (z + drop * z),
                    ]
                })
                .collect()
        })
        .collect();
    skin(mat, &rings, "")
}

/// Hay around a pole, combed downwards, with loose stalks all over it and
/// around its foot.
fn haystack(g: &mut Good) {
    let q = g.q;
    let (hay, pole) = (straw(g), g.mat("Frame"));
    let mut s = rod(
        &pole,
        &[([0.; 3], 0.05), ([0.05, 0.03, 2.68], 0.035)],
        q.pick(5, 7, 10),
    );
    let n = q.pick(10, 26, 48);
    let rows: [Flat; 14] = [
        [0.1, 0.],
        [1.12, 0.],
        [1.08, 0.12],
        [1.1, 0.4],
        [1.14, 0.7],
        [1.08, 0.98],
        [1.0, 1.2],
        [0.9, 1.42],
        [0.74, 1.66],
        [0.6, 1.86],
        [0.42, 2.06],
        [0.3, 2.22],
        [0.18, 2.36],
        [0.08, 2.44],
    ];
    let phase: [f64; 6] = std::array::from_fn(|_| g.rng.unit());
    let lean = g.rng.between(0.04, 0.09);
    // Layers sag over each other, one side more than the other.
    let radius = |t: f64, z: f64| {
        let slope = wave(t + phase[0]) + 0.8 * wave(2. * t + phase[1] + 0.35 * z);
        let lump = wave(5. * t + phase[2] + 0.9 * z) * wave(1.1 * z + phase[3]);
        let comb = wave(13. * t + phase[4] + 0.8 * z) + wave(19. * t + phase[5] - 0.6 * z);
        1. + 0.05 * slope + 0.07 * lump + 0.022 * comb
    };
    let spot = |t: f64, r: f64, z: f64| {
        let [x, y, z] = polar(t, r, z);
        [x + lean * z * (2.5 - z), y, z]
    };
    let rings: Vec<Vec<Point>> = rows
        .iter()
        .map(|[r, z]| {
            (0..n)
                .map(|i| {
                    let t = i as f64 / n as f64;
                    let k = if *r < 0.11 { 1. } else { radius(t, *z) };
                    let drop = if *z < 0.1 || *r < 0.11 {
                        0.
                    } else {
                        0.05 * wave(3. * t + phase[1] + *z)
                    };
                    spot(t, r * k, z + drop)
                })
                .collect()
        })
        .collect();
    s += &skin(&hay, &rings, "");
    let at = |z: f64| {
        let i = rows
            .iter()
            .skip(1)
            .position(|r| r[1] > z)
            .unwrap_or(1)
            .max(1)
            + 1;
        let [a, b] = [rows[i - 1], rows[i]];
        mix(a[0], b[0], (z - a[1]) / (b[1] - a[1]))
    };
    // Tufts lie over each other like scales, light ones and older ones.
    let old = g.common(
        "StrawOld",
        "a98b48 detail=wood axis=z frequency=26 contrast=.7 bump=.35 rough=.96 smooth=40",
    );
    let mut tufts = [Swarm::default(), Swarm::default()];
    let (layers, around) = q.pick((0, 0), (17, 50), (24, 70));
    for i in 0..layers {
        let z = 0.3 + 2. * f64::from(i) / f64::from(layers);
        let count = (f64::from(around) * at(z)).ceil().max(9.) as usize;
        for j in 0..count {
            let t = (j as f64 + g.rng.between(-0.4, 0.4)) / count as f64;
            let z = z + g.rng.between(-0.09, 0.09);
            let r = at(z) * radius(t, z);
            let long = g.rng.between(0.24, 0.42);
            let u = t + g.rng.between(-0.022, 0.022);
            let low = (z - long).max(0.02);
            let foot = at(low.max(0.13)) * radius(u, low);
            let wide = g.rng.between(0.024, 0.05);
            let line = [
                (spot(t, r - 0.01, z), 0.6 * wide),
                (
                    spot(0.5 * (t + u), 0.5 * (r + foot) + 0.03, 0.5 * (z + low)),
                    wide,
                ),
                (spot(u, foot + g.rng.between(0.03, 0.08), low), 0.004),
            ];
            tufts[usize::from(g.rng.unit() < 0.4)].stalk(&line);
        }
    }
    let [light, dark] = tufts;
    s += &light.parts(&hay);
    s += &dark.parts(&old);
    let mut loose = Swarm::default();
    for _ in 0..q.pick(0, 120, 320) {
        // Wisps come out of the stack and hang down.
        let (t, k) = (g.rng.unit(), g.rng.unit());
        let z = 0.12 + 2.15 * k;
        let r = at(z) * radius(t, z);
        let long = g.rng.between(0.12, 0.34);
        let out = g.rng.between(0.03, 0.12);
        let u = t + g.rng.between(-0.03, 0.03);
        let low = (z - 0.75 * long).max(0.012);
        let line = [
            (spot(t, 0.95 * r, z), 0.007),
            (spot(0.5 * (t + u), r + out, z - 0.2 * long), 0.006),
            (spot(u, r + out + 0.03, low), 0.003),
        ];
        loose.stalk(&line);
    }
    for _ in 0..q.pick(0, 80, 200) {
        // What has fallen lies around the foot.
        let k = g.rng.unit();
        let (t, r) = (g.rng.unit(), 1.05 + 0.3 * k * k);
        let a = polar(t, r, g.rng.between(0.008, 0.03));
        let d = polar(g.rng.unit(), 0.5 * g.rng.between(0.12, 0.32), 0.);
        let line = [
            (go(a, -1., d), 0.006),
            (go(a, 0.1, [d[1], -d[0], 0.05]), 0.006),
            (go(a, 1., d), 0.004),
        ];
        loose.stalk(&line);
    }
    s += &loose.parts(&hay);
    if q != Quality::Blockout {
        let peg = [([-0.03, -0.02, 2.5], 0.02), ([0.13, 0.06, 2.52], 0.02)];
        s += &rod(&pole, &peg, 5);
    }
    g.add(&s);
}

/// Split and round logs between two stakes.
fn woodpile(g: &mut Good) {
    let q = g.q;
    let bark = g.common(
        "LogBark",
        "5d4937 detail=bark frequency=5 contrast=.6 bump=.3 rough=.95 smooth=40",
    );
    let cut = g.common(
        "LogCut",
        "c29a66 detail=wood axis=y contrast=.5 rough=.85 smooth=20",
    );
    let dark = g.mat("Frame");
    let mut s = String::new();
    for x in [-0.98, 0.98] {
        for y in [-0.17, 0.17] {
            s += &bar(q, &dark, [x, y, 0.], [x, y, 1.12], [0.03, 0.03]);
        }
    }
    for y in [-0.17, 0.17] {
        s += &bar(q, &dark, [-1.02, y, 0.04], [1.02, y, 0.04], [0.035, 0.04]);
    }
    let r = 0.078;
    let rows = q.pick(4, 8, 8);
    let r = if q == Quality::Blockout { 1.9 * r } else { r };
    for j in 0..rows {
        let z = 0.08 + r + 1.72 * r * j as f64;
        if z + r > 1.2 {
            break;
        }
        let n = ((1.88 - r * (j % 2) as f64 * 2.) / (2. * r)) as usize;
        // Dark wood closes the gaps between the logs of a row.
        let last = (n as f64 - 1.) * r;
        let above = if j + 1 < rows && z + 2.72 * r <= 1.2 {
            r
        } else {
            0.
        };
        s += &hewn(
            Quality::Blockout,
            &bark,
            [-last, -0.2, z - r],
            [last, 0.2, z + above],
            0.,
        );
        for i in 0..n {
            let x = (i as f64 - 0.5 * (n as f64 - 1.)) * 2. * r;
            let k = g.rng.between(0.93, 1.03);
            let [a, b] = [g.rng.between(-0.29, -0.25), g.rng.between(0.25, 0.29)];
            let turn = g.rng.unit();
            let split = q != Quality::Blockout && g.rng.unit() < 0.55;
            let sides = q.pick(5, 7, 10);
            let outline: Vec<Flat> = if split {
                // Half a log.
                (0..=sides / 2 + 1)
                    .map(|i| {
                        let t = 0.5 * i as f64 / (sides / 2 + 1) as f64 + turn;
                        let [x, y, _] = polar(t, 1.08 * r * k, 0.);
                        let [dx, dy, _] = polar(turn + 0.25, 0.42 * r, 0.);
                        [x - dx, y - dy]
                    })
                    .collect()
            } else {
                round(sides).iter().map(|p| p.map(|v| v * r * k)).collect()
            };
            let ring = |y: f64, k: f64| -> Vec<Point> {
                outline
                    .iter()
                    .map(|p| [x + k * p[0], y, z + k * p[1]])
                    .collect()
            };
            s += &skin(&bark, &[ring(a + 0.004, 1.), ring(b - 0.004, 1.)], "");
            s += &skin(&cut, &[ring(a, 0.93), ring(b, 0.93)], "");
        }
    }
    g.add(&s);
}

/// Stones and crosses of many hands, each behind a low mound.
fn gravestone(g: &mut Good) {
    let q = g.q;
    let kind = g.variant % 6;
    let pale = g.common(
        "GraveStone",
        "918e84 detail=hewn contrast=.55 dirt=.4 streaks=.4 edges=.2 rough=.9",
    );
    let moss = g.common(
        "GraveMoss",
        "7c7c66 detail=hewn contrast=.6 dirt=.5 streaks=.5 moss=.35 rough=.94",
    );
    let mat = if kind % 2 == 0 { pale } else { moss };
    let y = [0.72, 1.];
    let mut s = String::new();
    let arch = |w: f64, h: f64, rise: f64, n: usize| -> Vec<Flat> {
        let mut line = vec![[-w, 0.], [w, 0.]];
        for i in 0..=n {
            let (s, c) = libm::sincos(std::f64::consts::PI * i as f64 / n as f64);
            line.push([w * c, h - rise + rise * s]);
        }
        line
    };
    let n = q.pick(3, 7, 12);
    let slab = |s: &mut String, line: &[Flat], y: Flat| *s += &board(q, &mat, line, y, 0.014);
    let mid = 0.5 * (y[0] + y[1]);
    match kind {
        // A round top.
        0 => slab(
            &mut s,
            &arch(0.31, 0.92, 0.26, n),
            [mid - 0.065, mid + 0.065],
        ),
        // Shoulders beside a small arch.
        1 => {
            slab(&mut s, &arch(0.33, 0.66, 0.06, n), [mid - 0.06, mid + 0.06]);
            let top: Vec<Flat> = arch(0.21, 0.32, 0.2, n)
                .iter()
                .map(|p| [p[0], p[1] + 0.62])
                .collect();
            slab(&mut s, &top, [mid - 0.056, mid + 0.056]);
        }
        // A cross on a stepped foot.
        2 | 5 => {
            let wood = g.mat("Frame");
            let (mat, w) = if kind == 5 {
                (wood, 0.05)
            } else {
                (mat.clone(), 0.07)
            };
            if kind == 2 {
                s += &hewn(
                    q,
                    &mat,
                    [-0.27, mid - 0.15, 0.],
                    [0.27, mid + 0.15, 0.12],
                    0.015,
                );
                s += &hewn(
                    q,
                    &mat,
                    [-0.18, mid - 0.1, 0.12],
                    [0.18, mid + 0.1, 0.22],
                    0.012,
                );
            }
            s += &hewn(
                q,
                &mat,
                [-w, mid - 0.045, 0.],
                [w, mid + 0.045, 1.04],
                0.012,
            );
            for k in [-1., 1.] {
                let (a, b) = (k * w * 0.98, k * 0.29);
                let from = [a.min(b), mid - 0.04, 0.68];
                s += &hewn(q, &mat, from, [a.max(b), mid + 0.04, 0.68 + 1.8 * w], 0.012);
            }
        }
        // A plain old block with a gable.
        3 => {
            let line = [
                [-0.29, 0.],
                [0.29, 0.],
                [0.3, 0.72],
                [0., 0.93],
                [-0.3, 0.72],
            ];
            slab(&mut s, &line, [mid - 0.08, mid + 0.08]);
        }
        // Low, broad and round.
        _ => slab(
            &mut s,
            &arch(0.37, 0.62, 0.17, n),
            [mid - 0.075, mid + 0.075],
        ),
    }
    if q != Quality::Blockout && [0, 1, 3, 4].contains(&kind) {
        // Lines of writing nobody can read any more.
        let dark = g.common("GraveLetters", "55524a detail=hewn rough=.95");
        let front = mid - [0.065, 0.06, 0., 0.08, 0.075, 0.][kind];
        let top = [0.62, 0.55, 0., 0.62, 0.42][kind.min(4)];
        for i in 0..q.pick(0, 3, 4) {
            let w = g.rng.between(0.12, 0.2);
            let z = top - 0.085 * i as f64;
            s += &hewn(
                Quality::Standard,
                &dark,
                [-w, front - 0.002, z],
                [w, front + 0.01, z + 0.022],
                0.,
            );
        }
    }
    s += &mound(g, kind);
    g.add(&s);
}
/// Only a young grave is a heap of earth. Old ones have sunk, and grass has
/// grown over them.
fn mound(g: &mut Good, kind: usize) -> String {
    let q = g.q;
    // Half its width and length, and the height.
    let half = [
        [0.31, 0.8, 0.085],
        [0.33, 0.84, 0.05],
        [0.29, 0.74, 0.07],
        [0.34, 0.82, 0.035],
        [0.3, 0.7, 0.06],
        [0.29, 0.82, 0.15],
    ][kind];
    let at = [0., -1.08 + half[1], 0.];
    if kind == 5 {
        let earth = g.common(
            "GraveEarth",
            "5b4a35 detail=moss contrast=.5 bump=.35 rough=.98",
        );
        let mut s = heap(g, &earth, at, half, 0.09);
        for i in 0..q.pick(0, 9, 16) {
            // Clods that rolled off.
            let r = g.rng.between(0.02, 0.045);
            let p = polar(g.rng.unit(), 1., 0.);
            let p = [0.9 * half[0] * p[0], at[1] + 0.93 * half[1] * p[1], 0.4 * r];
            let size = [r, 0.8 * r, 0.7 * r]
                .map(neat)
                .map(|v| v.to_string())
                .join(",");
            s += &format!("  boulder {earth} {size} at={} seed={i}\n", show(p));
        }
        return s;
    }
    let turf = g.common(
        "GraveTurf",
        "66703a detail=moss contrast=.6 bump=.5 rough=.98",
    );
    let blade = g.common("GraveGrass", "8a9650 rough=.9 smooth=60");
    let s = heap(g, &turf, at, half, 0.12);
    let mut grass = Swarm::default();
    for _ in 0..q.pick(0, 30, 80) {
        // Tufts of a few blades.
        let (t, r) = (g.rng.unit(), g.rng.unit().sqrt());
        let p = polar(t, r, 0.);
        let foot = [
            at[0] + half[0] * p[0],
            at[1] + half[1] * p[1],
            (half[2] * (1. - r.powi(3)) - 0.02).max(0.),
        ];
        for _ in 0..4 {
            let d = polar(g.rng.unit(), g.rng.between(0.02, 0.07), 0.);
            let high = g.rng.between(0.06, 0.17);
            let line = [
                (go(foot, 0.15, d), 0.005),
                (go(go(foot, 0.6, d), 0.6 * high, Z), 0.004),
                (go(go(foot, 1.3, d), high, Z), 0.0015),
            ];
            grass.stalk(&line);
        }
    }
    s + &grass.parts(&blade)
}

/// A hollowed stone with water for the animals.
fn trough(g: &mut Good) {
    let q = g.q;
    let rock = stone(g);
    let water = g.common("DarkWater", "1d2b2c rough=.08 smooth=60");
    let (w, d, h, t) = (0.92, 0.32, 0.46, 0.09);
    let z = 0.1;
    let mut s = String::new();
    for x in [-0.6, 0.6] {
        s += &hewn(q, &rock, [x - 0.13, -0.28, 0.], [x + 0.13, 0.28, z], 0.015);
    }
    let ring = |a: f64, b: f64, z: f64| -> Vec<Point> {
        rect([a, b], 0.05).iter().map(|p| [p[0], p[1], z]).collect()
    };
    let rings = [
        ring(w - 0.03, d - 0.03, z),
        ring(w, d, z + 0.03),
        ring(w, d, z + h - 0.02),
        ring(w - 0.02, d - 0.02, z + h),
        ring(w - t + 0.015, d - t + 0.015, z + h),
        ring(w - t, d - t, z + h - 0.02),
        ring(w - t - 0.03, d - t - 0.03, z + 0.1),
    ];
    s += &skin(&rock, &rings, "");
    let level = [z + 0.09, z + h - 0.1];
    let rings = level.map(|v| ring(w - t - 0.004, d - t - 0.004, v));
    s += &skin(&water, &rings, "");
    g.add(&s);
}

/// A straw skep on a small stand.
fn beehive(g: &mut Good) {
    let q = g.q;
    let (hay, wood, dark) = (straw(g), g.mat("Wood"), g.mat("Frame"));
    let mut s = String::new();
    for x in [-0.22, 0.22] {
        for y in [-0.22, 0.22] {
            s += &bar(
                q,
                &dark,
                [1.2 * x, 1.2 * y, 0.],
                [x, y, 0.5],
                [0.025, 0.025],
            );
        }
    }
    s += &hewn(q, &wood, [-0.3, -0.3, 0.49], [0.3, 0.3, 0.53], 0.008);
    let coils = q.pick(3, 9, 9);
    let n = q.pick(8, 14, 22);
    let high = 0.55 / coils as f64;
    for i in 0..coils {
        let t = (i as f64 + 0.5) / coils as f64;
        let r = 0.235 * (1. - t.powi(3)).sqrt().max(0.2);
        let z = 0.53 + high * (i as f64 + 0.5);
        let k = 0.56 * high;
        let rows = [
            [0.02, z - k],
            [r, z - k],
            [r + 0.8 * k, z - 0.5 * k],
            [r + k, z],
            [r + 0.8 * k, z + 0.5 * k],
            [r, z + k],
            [0.02, z + k],
        ];
        s += &turned(&hay, [0.; 3], n, &rows);
    }
    let hole = g.common("Hole", "15110d rough=1");
    s += &hewn(
        Quality::Standard,
        &hole,
        [-0.05, -0.285, 0.53],
        [0.05, -0.2, 0.575],
        0.,
    );
    g.add(&s);
}

/// Boards that point three ways.
fn signpost(g: &mut Good) {
    let q = g.q;
    let (wood, dark, iron) = (g.mat("Board"), g.mat("Frame"), g.mat("Metal"));
    let rock = stone(g);
    let mut s = bar(q, &dark, [0., 0., 0.], [0., 0., 2.5], [0.055, 0.055]);
    s += &turned(
        &dark,
        [0., 0., 2.5],
        4,
        &[[0.1, 0.], [0.1, 0.02], [0.012, 0.09]],
    );
    for i in 0..5 {
        let p = polar(i as f64 / 5., 0.13, 0.);
        let r = g.rng.between(0.09, 0.12);
        s += &format!(
            "  boulder {rock} {r},{},{} at={} seed={i}\n",
            neat(0.8 * r),
            neat(0.8 * r),
            show([p[0], p[1], 0.08])
        );
    }
    for (i, (yaw, long)) in [(12., 0.78), (163., 0.72), (262., 0.62)]
        .into_iter()
        .enumerate()
    {
        let z = 2.2 - 0.25 * i as f64;
        let h = 0.085;
        let line = [
            [0.03, z - h],
            [long - 0.12, z - h],
            [long, z],
            [long - 0.12, z + h],
            [0.03, z + h],
        ];
        let y = [-0.082, -0.054];
        let mut arm = board(q, &wood, &line, y, 0.005);
        if q != Quality::Blockout {
            for dz in [-0.04, 0.04] {
                arm += &stud(&iron, [0.055, y[0], z + dz], [0., -1., 0.], 0.01, 6);
            }
            for k in 0..2 {
                let (a, b) = (0.12, long - 0.2 - 0.08 * k as f64);
                let v = z + 0.02 - 0.05 * k as f64;
                arm += &hewn(
                    Quality::Standard,
                    &dark,
                    [a, y[0] - 0.002, v],
                    [b, y[0] + 0.01, v + 0.018],
                    0.,
                );
            }
        }
        // The post is square, so each arm turns about it with its own block.
        s += &placed(&arm, yaw, [0.; 3]);
        let foot = [[0., 0., z - 0.05], [0., 0., z + 0.05]];
        s += &placed(
            &timber(q, &dark, foot, Y, [0.06, 0.07], 0.008),
            yaw,
            [0.; 3],
        );
    }
    g.add(&s);
}

/// A lantern on the arm of a post. It lights the street.
fn lantern_post(g: &mut Good) {
    let q = g.q;
    let (dark, iron, glow) = (g.mat("Frame"), g.mat("Metal"), g.mat("Glow"));
    let rock = stone(g);
    let y = 0.3;
    let mut s = stack(
        &rock,
        [0., y, 0.],
        &rect([0.17, 0.17], q.pick(0., 0.03, 0.03)),
        &[[0.96, 0.], [1., 0.03], [1., 0.2], [0.8, 0.26]],
    );
    s += &bar(q, &dark, [0., y, 0.2], [0., y, 2.85], [0.055, 0.055]);
    s += &stack(
        &dark,
        [0., y, 2.84],
        &rect([0.075, 0.075], q.pick(0., 0.01, 0.01)),
        &[[0.9, 0.], [1., 0.02], [1., 0.04], [0.1, 0.1]],
    );
    s += &bar(
        q,
        &dark,
        [0., y + 0.1, 2.68],
        [0., -0.52, 2.68],
        [0.035, 0.045],
    );
    s += &bar(
        q,
        &dark,
        [0., y - 0.04, 2.22],
        [0., -0.12, 2.66],
        [0.028, 0.035],
    );
    // A hook, a cage and a light.
    let at = [0., -0.42, 0.];
    s += &rod(
        &iron,
        &[([0., -0.42, 2.65], 0.01), ([0., -0.42, 2.5], 0.01)],
        q.pick(4, 5, 7),
    );
    let (low, high) = (2.1, 2.4);
    let square = |k: f64| rect([k, k], q.pick(0., 0.012, 0.012));
    s += &stack(
        &iron,
        at,
        &square(0.12),
        &[[0.8, low - 0.03], [1., low - 0.015], [1., low]],
    );
    s += &stack(
        &iron,
        at,
        &square(0.14),
        &[
            [1., high],
            [1., high + 0.015],
            [0.32, high + 0.09],
            [0.22, high + 0.12],
        ],
    );
    s += &stack(&glow, at, &square(0.078), &[[0.85, low], [1., high]]);
    for x in [-0.095, 0.095] {
        for dy in [-0.095, 0.095] {
            let p = |z: f64| [x, at[1] + dy, z];
            s += &bar(q, &iron, p(low - 0.005), p(high + 0.005), [0.009, 0.009]);
        }
    }
    if q != Quality::Blockout {
        for z in [low + 0.1, low + 0.2] {
            for k in [-0.095, 0.095] {
                s += &bar(
                    q,
                    &iron,
                    [-0.095, at[1] + k, z],
                    [0.095, at[1] + k, z],
                    [0.005, 0.005],
                );
                s += &bar(
                    q,
                    &iron,
                    [k, at[1] - 0.095, z],
                    [k, at[1] + 0.095, z],
                    [0.005, 0.005],
                );
            }
        }
    }
    s += "  glow 0,-.42,2.25 power=3 range=10 color=ffbe78 radius=.09 flicker=.05\n";
    g.add(&s);
}

/// Washing between two posts.
fn clothesline(g: &mut Good) {
    let q = g.q;
    let dark = g.mat("Frame");
    let rope = g.common(
        "Rope",
        "a8956c detail=fabric frequency=22 contrast=.4 bump=.12 rough=.95 smooth=60",
    );
    let looks = [
        canvas_common(g, "Linen", "d8cfbb"),
        canvas_common(g, "LinenBlue", "6d8299"),
        canvas_common(g, "LinenRust", "9c5a3e"),
    ];
    let mut s = String::new();
    for x in [-1.78, 1.78] {
        s += &bar(q, &dark, [x, 0., 0.], [x, 0., 1.94], [0.045, 0.045]);
        s += &bar(q, &dark, [x, -0.33, 1.8], [x, 0.33, 1.8], [0.03, 0.03]);
    }
    let line = |x: f64| 1.84 - 0.13 * (1. - (x / 1.78).powi(2));
    let n = q.pick(4, 10, 16);
    let points: Vec<_> = (0..=n)
        .map(|i| mix(-1.78, 1.78, i as f64 / n as f64))
        .map(|x| ([x, 0., line(x)], 0.007))
        .collect();
    s += &rod(&rope, &points, q.pick(3, 4, 5));
    let turn = g.variant % 2;
    let sizes: [Flat; 4] = [[0.78, 1.0], [0.42, 0.62], [0.62, 0.86], [0.5, 0.5]];
    let mut x = -1.55;
    for i in 0..4 {
        let [w, h] = sizes[(i + turn) % 4];
        let mat = looks[(i * 2 + turn) % 3].clone();
        let (from, phase) = (x, g.rng.unit());
        let shape = move |u: f64, v: f64| -> Point {
            let xx = from + w * u;
            let fold = 0.045 * v * wave(2.2 * u + phase) + 0.05 * v * v;
            [xx, fold, line(xx) + 0.004 - h * v]
        };
        let steps = q.pick([2, 1], [8, 4], [14, 7]);
        s += &cloth(&mat, steps, [0., 1.], [0., 1.], 0.008, &shape);
        x += w + 0.14;
    }
    g.add(&s);
}

/// A small house of boards behind the large one.
fn privy(g: &mut Good) {
    let q = g.q;
    let (wood, plank, dark, iron) = (
        g.mat("Wood"),
        g.mat("Board"),
        g.mat("Frame"),
        g.mat("Metal"),
    );
    let shingle = g.own(
        "YardShingle",
        "6d5641 detail=wood contrast=.5 edges=.3 dirt=.2 rough=.86 smooth=24",
    );
    let hole = g.common("Hole", "15110d rough=1");
    let mut s = String::new();
    let (w, d) = (0.55, 0.55);
    let (front, back) = (2.2, 1.9);
    for x in [-w, w] {
        for (y, h) in [(-d, front), (d, back)] {
            s += &bar(q, &dark, [x, y, 0.], [x, y, h], [0.045, 0.045]);
        }
        s += &bar(
            q,
            &dark,
            [x, -0.68, front + 0.065],
            [x, 0.7, back - 0.035],
            [0.035, 0.04],
        );
    }
    for (y, z) in [(-d, 0.08), (-d, front - 0.06), (d, 0.08), (d, back - 0.06)] {
        s += &bar(q, &dark, [-w, y, z], [w, y, z], [0.035, 0.045]);
    }
    let n = q.pick(1, 6, 7);
    let wide = 2. * w / n as f64;
    // Boards of the back and the sides, whose tops follow the roof.
    for i in 0..n {
        let c = -w + wide * (i as f64 + 0.5);
        let half = 0.5 * wide - 0.003;
        let line = |a: f64, b: f64| {
            [
                [c - half, 0.05],
                [c + half, 0.05],
                [c + half, b],
                [c - half, a],
            ]
        };
        s += &board(q, &wood, &line(back, back), [d + 0.036, d + 0.056], 0.004);
        let top = |y: f64| mix(front, back, (y + d) / (2. * d));
        let side = board(
            q,
            &wood,
            &line(top(c - half), top(c + half)),
            [0.036, 0.056],
            0.004,
        );
        s += &placed(&side, 90., [-w, 0., 0.]);
        let line = [
            [c - half, 0.05],
            [c + half, 0.05],
            [c + half, top(-c - half)],
            [c - half, top(-c + half)],
        ];
        s += &placed(
            &board(q, &wood, &line, [0.036, 0.056], 0.004),
            -90.,
            [w, 0., 0.],
        );
    }
    // The door with its ledges and a small opening.
    let n = q.pick(1, 5, 5);
    let wide = 0.92 / n as f64;
    for i in 0..n {
        let c = -0.46 + wide * (i as f64 + 0.5);
        let half = 0.5 * wide - 0.002;
        let line = [
            [c - half, 0.1],
            [c + half, 0.1],
            [c + half, 2.02],
            [c - half, 2.02],
        ];
        s += &board(q, &plank, &line, [-d - 0.056, -d - 0.034], 0.004);
    }
    for z in [0.45, 1.5] {
        s += &hewn(
            q,
            &dark,
            [-0.42, -d - 0.076, z],
            [0.42, -d - 0.054, z + 0.1],
            0.005,
        );
    }
    let gap = [[0., 1.68], [0.07, 1.76], [0., 1.84], [-0.07, 1.76]];
    s += &board(Quality::Standard, &hole, &gap, [-d - 0.059, -d - 0.05], 0.);
    if q != Quality::Blockout {
        let line = [[0.36, 1.], [0.36, 1.1]].map(|[x, z]| ([x, -d - 0.08, z], 0.01));
        s += &rod(&iron, &line, 6);
        s += &hewn(
            q,
            &iron,
            [0.34, -d - 0.075, 0.98],
            [0.38, -d - 0.05, 1.12],
            0.003,
        );
    }
    let y = [-0.72, 0.72];
    let slope = [0., y[1] - y[0], -0.375];
    let ridge = [[-0.65, y[0], front + 0.11], [0.65, y[0], front + 0.11]];
    let (rows, n) = q.pick((1, 1), (5, 6), (7, 8));
    s += &shingles(g, &shingle, ridge, slope, rows, n);
    g.add(&s);
}

/// A painted board on an arm that names a trade by its picture.
fn sign(g: &mut Good) {
    let q = g.q;
    let trade = match g.name {
        "smithy_sign" => 1,
        "bakery_sign" => 2,
        "store_sign" => 3,
        _ => 0,
    };
    let (dark, iron) = (g.mat("Frame"), g.mat("Metal"));
    let paint = ["6e2a22", "2f3b45", "3c5a45", "8a6a2c"][trade];
    let role = ["SignRed", "SignSlate", "SignGreen", "SignOchre"][trade];
    let field = g.common(
        role,
        &format!("{paint} detail=wood contrast=.3 edges=.4 rough=.7"),
    );
    let pale = g.common("SignPale", "e0c98f detail=plain edges=.3 rough=.6");
    let rock = stone(g);
    let px = -0.45;
    let mut s = stack(
        &rock,
        [px, 0., 0.],
        &rect([0.12, 0.12], q.pick(0., 0.02, 0.02)),
        &[[0.96, 0.], [1., 0.03], [1., 0.16], [0.75, 0.21]],
    );
    s += &bar(q, &dark, [px, 0., 0.15], [px, 0., 2.68], [0.05, 0.05]);
    s += &bar(
        q,
        &dark,
        [px - 0.1, 0., 2.52],
        [0.56, 0., 2.52],
        [0.03, 0.04],
    );
    s += &bar(
        q,
        &dark,
        [px + 0.04, 0., 2.12],
        [px + 0.4, 0., 2.5],
        [0.025, 0.03],
    );
    let c = [0.16, 2.02];
    for x in [c[0] - 0.24, c[0] + 0.24] {
        s += &rod(
            &iron,
            &[([x, 0., 2.49], 0.008), ([x, 0., 2.28], 0.008)],
            q.pick(3, 5, 6),
        );
    }
    // A shield with a frame of the same shape.
    let shape = |k: f64| -> Vec<Flat> {
        [
            [-0.34, 0.27],
            [-0.34, -0.12],
            [-0.2, -0.27],
            [0., -0.34],
            [0.2, -0.27],
            [0.34, -0.12],
            [0.34, 0.27],
        ]
        .iter()
        .map(|p| [c[0] + k * p[0], c[1] + k * p[1]])
        .collect()
    };
    s += &board(q, &dark, &shape(1.), [-0.018, 0.018], 0.005);
    s += &board(q, &field, &shape(0.88), [-0.024, 0.024], 0.003);
    let block = |a: Flat, b: Flat| {
        let [x, z] = c;
        hewn(
            q,
            &pale,
            [x + a[0], -0.036, z + a[1]],
            [x + b[0], 0.036, z + b[1]],
            0.005,
        )
    };
    match trade {
        1 => {
            // An anvil.
            s += &block([-0.13, 0.03], [0.17, 0.11]);
            s += &block([-0.05, -0.08], [0.07, 0.035]);
            s += &block([-0.12, -0.14], [0.14, -0.075]);
            let horn = [[-0.125, 0.04], [-0.125, 0.11], [-0.23, 0.105]];
            let horn = horn.map(|p| [c[0] + p[0], c[1] + p[1]]);
            s += &board(q, &pale, &horn, [-0.034, 0.034], 0.003);
        }
        2 => {
            // A pretzel in front of the board and one behind it: a bow and
            // two arms that cross.
            for y in [-0.03, 0.03] {
                let at = |x: f64, z: f64, y: f64| ([c[0] + x, y, c[1] + z], 0.021);
                let n = q.pick(8, 14, 24);
                let bow: Vec<_> = (0..=n)
                    .map(|i| {
                        let (sn, cs) = libm::sincos(TAU * mix(-0.12, 0.62, i as f64 / n as f64));
                        at(0.17 * cs, 0.12 * sn + 0.01, y)
                    })
                    .collect();
                s += &rod(&pale, &bow, q.pick(4, 6, 8));
                for k in [-1., 1.] {
                    let lift = y + 0.005 * k;
                    let arm = [
                        at(0.125 * k, -0.075, lift),
                        at(0.03 * k, -0.045, lift),
                        at(-0.05 * k, 0.03, lift),
                        at(-0.09 * k, 0.115, lift),
                    ];
                    s += &rod(&pale, &arm, q.pick(4, 6, 8));
                }
            }
        }
        3 => {
            // A sack with its tie.
            let sack = [
                [-0.13, -0.17],
                [0.13, -0.17],
                [0.17, -0.06],
                [0.1, 0.06],
                [-0.1, 0.06],
                [-0.17, -0.06],
            ];
            let sack = sack.map(|p| [c[0] + p[0], c[1] + p[1]]);
            s += &board(q, &pale, &sack, [-0.036, 0.036], 0.006);
            let top = [[-0.05, 0.08], [0.05, 0.08], [0.1, 0.16], [-0.1, 0.16]];
            let top = top.map(|p| [c[0] + p[0], c[1] + p[1]]);
            s += &board(q, &pale, &top, [-0.034, 0.034], 0.004);
            s += &block([-0.06, 0.055], [0.06, 0.085]);
        }
        _ => {
            // A mug with foam.
            s += &block([-0.11, -0.15], [0.07, 0.08]);
            s += &block([-0.125, 0.075], [0.085, 0.13]);
            s += &block([0.065, 0.02], [0.14, 0.05]);
            s += &block([0.115, -0.09], [0.14, 0.025]);
            s += &block([0.065, -0.115], [0.14, -0.085]);
        }
    }
    g.add(&s);
}
