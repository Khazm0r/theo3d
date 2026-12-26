//! What stands below the ground: coffins of stone, altars, cages and bowls
//! of fire.
use super::*;

/// A stone coffin with its head at the back. In every other copy the lid lies
/// aslant and leaves a dark gap.
pub(in super::super::super) fn sarcophagus(g: &mut Good) {
    let q = g.q;
    let [w, d, h] = g.size;
    let stone = masonry(g);
    let [frame, metal] = roles(g, ["Frame", "Metal"]);
    let dark = g.common("Soot", "17130f rough=.96");
    let ajar = g.variant % 2 == 1;
    let (a, b) = (0.5 * w - 0.07, 0.5 * d - 0.07);
    let mut t = slab(
        q,
        &stone,
        [-0.5 * w, -0.5 * d, 0.],
        [0.5 * w, 0.5 * d, 0.1],
        0.02,
    );
    t += &slab(q, &stone, [-a, -b, 0.098], [a, b, 0.17], 0.025);
    let (low, high) = (0.168, h - 0.26);
    let (x, y) = (a - 0.06, b - 0.06);
    t += &block(&stone, [-x, -y, low], [x, y, high - 0.1]);
    t += &slab(
        q,
        &stone,
        [-x - 0.03, -y - 0.03, high - 0.11],
        [x + 0.03, y + 0.03, high],
        0.015,
    );
    if q != Quality::Blockout {
        // Posts with fields between them, narrow sides first.
        let post = |x: f64, y: f64| {
            let e = 0.055;
            slab(
                q,
                &stone,
                [x - e, y - e, low - 0.01],
                [x + e, y + e, high - 0.1],
                0.012,
            )
        };
        for k in [-1., 1.] {
            for j in [-1., 0., 1.] {
                t += &post(k * x, j * y);
                if j != 0. {
                    t += &post(k * x / 3., j * y);
                }
            }
        }
        let mid = 0.5 * (low + high - 0.1);
        for k in [-1., 1.] {
            for j in [-1., 1.] {
                let y0 = j * (0.5 * y);
                let at = [k * (x + 0.012), y0, mid];
                t += &nail(q, &metal, at, [k, 0., 0.], 0.045);
            }
            for i in [-1., 0., 1.] {
                let at = [i * x * 2. / 3., k * (y + 0.012), mid];
                t += &nail(q, &metal, at, [0., k, 0.], 0.05);
            }
        }
    }
    // The lid with a sword on it, turned a little on an open one.
    let turn = if ajar { 7f64 } else { 0. };
    let (s, c) = libm::sincos(turn.to_radians());
    let shift = if ajar { 0.1 } else { 0. };
    let place = move |[u, v, z]: Point| [c * u - s * v + shift, s * u + c * v, z];
    let slope = |[u, v]: Flat, k: f64, z: f64| {
        [[-u, -v], [u, -v], [u, v], [-u, v]]
            .map(|p| place([p[0] * k, p[1], z]))
            .to_vec()
    };
    let (u, v) = (
        if ajar { x - 0.03 } else { x + 0.06 },
        if ajar { y - 0.08 } else { y + 0.06 },
    );
    if ajar {
        t += &block(
            &dark,
            [-x + 0.09, -y + 0.09, high - 0.005],
            [x - 0.09, y - 0.09, high + 0.002],
        );
    }
    let z = high + 0.002;
    t += &loft(
        &stone,
        &[
            slope([u, v], 1., z),
            slope([u, v], 1., z + 0.06),
            slope([u - 0.03, v - 0.03], 1., z + 0.085),
            slope([u - 0.09, v - 0.08], 0.55, z + 0.17),
        ],
    );
    let top = z + 0.168;
    let bar = |mat: &str, [a, b]: Flat, r: f64, tall: f64| {
        let ring = |z: f64, e: f64| {
            [
                [-r + e, a + e],
                [r - e, a + e],
                [r - e, b - e],
                [-r + e, b - e],
            ]
            .map(|p| place([p[0], p[1], z]))
            .to_vec()
        };
        loft(
            mat,
            &[
                ring(top - 0.01, 0.),
                ring(top + 0.6 * tall, 0.),
                ring(top + tall, 0.008),
            ],
        )
    };
    let long = v - 0.12;
    t += &bar(&metal, [-long, 0.42 * long], 0.026, 0.022);
    t += &bar(&frame, [0.46 * long, 0.8 * long], 0.02, 0.03);
    t += &bar(&metal, [0.41 * long, 0.48 * long], 0.15, 0.034);
    t += &bar(&metal, [0.8 * long, 0.88 * long], 0.036, 0.04);
    g.add(&t);
}

/// A stone table with a cloth and a sign of the sun above it.
pub(in super::super::super) fn altar(g: &mut Good) {
    let q = g.q;
    let [w, d, h] = g.size;
    let stone = masonry(g);
    let [metal, cloth] = roles(g, ["Metal", "Cloth"]);
    let (a, b) = (0.5 * w, 0.5 * d);
    let mut t = slab(q, &stone, [-a, -b, 0.], [a, b, 0.1], 0.02);
    let soft = q.pick(Cut::Square, Cut::Soft(0.03), Cut::Soft(0.03));
    let rows = [
        [w - 0.16, d - 0.16, 0.098],
        [w - 0.16, d - 0.16, 0.2],
        [w - 0.36, d - 0.3, 0.28],
        [w - 0.36, d - 0.3, h - 0.22],
        [w - 0.2, d - 0.16, h - 0.12],
        [w - 0.2, d - 0.16, h - 0.1],
    ];
    t += &stack(&stone, [0., 0.], soft, &rows);
    t += &slab(
        q,
        &stone,
        [0.02 - a, 0.02 - b, h - 0.102],
        [a - 0.02, b - 0.02, h],
        0.018,
    );
    if q != Quality::Blockout {
        // A field in front with a disc and rays.
        let y = -0.5 * (d - 0.3);
        let mid = 0.5 * h - 0.02;
        for x in [-1., 1.] {
            let x = x * 0.36 * w;
            t += &slab(
                q,
                &stone,
                [x - 0.06, y - 0.035, 0.24],
                [x + 0.06, y + 0.02, h - 0.2],
                0.01,
            );
        }
        let disc = [[0., 0.105], [0.022, 0.105], [0.035, 0.085]];
        t += &turned_along(
            &metal,
            [0., y + 0.005, mid],
            [0., -1., 0.],
            &disc,
            q.pick(8, 14, 24),
        );
        for i in 0..8 {
            let (s, c) = libm::sincos(TAU * i as f64 / 8.);
            let p = |r: f64| [r * c, y - 0.004, mid + r * s];
            t += &beam(
                &metal,
                p(0.13),
                p(if i % 2 == 0 { 0.22 } else { 0.18 }),
                0.02,
                0.02,
            );
        }
        // The cloth hangs over the front and the back.
        let (e, z) = (0.24, h + 0.001);
        let top = z + 0.006;
        t += &block(&cloth, [-e, -b + 0.005, z - 0.004], [e, b - 0.005, top]);
        for k in [-1., 1.] {
            let y = k * (b - 0.004);
            let p = [y.min(y + 0.012 * k), y.max(y + 0.012 * k)];
            t += &block(&cloth, [-e, p[0], h - 0.4], [e, p[1], top]);
            t += &block(
                &metal,
                [-e - 0.002, p[0] - 0.002, h - 0.4],
                [e + 0.002, p[1] + 0.002, h - 0.37],
            );
        }
    }
    g.add(&t);
}

/// A fire in an iron bowl on three legs.
pub(in super::super::super) fn brazier(g: &mut Good) {
    let q = g.q;
    let metal = g.mat("Metal");
    let [ember, flame] = coal(g);
    let n = q.pick(8, 14, 22);
    let z = 0.72;
    let bowl = [
        [0., 0.05],
        [0.03, 0.15],
        [0.1, 0.25],
        [0.19, 0.31],
        [0.215, 0.33],
        [0.225, 0.31],
        [0.215, 0.285],
        [0.17, 0.27],
    ];
    let mut t = turned_along(&metal, [0., 0., z - 0.02], [0., 0., 1.], &bowl, n);
    let bed = [[0., 0.265], [0.04, 0.2], [0.065, 0.05]];
    t += &turned_along(&ember, [0., 0., z + 0.148], [0., 0., 1.], &bed, n.min(14));
    for i in 0..3 {
        let (s, c) = libm::sincos(TAU * i as f64 / 3. + 0.5 * PI);
        let at = |r: f64, z: f64| [r * c, r * s, z];
        let line = [
            at(0.31, 0.012),
            at(0.24, 0.05),
            at(0.13, 0.36),
            at(0.2, 0.68),
            at(0.3, 0.9),
        ];
        t += &tube(q, &metal, &flow(&line, q.pick(1, 2, 4)), 0.017);
    }
    t += &collar(q, &metal, [0., 0., 0.35], 0.135, 0.035);
    t += &blaze(q, &flame, [0., 0., z + 0.18], 0.17, 0.42);
    let color = if g.style == "underworld" {
        "6dffb8"
    } else {
        "ff9a48"
    };
    t += &format!("  glow 0,0,1.15 power=4 range=9 color={color} flicker=.3 radius=.12\n");
    g.add(&t);
}

/// A cell of iron bars with its back to a wall. The door stands open.
pub(in super::super::super) fn cage(g: &mut Good) {
    let q = g.q;
    let [w, d, h] = g.size;
    let iron = g.common(
        "Cage",
        "3d3b3a detail=metal metal=.7 rough=.6 rust=.5 smooth=24",
    );
    let [wood, board, cloth] = roles(g, ["Wood", "Board", "Cloth"]);
    let (a, b) = (0.5 * w - 0.03, 0.5 * d - 0.03);
    let mut t = String::new();
    // Bars between two points, with bands across them.
    let grate = |[p, r]: [Flat; 2], [low, high]: Flat| {
        let along = [r[0] - p[0], r[1] - p[1]];
        let long = along[0].hypot(along[1]);
        let n = (long / 0.135).round().max(2.) as usize;
        let at = |k: f64, z: f64| [p[0] + k * along[0], p[1] + k * along[1], z];
        let mut s = String::new();
        for z in [low + 0.03, 0.42 * (low + high), high - 0.03] {
            s += &beam(&iron, at(0., z), at(1., z), 0.014, 0.05);
        }
        for i in 1..n {
            let k = i as f64 / n as f64;
            if q == Quality::Blockout && i % 2 == 0 {
                continue;
            }
            let [x, y, _] = at(k, 0.);
            s += &cylinder(
                &iron,
                [x, y, 0.5 * (low + high)],
                0.011,
                high - low,
                q.pick(4, 5, 8),
                "",
            );
        }
        s
    };
    let post = |[x, y]: Flat| {
        slab(
            q,
            &iron,
            [x - 0.03, y - 0.03, 0.],
            [x + 0.03, y + 0.03, h],
            0.006,
        )
    };
    let gate = [0.05, 0.95];
    for p in [
        [-a, -b],
        [a, -b],
        [-a, b],
        [a, b],
        [gate[0] - 0.03, -b],
        [gate[1].min(a) + 0.03, -b],
    ] {
        if p[0] < a + 0.001 {
            t += &post(p);
        }
    }
    t += &grate([[-a, -b], [-a, b]], [0.04, h - 0.02]);
    t += &grate([[a, -b], [a, b]], [0.04, h - 0.02]);
    t += &grate([[-a, -b], [gate[0], -b]], [0.04, h - 0.02]);
    t += &beam(&iron, [-a, -b, h - 0.03], [a, -b, h - 0.03], 0.05, 0.05);
    t += &beam(&iron, [-a, b, h - 0.03], [a, b, h - 0.03], 0.05, 0.05);
    // The leaf is turned inwards, along the side.
    let hinge = a - 0.07;
    t += &grate([[hinge, -b + 0.04], [hinge, -b + 0.86]], [0.06, 2.05]);
    t += &slab(
        q,
        &iron,
        [hinge - 0.03, -b + 0.76, 0.98],
        [hinge + 0.03, -b + 0.88, 1.16],
        0.006,
    );
    // A plank bed with a blanket, and a chain on the back.
    let (x0, x1) = (-a + 0.06, -a + 0.76);
    let (y0, y1) = (b - 1.72, b - 0.06);
    t += &planks(
        q,
        [&wood, &board],
        [x0, y0, 0.33],
        [x1, y1, 0.37],
        4,
        [0.006, 0.004],
    );
    for y in [y0 + 0.15, y1 - 0.15] {
        for x in [x0 + 0.06, x1 - 0.06] {
            t += &slab(
                q,
                &wood,
                [x - 0.03, y - 0.03, 0.],
                [x + 0.03, y + 0.03, 0.332],
                0.004,
            );
        }
    }
    if q != Quality::Blockout {
        t += &slab(
            q,
            &cloth,
            [x0 + 0.03, y0 + 0.5, 0.368],
            [x1 - 0.03, y1 - 0.02, 0.42],
            0.02,
        );
        for i in 0..5 {
            let z = 1.5 - 0.075 * i as f64;
            for k in [-0.018, 0.018] {
                let [x, y] = if i % 2 == 0 { [k, 0.] } else { [0., k] };
                let at = |z: f64| [0.35 + x, b - 0.05 + y, z];
                t += &beam(&iron, at(z - 0.045), at(z + 0.045), 0.01, 0.01);
            }
        }
        t += &beam(&iron, [0.35, b, 1.56], [0.35, b - 0.09, 1.54], 0.03, 0.03);
    }
    g.add(&t);
}
