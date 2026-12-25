//! What belongs into a bath: tubs and pools with water, a stand with a bowl
//! and a mirror, towels, pails and a cabin with a shower. Only a furnished
//! room asks for these, so they are no words of the catalog.
use super::*;

/// The larger one of two forms.
pub(in super::super::super::super) const LARGE: usize = 1;
/// Number and shape of each. The water of a pool is a model of its own, so
/// that nobody walks on it.
pub(in super::super::super::super) const FORMS: [(usize, Thing); 10] = [
    form(0, "tub", [1.7, 0.85, 0.62], 1, tub),
    form(0, "pool", [3.2, 2.4, 0.46], 5, pool),
    form(LARGE, "pool", [5., 3.4, 0.46], 5, pool),
    form(0, "water", [2.664, 1.864, 0.158], 0, surface),
    form(LARGE, "water", [4.464, 2.864, 0.158], 0, surface),
    form(0, "washstand", [0.9, 0.5, 1.72], 1, washstand),
    form(0, "towels", [0.9, 0.36, 0.98], 1, towels),
    form(0, "bucket", [0.36, 0.33, 0.38], 1, bucket),
    form(0, "mat", [0.62, 1., 0.022], 0, rug),
    form(0, "shower", [1., 1., 2.12], 1, shower),
];
const fn form(
    number: usize,
    name: &'static str,
    size: [f64; 3],
    boxes: usize,
    make: fn(&mut Good),
) -> (usize, Thing) {
    let thing = Thing {
        name,
        size,
        boxes,
        make,
    };
    (number, thing)
}

/// Still water that engines move, dark in the underworld.
fn water(g: &mut Good) -> String {
    let (role, [deep, scatter]) = if g.style == "underworld" {
        ("BathDark", ["3f7f68", "12382c"])
    } else {
        ("Bath", ["7fbcc4", "3f8088"])
    };
    let text = concat!(
        "{\"color\":\"dcebec\",\"roughness\":0.05,\"smooth\":70,\"detail\":{\"pattern\":\"current\",",
        "\"scale\":2.6,\"bump\":0.02,\"contrast\":0.05,\"variation\":0.02,\"flow\":{",
        "\"velocity\":[0.03,0.02,0],\"foam\":0,\"color\":\"e4eeee\",\"streaks\":0,\"shore\":0,\"live\":true}},",
        "\"transmission\":{\"ior\":1.333,\"amount\":0.94,\"attenuation\":\"DEEP\",\"distance\":0.5,",
        "\"thickness\":0.3,\"scatter\":\"SCATTER\"}}"
    );
    let text = text.replace("DEEP", deep).replace("SCATTER", scatter);
    g.common(role, &text)
}
/// Glazed tiles in the colour of the style.
fn tiles(g: &mut Good) -> String {
    let color = match g.style {
        "castle" => "7f8a86",
        "temple" => "5f97a0",
        "industrial" => "d8dcd6",
        "timber" => "8fa08c",
        "elven" => "9fc0b4",
        "dwarven" => "3f5a66",
        "desert" => "2a7f93",
        "station" => "c9d2d4",
        "nordic" => "6f7f86",
        "underworld" => "2c2738",
        _ => "8aa3a0",
    };
    g.own(
        "BathTile",
        &format!("{color} detail=tiles frequency=7 smooth=24"),
    )
}

// Vessels: an outline that shrinks by a length, and rows of such lengths with
// their heights, up the outer side and down the inner one.

type Outline<'a> = &'a dyn Fn(f64) -> Vec<Flat>;
type Lift<'a> = &'a dyn Fn(f64) -> f64;

/// Between an ellipse, for 2, and a rectangle.
fn rounded(w: f64, d: f64, power: f64, n: usize) -> impl Fn(f64) -> Vec<Flat> {
    move |off| {
        let half = [0.5 * w - off, 0.5 * d - off];
        let k = |v: f64| libm::copysign(libm::pow(v.abs(), 2. / power), v);
        (0..n)
            .map(|i| {
                let (s, c) = libm::sincos(TAU * (i as f64 + 0.5) / n as f64);
                [half[0] * k(c), half[1] * k(s)]
            })
            .collect()
    }
}
/// The same from upright staves with a joint of this depth between two of
/// them. It ends before the lowest rows, whose caps have to be convex.
fn staved(w: f64, d: f64, power: f64, n: usize, joint: f64) -> impl Fn(f64) -> Vec<Flat> {
    let round = rounded(w, d, power, 6 * n);
    move |off| {
        let deep = round(off + if off < 0.04 { joint } else { 0. });
        let full = round(off);
        (0..n)
            .flat_map(|i| [deep[6 * i], full[6 * i + 1], full[6 * i + 5]])
            .collect()
    }
}
fn cornered(w: f64, d: f64, cut: f64) -> impl Fn(f64) -> Vec<Flat> {
    move |off| Cut::Soft(cut).ring(w - 2. * off, d - 2. * off)
}
fn level(_: f64) -> f64 {
    1.
}
/// A hollow body. `lift` stretches it upwards at some places along X.
fn vessel(mat: &str, line: Outline<'_>, rows: &[Flat], lift: Lift<'_>) -> String {
    let ring = |[off, z]: &Flat| -> Vec<Point> {
        let line = line(*off);
        line.iter().map(|[x, y]| [*x, *y, z * lift(*x)]).collect()
    };
    let rings: Vec<_> = rows.iter().map(ring).collect();
    loft(mat, &rings)
}
/// A hoop around it with this section.
fn around(mat: &str, line: Outline<'_>, section: &[Flat], lift: Lift<'_>) -> String {
    let lines: Vec<_> = section.iter().map(|[off, _]| line(*off)).collect();
    let rings: Vec<Vec<_>> = (0..lines[0].len())
        .map(|i| {
            let at = |(l, [_, z]): (&Vec<Flat>, &Flat)| [l[i][0], l[i][1], z * lift(l[i][0])];
            lines.iter().zip(section).map(at).collect()
        })
        .collect();
    capped(mat, &rings, "closed")
}
/// A flat hoop between two heights of a side that leans from `off[0]` below
/// to `off[1]` above.
fn hoop(mat: &str, line: Outline<'_>, off: Flat, z: Flat, thick: f64) -> String {
    let section = [
        [off[0] + 0.004, z[0]],
        [off[0] - thick, z[0]],
        [off[1] - thick, z[1]],
        [off[1] + 0.004, z[1]],
    ];
    around(mat, line, &section, &level)
}
/// A bent grip or tap from corner points of one plane.
fn pipe(q: Quality, mat: &str, line: &[Point], bend: f64, r: f64) -> String {
    let side = unit(cross(less(line[1], line[0]), less(line[2], line[1])));
    let line = bent(line, bend, q.pick(1, 2, 4));
    let cut = Cut::Round(q.pick(4, 6, 10));
    sweep(mat, &line, side, cut, |_| [2. * r, 2. * r])
}
/// The faces of a block: which way it looks, where a point `[along, up]` of
/// it lies with `out` before it, and half its length.
fn sides([a, b]: Flat) -> [(Flat, f64); 4] {
    [([0., -1.], a), ([0., 1.], a), ([1., 0.], b), ([-1., 0.], b)]
}
fn on_side([x, y]: Flat, [a, b]: Flat, u: f64, v: f64, out: f64) -> Point {
    if x == 0. {
        [-y * u, y * (b + out), v]
    } else {
        [x * (a + out), x * u, v]
    }
}

/// A tub for one person, full of water.
fn tub(g: &mut Good) {
    let s = Set::new(g);
    let q = g.q;
    let [w, d, _] = g.size;
    let [a, b] = [0.5 * w, 0.5 * d];
    let wet = water(g);
    let n = q.pick(10, 20, 32);
    let fine = s.fine();
    let text = match s.style {
        "castle" => {
            let line = cornered(w, d, 0.15);
            let stone = masonry(g);
            let pale = g.own("BathStone", "a29a8a detail=hewn edges=.3 smooth=24");
            let rows = [
                [0., 0.],
                [0., 0.07],
                [0.035, 0.1],
                [0.035, 0.45],
                [0., 0.5],
                [0., 0.605],
                [0.012, 0.617],
                [0.1, 0.617],
                [0.112, 0.605],
                [0.13, 0.2],
                [0.17, 0.14],
            ];
            let mut s = vessel(&stone, &line, &rows, &level);
            s += &vessel(&wet, &line, &[[0.1, 0.12], [0.1, 0.52]], &level);
            if fine {
                let half: Vec<_> = [0., 0.5, 0.62, 0.74, 0.86, 0.96, 1.]
                    .map(|t| {
                        [
                            point_arch(0.31 * t, 0.095, 0.155, 0.155).max(0.004),
                            0.12 + 0.31 * t,
                        ]
                    })
                    .to_vec();
                let core = [a - 0.035, b - 0.035];
                for (dir, long) in sides(core) {
                    let n = if long > 0.5 { 6 } else { 2 };
                    let step = 2. * (long - 0.12) / n as f64;
                    for i in 0..n {
                        let mid = (i as f64 - 0.5 * (n - 1) as f64) * step;
                        s += &panel(
                            &pale,
                            &mirrored(&half),
                            [-0.01, 0.014],
                            0.008,
                            &|u, v, o| on_side(dir, core, mid + u, v, o),
                        );
                    }
                }
            }
            s
        }
        "temple" => {
            let line = rounded(w - 0.02, d - 0.02, 3., n);
            let rows = [
                [0.13, 0.09],
                [0.06, 0.13],
                [0.025, 0.24],
                [0.03, 0.38],
                [0.055, 0.46],
                [0.04, 0.49],
                [0.004, 0.52],
                [0., 0.55],
                [0.004, 0.59],
                [0.02, 0.605],
                [0.07, 0.605],
                [0.085, 0.58],
                [0.1, 0.35],
                [0.15, 0.19],
            ];
            let mut t = vessel(&s.frame, &line, &rows, &level);
            t += &vessel(&wet, &line, &[[0.07, 0.17], [0.07, 0.5]], &level);
            t += &hoop(&s.metal, &line, [0.05, 0.05], [0.462, 0.487], 0.012);
            for x in [-0.5, 0.5] {
                t += &moulded(q, &s.frame, [x, 0.], [0.26, 0.68], [0., 0.115], 0.03);
            }
            if fine {
                // Rings in bronze bosses.
                for x in [-0.5, 0., 0.5_f64] {
                    for y in [-1., 1.] {
                        // The side bends inwards towards the ends.
                        let bend = libm::cbrt(1. - libm::pow(x.abs() / (a - 0.04), 3.));
                        let side = bend * (b - 0.04);
                        let at = [x, y * (side + 0.004), 0.36];
                        t += &nail(q, &s.metal, at, [0., y, 0.], 0.032);
                        let ring = [[-0.02, 0.36], [-0.055, 0.32], [0., 0.255], [0.055, 0.32]];
                        let mut ring: Vec<Point> = ring
                            .iter()
                            .map(|[u, z]| [x + u, y * (side + 0.022), *z])
                            .collect();
                        ring.push([x + 0.02, y * (side + 0.022), 0.36]);
                        t += &pipe(q, &s.metal, &ring, 0.04, 0.008);
                    }
                }
            }
            t
        }
        "industrial" => {
            let white = g.own(
                "BathEnamel",
                "e2e5e0 detail=plain dirt=.15 rough=.24 smooth=60",
            );
            let line = rounded(w - 0.14, d - 0.02, 3.2, n);
            let outer = [
                [0.12, 0.1],
                [0.07, 0.13],
                [0.045, 0.24],
                [0.03, 0.5],
                [0.06, 0.5],
                [0.09, 0.2],
            ];
            let inner = [
                [0.18, 0.165],
                [0.1, 0.2],
                [0.072, 0.3],
                [0.045, 0.49],
                [0.03, 0.51],
                [0.005, 0.52],
                [0., 0.535],
                [0.008, 0.55],
                [0.035, 0.55],
                [0.06, 0.52],
                [0.085, 0.3],
                [0.115, 0.225],
                [0.18, 0.19],
            ];
            let mut t = vessel(&s.frame, &line, &outer, &level);
            t += &vessel(&white, &line, &inner, &level);
            t += &vessel(&wet, &line, &[[0.05, 0.18], [0.05, 0.46]], &level);
            t += &s.legs([0., 0.], [0.5, 0.24], 0.06, [0., 0.17]);
            if fine {
                t += &hoop(&s.metal, &line, [0.036, 0.034], [0.4, 0.43], 0.004);
                // Hot and cold.
                for y in [-0.07, 0.07] {
                    let x = a - 0.03;
                    t += &pipe(
                        q,
                        &s.metal,
                        &[
                            [x, y, 0.],
                            [x, y, 0.6],
                            [x - 0.17, y, 0.6],
                            [x - 0.17, y, 0.5],
                        ],
                        0.05,
                        0.014,
                    );
                    let rows = [[0., 0.012], [0.02, 0.034], [0.035, 0.034], [0.04, 0.02]];
                    let n = q.pick(5, 8, 12);
                    t += &turned_along(&s.metal, [x, y, 0.6], [0., 0., 1.], &rows, n);
                }
                t += &slab(
                    q,
                    &s.metal,
                    [a - 0.05, -0.11, 0.3],
                    [a - 0.01, 0.11, 0.33],
                    0.004,
                );
            }
            t
        }
        "elven" => {
            let line = rounded(w - 0.01, d - 0.01, 1.8, n);
            // Both ends rise like those of a boat.
            let lift = |x: f64| 1. + 0.2 * libm::pow((x / a).abs(), 3.);
            let rows = [
                [0.31, 0.09],
                [0.17, 0.17],
                [0.06, 0.32],
                [0.006, 0.47],
                [0., 0.495],
                [0.012, 0.508],
                [0.03, 0.495],
                [0.085, 0.32],
                [0.19, 0.2],
                [0.31, 0.15],
            ];
            let mut t = vessel(&s.frame, &line, &rows, &lift);
            t += &vessel(
                &wet,
                &line,
                &[[0.31, 0.16], [0.22, 0.18], [0.115, 0.32], [0.053, 0.42]],
                &level,
            );
            t += &vessel(
                &s.frame,
                &line,
                &[[0.2, 0.], [0.2, 0.025], [0.3, 0.1]],
                &level,
            );
            if fine {
                let gold = [[0.03, 0.44], [0.013, 0.44], [0.0, 0.47], [0.02, 0.47]];
                t += &around(&s.metal, &line, &gold, &lift);
                // Golden stems grow up the shell.
                let way = [[0.17, 0.17], [0.105, 0.245], [0.06, 0.32], [0.013, 0.45]];
                let lines = way.map(|[off, z]| (line(off - 0.001), z));
                for i in (0..n).step_by(q.pick(1, 2, 2)) {
                    let stem = lines.each_ref().map(|(l, z)| {
                        let [x, y] = l[i];
                        [x, y, z * lift(x)]
                    });
                    t += &tube(q, &s.metal, &stem, 0.007);
                }
            }
            t
        }
        "dwarven" => {
            let line = cornered(w - 0.012, d - 0.012, 0.13);
            let rows = [
                [0., 0.],
                [0., 0.08],
                [0.035, 0.12],
                [0.035, 0.4],
                [0., 0.45],
                [0., 0.6],
                [0.012, 0.612],
                [0.11, 0.612],
                [0.12, 0.6],
                [0.13, 0.2],
                [0.17, 0.14],
            ];
            let mut t = vessel(&s.frame, &line, &rows, &level);
            t += &vessel(&wet, &line, &[[0.115, 0.12], [0.115, 0.52]], &level);
            t += &hoop(&s.metal, &line, [0., 0.], [0.49, 0.56], 0.006);
            if fine {
                t += &rivets(q, &s.metal, [a, b, 0.13], 0.525, 0.17, 0.011);
                let core = [a - 0.041, b - 0.041];
                for (dir, long) in sides(core) {
                    let n = if long > 0.5 { 4 } else { 1 };
                    for i in 0..n {
                        let mid = (i as f64 - 0.5 * (n - 1) as f64) * 0.36;
                        for (mat, k, o) in [
                            (&s.metal, 1., 0.01),
                            (&s.frame, 0.74, 0.016),
                            (&s.glow, 0.3, 0.02),
                        ] {
                            let size = [0.14 * k, 0.115 * k];
                            t +=
                                &lozenge(mat, [mid, 0.26], size, [-0.004, o], 0.003, &|u, v, o| {
                                    on_side(dir, core, u, v, o)
                                });
                        }
                    }
                }
            }
            t
        }
        "desert" => {
            let tile = tiles(g);
            let line = cornered(w, d, 0.045);
            let rows = [
                [0.02, 0.04],
                [0.02, 0.53],
                [0.12, 0.53],
                [0.12, 0.16],
                [0.15, 0.13],
            ];
            let mut t = vessel(&tile, &line, &rows, &level);
            t += &vessel(&wet, &line, &[[0.1, 0.11], [0.1, 0.48]], &level);
            t += &vessel(
                &s.frame,
                &line,
                &[[0., 0.], [0., 0.05], [0.012, 0.062]],
                &level,
            );
            let edge = [
                [0.128, 0.52],
                [0., 0.52],
                [0., 0.585],
                [0.012, 0.6],
                [0.116, 0.6],
                [0.128, 0.585],
            ];
            t += &around(&s.frame, &line, &edge, &level);
            if fine {
                let core = [a - 0.02, b - 0.02];
                for (dir, long) in sides(core) {
                    let n = if long > 0.5 { 5 } else { 2 };
                    let step = 2. * (long - 0.05) / n as f64;
                    let r = 0.135;
                    for i in 0..n {
                        let mid = (i as f64 - 0.5 * (n - 1) as f64) * step;
                        // A star of two squares with a red heart.
                        let place =
                            |u: f64, v: f64, o: f64| on_side(dir, core, mid + u, 0.29 + v, o);
                        let square = |e: f64| mirrored(&[[e, -e], [e, e]]);
                        t += &lozenge(
                            &s.frame,
                            [0., 0.],
                            [1.36 * r, 1.36 * r],
                            [-0.004, 0.006],
                            0.002,
                            &place,
                        );
                        t += &panel(&s.frame, &square(0.95 * r), [-0.004, 0.0065], 0.002, &place);
                        t += &lozenge(
                            &tile,
                            [0., 0.],
                            [1.02 * r, 1.02 * r],
                            [0., 0.0095],
                            0.002,
                            &place,
                        );
                        t += &lozenge(
                            &s.cloth,
                            [0., 0.],
                            [0.5 * r, 0.5 * r],
                            [0., 0.013],
                            0.002,
                            &place,
                        );
                    }
                }
            }
            t
        }
        "station" => {
            let line = cornered(w, d, 0.2);
            let rows = [
                [0.03, 0.08],
                [0., 0.12],
                [0., 0.55],
                [0.012, 0.565],
                [0.09, 0.565],
                [0.1, 0.55],
                [0.12, 0.28],
                [0.2, 0.17],
            ];
            let mut t = vessel(&s.wood, &line, &rows, &level);
            t += &vessel(&s.frame, &line, &[[0.05, 0.], [0.05, 0.09]], &level);
            t += &vessel(&wet, &line, &[[0.09, 0.15], [0.09, 0.47]], &level);
            t += &hoop(&s.glow, &line, [0., 0.], [0.485, 0.497], 0.002);
            if fine {
                t += &hoop(&s.board, &line, [0., 0.], [0.14, 0.2], 0.004);
                let x = a - 0.045;
                let line = [
                    [x, 0., 0.55],
                    [x, 0., 0.65],
                    [x - 0.17, 0., 0.65],
                    [x - 0.17, 0., 0.61],
                ];
                t += &pipe(q, &s.metal, &line, 0.04, 0.014);
                for y in [-0.09, 0.09] {
                    t += &nail(q, &s.metal, [x, y, 0.565], [0., 0., 1.], 0.022);
                }
                // The temperature.
                t += &slab(
                    q,
                    &s.frame,
                    [-0.16, -b - 0.004, 0.3],
                    [0.16, 0.02 - b, 0.42],
                    0.004,
                );
                t += &slab(
                    q,
                    &s.glow,
                    [-0.12, -b - 0.007, 0.34],
                    [0.04, 0.02 - b, 0.38],
                    0.,
                );
            }
            t
        }
        "underworld" => {
            let line = |off: f64| -> Vec<Flat> {
                let half = [a - 0.02 - off, b - 0.02 - off];
                let all = CRACKS[..12].iter();
                all.map(|[x, y]| [half[0] * x, half[1] * y]).collect()
            };
            let rows = [
                [0.05, 0.],
                [0., 0.09],
                [0.04, 0.2],
                [0.045, 0.38],
                [0.005, 0.5],
                [0.012, 0.565],
                [0.03, 0.58],
                [0.1, 0.57],
                [0.115, 0.535],
                [0.14, 0.25],
                [0.2, 0.14],
            ];
            let mut t = vessel(&s.board, &line, &rows, &level);
            t += &vessel(&wet, &line, &[[0.1, 0.12], [0.1, 0.48]], &level);
            if fine {
                t += &hoop(&s.glow, &line, [0.043, 0.044], [0.275, 0.295], 0.004);
                for y in [-1., 1.] {
                    for (i, x) in [-0.54, -0.19, 0.17, 0.52].into_iter().enumerate() {
                        // Ribs hold the basin.
                        let p = |u: f64, out: f64, z: f64| [x + u, y * (b + out), z];
                        let rib = [
                            p(0.03, -0.055, 0.02),
                            p(0., -0.015, 0.2),
                            p(-0.01, -0.02, 0.45),
                            p(0., -0.07, 0.605),
                            p(0.02, -0.15, 0.59),
                        ];
                        t += &stem(q, &s.round, &rib, [0.026, 0.03, 0.01], q.pick(1, 3, 5));
                        if i % 3 == 0 {
                            t += &thorn(q, &s.round, p(0., -0.015, 0.4), [0., y, 0.9], 0.013, 0.07);
                        }
                    }
                }
            }
            t
        }
        "timber" | "nordic" => {
            let north = s.style == "nordic";
            let long = if north { w - 0.22 } else { w - 0.06 };
            let n = q.pick(4, 18, 26);
            let staves = staved(long, d - 0.02, 2.6, n, 0.007);
            let line = staved(long, d - 0.02, 2.6, n, 0.);
            let rows = [
                [0.045, 0.],
                [0.004, 0.5],
                [0.01, 0.51],
                [0.036, 0.51],
                [0.042, 0.5],
                [0.08, 0.09],
            ];
            let mut t = vessel(&s.wood, &staves, &rows, &level);
            t += &vessel(&wet, &line, &[[0.07, 0.08], [0.03, 0.42]], &level);
            let lean = |z: f64| 0.045 - 0.082 * z;
            for z in [0.09, 0.37] {
                let z = [z, z + if north { 0.05 } else { 0.035 }];
                t += &hoop(&s.metal, &line, z.map(lean), z, 0.006);
            }
            for x in [-1., 1.] {
                if north {
                    let at = [x * (0.5 * long - 0.02), 0., 0.49];
                    t += &slab(
                        q,
                        &s.frame,
                        [x * 0.5 * long - 0.03, -0.075, 0.12],
                        [x * 0.5 * long + 0.03, 0.075, 0.5],
                        0.01,
                    );
                    t += &beast(
                        q,
                        [&s.frame, &s.metal],
                        at,
                        [x, 0., 0.25],
                        unit([-0.25 * x, 0., 1.]),
                        0.15,
                    );
                } else {
                    // Two longer staves with a grip.
                    let half = [[0.09, 0.05], [0.1, 0.5], [0.09, 0.59], [0.06, 0.62]];
                    let place =
                        |u: f64, v: f64, o: f64| [x * (0.5 * long - 0.035 + 0.04 * v + o), u, v];
                    t += &panel(&s.frame, &mirrored(&half), [0., 0.045], 0.006, &place);
                    if fine {
                        let grip = [[-0.05, 0.57], [-0.05, 0.6], [0.05, 0.6], [0.05, 0.57]];
                        let grip = grip.map(|[u, z]| {
                            [x * (0.5 * long + 0.022 + 0.6 * (z - 0.57)), u, z - 0.02]
                        });
                        t += &pipe(q, &s.metal, &grip, 0.02, 0.009);
                    }
                }
            }
            t
        }
        _ => {
            let copper = g.own(
                "BathCopper",
                "a4623c detail=metal metal=.7 rough=.4 age=.2 smooth=64",
            );
            let line = rounded(w - 0.03, d - 0.02, 2.5, n);
            // The back is higher than the foot.
            let lift = |x: f64| 1. + 0.24 * ease((-x / a - 0.2) / 0.75);
            let rows = [
                [0.1, 0.06],
                [0.055, 0.1],
                [0.035, 0.3],
                [0.02, 0.455],
                [0.004, 0.465],
                [0., 0.48],
                [0.004, 0.495],
                [0.02, 0.5],
                [0.034, 0.49],
                [0.05, 0.3],
                [0.08, 0.13],
                [0.13, 0.1],
            ];
            let mut t = vessel(&copper, &line, &rows, &lift);
            t += &vessel(
                &wet,
                &line,
                &[[0.1, 0.09], [0.06, 0.15], [0.036, 0.41]],
                &level,
            );
            for x in [-0.45, 0.45] {
                t += &slab(
                    q,
                    &s.frame,
                    [x - 0.05, -0.36, 0.],
                    [x + 0.05, 0.36, 0.085],
                    0.012,
                );
            }
            if fine {
                for x in [-0.45, 0.45] {
                    for y in [-0.33, 0.33] {
                        t += &slab(
                            q,
                            &s.frame,
                            [x - 0.045, y - 0.03, 0.08],
                            [x + 0.045, y + 0.03, 0.14],
                            0.012,
                        );
                    }
                }
                for y in [-1., 1.] {
                    let grip = [[-0.08, 0.38], [-0.08, 0.35], [0.08, 0.35], [0.08, 0.38]];
                    let out = [-0.042, 0.004, 0.004, -0.042];
                    let grip: Vec<_> = grip
                        .iter()
                        .zip(out)
                        .map(|([u, z], o)| [*u, y * (b + o), *z])
                        .collect();
                    t += &pipe(q, &s.metal, &grip, 0.02, 0.01);
                }
                t += &hoop(&copper, &line, [0.037, 0.037], [0.23, 0.245], 0.004);
            }
            t
        }
    };
    g.add(&text);
}

/// How wide the walls of a pool are, and where its water stands.
const WALL: f64 = 0.27;
const LEVEL: f64 = 0.36;

/// A basin for several people with a seat below the water. Its four walls are
/// single parts, so that their boxes leave the inside free.
fn pool(g: &mut Good) {
    let s = Set::new(g);
    let q = g.q;
    let [w, d, h] = g.size;
    let [a, b] = [0.5 * w, 0.5 * d];
    let tile = tiles(g);
    let wooden = matches!(s.style, "timber" | "nordic");
    let (core, coping) = match s.style {
        "castle" | "stone" => (
            masonry(g),
            g.own("BathStone", "a29a8a detail=hewn edges=.3 smooth=24"),
        ),
        "dwarven" => (masonry(g), s.frame.clone()),
        "temple" => (s.frame.clone(), s.frame.clone()),
        "elven" => (
            s.frame.clone(),
            g.own(
                "BathStone",
                "ccccc1 detail=marble contrast=.25 rough=.5 smooth=24",
            ),
        ),
        "desert" => (tile.clone(), s.frame.clone()),
        "timber" | "nordic" => (s.board.clone(), s.other.clone()),
        "industrial" => (
            s.frame.clone(),
            g.own("BathConcrete", "9a9b96 detail=concrete age=.3"),
        ),
        "station" => (s.wood.clone(), s.wood.clone()),
        _ => (s.board.clone(), s.wood.clone()),
    };
    let cap = 0.085;
    let e = 0.02;
    let mut t = String::new();
    // Along X from end to end, along Y between those.
    let walls = [
        ([-a, -b], [a, WALL - b]),
        ([-a, b - WALL], [a, b]),
        ([-a, WALL - b], [WALL - a, b - WALL]),
        ([a - WALL, WALL - b], [a, b - WALL]),
    ];
    for (i, (p, r)) in walls.into_iter().enumerate() {
        let k = usize::from(i > 1);
        let mut lo = p;
        let mut hi = r;
        lo[1 - k] += e;
        hi[1 - k] -= e;
        if k == 0 {
            lo[0] += e;
            hi[0] -= e;
        }
        if wooden {
            // Planks above each other.
            let n = q.pick(1, 3, 3);
            let step = (h - cap) / n as f64;
            for j in 0..n {
                let z = j as f64 * step;
                let mat = if j % 2 == 0 { &core } else { &coping };
                t += &slab(q, mat, [lo[0], lo[1], z], [hi[0], hi[1], z + step], 0.008);
            }
        } else {
            t += &block(&core, [lo[0], lo[1], 0.], [hi[0], hi[1], h - cap + 0.002]);
        }
        let long = r[k] - p[k];
        let n = if wooden {
            1
        } else {
            q.pick(
                1,
                (long / 0.8).round() as usize,
                (long / 0.8).round() as usize,
            )
        };
        for j in 0..n {
            let [mut lo, mut hi] = [p, r];
            lo[k] = p[k] + long * j as f64 / n as f64 + 0.002;
            hi[k] = p[k] + long * (j + 1) as f64 / n as f64 - 0.002;
            t += &slab(
                q,
                &coping,
                [lo[0], lo[1], h - cap],
                [hi[0], hi[1], h],
                0.014,
            );
        }
    }
    // Floor, seat and a lining of tiles.
    let [x, y] = [a - WALL + 0.03, b - WALL + 0.03];
    let lining = if wooden { &s.wood } else { &tile };
    t += &block(lining, [-x, -y, 0.], [x, y, 0.06]);
    t += &block(lining, [-x, y - 0.4, 0.05], [x, y, 0.2]);
    if lined(s.style) {
        // The coping reaches a little over it.
        let z = [0.05, h - cap + 0.004];
        let l = 0.026;
        for k in [-1., 1.] {
            let [u, v] = [k * x, k * (x - l)];
            t += &block(lining, [u.min(v), -y, z[0]], [u.max(v), y, z[1]]);
            let [u, v] = [k * y, k * (y - l)];
            t += &block(lining, [-x, u.min(v), z[0]], [x, u.max(v), z[1]]);
        }
    }
    if s.fine() {
        t += &trim(&s, &coping, [a - e, b - e], h - cap);
        // Spouts above the seat.
        for x in [-0.25 * a, 0.25 * a] {
            let line = [
                [x, b - 0.13, h - 0.01],
                [x, b - 0.13, h + 0.03],
                [x, b - WALL - 0.06, h + 0.03],
                [x, b - WALL - 0.06, h - 0.02],
            ];
            t += &pipe(q, &s.metal, &line, 0.04, 0.017);
        }
    }
    g.add(&t);
}
/// The ornaments on the outer sides of a pool, some of them from its coping.
fn trim(s: &Set, stone: &str, core: Flat, top: f64) -> String {
    let q = s.q;
    let mut t = String::new();
    let mid = 0.5 * top;
    for (dir, long) in sides(core) {
        let place = |u: f64, v: f64, o: f64| on_side(dir, core, u, v, o);
        let n = (long / 0.36).round().max(2.) as usize;
        let step = 2. * (long - 0.05) / n as f64;
        let spot = |i: usize| (i as f64 - 0.5 * (n - 1) as f64) * step;
        let bar = |mat: &str, x: Flat, z: Flat, out: f64| {
            let line = [[x[1], z[0]], [x[1], z[1]], [x[0], z[1]], [x[0], z[0]]];
            panel(mat, &line, [-0.004, out], 0.003, &place)
        };
        let whole = [0.02 - long, long - 0.02];
        match s.style {
            "station" => {
                t += &bar(&s.frame, whole, [0., 0.07], 0.004);
                t += &bar(&s.glow, whole, [top - 0.035, top - 0.02], 0.005);
                for i in 0..n {
                    let x = [spot(i) - 0.46 * step, spot(i) + 0.46 * step];
                    t += &bar(&s.board, x, [0.1, top - 0.06], 0.008);
                }
            }
            "timber" | "nordic" => {
                for i in 0..=n {
                    let x = spot(i) - 0.5 * step;
                    t += &bar(&s.frame, [x - 0.045, x + 0.045], [0., top], 0.018);
                }
                t += &bar(&s.metal, whole, [0.25 * top, 0.25 * top + 0.035], 0.006);
            }
            "industrial" => {
                t += &bar(&s.metal, whole, [0.02, 0.06], 0.012);
                for i in 0..=n {
                    let x = spot(i) - 0.5 * step;
                    t += &bar(&s.frame, [x - 0.03, x + 0.03], [0.05, top], 0.016);
                    t += &nail(
                        q,
                        &s.metal,
                        place(x, 0.8 * top, 0.016),
                        [dir[0], dir[1], 0.],
                        0.011,
                    );
                }
            }
            "underworld" => {
                for i in 0..=n {
                    let x = spot(i) - 0.5 * step;
                    let line = [
                        place(x, 0.012, 0.012),
                        place(x + 0.03, mid, 0.016),
                        place(x, top + 0.01, 0.),
                    ];
                    t += &stem(q, &s.round, &line, [0.02, 0.028, 0.016], q.pick(1, 2, 4));
                }
                for i in 0..n {
                    let x = [spot(i) - 0.2 * step, spot(i) + 0.24 * step];
                    let z = mid + 0.04 * if i % 2 == 0 { 1. } else { -1. };
                    t += &bar(&s.glow, x, [z, z + 0.014], 0.003);
                }
            }
            "elven" | "castle" => {
                let wide = 0.4 * step;
                let (z0, high) = (0.05, top - 0.09);
                let half: Vec<_> = [0., 0.4, 0.6, 0.75, 0.88, 0.97, 1.]
                    .map(|k| {
                        let z = k * high;
                        [
                            point_arch(z, wide, 0.35 * high, 0.65 * high).max(0.004),
                            z0 + z,
                        ]
                    })
                    .to_vec();
                for i in 0..n {
                    let shape = |k: f64| -> Vec<Flat> {
                        let line = mirrored(&half);
                        line.iter()
                            .map(|[u, v]| {
                                [spot(i) + k * u, z0 + 0.014 * (1. - k) / 0.1 + k * (v - z0)]
                            })
                            .collect()
                    };
                    t += &panel(&s.metal, &shape(1.), [-0.004, 0.006], 0.003, &place);
                    t += &panel(stone, &shape(0.9), [0., 0.011], 0.004, &place);
                }
            }
            "dwarven" | "temple" | "desert" => {
                let bright = if s.style == "desert" {
                    &s.frame
                } else {
                    &s.metal
                };
                let heart = match s.style {
                    "dwarven" => &s.glow,
                    "temple" => &s.frame,
                    _ => &s.cloth,
                };
                for i in 0..n {
                    let r = [0.42 * step.min(0.4), 0.36 * top];
                    let at = [spot(i), mid];
                    for (mat, k, o) in [
                        (bright, 1., 0.008),
                        (&s.frame, 0.72, 0.013),
                        (heart, 0.34, 0.017),
                    ] {
                        t += &lozenge(mat, at, r.map(|v| k * v), [-0.004, o], 0.003, &place);
                    }
                }
                t += &bar(bright, whole, [0.012, 0.035], 0.006);
                t += &bar(bright, whole, [top - 0.034, top - 0.012], 0.006);
            }
            _ => {
                t += &bar(stone, whole, [0.01, 0.06], 0.02);
            }
        }
    }
    t
}
/// Whether tiles cover the inner sides of its walls.
fn lined(style: &str) -> bool {
    !matches!(style, "timber" | "nordic" | "desert")
}
/// The water of a pool. It ends a hair before the walls and above the seat,
/// so that the two models do not run through each other.
fn surface(g: &mut Good) {
    let mat = water(g);
    let e = if lined(g.style) { 0. } else { 0.016 };
    let [a, b] = [0.5 * g.size[0] + e, 0.5 * g.size[1] + e];
    g.add(&block(&mat, [-a, -b, 0.202], [a, b, LEVEL]));
}

/// A bowl of water on a small table, with a mirror above it.
fn washstand(g: &mut Good) {
    let s = Set::new(g);
    let q = g.q;
    let [w, d, h] = g.size;
    let [a, b] = [0.5 * w, 0.5 * d];
    let top = 0.8;
    let t = 0.045;
    let mut text = s.top([0., 0.], [w, d], [top - t, top]);
    if matches!(s.style, "castle" | "dwarven" | "desert" | "station") {
        let foot = 0.07;
        text += &slab(
            q,
            if s.style == "station" {
                &s.frame
            } else {
                &s.body
            },
            [0.08 - a, 0.08 - b, 0.],
            [a - 0.08, b - 0.05, foot + 0.01],
            0.008,
        );
        text += &s.cabinet(
            [0.05 - a, a - 0.05],
            [0.05 - b, b - 0.03],
            [foot, top - t + 0.003],
            2,
            false,
        );
    } else {
        let half = [a - 0.07, b - 0.07];
        text += &s.legs([0., 0.], half, 0.055, [0., top - t + 0.004]);
        let shelf = if s.style == "temple" {
            &s.frame
        } else {
            &s.board
        };
        text += &slab(
            q,
            shelf,
            [-half[0], -half[1], 0.2],
            [half[0], half[1], 0.225],
            0.005,
        );
        text += &slab(
            q,
            if s.style == "temple" {
                &s.frame
            } else {
                &s.body
            },
            [-half[0], -half[1], top - t - 0.08],
            [half[0], half[1], top - t + 0.003],
            0.005,
        );
        if s.fine() {
            let [linen, dyed] = cloths(g);
            for (x, mat) in [(-0.2, &linen), (-0.07, &dyed), (0.06, &linen)] {
                text += &roll(q, mat, [x, -0.15, 0.225], 0.3, 0.061);
            }
        }
    }
    // The bowl, filled.
    let mat = ware(g);
    let r = 0.185;
    let y = -0.035;
    let rows = [
        [0.02, 0.],
        [0.08, 0.],
        [0.085, 0.012],
        [0.15, 0.06],
        [r, 0.115],
        [r + 0.008, 0.125],
        [r - 0.006, 0.127],
        [0.14, 0.066],
        [0.02, 0.026],
    ];
    text += &lathe(&mat, [0., y, top - 0.001], &rows, q.pick(8, 16, 28));
    let wet = water(g);
    text += &lathe(
        &wet,
        [0., y, top],
        &[
            [0.002, 0.02],
            [0.05, 0.02],
            [0.145, 0.06],
            [0.176, 0.1],
            [0.002, 0.1],
        ],
        q.pick(8, 16, 28),
    );
    // The mirror stands on the back of the top.
    let glass = g.common(
        "Mirror",
        "b9c6ca detail=plain metal=.92 rough=.1 bump=.001 contrast=.05 dirt=0 smooth=40",
    );
    let (lo, hi) = (1.0, h - 0.1);
    let mid = 0.5 * (lo + hi);
    let back = b - 0.03;
    let place = |u: f64, v: f64, o: f64| [u, back - o, v];
    let frame = match s.style {
        "temple" | "elven" => &s.metal,
        "desert" | "station" => &s.wood,
        _ => &s.frame,
    };
    let oval = matches!(s.style, "temple" | "elven" | "underworld");
    let half = [0.27, 0.5 * (hi - lo)];
    let shape = |e: f64| -> Vec<Flat> {
        let [u, v] = half.map(|h| h - e);
        if oval {
            let n = q.pick(8, 16, 28);
            // From the lowest point up one side and down the other.
            return (0..n)
                .map(|i| {
                    let (s, c) = libm::sincos(TAU * (i as f64 + 0.5) / n as f64);
                    [u * s, mid - v * c]
                })
                .collect();
        }
        let c = if matches!(s.style, "station" | "dwarven") {
            0.07
        } else {
            0.
        };
        if c > 0. {
            return mirrored(&[
                [u - c, mid - v],
                [u, mid - v + c],
                [u, mid + v - c],
                [u - c, mid + v],
            ]);
        }
        mirrored(&[[u, mid - v], [u, mid + v]])
    };
    text += &panel(frame, &shape(0.), [-0.015, 0.022], 0.007, &place);
    text += &panel(&glass, &shape(0.04), [0., 0.026], 0.002, &place);
    for x in [-1., 1.] {
        // Two posts from the top to the middle of the mirror.
        let post = [[x * 0.2, back, top - 0.01], [x * 0.2, back, mid]];
        text += &bar(
            frame,
            post[0],
            post[1],
            [1., 0., 0.],
            [0.035, 0.024],
            Cut::Square,
        );
    }
    if s.fine() {
        let y = [back - 0.022, back + 0.015];
        if matches!(s.style, "industrial" | "station") {
            // A lamp above the glass, whose crest would reach into the wall.
            let [lo, hi] = [[-0.2, y[0] - 0.05, hi - 0.006], [0.2, y[1], hi + 0.045]];
            text += &slab(q, frame, lo, hi, 0.008);
            text += &slab(
                q,
                &s.glow,
                [-0.17, lo[1] - 0.004, lo[2] + 0.016],
                [0.17, lo[1] + 0.01, lo[2] + 0.034],
                0.,
            );
        } else if !oval {
            text += &crest(&s, 0.27, [hi - 0.004, h], y);
        } else {
            for x in [-1., 0., 1.] {
                let foot = [0.07 * x, back, hi - 0.012 - 0.01 * x.abs()];
                let tip = [0.15 * x, back - 0.01, h - 0.03 * x.abs()];
                text += &match s.style {
                    "underworld" => thorn(q, &s.round, foot, less(tip, foot), 0.018, 0.1),
                    _ => leaf(q, &s.metal, foot, tip, [0., -1., 0.1], 0.05),
                };
            }
        }
        if s.style == "station" {
            text += &slab(
                q,
                &s.glow,
                [-0.17, back - 0.03, lo + 0.015],
                [0.17, back - 0.02, lo + 0.027],
                0.,
            );
        }
        // Soap in a dish, and a small jug.
        let soap = g.common("Soap", "d9c9a0 detail=plain rough=.6 smooth=50");
        text += &slab(
            q,
            &mat,
            [0.27, -0.15, top - 0.001],
            [0.39, -0.07, top + 0.012],
            0.004,
        );
        text += &slab(
            q,
            &soap,
            [0.29, -0.135, top + 0.01],
            [0.37, -0.085, top + 0.036],
            0.008,
        );
        let jug = [
            [0.005, 0.],
            [0.035, 0.],
            [0.05, 0.05],
            [0.045, 0.1],
            [0.022, 0.14],
            [0.03, 0.17],
            [0.024, 0.17],
            [0.016, 0.14],
            [0.005, 0.12],
        ];
        text += &lathe(&mat, [-0.32, 0.03, top - 0.001], &jug, q.pick(6, 10, 18));
    }
    g.add(&text);
}

/// White linen and cloth in the colour of the style.
fn cloths(g: &mut Good) -> [String; 2] {
    let linen = if g.style == "underworld" {
        "8d8396"
    } else {
        "e4ddcd"
    };
    [woven(g, "BathLinen", linen), g.mat("Cloth")]
}
/// A rolled towel that lies along Y from `at`, a point of its lower side.
fn roll(q: Quality, mat: &str, at: Point, long: f64, r: f64) -> String {
    let n = q.pick(5, 8, 14);
    let at = [at[0], at[1], at[2] + r * libm::cos(PI / n as f64) - 0.002];
    let rows = [
        [0.012, 0.3 * r],
        [0.004, 0.55 * r],
        [0., 0.88 * r],
        [0.012, r],
        [long - 0.012, r],
        [long, 0.88 * r],
        [long - 0.012, 0.3 * r],
    ];
    turned_along(mat, at, [0., 1., 0.], &rows, n)
}
/// A towel over a rail along X: where it hangs from and to, its length in
/// front and behind.
fn hanging(q: Quality, mat: &str, x: Flat, [y, z]: Flat, long: Flat, wave: f64) -> String {
    let n = q.pick(1, 4, 9);
    let thick = 0.012;
    let r = 0.02;
    let rings: Vec<Vec<Point>> = (0..=n)
        .map(|i| {
            let k = i as f64 / n as f64;
            let u = mix(x[0], x[1], k);
            // Folds grow towards the lower edge.
            let fold = wave * libm::sin(TAU * 1.5 * k + 0.6);
            let line = |r: f64, e: f64| {
                [
                    [y - r + fold - 0.006, z - long[0] + e],
                    [y - r + 0.4 * fold, z - 0.5 * long[0]],
                    [y - r, z],
                    [y - 0.6 * r, z + 0.8 * r],
                    [y + 0.6 * r, z + 0.8 * r],
                    [y + r, z],
                    [y + r - 0.4 * fold, z - 0.5 * long[1]],
                    [y + r - fold + 0.006, z - long[1] + e],
                ]
            };
            let outer = line(r, 0.);
            let inner = line(r - thick, 0.002);
            let all = outer.into_iter().chain(inner.into_iter().rev());
            all.map(|[y, z]| [u, y, z]).collect()
        })
        .collect();
    capped(mat, &rings, "strip")
}
/// A rail with towels and more of them on a shelf below.
fn towels(g: &mut Good) {
    let s = Set::new(g);
    let q = g.q;
    let [w, d, h] = g.size;
    let [a, b] = [0.5 * w, 0.5 * d];
    let [linen, dyed] = cloths(g);
    let stone = matches!(s.style, "temple" | "dwarven");
    let shelf = if stone { &s.frame } else { &s.board };
    let x = a - 0.045;
    let rail = h - 0.05;
    // Bones stand upright, their thin end would miss the foot.
    let (foot, out) = if s.style == "underworld" {
        (0.055, 0.)
    } else {
        (0.045, 1.)
    };
    let mut t = String::new();
    for k in [-1., 1.] {
        t += &s.leg([k * x, 0.], 0.05, [0.03, h - 0.02], [k * out, 0.]);
        t += &slab(
            q,
            if stone { &s.frame } else { &s.body },
            [k * x - 0.045, -b, 0.],
            [k * x + 0.045, b, foot],
            0.01,
        );
        t += &nail(q, &s.metal, [k * x, 0., h - 0.02], [0., 0., 1.], 0.026);
    }
    let low = 0.17;
    t += &slab(
        q,
        shelf,
        [-x, 0.02 - b, low - 0.03],
        [x, b - 0.02, low],
        0.006,
    );
    t += &rung(q, &s.metal, [-x, 0., rail], [x, 0., rail], 0.014);
    t += &rung(q, &s.metal, [-x, 0.1, 0.62], [x, 0.1, 0.62], 0.012);
    for k in [-1., 1.] {
        t += &rung(
            q,
            &s.metal,
            [k * x, -0.01, 0.62],
            [k * x, 0.115, 0.62],
            0.011,
        );
    }
    t += &hanging(q, &linen, [-0.34, -0.02], [0., rail], [0.5, 0.36], 0.012);
    t += &hanging(q, &dyed, [0.03, 0.33], [0., rail], [0.42, 0.44], -0.01);
    t += &hanging(q, &linen, [-0.1, 0.26], [0.1, 0.62], [0.24, 0.3], 0.006);
    if s.fine() {
        // A woven stripe above the hem.
        t += &slab(
            q,
            &dyed,
            [-0.335, -0.042, rail - 0.36],
            [-0.025, -0.014, rail - 0.33],
            0.,
        );
        let r = 0.062;
        for (i, u) in [-0.29, -0.155, -0.02].into_iter().enumerate() {
            let mat = if i == 1 { &dyed } else { &linen };
            t += &roll(q, mat, [u, -0.14, low], 0.28, r);
        }
        t += &roll(q, &linen, [-0.0875 - 0.135, -0.13, low + 1.52 * r], 0.27, r);
        // Folded ones beside them.
        for i in 0..3 {
            let mat = if i == 1 { &dyed } else { &linen };
            let z = low - 0.002 + 0.042 * i as f64;
            t += &slab(q, mat, [0.1, -0.12, z], [0.36, 0.13, z + 0.044], 0.012);
        }
    }
    g.add(&t);
}

/// A pail of water with a bail.
fn bucket(g: &mut Good) {
    let s = Set::new(g);
    let q = g.q;
    let [w, _, h] = g.size;
    let wet = water(g);
    let wooden = matches!(s.style, "stone" | "castle" | "timber" | "nordic" | "elven");
    let body = if wooden || s.style == "station" {
        s.wood.clone()
    } else if s.style == "industrial" || s.style == "underworld" {
        s.metal.clone()
    } else {
        ware(g)
    };
    let r = 0.5 * w - 0.02;
    let high = 0.25;
    let lean = |z: f64| 0.045 * (1. - z / high);
    let rows = [[0.045, 0.], [0., high], [0.018, high], [0.055, 0.03]];
    let staves = |joint: f64| staved(2. * r, 2. * r, 2., q.pick(4, 11, 15), joint);
    let (jointed, tight) = (staves(0.007), staves(0.));
    let round = rounded(2. * r, 2. * r, 2., q.pick(8, 14, 24));
    let [outer, line]: [Outline<'_>; 2] = if wooden {
        [&jointed, &tight]
    } else {
        [&round; 2]
    };
    let mut t = vessel(&body, outer, &rows, &level);
    t += &vessel(&wet, line, &[[0.05, 0.028], [0.014, 0.2]], &level);
    let band = if s.style == "station" {
        &s.frame
    } else {
        &s.metal
    };
    for z in [0.045, 0.18] {
        let z = [z, z + 0.022];
        t += &hoop(band, line, z.map(lean), z, 0.004);
    }
    // The bail stands upright between two ears.
    let x = r - 0.004;
    for k in [-1., 1.] {
        t += &slab(
            q,
            band,
            [k * x - 0.01, -0.025, high - 0.05],
            [k * x + 0.01, 0.025, high + 0.03],
            0.003,
        );
    }
    let n = q.pick(4, 8, 14);
    let arc: Vec<Point> = (0..=n)
        .map(|i| {
            let (s, c) = libm::sincos(PI * i as f64 / n as f64);
            [-x * c, 0., high + 0.01 + (h - high - 0.018) * s]
        })
        .collect();
    t += &tube(q, band, &arc, 0.007);
    g.add(&t);
}

/// A cabin on board, open in front.
fn shower(g: &mut Good) {
    let s = Set::new(g);
    let q = g.q;
    let [a, b] = [0.5 * g.size[0], 0.5 * g.size[1]];
    let h = g.size[2];
    let pane = g.own("BathPane", "b7ced6 detail=plain rough=.2 smooth=24");
    let mut t = slab(
        q,
        &s.frame,
        [0.03 - a, 0.03 - b, 0.],
        [a - 0.03, b - 0.03, 0.05],
        0.006,
    );
    t += &slab(q, &s.wood, [-a, -b, 0.045], [a, b, 0.09], 0.012);
    t += &slab(
        q,
        &s.board,
        [0.1 - a, 0.08 - b, 0.086],
        [a - 0.1, b - 0.12, 0.096],
        0.004,
    );
    t += &slab(q, &s.wood, [-a, b - 0.08, 0.085], [a, b, h - 0.08], 0.01);
    t += &slab(q, &s.wood, [-a, -b, h - 0.09], [a, b, h], 0.014);
    t += &slab(
        q,
        &s.glow,
        [0.12 - a, 0.1 - b, h - 0.096],
        [a - 0.12, 0.13 - b, h - 0.08],
        0.,
    );
    for k in [-1., 1.] {
        let side = |mat: &str, x: Flat, y: Flat, z: Flat, c: f64| {
            let [u, v] = [k * x[0], k * x[1]];
            slab(q, mat, [u.min(v), y[0], z[0]], [u.max(v), y[1], z[1]], c)
        };
        t += &side(
            &s.wood,
            [a - 0.06, a],
            [-b, 0.07 - b],
            [0.085, h - 0.08],
            0.01,
        );
        t += &side(
            &pane,
            [a - 0.035, a - 0.015],
            [0.06 - b, b - 0.07],
            [0.3, h - 0.25],
            0.,
        );
        t += &side(
            &s.wood,
            [a - 0.05, a - 0.004],
            [0.06 - b, b - 0.07],
            [0.085, 0.31],
            0.006,
        );
        t += &side(
            &s.frame,
            [a - 0.045, a - 0.008],
            [0.06 - b, b - 0.07],
            [h - 0.26, h - 0.085],
            0.004,
        );
    }
    // Pipe, head, a valve and a drain.
    let y = b - 0.1;
    let line = [
        [0., y, 1.05],
        [0., y, 1.95],
        [0., 0.02, 1.95],
        [0., 0.02, 1.9],
    ];
    t += &pipe(q, &s.metal, &line, 0.07, 0.013);
    let n = q.pick(6, 12, 20);
    let head = [[0., 0.11], [0.018, 0.12], [0.03, 0.1], [0.05, 0.02]];
    t += &turned_along(&s.metal, [0., 0.02, 1.86], [0., 0., 1.], &head, n);
    t += &slab(
        q,
        &s.frame,
        [-0.09, b - 0.115, 1.02],
        [0.09, b - 0.07, 1.22],
        0.006,
    );
    t += &slab(
        q,
        &s.glow,
        [-0.06, b - 0.119, 1.15],
        [0.06, b - 0.1, 1.19],
        0.,
    );
    t += &nail(q, &s.metal, [0., b - 0.115, 1.08], [0., -1., 0.], 0.03);
    let drain = [[0., 0.07], [0.004, 0.07], [0.006, 0.05]];
    t += &turned_along(&s.frame, [0., -0.02, 0.095], [0., 0., 1.], &drain, n);
    g.add(&t);
}
